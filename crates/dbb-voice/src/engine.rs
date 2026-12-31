//! Le moteur vu de DBB : un programme lancé à la demande, à qui on parle sans jamais attendre.
//!
//! Il est livré avec l'app, à côté d'elle, et n'en fait pas partie : rien de ce qui le concerne
//! ne peut empêcher DBB de s'ouvrir.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::protocol::{read, write, Reply, Request};

/// Les dernières lignes du moteur, pour comprendre pourquoi il s'est arrêté.
const KEPT_LINES: usize = 40;
/// Le temps qu'on lui laisse pour s'arrêter de lui-même.
const GRACE: Duration = Duration::from_millis(800);

/// Comment lancer le moteur.
#[derive(Debug, Clone)]
pub struct Program {
    pub path: PathBuf,
    pub args: Vec<OsString>,
    /// Multiplie le temps qu'on lui laisse avant de le croire bloqué : 1, sauf dans les essais.
    pub patience: f32,
}

impl Program {
    /// Le moteur livré avec l'app, rangé à côté d'elle.
    pub fn beside_app() -> Self {
        let name = if cfg!(windows) {
            "dbb-voice.exe"
        } else {
            "dbb-voice"
        };
        let app = std::env::current_exe().unwrap_or_default();
        Self {
            path: app.with_file_name(name),
            args: Vec::new(),
            patience: 1.0,
        }
    }

    /// Il est bien là : un antivirus peut l'avoir retiré.
    pub fn exists(&self) -> bool {
        self.path.is_file()
    }
}

/// Ce qui arrive du moteur.
#[derive(Debug)]
pub enum Said {
    Reply(Reply),
    /// Il ne répondra plus : il s'est arrêté, ou ne dit plus rien de lisible.
    Left,
}

pub struct Engine {
    child: Option<Child>,
    to: Option<Sender<(Request, Vec<f32>)>>,
    lines: Arc<Mutex<VecDeque<String>>>,
}

impl Engine {
    /// Lance le moteur. `say` reçoit ses réponses sur un autre fil d'exécution, et `Said::Left`
    /// une seule fois, à la fin.
    pub fn start(program: &Program, say: impl Fn(Said) + Send + 'static) -> io::Result<Self> {
        let mut command = Command::new(&program.path);
        command
            .args(&program.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Sans fenêtre de console.
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn()?;
        let (stdin, stdout, stderr) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());

        let (to, asked) = mpsc::channel::<(Request, Vec<f32>)>();
        thread::spawn(move || {
            let Some(mut stdin) = stdin else { return };
            // Fermer l'envoi ferme l'entrée du moteur, et c'est ce qui l'arrête.
            for (request, sound) in asked {
                if write(&mut stdin, &request, &sound).is_err() {
                    return;
                }
            }
        });

        thread::spawn(move || {
            if let Some(stdout) = stdout {
                let mut from = BufReader::new(stdout);
                while let Ok(Some((reply, _))) = read(&mut from) {
                    say(Said::Reply(reply));
                }
            }
            say(Said::Left);
        });

        let lines = Arc::new(Mutex::new(VecDeque::new()));
        let kept = Arc::clone(&lines);
        thread::spawn(move || {
            let Some(stderr) = stderr else { return };
            for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                if kept.len() == KEPT_LINES {
                    kept.pop_front();
                }
                kept.push_back(String::from_utf8_lossy(&line).trim_end().to_string());
            }
        });

        Ok(Self {
            child: Some(child),
            to: Some(to),
            lines,
        })
    }

    /// Demande sans attendre : la réponse arrivera par `say`.
    pub fn ask(&self, request: Request, sound: Vec<f32>) {
        if let Some(to) = &self.to {
            // Un moteur parti ne lit plus : `Said::Left` l'a dit, ou va le dire.
            let _ = to.send((request, sound));
        }
    }

    pub fn id(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// Ses dernières lignes, la plus récente à la fin.
    pub fn last_lines(&self) -> Vec<String> {
        let lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.iter().cloned().collect()
    }

    /// L'arrête, et attend qu'il le soit.
    pub fn stop(mut self) {
        self.to = None;
        if let Some(child) = self.child.take() {
            wait_or_kill(child);
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.to = None;
        if let Some(child) = self.child.take() {
            thread::spawn(move || wait_or_kill(child));
        }
    }
}

/// Il s'arrête de lui-même quand son entrée se ferme. S'il est bloqué, on l'arrête.
fn wait_or_kill(mut child: Child) {
    let step = Duration::from_millis(20);
    for _ in 0..GRACE.as_millis() / step.as_millis() {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(step);
    }
    let _ = child.kill();
    let _ = child.wait();
}
