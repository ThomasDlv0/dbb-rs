//! Une dictée, du micro au texte final.
//!
//! Un seul fil d'exécution reçoit tout : le son, les réponses du moteur, les demandes de
//! l'interface et l'heure qui passe. Il n'attend jamais personne, donc rien ne peut le bloquer.
//!
//! Le son reste en mémoire le temps de la dictée, jamais sur le disque. Tant qu'il est là, rien
//! n'est perdu : un moteur qui plante, se bloque ou prend du retard est remplacé, et le texte
//! refait. Si aucun n'y arrive, le son attend qu'on réessaie.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dbb_types::{VoiceEnded as Ended, VoiceProblem as Problem, VoiceUpdate as Update};

use crate::engine::{Engine, Program, Said};
use crate::microphone::{Hear, Heard, Meter, Opened, Source};
use crate::model::{self, Pace};
use crate::protocol::{Reply, Request};
use crate::spacing::spaced;
use crate::SAMPLE_RATE;

const SECOND: usize = SAMPLE_RATE;
/// La carte graphique ne sert que sur les Mac à puce Apple. Ailleurs, le processeur suffit, et
/// les pilotes graphiques sont la première cause de plantage de ce genre de moteur.
const USES_CARD: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

/// Le son part vers le moteur par dixièmes de seconde, ou par secondes entières quand il y a du
/// retard à rattraper.
const STEP: usize = SECOND / 10;
const CATCH_UP: usize = SECOND;
/// Le son que le moteur peut avoir devant lui. Le reste attend chez nous.
const AHEAD: usize = 3 * SECOND;
/// Au-delà de ce retard, le moteur doit en rattraper la moitié toutes les quatre secondes.
/// Sinon l'ordinateur ne suit pas la voix, et le texte viendra à la fin.
const TOO_LATE: usize = 4 * SECOND;
const LOOK_AGAIN: Duration = Duration::from_secs(4);
const REGAINED: usize = 2 * SECOND;

/// Du silence absolu, valeur par valeur : aucun vrai micro n'en donne aussi longtemps.
const MUTE_AFTER: usize = 2 * SECOND;
/// Un micro oublié se ferme : après une minute sans un mot, ou au bout d'un quart d'heure.
const QUIET: Duration = Duration::from_secs(60);
const LONGEST: usize = 15 * 60 * SECOND;

/// Le volume à partir duquel c'est sans doute une voix.
const A_VOICE: f32 = 0.35;
/// Assez de voix pour qu'un texte vide, ou qui n'avance plus, soit louche.
const SUSPICIOUS: usize = 2 * SECOND;
/// Relu d'un bloc à la fin, le texte est nettement plus juste. Pas au prix d'une longue attente.
const REREAD: Duration = Duration::from_millis(2500);

/// Un moteur perdu est relancé, puis relancé sans la carte graphique, puis on renonce.
const LIVES: u8 = 3;
/// Sans dictée, le moteur rend sa mémoire.
const IDLE: Duration = Duration::from_secs(5 * 60);
const TICK: Duration = Duration::from_millis(100);

enum Event {
    Prepare,
    Start(String),
    Retry(String),
    Stop,
    Cancel,
    Asking(u64),
    Opened(u64, Result<Box<dyn Opened>, Problem>),
    Heard(u64, Heard),
    Closed(u64),
    Said(u64, Said),
    Quit,
}

/// La dictée, vue de l'app. La lâcher ferme le micro et le moteur, et attend que ce soit fait.
pub struct Voice {
    to: Sender<Event>,
    room: Option<JoinHandle<()>>,
}

impl Voice {
    /// `tell` reçoit tout ce que l'interface doit savoir, dans l'ordre.
    pub fn new(
        program: Program,
        model: PathBuf,
        source: Arc<dyn Source>,
        tell: impl Fn(Update) + Send + 'static,
    ) -> Self {
        let (to, events) = mpsc::channel();
        let mut room = Room {
            program,
            model,
            source,
            tell: Box::new(tell),
            back: to.clone(),
            running: None,
            current: None,
            kept: Vec::new(),
            numbers: 0,
            used: Instant::now(),
            sick_card: false,
        };
        let room = thread::spawn(move || room.live(&events));
        Self {
            to,
            room: Some(room),
        }
    }

    /// Lance le moteur à l'avance : le texte arrivera dès les premiers mots.
    pub fn prepare(&self) {
        self.send(Event::Prepare);
    }

    /// Ouvre le micro. `language` est un code comme « fr ». Sans effet pendant une dictée.
    pub fn start(&self, language: &str) {
        self.send(Event::Start(language.to_string()));
    }

    /// Ferme le micro et termine le texte.
    pub fn stop(&self) {
        self.send(Event::Stop);
    }

    /// Ferme le micro et oublie tout, même un enregistrement qui attendait d'être relu.
    pub fn cancel(&self) {
        self.send(Event::Cancel);
    }

    /// Relit l'enregistrement d'une dictée que le moteur n'a pas pu finir.
    pub fn retry(&self, language: &str) {
        self.send(Event::Retry(language.to_string()));
    }

    fn send(&self, event: Event) {
        let _ = self.to.send(event);
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.send(Event::Quit);
        if let Some(room) = self.room.take() {
            let _ = room.join();
        }
    }
}

/// Le moteur en marche.
struct Running {
    number: u64,
    engine: Engine,
    /// Ce que vaut cet ordinateur, une fois le modèle chargé.
    trial: Option<Duration>,
    /// Les réponses attendues, dans l'ordre, et le temps qu'on laisse à chacune.
    expected: VecDeque<(Expected, Duration)>,
    /// Depuis quand il travaille à la première.
    since: Instant,
    patience: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expected {
    Load,
    Begin,
    Feed,
    Finish,
    Forget,
    Whole,
}

impl Running {
    fn ask(&mut self, request: Request, sound: Vec<f32>) {
        let seconds = sound.len() as f32 / SECOND as f32;
        // Un ordinateur lent n'est pas un ordinateur bloqué : on laisse large.
        let (what, allowed) = match request {
            Request::Load { .. } => (Expected::Load, 180.0),
            Request::Begin { .. } => (Expected::Begin, 30.0),
            Request::Feed => (Expected::Feed, 20.0 + 15.0 * seconds),
            Request::Finish => (Expected::Finish, 45.0),
            Request::Forget => (Expected::Forget, 45.0),
            Request::Whole { .. } => (Expected::Whole, 60.0 + 15.0 * seconds),
        };
        if self.expected.is_empty() {
            self.since = Instant::now();
        }
        let allowed = Duration::from_secs_f32(allowed * self.patience);
        self.expected.push_back((what, allowed));
        self.engine.ask(request, sound);
    }

    fn is_stuck(&self) -> bool {
        self.expected
            .front()
            .is_some_and(|(_, allowed)| self.since.elapsed() > *allowed)
    }
}

/// Où en est le texte en direct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direct {
    /// Le moteur n'est pas encore prêt. Le son l'attend.
    NotYet,
    On,
    /// On a renoncé : le texte viendra d'un bloc, à la fin.
    Off,
}

/// Où en est la fin du texte.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// Le micro capte encore, ou le moteur n'a pas encore tout entendu.
    NotAsked,
    /// La fin du texte en direct est demandée.
    Asked,
    /// Le texte est relu d'un bloc. S'il n'aboutit pas, celui-ci fera l'affaire.
    Rereading(Option<String>),
}

struct Current {
    number: u64,
    language: String,
    microphone: Option<Box<dyn Opened>>,
    /// Le micro capte.
    listening: bool,
    /// On a demandé la fin, et pourquoi.
    ended: Option<Ended>,
    /// Le micro est fermé : `sound` est complet.
    closed: bool,
    sound: Vec<f32>,
    given: usize,
    heard: usize,
    direct: Direct,
    end: End,
    text: String,
    meter: Meter,
    /// Valeurs nulles d'affilée, et si l'interface sait que le micro est muet.
    zeros: usize,
    mute: bool,
    /// Le son de voix reçu depuis que le texte a bougé.
    unwritten: usize,
    moved: Instant,
    /// Le retard du moteur au dernier relevé. Entre deux, il monte et descend à chaque réponse.
    late: (usize, Instant),
    lost_engines: u8,
}

impl Current {
    fn new(number: u64, language: String) -> Self {
        Self {
            number,
            language,
            microphone: None,
            listening: false,
            ended: None,
            closed: false,
            sound: Vec::new(),
            given: 0,
            heard: 0,
            direct: Direct::NotYet,
            end: End::NotAsked,
            text: String::new(),
            meter: Meter::default(),
            zeros: 0,
            mute: false,
            unwritten: 0,
            moved: Instant::now(),
            late: (0, Instant::now()),
            lost_engines: 0,
        }
    }
}

struct Room {
    program: Program,
    model: PathBuf,
    source: Arc<dyn Source>,
    tell: Box<dyn Fn(Update) + Send>,
    back: Sender<Event>,
    running: Option<Running>,
    current: Option<Current>,
    /// Le son d'une dictée que le moteur n'a pas pu finir.
    kept: Vec<f32>,
    numbers: u64,
    used: Instant,
    /// La carte graphique a déjà fait perdre un moteur deux fois : on s'en passe.
    sick_card: bool,
}

impl Room {
    fn live(&mut self, events: &Receiver<Event>) {
        loop {
            match events.recv_timeout(TICK) {
                Ok(Event::Quit) | Err(RecvTimeoutError::Disconnected) => {
                    self.cancel();
                    if let Some(running) = self.running.take() {
                        running.engine.stop();
                    }
                    return;
                }
                Ok(event) => self.receive(event),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.look_at_the_clock();
            self.advance();
        }
    }

    fn number(&mut self) -> u64 {
        self.numbers += 1;
        self.numbers
    }

    fn receive(&mut self, event: Event) {
        match event {
            Event::Prepare => {
                self.used = Instant::now();
                self.need_engine();
            }
            Event::Start(language) => self.start(language),
            Event::Retry(language) => self.retry(language),
            Event::Stop => self.end(Ended::Stopped),
            Event::Cancel => self.cancel(),
            Event::Asking(number) => {
                if self.is_current(number) {
                    (self.tell)(Update::Asking);
                }
            }
            Event::Opened(number, result) => self.opened(number, result),
            Event::Heard(number, heard) => {
                if self.is_current(number) {
                    self.heard(heard);
                }
            }
            Event::Closed(number) => {
                if let Some(current) = self.current.as_mut().filter(|c| c.number == number) {
                    current.closed = true;
                }
            }
            Event::Said(number, said) => {
                if self.running.as_ref().is_some_and(|r| r.number == number) {
                    self.said(said);
                }
            }
            Event::Quit => {}
        }
    }

    fn is_current(&self, number: u64) -> bool {
        self.current.as_ref().is_some_and(|c| c.number == number)
    }

    // --- Le moteur

    /// Un moteur avec son modèle. S'il tourne déjà, il sert encore.
    fn need_engine(&mut self) {
        if self.running.is_some() {
            return;
        }
        let number = self.number();
        let back = self.back.clone();
        let engine = Engine::start(&self.program, move |said| {
            let _ = back.send(Event::Said(number, said));
        });
        match engine {
            Ok(engine) => {
                let mut running = Running {
                    number,
                    engine,
                    trial: None,
                    expected: VecDeque::new(),
                    since: Instant::now(),
                    patience: self.program.patience,
                };
                let request = Request::Load {
                    path: self.model.clone(),
                    processor_only: !USES_CARD || self.sick_card,
                };
                running.ask(request, Vec::new());
                self.running = Some(running);
            }
            Err(err) => {
                eprintln!("dictée : le moteur ne se lance pas ({err})");
                self.fail(Problem::NoEngine);
            }
        }
    }

    fn said(&mut self, said: Said) {
        let reply = match said {
            Said::Left => return self.lost_engine("il s'est arrêté"),
            Said::Reply(reply) => reply,
        };
        let Some(running) = self.running.as_mut() else {
            return;
        };
        let Some((expected, _)) = running.expected.pop_front() else {
            return self.lost_engine("il répond sans qu'on demande");
        };
        running.since = Instant::now();
        if let Reply::Failed { why } = &reply {
            eprintln!("dictée : {expected:?} refusé ({why})");
        }
        match (expected, reply) {
            (Expected::Load, Reply::Loaded { trial_ms }) => {
                running.trial = Some(Duration::from_millis(trial_ms));
            }
            (Expected::Load, _) => {
                // Le même fichier donnerait la même erreur.
                self.running = None;
                self.fail(Problem::Model);
            }
            (_, reply) => self.wrote(expected, reply),
        }
    }

    /// Une réponse qui concerne la dictée en cours.
    fn wrote(&mut self, expected: Expected, reply: Reply) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        match (expected, reply) {
            (Expected::Feed, Reply::Heard { samples, text }) => {
                current.heard += samples;
                if let Some(text) = text.filter(|text| *text != current.text) {
                    if current.direct == Direct::On {
                        current.moved = Instant::now();
                        current.unwritten = 0;
                        (self.tell)(Update::Text(spaced(text.trim_start(), &current.language)));
                        current.text = text;
                    }
                }
            }
            // Le direct s'est arrêté : la suite se fera d'un bloc.
            (Expected::Begin | Expected::Feed, Reply::Failed { .. }) => {
                current.direct = Direct::Off;
            }
            (Expected::Finish, Reply::Written { text }) => self.written(text),
            (Expected::Finish, _) => {
                current.direct = Direct::Off;
                current.end = End::NotAsked;
            }
            (Expected::Whole, reply) => {
                let before = match &current.end {
                    End::Rereading(before) => before.clone(),
                    _ => None,
                };
                match (reply, before) {
                    (Reply::Written { text }, _) if !text.trim().is_empty() => self.done(&text),
                    (_, Some(before)) => self.done(&before),
                    (Reply::Written { .. }, None) => self.done(""),
                    (_, None) => self.fail(Problem::Engine),
                }
            }
            _ => {}
        }
    }

    /// Le texte en direct est complet. On le relit d'un bloc s'il est louche (de la voix, mais
    /// rien d'écrit), ou simplement pour qu'il soit plus juste, quand c'est rapide.
    fn written(&mut self, text: String) {
        let Some(current) = self.current.as_ref() else {
            return;
        };
        let written = !text.trim().is_empty();
        let grew = text.trim().len() > current.text.trim().len();
        let suspicious = current.unwritten > SUSPICIOUS && !grew;
        let quick = self
            .running
            .as_ref()
            .and_then(|running| running.trial)
            .is_some_and(|trial| model::whole_cost(trial, current.sound.len()) <= REREAD);
        if suspicious || (written && quick) {
            self.reread(written.then_some(text));
        } else {
            self.done(&text);
        }
    }

    fn reread(&mut self, before: Option<String>) {
        let (Some(current), Some(running)) = (self.current.as_mut(), self.running.as_mut()) else {
            return;
        };
        let language = current.language.clone();
        running.ask(Request::Whole { language }, current.sound.clone());
        current.direct = Direct::Off;
        current.end = End::Rereading(before);
    }

    /// Le moteur est perdu. Le son, lui, est toujours là : un autre reprend du début.
    fn lost_engine(&mut self, why: &str) {
        if let Some(running) = self.running.take() {
            let last = running.engine.last_lines();
            eprintln!("dictée : moteur perdu, {why}. {}", last.join(" / "));
        }
        let Some(current) = self.current.as_mut() else {
            return;
        };
        // Il ne faisait que relire un texte déjà complet.
        if let End::Rereading(Some(before)) = &current.end {
            let before = before.clone();
            return self.done(&before);
        }
        current.lost_engines += 1;
        if current.lost_engines >= LIVES {
            return self.fail(Problem::Engine);
        }
        self.sick_card |= current.lost_engines >= 2;
        current.given = 0;
        current.heard = 0;
        // Micro fermé, il n'y a plus de direct à suivre : d'un bloc, c'est plus rapide.
        current.direct = if current.ended.is_some() {
            Direct::Off
        } else {
            Direct::NotYet
        };
        current.end = End::NotAsked;
        self.need_engine();
    }

    // --- Le micro

    fn start(&mut self, language: String) {
        if self.current.is_some() {
            return;
        }
        let number = self.number();
        self.kept = Vec::new();
        self.current = Some(Current::new(number, language));
        (self.tell)(Update::Opening);

        // Ouvrir le micro peut prendre des secondes, et la question du système aussi longtemps
        // que la personne veut.
        let (source, back) = (Arc::clone(&self.source), self.back.clone());
        thread::spawn(move || {
            let asking = || {
                let _ = back.send(Event::Asking(number));
            };
            let result = if source.allowed(&asking) {
                let to = back.clone();
                let hear: Hear = Arc::new(move |heard| {
                    let _ = to.send(Event::Heard(number, heard));
                });
                source.open(hear)
            } else {
                Err(Problem::NotAllowed)
            };
            let _ = back.send(Event::Opened(number, result));
        });
        // Pendant ce temps, le moteur se prépare. Le son attendra s'il est en retard.
        self.need_engine();
    }

    /// Une dictée dont le micro est déjà fermé : il ne reste qu'à l'écrire.
    fn retry(&mut self, language: String) {
        if self.current.is_some() {
            return;
        }
        if self.kept.is_empty() {
            return (self.tell)(Update::Failed {
                problem: Problem::Gone,
                text: String::new(),
            });
        }
        let number = self.number();
        self.current = Some(Current {
            sound: std::mem::take(&mut self.kept),
            ended: Some(Ended::Stopped),
            closed: true,
            direct: Direct::Off,
            ..Current::new(number, language)
        });
        (self.tell)(Update::Finishing);
        self.need_engine();
    }

    fn opened(&mut self, number: u64, result: Result<Box<dyn Opened>, Problem>) {
        let Some(current) = self.current.as_mut().filter(|c| c.number == number) else {
            // Le micro d'une dictée abandonnée entre-temps.
            if let Ok(microphone) = result {
                thread::spawn(move || microphone.close());
            }
            return;
        };
        match result {
            Ok(microphone) => {
                current.microphone = Some(microphone);
                // Il a rendu du son avant de se dire ouvert, et la fin est déjà demandée.
                if current.ended.is_some() {
                    self.close();
                }
            }
            Err(problem) => self.fail(problem),
        }
    }

    fn heard(&mut self, heard: Heard) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        let sound = match heard {
            Heard::Sound(sound) => sound,
            Heard::Lost(_) if current.ended.is_some() => return,
            Heard::Lost(_) if current.listening => return self.end(Ended::Lost),
            Heard::Lost(problem) => return self.fail(problem),
        };
        if !current.listening {
            current.listening = true;
            current.moved = Instant::now();
            (self.tell)(Update::Listening);
        }

        if sound.iter().all(|sample| *sample == 0.0) {
            current.zeros += sound.len();
        } else {
            current.zeros = 0;
        }
        let mute = current.zeros >= MUTE_AFTER;
        if mute != current.mute {
            current.mute = mute;
            (self.tell)(Update::Mute(mute));
        }

        let level = current.meter.read(&sound);
        if level > A_VOICE {
            current.unwritten += sound.len();
            // Sans texte en direct, seule la voix dit que la dictée continue.
            if current.direct != Direct::On {
                current.moved = Instant::now();
            }
        }
        if current.ended.is_none() {
            (self.tell)(Update::Level(level));
        }
        current.sound.extend_from_slice(&sound);
        if current.sound.len() >= LONGEST {
            self.end(Ended::TooLong);
        }
    }

    /// Ferme le micro. Le texte se termine quand tout le son est arrivé.
    fn end(&mut self, why: Ended) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        if current.ended.is_some() {
            return;
        }
        if !current.listening {
            current.ended = Some(Ended::Early);
            return self.done("");
        }
        current.ended = Some(why);
        (self.tell)(Update::Finishing);
        self.close();
    }

    fn close(&mut self) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        let Some(microphone) = current.microphone.take() else {
            return;
        };
        let (number, back) = (current.number, self.back.clone());
        thread::spawn(move || {
            microphone.close();
            let _ = back.send(Event::Closed(number));
        });
    }

    // --- La fin

    fn done(&mut self, text: &str) {
        let Some(current) = self.leave() else { return };
        (self.tell)(Update::Done {
            text: spaced(text.trim(), &current.language),
            ended: current.ended.unwrap_or(Ended::Stopped),
        });
    }

    fn fail(&mut self, problem: Problem) {
        let Some(current) = self.leave() else { return };
        // Celui qui a échoué ne sert plus : le prochain essai repart de zéro.
        if problem == Problem::Engine {
            self.running = None;
            self.kept = current.sound;
        }
        (self.tell)(Update::Failed {
            problem,
            text: spaced(current.text.trim(), &current.language),
        });
    }

    fn cancel(&mut self) {
        self.kept = Vec::new();
        let Some(current) = self.leave() else { return };
        match (current.direct, &current.end) {
            // Un long calcul ne s'interrompt pas : on arrête celui qui le fait.
            (_, End::Rereading(_)) => self.running = None,
            (Direct::On, End::NotAsked) => {
                if let Some(running) = self.running.as_mut() {
                    running.ask(Request::Forget, Vec::new());
                }
            }
            _ => {}
        }
        (self.tell)(Update::Cancelled);
    }

    /// Quitte la dictée en cours, et ferme son micro.
    fn leave(&mut self) -> Option<Current> {
        let mut current = self.current.take()?;
        if let Some(microphone) = current.microphone.take() {
            thread::spawn(move || microphone.close());
        }
        self.used = Instant::now();
        Some(current)
    }

    // --- Le temps qui passe

    fn look_at_the_clock(&mut self) {
        if self.running.as_ref().is_some_and(Running::is_stuck) {
            self.lost_engine("il ne répond plus");
        }
        if self.current.is_none() && self.used.elapsed() > IDLE {
            self.running = None;
        }
        let Some(current) = self.current.as_mut() else {
            return;
        };
        if current.listening && current.ended.is_none() && current.moved.elapsed() > QUIET {
            return self.end(Ended::Quiet);
        }

        // Le moteur suit-il la voix ?
        let (before, looked) = current.late;
        let following = current.direct == Direct::On && current.end == End::NotAsked;
        if !following || looked.elapsed() < LOOK_AGAIN {
            return;
        }
        let late = current.sound.len() - current.heard;
        current.late = (late, Instant::now());
        if late > TOO_LATE && late + REGAINED > before {
            if let Some(running) = self.running.as_mut() {
                running.ask(Request::Forget, Vec::new());
            }
            self.give_up_direct();
        }
    }

    fn give_up_direct(&mut self) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        current.direct = Direct::Off;
        if current.ended.is_none() {
            (self.tell)(Update::Later);
        }
    }

    /// Donne au moteur ce qu'il peut faire maintenant.
    fn advance(&mut self) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        if current.end != End::NotAsked {
            return;
        }
        if current.closed && current.sound.is_empty() {
            return self.done("");
        }
        let Some((running, trial)) = self
            .running
            .as_mut()
            .and_then(|running| running.trial.map(|trial| (running, trial)))
        else {
            return;
        };
        if current.direct == Direct::NotYet && !current.sound.is_empty() {
            let Some(pace) = Pace::for_computer(trial) else {
                return self.give_up_direct();
            };
            let language = current.language.clone();
            running.ask(Request::Begin { language, pace }, Vec::new());
            current.direct = Direct::On;
            // Le retard pris pendant que le moteur se préparait ne compte pas contre lui.
            current.late = (usize::MAX, Instant::now());
        }
        match current.direct {
            Direct::NotYet => {}
            Direct::On => {
                while current.given - current.heard < AHEAD {
                    let left = current.sound.len() - current.given;
                    if left == 0 || (left < STEP && !current.closed) {
                        break;
                    }
                    let size = if left >= CATCH_UP {
                        CATCH_UP
                    } else {
                        left.min(STEP)
                    };
                    let piece = current.sound[current.given..current.given + size].to_vec();
                    current.given += size;
                    running.ask(Request::Feed, piece);
                }
                if current.closed && current.given == current.sound.len() {
                    running.ask(Request::Finish, Vec::new());
                    current.end = End::Asked;
                }
            }
            Direct::Off => {
                if current.closed {
                    self.reread(None);
                }
            }
        }
    }
}
