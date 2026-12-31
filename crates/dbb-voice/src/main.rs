//! Le moteur de dictée : un programme à part, livré avec DBB, qui écrit ce qu'il entend.
//!
//! C'est le seul endroit où tourne la bibliothèque qui calcule. S'il plante, se bloque ou ne se
//! lance pas, DBB perd une conversation, rien d'autre.

use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use dbb_voice::model::{self, Pace};
use dbb_voice::protocol::{read, write, Reply, Request};
use dbb_voice::SAMPLE_RATE;
use transcribe_cpp::{
    Backend, BackendMask, Model, ModelOptions, ParakeetBufferedStreamOptions, RunOptions, Session,
    StreamExtension, StreamOptions,
};

type Asked = (Request, Vec<f32>);

/// Sert DBB jusqu'à ce qu'il ferme la conversation.
fn main() {
    let mut replies = match take_stdout() {
        Ok(file) => file,
        Err(err) => {
            eprintln!("moteur de dictée : pas de sortie ({err})");
            leave(2)
        }
    };
    let (tx, asked) = mpsc::channel();
    thread::spawn(move || listen(&tx));

    let mut session: Option<Session> = None;
    while let Ok((request, sound)) = asked.recv() {
        let reply = match (request, session.as_mut()) {
            (
                Request::Load {
                    path,
                    processor_only,
                },
                _,
            ) => match load(&path, processor_only) {
                Ok((ready, trial_ms)) => {
                    session = Some(ready);
                    Reply::Loaded { trial_ms }
                }
                Err(why) => Reply::Failed { why },
            },
            (Request::Begin { language, pace }, Some(session)) => {
                if follow(session, &language, pace, &asked, &mut replies).is_err() {
                    leave(1)
                }
                continue;
            }
            (Request::Whole { language }, Some(session)) => {
                match session.run(&sound, &options(&language)) {
                    Ok(transcript) => Reply::Written {
                        text: transcript.text,
                    },
                    Err(err) => failed(err),
                }
            }
            (Request::Forget, _) => Reply::Forgotten,
            (Request::Feed | Request::Finish, _) => failed("aucun texte en cours"),
            (_, None) => failed("aucun modèle chargé"),
        };
        if write(&mut replies, &reply, &[]).is_err() {
            leave(1)
        }
    }
    leave(0)
}

/// Écrit en direct, jusqu'à la fin du texte ou son abandon.
fn follow(
    session: &mut Session,
    language: &str,
    pace: Pace,
    asked: &Receiver<Asked>,
    replies: &mut File,
) -> io::Result<()> {
    let mut stream = match session.stream(&options(language), &live_options(pace)) {
        Ok(stream) => stream,
        Err(err) => return write(replies, &failed(err), &[]),
    };
    write(replies, &Reply::Begun, &[])?;
    while let Ok((request, sound)) = asked.recv() {
        let reply = match request {
            Request::Feed => match stream.feed(&sound) {
                Ok(update) => Reply::Heard {
                    samples: sound.len(),
                    text: (update.committed_changed || update.tentative_changed)
                        .then(|| stream.text().full),
                },
                Err(err) => return write(replies, &failed(err), &[]),
            },
            Request::Finish => {
                let reply = match stream.finalize() {
                    Ok(_) => Reply::Written {
                        text: stream.text().full,
                    },
                    Err(err) => failed(err),
                };
                return write(replies, &reply, &[]);
            }
            Request::Forget => return write(replies, &Reply::Forgotten, &[]),
            other => {
                let why = format!("inattendu pendant un texte en direct : {other:?}");
                return write(replies, &Reply::Failed { why }, &[]);
            }
        };
        write(replies, &reply, &[])?;
    }
    Ok(())
}

fn options(language: &str) -> RunOptions {
    RunOptions {
        language: Some(language.to_string()),
        ..Default::default()
    }
}

fn live_options(pace: Pace) -> StreamOptions {
    StreamOptions {
        family: Some(StreamExtension::ParakeetBuffered(
            ParakeetBufferedStreamOptions {
                left_ms: Some(model::BEFORE as i32),
                chunk_ms: Some(pace.step as i32),
                right_ms: Some(pace.ahead as i32),
            },
        )),
        ..Default::default()
    }
}

/// Charge le modèle, et mesure le temps qu'il met ici à lire quelques secondes.
fn load(path: &Path, processor_only: bool) -> Result<(Session, u64), String> {
    transcribe_cpp::init_logging();
    // Parler à la carte graphique fait tourner son pilote : si on n'en veut pas, on ne demande
    // même pas si elle est là.
    let (started, backend) = if processor_only {
        let processor = transcribe_cpp::init_backends_with(None::<&Path>, BackendMask::CPU);
        (processor, Backend::Cpu)
    } else {
        (transcribe_cpp::init_backends_default(), Backend::Auto)
    };
    started.map_err(text)?;
    let options = ModelOptions {
        backend,
        ..Default::default()
    };
    let mut session = Model::load_with(path, &options)
        .and_then(|model| model.session())
        .map_err(text)?;

    // Le tout premier calcul prépare la carte graphique, et peut durer plusieurs secondes :
    // autant le faire sur du silence, plutôt que sur les premiers mots.
    let mut read = |sound: &[f32]| session.run(sound, &RunOptions::default()).map_err(text);
    read(&vec![0.0; SAMPLE_RATE])?;
    let began = Instant::now();
    read(&model::trial())?;
    let trial_ms = began.elapsed().as_millis() as u64;
    Ok((session, trial_ms))
}

fn text(err: impl ToString) -> String {
    err.to_string()
}

fn failed(why: impl ToString) -> Reply {
    Reply::Failed { why: text(why) }
}

/// Lit les demandes sans attendre le calcul en cours. Quand DBB ferme la conversation, ou
/// disparaît, le programme s'arrête aussitôt, même au milieu d'un calcul.
fn listen(to: &Sender<Asked>) {
    let mut from = BufReader::new(io::stdin().lock());
    loop {
        match read(&mut from) {
            Ok(Some(asked)) => {
                if to.send(asked).is_err() {
                    leave(1)
                }
            }
            Ok(None) => leave(0),
            Err(err) => {
                eprintln!("moteur de dictée : demande illisible ({err})");
                leave(1)
            }
        }
    }
}

/// Quitte sans passer par le ménage de la bibliothèque : sur Mac, il peut planter si un modèle
/// est encore chargé. Le système reprend toute la mémoire de lui-même.
fn leave(code: i32) -> ! {
    let _ = io::stderr().flush();
    // SAFETY: rien ne s'exécute après la fin du programme.
    unsafe { libc::_exit(code) }
}

/// Garde la vraie sortie pour les réponses, et envoie tout le reste vers les erreurs : une
/// ligne écrite par la bibliothèque au milieu d'une réponse la rendrait illisible.
#[cfg(unix)]
fn take_stdout() -> io::Result<File> {
    use std::os::fd::FromRawFd;
    // SAFETY: de simples copies de descripteurs ; le nouveau n'appartient qu'au fichier rendu.
    unsafe {
        let ours = libc::dup(libc::STDOUT_FILENO);
        if ours < 0 || libc::dup2(libc::STDERR_FILENO, libc::STDOUT_FILENO) < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_fd(ours))
    }
}

#[cfg(windows)]
fn take_stdout() -> io::Result<File> {
    use std::os::windows::io::FromRawHandle;
    // SAFETY: la bibliothèque écrit par le descripteur 1 du langage C, qu'on détourne. Les
    // réponses passent par une copie de l'original, qui n'appartient qu'au fichier rendu.
    unsafe {
        let ours = libc::dup(1);
        if ours < 0 || libc::dup2(2, 1) < 0 {
            return Err(io::Error::last_os_error());
        }
        let handle = libc::get_osfhandle(ours);
        if handle == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_handle(handle as _))
    }
}
