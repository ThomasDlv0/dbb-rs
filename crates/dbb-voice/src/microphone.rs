//! Le micro : l'ouvrir, en rendre le son, et dire clairement ce qui ne va pas.

use std::sync::Arc;

use dbb_types::VoiceProblem as Problem;
use handy_recorder::{AudioChunk, Error, ErrorKind, Permission, Recorder, RecorderConfig, Sink};

/// Ce qu'un micro ouvert rend, dans l'ordre et sans trou.
#[derive(Debug)]
pub enum Heard {
    Sound(Vec<f32>),
    /// Il s'est arrêté tout seul : débranché, pris par une autre app, ordinateur en veille.
    Lost(Problem),
}

pub type Hear = Arc<dyn Fn(Heard) + Send + Sync>;

/// D'où vient le son : le micro, ou un enregistrement pendant les essais.
pub trait Source: Send + Sync + 'static {
    /// L'utilisateur accepte-t-il ? Attend sa réponse si le système lui pose la question, après
    /// avoir appelé `asking`.
    fn allowed(&self, asking: &dyn Fn()) -> bool;

    /// Peut prendre plusieurs secondes. Le premier son reçu dit que le micro capte vraiment.
    fn open(&self, hear: Hear) -> Result<Box<dyn Opened>, Problem>;
}

pub trait Opened: Send {
    /// Quand cette fonction revient, tout ce qui a été capté a été rendu.
    fn close(self: Box<Self>);
}

/// Le micro choisi dans les réglages du système.
pub struct Microphone;

impl Source for Microphone {
    fn allowed(&self, asking: &dyn Fn()) -> bool {
        match handy_recorder::permission_status() {
            Permission::Denied => false,
            Permission::NotDetermined => {
                asking();
                ask_the_user()
            }
            // Sous Linux, et parfois sous Windows, seule l'ouverture du micro donne la réponse.
            _ => true,
        }
    }

    fn open(&self, hear: Hear) -> Result<Box<dyn Opened>, Problem> {
        let config = RecorderConfig {
            // Des AirPods aussi reliés à un téléphone n'envoient sinon que du silence.
            take_headset: true,
            ..RecorderConfig::speech()
        };
        let lost = Arc::clone(&hear);
        let recorder = Recorder::open_with_failure_handler(config, move |err| {
            lost(Heard::Lost(problem(&err)));
        })
        .map_err(|err| problem(&err))?;
        recorder
            .start(Ear(hear))
            .map_err(|err| problem(&err.error))?;
        Ok(Box::new(recorder))
    }
}

struct Ear(Hear);

impl Sink for Ear {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        let real = chunk.valid_frames * usize::from(chunk.channels);
        (self.0)(Heard::Sound(chunk.samples[..real].to_vec()));
    }
}

impl Opened for Recorder<Ear> {
    fn close(self: Box<Self>) {
        let _ = self.stop();
        let _ = (*self).close();
    }
}

fn problem(err: &Error) -> Problem {
    match err.kind() {
        ErrorKind::PermissionDenied => Problem::NotAllowed,
        ErrorKind::DeviceUnavailable => Problem::NoMicrophone,
        ErrorKind::DeviceBusy => Problem::Busy,
        ErrorKind::NoAudio | ErrorKind::OpenTimedOut => Problem::NoSound,
        ErrorKind::DeviceLost | ErrorKind::StreamInvalidated | ErrorKind::Stalled => Problem::Lost,
        _ => Problem::Microphone,
    }
}

/// Pose la question de macOS, une seule fois dans la vie de l'app, et attend la réponse.
#[cfg(target_os = "macos")]
fn ask_the_user() -> bool {
    use std::sync::mpsc;

    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};

    // SAFETY: une constante du système, présente depuis macOS 10.7.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return true;
    };
    let (tx, answer) = mpsc::channel();
    let block = RcBlock::new(move |yes: Bool| {
        let _ = tx.send(yes.as_bool());
    });
    // SAFETY: le bloc est copié par le système, et peut être appelé depuis un autre fil.
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &block) };
    answer.recv().unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
fn ask_the_user() -> bool {
    true
}

/// Le volume à montrer. Chaque micro a sa force et chaque pièce son bruit de fond : il s'y
/// habitue, pour que les barres bougent pareil avec un bon micro et un mauvais.
#[derive(Debug)]
pub struct Meter {
    /// En décibels : ce que donne la pièce, et ce que donne la voix.
    room: f32,
    voice: f32,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            room: -60.0,
            voice: -34.0,
        }
    }
}

impl Meter {
    /// De 0 (la pièce) à 1 (une voix forte), pour quelques centièmes de seconde de son.
    pub fn read(&mut self, sound: &[f32]) -> f32 {
        if sound.is_empty() {
            return 0.0;
        }
        let power = sound.iter().map(|sample| sample * sample).sum::<f32>() / sound.len() as f32;
        let level = 10.0 * power.max(1e-9).log10();
        // Le bruit de fond se lit entre les mots : il descend vite et remonte lentement. La
        // force de la voix, c'est l'inverse.
        self.room += (level - self.room) * if level < self.room { 0.25 } else { 0.004 };
        self.voice += (level - self.voice) * if level > self.voice { 0.3 } else { 0.012 };
        // Réglé sur de vraies voix, avec des micros forts et faibles : une syllabe ordinaire
        // arrive à mi-hauteur, et le souffle d'une pièce ne se voit pas.
        let quiet = self.room + 9.0;
        let loud = (self.voice + 4.0).max(quiet + 18.0);
        ((level - quiet) / (loud - quiet)).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 30 ms de son à cette force.
    fn sound(strength: f32) -> Vec<f32> {
        (0..480)
            .map(|n| strength * (n as f32 * 0.35).sin())
            .collect()
    }

    /// Une seconde de pièce, puis une phrase : les barres doivent dormir, puis bouger.
    fn quiet_then_talking(room: f32, voice: f32) -> (f32, f32) {
        let mut meter = Meter::default();
        let quiet = (0..33).map(|_| meter.read(&sound(room))).last().unwrap();
        let talking = (0..12).map(|_| meter.read(&sound(voice))).last().unwrap();
        (quiet, talking)
    }

    #[test]
    fn any_microphone_shows_a_voice_the_same_way() {
        for (room, voice) in [(0.0002, 0.02), (0.002, 0.1), (0.004, 0.4)] {
            let (quiet, talking) = quiet_then_talking(room, voice);
            assert!(quiet < 0.1, "la pièce à {room} : {quiet}");
            assert!(talking > 0.55, "la voix à {voice} : {talking}");
        }
    }

    #[test]
    fn a_dead_microphone_shows_nothing() {
        let mut meter = Meter::default();
        for _ in 0..100 {
            assert_eq!(meter.read(&[0.0; 480]), 0.0);
        }
    }
}
