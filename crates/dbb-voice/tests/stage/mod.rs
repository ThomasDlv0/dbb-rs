//! De quoi jouer une dictée sans micro : un enregistrement rendu à la vitesse voulue.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dbb_types::VoiceProblem as Problem;
use dbb_voice::microphone::{Hear, Heard, Opened, Source};
use dbb_voice::SAMPLE_RATE;

pub type Given = Arc<Mutex<Arc<AtomicUsize>>>;

/// Un micro de théâtre.
#[derive(Clone)]
pub struct Stage {
    pub sound: Vec<f32>,
    /// `1` est la vitesse de la voix.
    pub speed: f32,
    pub allowed: bool,
    /// Le système pose la question, et la personne met ce temps à répondre.
    pub asks: Option<Duration>,
    pub opens_in: Duration,
    pub problem: Option<Problem>,
    /// Se coupe tout seul à la fin de l'enregistrement, au lieu de rendre du silence.
    pub cuts: bool,
    /// Ce que le micro a rendu depuis sa dernière ouverture.
    pub given: Given,
}

impl Stage {
    pub fn new(sound: Vec<f32>, speed: f32) -> Self {
        Self {
            sound,
            speed,
            allowed: true,
            asks: None,
            opens_in: Duration::ZERO,
            problem: None,
            cuts: false,
            given: Arc::default(),
        }
    }
}

struct Playing {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Source for Stage {
    fn allowed(&self, asking: &dyn Fn()) -> bool {
        if let Some(time) = self.asks {
            asking();
            thread::sleep(time);
        }
        self.allowed
    }

    fn open(&self, hear: Hear) -> Result<Box<dyn Opened>, Problem> {
        thread::sleep(self.opens_in);
        if let Some(problem) = self.problem {
            return Err(problem);
        }
        let stop = Arc::new(AtomicBool::new(false));
        // Le micro d'avant peut encore rendre son dernier morceau : chacun son compte.
        let given = Arc::<AtomicUsize>::default();
        *self.given.lock().unwrap() = Arc::clone(&given);
        let (stage, stopped) = (self.clone(), Arc::clone(&stop));
        let thread = thread::spawn(move || {
            let began = Instant::now();
            let mut sent = 0;
            for piece in stage.sound.chunks(480) {
                let last = stopped.load(Ordering::Relaxed);
                if last {
                    // Un vrai micro rend encore un morceau en se fermant : la fin du dernier mot.
                    thread::sleep(Duration::from_millis(60));
                }
                given.fetch_add(piece.len(), Ordering::Relaxed);
                hear(Heard::Sound(piece.to_vec()));
                if last {
                    return;
                }
                sent += piece.len();
                let due = sent as f32 / SAMPLE_RATE as f32 / stage.speed;
                thread::sleep(Duration::from_secs_f32(due).saturating_sub(began.elapsed()));
            }
            if stage.cuts {
                hear(Heard::Lost(Problem::Lost));
            }
        });
        Ok(Box::new(Playing { stop, thread }))
    }
}

impl Opened for Playing {
    fn close(self: Box<Self>) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}
