//! La dictée, avec un faux micro et un faux moteur qui tombe en panne sur commande.
//!
//! Le faux moteur écrit combien de valeurs il a entendues et une somme de contrôle : un morceau
//! de son perdu, doublé ou déplacé change le texte.

mod stage;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use dbb_types::{VoiceEnded as Ended, VoiceProblem as Problem, VoiceUpdate as Update};
use dbb_voice::{Program, Voice, SAMPLE_RATE};
use stage::{Given, Stage};

struct Show {
    voice: Voice,
    updates: Receiver<Update>,
    orders: PathBuf,
    given: Given,
}

/// Une dictée avec ce moteur, une consigne par lancement, et ce micro.
fn show(orders: &str, stage: Stage) -> Show {
    show_with(env!("CARGO_BIN_EXE_pretend"), orders, stage)
}

fn show_with(engine: &str, orders: &str, stage: Stage) -> Show {
    static SHOWS: AtomicU32 = AtomicU32::new(0);
    let number = SHOWS.fetch_add(1, Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("dbb-voice-{}-{number}", std::process::id()));
    std::fs::write(&file, orders).unwrap();
    let program = Program {
        path: engine.into(),
        args: vec![file.clone().into()],
        // Un moteur bloqué est remplacé en une seconde au lieu de vingt.
        patience: 0.05,
    };
    let given = Arc::clone(&stage.given);
    let (tx, updates) = mpsc::channel();
    let voice = Voice::new(
        program,
        PathBuf::from("."),
        Arc::new(stage),
        move |update| {
            let _ = tx.send(update);
        },
    );
    Show {
        voice,
        updates,
        orders: file,
        given,
    }
}

impl Show {
    /// Tout ce que l'interface apprend jusqu'à ce que `last` soit vrai. Les volumes sont
    /// comptés, pas gardés.
    fn until(&self, seconds: u64, last: impl Fn(&Update) -> bool) -> Vec<Update> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let mut seen = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let Ok(update) = self.updates.recv_timeout(left) else {
                panic!("rien de plus après {seconds} s : {seen:?}");
            };
            let done = last(&update);
            if !matches!(update, Update::Level(_)) {
                seen.push(update);
            }
            if done {
                return seen;
            }
        }
    }

    fn end(&self, seconds: u64) -> Update {
        self.until(seconds, is_end).pop().unwrap()
    }

    /// Attend que ce nombre de valeurs soit écrit en direct.
    fn until_written(&self, samples: usize) {
        self.until(20, |update| match update {
            Update::Text(text) => text
                .split(' ')
                .next()
                .and_then(|count| count.parse::<usize>().ok())
                .is_some_and(|count| count >= samples),
            _ => false,
        });
    }
}

fn is_end(update: &Update) -> bool {
    matches!(
        update,
        Update::Done { .. } | Update::Failed { .. } | Update::Cancelled
    )
}

/// Une voix qui ne se répète pas.
fn talk(seconds: f32) -> Vec<f32> {
    (0..(seconds * SAMPLE_RATE as f32) as usize)
        .map(|n| 0.1 + 0.2 * ((n * n % 9973) as f32 / 9973.0) * (n as f32 * 0.31).sin())
        .collect()
}

fn count(sound: &[f32]) -> (usize, i64) {
    let sum = sound
        .iter()
        .enumerate()
        .map(|(at, sample)| (at as i64 % 97 + 1) * (sample * 1000.0).round() as i64)
        .sum();
    (sound.len(), sum)
}

/// Le texte final compte exactement ce que le micro a rendu, jusqu'à son dernier morceau.
#[track_caller]
fn assert_complete(show: &Show, sound: &[f32], end: Update, how: &str, ended: Ended) {
    // Un morceau rendu trop tard, après la fin du texte, serait la fin d'un mot perdue.
    std::thread::sleep(Duration::from_millis(150));
    let given = show.given.lock().unwrap().load(Ordering::Relaxed);
    assert!(given > 0);
    let text = format!("{how} {:?}", count(&sound[..given]));
    assert_eq!(end, Update::Done { text, ended });
}

#[test]
fn everything_said_is_written() {
    let sound = talk(4.0);
    let show = show("ok", Stage::new(sound.clone(), 8.0));
    show.voice.start("fr");
    let began = show.until(5, |update| *update == Update::Listening);
    assert_eq!(began, [Update::Opening, Update::Listening]);
    show.until_written(40_000);
    show.voice.stop();
    let end = show.until(5, is_end);
    assert!(end.contains(&Update::Finishing));
    assert_complete(
        &show,
        &sound,
        end.last().unwrap().clone(),
        "bloc",
        Ended::Stopped,
    );
}

/// Sur un ordinateur lent, relire une longue dictée ferait attendre : le direct suffit.
#[test]
fn a_long_dictation_is_not_read_again_on_a_slow_computer() {
    let sound = talk(30.0);
    let show = show("trial 700", Stage::new(sound.clone(), 10.0));
    show.voice.start("fr");
    show.until_written(450_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "direct", Ended::Stopped);
}

/// Trop lent pour le direct : on le dit tout de suite, et le texte vient à la fin.
#[test]
fn a_very_slow_computer_does_not_even_try() {
    let sound = talk(4.0);
    let show = show("trial 1500", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    let began = show.until(5, |update| *update == Update::Later);
    assert_eq!(began, [Update::Opening, Update::Listening, Update::Later]);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

/// Il plante en relisant : le texte en direct était complet, il suffit.
#[test]
fn a_crash_while_reading_again_keeps_the_live_text() {
    let sound = talk(4.0);
    let show = show("stumble", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    show.until_written(20_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "direct", Ended::Stopped);
}

/// On peut parler tout de suite : le son attend le moteur.
#[test]
fn words_said_while_the_engine_loads_are_kept() {
    let sound = talk(6.0);
    let show = show("load 1.5", Stage::new(sound.clone(), 3.0));
    show.voice.start("fr");
    show.until_written(80_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

#[test]
fn a_crash_loses_nothing() {
    let sound = talk(8.0);
    let show = show("crash 12\nok", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    show.until_written(100_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

/// Il plante alors que le micro est déjà fermé : on refait tout d'un bloc.
#[test]
fn a_crash_at_the_very_end_loses_nothing() {
    let sound = talk(1.0);
    let show = show("load 1\nok", Stage::new(sound.clone(), 10.0));
    show.voice.start("fr");
    show.until(5, |update| *update == Update::Listening);
    std::thread::sleep(Duration::from_millis(400));
    show.voice.stop();
    // Pendant qu'il se charge, on l'arrête de force.
    let pid = std::fs::read_to_string(format!("{}.pid", show.orders.display())).unwrap();
    std::process::Command::new("kill")
        .args(["-9", &pid])
        .status()
        .unwrap();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

#[test]
fn a_hung_engine_is_replaced() {
    let sound = talk(12.0);
    let show = show("hang 8\nok", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    show.until_written(150_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

#[test]
fn two_lost_engines_are_not_the_end() {
    let sound = talk(12.0);
    let show = show("crash 5\ncrash 5\nok", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    show.until_written(150_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

/// Il plante à chaque essai : on le dit, et le son reste là pour réessayer.
#[test]
fn an_engine_that_never_works_says_so() {
    let sound = talk(20.0);
    let show = show(
        "crash 4\ncrash 4\ncrash 4\nok",
        Stage::new(sound.clone(), 4.0),
    );
    show.voice.start("fr");
    let Update::Failed { problem, text } = show.end(10) else {
        panic!("il fallait le dire")
    };
    assert_eq!(problem, Problem::Engine);
    assert!(
        text.ends_with("valeurs"),
        "ce qui était écrit est gardé : {text}"
    );

    show.voice.retry("fr");
    let seen = show.until(5, is_end);
    assert_eq!(seen[0], Update::Finishing);
    let Update::Done { text, .. } = &seen[1] else {
        panic!("la relecture devait aboutir : {seen:?}")
    };
    // Le micro s'est fermé à la panne : tout ce qu'il avait rendu jusque-là est relu.
    let read: usize = text["bloc (".len()..]
        .split(',')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(read > 0);
    assert_eq!(*text, format!("bloc {:?}", count(&sound[..read])));

    // Relu, l'enregistrement n'a plus à être gardé.
    show.voice.retry("fr");
    let gone = Update::Failed {
        problem: Problem::Gone,
        text: String::new(),
    };
    assert_eq!(show.end(3), gone);
}

#[test]
fn a_slow_computer_writes_everything_at_the_end() {
    let sound = talk(60.0);
    let show = show("slow 2", Stage::new(sound.clone(), 3.0));
    show.voice.start("fr");
    show.until(20, |update| *update == Update::Later);
    show.voice.stop();
    let end = show.end(30);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

/// Un moteur tout juste assez rapide garde le direct, même s'il part en retard.
#[test]
fn a_late_start_is_caught_up() {
    let sound = talk(40.0);
    let show = show("slow 0.05", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    let seen = show.until(20, |update| {
        *update == Update::Later || matches!(update, Update::Text(text) if text.starts_with('6'))
    });
    assert!(!seen.contains(&Update::Later));
    show.voice.cancel();
}

/// Le direct se fige alors qu'on parle encore : le texte final est refait en entier.
#[test]
fn a_frozen_text_is_written_again() {
    let sound = talk(40.0);
    let show = show("freeze 6", Stage::new(sound.clone(), 16.0));
    show.voice.start("fr");
    show.until(5, |update| matches!(update, Update::Text(_)));
    std::thread::sleep(Duration::from_millis(1600));
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

#[test]
fn a_refusal_is_told_and_a_question_waits() {
    let mut stage = Stage::new(talk(4.0), 4.0);
    stage.allowed = false;
    let refused = show("ok", stage.clone());
    refused.voice.start("fr");
    let failed = |problem| Update::Failed {
        problem,
        text: String::new(),
    };
    assert_eq!(refused.end(3), failed(Problem::NotAllowed));

    stage.allowed = true;
    stage.asks = Some(Duration::from_millis(700));
    let asked = show("ok", stage.clone());
    asked.voice.start("fr");
    let began = asked.until(5, |update| *update == Update::Listening);
    assert_eq!(began, [Update::Opening, Update::Asking, Update::Listening]);

    stage.asks = None;
    stage.problem = Some(Problem::NoMicrophone);
    let none = show("ok", stage);
    none.voice.start("fr");
    assert_eq!(none.end(3), failed(Problem::NoMicrophone));
}

#[test]
fn an_unplugged_microphone_keeps_the_text() {
    let sound = talk(3.0);
    let mut stage = Stage::new(sound.clone(), 4.0);
    stage.cuts = true;
    let show = show("ok", stage);
    show.voice.start("fr");
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Lost);
}

#[test]
fn a_silent_microphone_is_noticed_then_forgiven() {
    let mut sound = vec![0.0; 3 * SAMPLE_RATE];
    sound.extend(talk(10.0));
    let show = show("ok", Stage::new(sound, 4.0));
    show.voice.start("fr");
    show.until(5, |update| *update == Update::Mute(true));
    show.until(5, |update| *update == Update::Mute(false));
}

#[test]
fn cancelling_forgets_and_the_next_one_is_clean() {
    let sound = talk(10.0);
    let show = show("ok", Stage::new(sound.clone(), 4.0));
    show.voice.start("fr");
    show.until_written(20_000);
    show.voice.cancel();
    assert_eq!(show.end(3), Update::Cancelled);

    show.voice.start("fr");
    show.until_written(20_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

/// Arrêtée avant que le micro capte, une dictée finit tout de suite, même si le système attend
/// encore une réponse. Le micro ne reste pas ouvert pour autant.
#[test]
fn stopping_before_the_microphone_opens_waits_for_nothing() {
    let sound = talk(10.0);
    let mut stage = Stage::new(sound.clone(), 4.0);
    stage.asks = Some(Duration::from_millis(500));
    let show = show("ok", stage);
    show.voice.start("fr");
    show.until(3, |update| *update == Update::Asking);
    let asked = Instant::now();
    show.voice.stop();
    let early = Update::Done {
        text: String::new(),
        ended: Ended::Early,
    };
    assert_eq!(show.end(3), early);
    assert!(asked.elapsed() < Duration::from_millis(300));

    let given = || show.given.lock().unwrap().load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(900));
    let after = given();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(given(), after, "le micro est resté ouvert");

    show.voice.start("fr");
    show.until_written(20_000);
    show.voice.stop();
    let end = show.end(5);
    assert_complete(&show, &sound, end, "bloc", Ended::Stopped);
}

#[test]
fn a_missing_model_is_told() {
    let show = show("refuse", Stage::new(talk(4.0), 4.0));
    show.voice.start("fr");
    assert!(matches!(
        show.end(3),
        Update::Failed {
            problem: Problem::Model,
            ..
        }
    ));
}

/// Un antivirus a retiré le programme : on le dit tout de suite, sans laisser parler dans le vide.
#[test]
fn a_missing_engine_is_told() {
    let show = show_with("pas-de-moteur-ici", "", Stage::new(talk(4.0), 4.0));
    show.voice.start("fr");
    let missing = Update::Failed {
        problem: Problem::NoEngine,
        text: String::new(),
    };
    assert_eq!(show.until(1, is_end), [Update::Opening, missing]);
}

/// Une mise à jour remplace le fichier du moteur : il doit être arrêté pour de bon avant.
#[cfg(unix)]
#[test]
fn letting_go_stops_the_engine() {
    let show = show("ok", Stage::new(talk(4.0), 4.0));
    show.voice.start("fr");
    show.until_written(10_000);
    let pid = std::fs::read_to_string(format!("{}.pid", show.orders.display())).unwrap();
    let alive = || {
        let check = std::process::Command::new("kill")
            .args(["-0", &pid])
            .stderr(std::process::Stdio::null())
            .status();
        check.unwrap().success()
    };
    assert!(alive());
    drop(show.voice);
    assert!(!alive(), "le moteur tourne encore");
}
