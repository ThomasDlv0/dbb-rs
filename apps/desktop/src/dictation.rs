//! Dicter dans la zone de message de l'IA : le texte s'écrit pendant qu'on parle, à la place du
//! curseur, et rien ne part tant qu'on n'a pas envoyé.

use std::time::Duration;

use dbb_types::{t, MicrophonePage, VoiceEnded, VoiceProblem, VoiceStatus, VoiceUpdate};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api::{self, VoiceLine};
use crate::util;

/// Une attente plus courte ne se voit pas : la montrer ferait clignoter la page.
const SHORT_WAIT: Duration = Duration::from_millis(350);
/// Sans suite depuis ce temps, le dernier mot est complet : on fait une pause.
const PAUSE: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// Le micro s'ouvre : il ne capte pas encore.
    Opening,
    Listening,
    /// Le micro est fermé, le texte se termine.
    Finishing,
}

/// Ce qu'il faut dire à la personne, et ce qu'elle peut y faire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice {
    pub text: &'static str,
    pub serious: bool,
    pub action: Option<Action>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Une page des réglages de l'ordinateur.
    System(MicrophonePage),
    /// Les Réglages de DBB.
    Settings,
    /// Relire l'enregistrement, qui est toujours là.
    Retry,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::System(MicrophonePage::Access) => {
                t!("Autoriser le micro", "Allow the microphone")
            }
            Action::System(MicrophonePage::Choice) => {
                t!("Choisir le micro", "Choose the microphone")
            }
            Action::Settings => t!("Réglages", "Settings"),
            Action::Retry => t!("Réessayer", "Try again"),
        }
    }
}

/// La dictée d'une fenêtre.
#[derive(Clone, Copy)]
pub struct Dictation {
    status: RwSignal<VoiceStatus>,
    pub phase: RwSignal<Phase>,
    /// L'attente en cours dure assez pour être montrée.
    pub slow: RwSignal<bool>,
    pub notice: RwSignal<Option<Notice>>,
    /// Le message autour de la dictée, et ce qui a été dit jusqu'ici.
    pub place: RwSignal<Place>,
    pub said: RwSignal<Pieces>,
    /// La personne marque une pause : le dernier mot ne changera plus.
    pub paused: RwSignal<bool>,
    /// Les volumes reçus depuis la dernière image de l'onde.
    pub levels: StoredValue<Vec<f32>>,
    /// Le message, et où y mettre le curseur (compté en UTF-16, comme le navigateur).
    text: RwSignal<String>,
    select: Callback<(u32, u32)>,
    send: Callback<()>,
    send_after: StoredValue<bool>,
    /// La dernière dictée posée dans le message : ⌘Z l'enlève, « Réessayer » la remplace.
    written: StoredValue<Option<Written>>,
    line: StoredValue<Option<VoiceLine>, LocalStorage>,
    /// Compte les attentes : une minuterie en retard ne concerne plus rien.
    turn: StoredValue<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Written {
    place: Place,
    filled: Filled,
}

impl Dictation {
    /// `text` est le message. `select` y place le curseur, `send` l'envoie.
    pub fn new(text: RwSignal<String>, select: Callback<(u32, u32)>, send: Callback<()>) -> Self {
        let dictation = Self {
            status: RwSignal::new(VoiceStatus::default()),
            phase: RwSignal::new(Phase::Idle),
            slow: RwSignal::new(false),
            notice: RwSignal::new(None),
            place: RwSignal::new(Place::default()),
            said: RwSignal::new(Pieces::default()),
            paused: RwSignal::new(false),
            levels: StoredValue::new(Vec::new()),
            text,
            select,
            send,
            send_after: StoredValue::new(false),
            written: StoredValue::new(None),
            line: StoredValue::new_local(None),
            turn: StoredValue::new(0),
        };
        spawn_local(async move {
            // Une page rechargée en pleine dictée ne la connaît plus : le micro se ferme.
            api::voice_cancel().await;
            if let Ok(status) = api::voice_status().await {
                dictation.status.set(status);
            }
        });
        api::on_voice_status(move |status| dictation.status.set(status));
        dictation
    }

    /// La dictée est activée dans les Réglages, et prête.
    pub fn available(&self) -> bool {
        self.status.with(VoiceStatus::ready)
    }

    /// Le raccourci du micro a quelque chose à faire.
    pub fn can_toggle(&self) -> bool {
        self.is_on_now() || self.status.with_untracked(VoiceStatus::ready)
    }

    pub fn is_on(&self) -> bool {
        self.phase.get() != Phase::Idle
    }

    fn is_on_now(&self) -> bool {
        self.phase.get_untracked() != Phase::Idle
    }

    /// Ouvre le micro, ou termine la dictée. `selection` est celle du message.
    pub fn toggle(&self, selection: (u32, u32)) {
        if self.is_on_now() {
            self.stop();
        } else if self.status.with_untracked(VoiceStatus::ready) {
            let this = *self;
            self.begin(selection, Phase::Opening, move || {
                api::voice_start(move |update| this.hear(update), move || this.refuse())
            });
        }
    }

    /// Termine la dictée en gardant ce qui a été dit. Vrai s'il y en avait une.
    pub fn stop(&self) -> bool {
        match self.phase.get_untracked() {
            Phase::Idle => return false,
            Phase::Finishing => {}
            Phase::Opening | Phase::Listening => {
                self.go_to(Phase::Finishing);
                spawn_local(api::voice_stop());
            }
        }
        true
    }

    /// Envoie le message, en terminant d'abord la dictée. Vrai s'il y en avait une.
    pub fn stop_and_send(&self) -> bool {
        let stopped = self.stop();
        self.send_after.set_value(stopped);
        stopped
    }

    /// Enlève du message la dictée qu'on vient d'y poser. Faux s'il a changé depuis.
    pub fn take_back(&self) -> bool {
        let Some(Written { place, filled }) = self.written.get_value() else {
            return false;
        };
        if self.is_on_now() || self.text.with_untracked(|text| *text != filled.text) {
            return false;
        }
        self.written.set_value(None);
        self.text.set(place.original);
        self.select.run(place.selection);
        true
    }

    pub fn act(&self, action: Action) {
        match action {
            Action::System(page) => spawn_local(api::voice_system_settings(page)),
            Action::Settings => spawn_local(async {
                let _ = api::open_settings(Some("ai")).await;
            }),
            Action::Retry => self.retry(),
        }
    }

    fn retry(&self) {
        if self.is_on_now() {
            return;
        }
        // Ce qui avait été sauvé laisse la place au texte complet, au lieu d'être écrit deux fois.
        let selection = self.written.with_value(|written| {
            let written = written.as_ref()?;
            let same = self
                .text
                .with_untracked(|text| *text == written.filled.text);
            same.then_some(written.filled.range)
        });
        let end = utf16(&self.text.get_untracked());
        let this = *self;
        self.begin(
            selection.unwrap_or((end, end)),
            Phase::Finishing,
            move || api::voice_retry(move |update| this.hear(update), move || this.refuse()),
        );
    }

    fn begin(&self, selection: (u32, u32), phase: Phase, line: impl FnOnce() -> VoiceLine) {
        self.notice.set(None);
        self.send_after.set_value(false);
        self.levels.set_value(Vec::new());
        self.said.set(Pieces::default());
        self.place
            .set(Place::new(&self.text.get_untracked(), selection));
        self.go_to(phase);
        self.line.set_value(Some(line()));
    }

    fn go_to(&self, phase: Phase) {
        self.phase.set(phase);
        self.slow.set(false);
        self.turn.update_value(|turn| *turn += 1);
        let this = *self;
        if matches!(phase, Phase::Opening | Phase::Finishing) {
            self.later(SHORT_WAIT, move || this.slow.set(true));
        }
    }

    /// Fait quelque chose dans un moment, sauf s'il se passe autre chose d'ici là.
    fn later(&self, wait: Duration, then: impl FnOnce() + 'static) {
        self.turn.update_value(|turn| *turn += 1);
        let (current, turn) = (self.turn, self.turn.get_value());
        set_timeout(
            move || {
                if current.try_get_value() == Some(turn) {
                    then();
                }
            },
            wait,
        );
    }

    fn hear(&self, update: VoiceUpdate) {
        // Un message en retard, d'une dictée déjà finie.
        if !self.is_on_now() {
            return;
        }
        match update {
            VoiceUpdate::Opening => {}
            VoiceUpdate::Asking => self.tell(
                t!(
                    "Ton ordinateur te demande si DBB peut utiliser le micro.",
                    "Your computer is asking whether DBB can use the microphone."
                ),
                None,
            ),
            VoiceUpdate::Listening => {
                if self.phase.get_untracked() == Phase::Opening {
                    self.notice.set(None);
                    self.go_to(Phase::Listening);
                }
            }
            VoiceUpdate::Level(level) => self.levels.update_value(|levels| levels.push(level)),
            VoiceUpdate::Text(text) => {
                self.said.update(|said| said.write(&text));
                self.paused.set(false);
                let this = *self;
                if self.phase.get_untracked() == Phase::Listening {
                    self.later(PAUSE, move || this.paused.set(true));
                }
            }
            VoiceUpdate::Mute(true) => self.tell(
                t!(
                    "Aucun son n'arrive : le micro est peut-être coupé.",
                    "No sound is coming in: the microphone may be muted."
                ),
                Some(Action::System(MicrophonePage::Choice)),
            ),
            VoiceUpdate::Mute(false) => self.notice.set(None),
            VoiceUpdate::Later => self.tell(
                t!(
                    "Cet ordinateur ne suit pas la voix en direct. Continue : le texte arrivera à la fin.",
                    "This computer can't keep up with your voice. Go on: the text will come at the end."
                ),
                None,
            ),
            VoiceUpdate::Finishing => {
                if self.phase.get_untracked() != Phase::Finishing {
                    self.go_to(Phase::Finishing);
                }
            }
            VoiceUpdate::Done { text, ended } => {
                self.notice.set(ending(ended, text.is_empty()));
                self.end(&text);
            }
            VoiceUpdate::Failed { problem, text } => {
                let mut notice = failure(problem);
                // Sous Linux, chaque bureau a ses propres réglages : aucune page à ouvrir.
                if util::platform() == "linux" {
                    notice.action = notice.action.filter(|action| !matches!(action, Action::System(_)));
                }
                self.notice.set(Some(notice));
                self.send_after.set_value(false);
                self.end(&text);
            }
            VoiceUpdate::Cancelled => {
                self.notice.set(None);
                self.send_after.set_value(false);
                self.end("");
            }
        }
    }

    /// Rien ne commencera : la dictée vient d'être coupée dans les Réglages.
    fn refuse(&self) {
        self.tell(
            t!(
                "Active d'abord la dictée dans Réglages → Assistant IA.",
                "Turn dictation on first in Settings → AI assistant."
            ),
            Some(Action::Settings),
        );
        self.send_after.set_value(false);
        self.end("");
    }

    fn tell(&self, text: &'static str, action: Option<Action>) {
        self.notice.set(Some(Notice {
            text,
            serious: false,
            action,
        }));
    }

    /// Pose le texte dans le message, et rend le clavier à la personne.
    fn end(&self, text: &str) {
        let place = self.place.get_untracked();
        self.go_to(Phase::Idle);
        if text.is_empty() {
            self.select.run(place.selection);
        } else {
            let filled = place.fill(text);
            self.text.set(filled.text.clone());
            self.select.run((filled.range.1, filled.range.1));
            self.written.set_value(Some(Written { place, filled }));
        }
        if self.send_after.get_value() {
            self.send_after.set_value(false);
            self.send.run(());
        }
    }
}

fn failure(problem: VoiceProblem) -> Notice {
    let (text, action) = match problem {
        VoiceProblem::NotAllowed => (
            t!(
                "Ton ordinateur ne laisse pas DBB utiliser le micro. Autorise‑le, puis réessaie.",
                "Your computer doesn't let DBB use the microphone. Allow it, then try again."
            ),
            Some(Action::System(MicrophonePage::Access)),
        ),
        VoiceProblem::NoMicrophone => (
            t!(
                "Aucun micro trouvé. Branches-en un, puis réessaie.",
                "No microphone found. Plug one in, then try again."
            ),
            None,
        ),
        VoiceProblem::Busy => (
            t!(
                "Une autre app garde le micro pour elle. Ferme-la, puis réessaie.",
                "Another app is keeping the microphone to itself. Close it, then try again."
            ),
            None,
        ),
        VoiceProblem::NoSound => (
            t!(
                "Le micro s'ouvre, mais n'envoie aucun son. Choisis-en un autre, puis réessaie.",
                "The microphone opens, but sends no sound. Choose another one, then try again."
            ),
            Some(Action::System(MicrophonePage::Choice)),
        ),
        VoiceProblem::Lost => (
            t!(
                "Le micro s'est déconnecté. Rebranche-le, puis réessaie.",
                "The microphone was disconnected. Plug it back in, then try again."
            ),
            None,
        ),
        VoiceProblem::Microphone => (
            t!(
                "Le micro ne répond pas. Réessaie dans un instant.",
                "The microphone isn't responding. Try again in a moment."
            ),
            None,
        ),
        VoiceProblem::Model => (
            t!(
                "Le modèle de dictée ne se charge pas. Dans les Réglages, coupe la dictée, supprime son modèle, puis réactive-la.",
                "The dictation model won't load. In Settings, turn dictation off, remove its model, then turn it back on."
            ),
            Some(Action::Settings),
        ),
        VoiceProblem::Engine => (
            t!(
                "L'écriture s'est arrêtée, mais ce que tu as dit est gardé.",
                "Writing stopped, but what you said has been kept."
            ),
            Some(Action::Retry),
        ),
        VoiceProblem::Gone => (
            t!(
                "Cet enregistrement n'est plus là. Dicte de nouveau.",
                "That recording is gone. Dictate it again."
            ),
            None,
        ),
        VoiceProblem::NoEngine => (
            t!(
                "Le moteur de dictée ne se lance pas. Un antivirus l'a peut-être bloqué : réinstalle DBB.",
                "The dictation engine won't start. An antivirus may have blocked it: reinstall DBB."
            ),
            None,
        ),
    };
    Notice {
        text,
        serious: true,
        action,
    }
}

/// Ce qu'il faut dire d'une dictée finie sans qu'on l'ait demandé, ou restée vide.
fn ending(ended: VoiceEnded, empty: bool) -> Option<Notice> {
    let text = match ended {
        VoiceEnded::Early => return None,
        _ if empty => t!(
            "Aucun mot entendu. Parle plus près du micro, puis réessaie.",
            "No words were heard. Speak closer to the microphone, then try again."
        ),
        VoiceEnded::Stopped => return None,
        VoiceEnded::Lost => t!(
            "Le micro s'est déconnecté. Tout ce que tu avais dit est là.",
            "The microphone was disconnected. Everything you had said is here."
        ),
        VoiceEnded::Quiet => t!(
            "Plus un mot depuis une minute : le micro s'est fermé.",
            "Not a word for a minute: the microphone was turned off."
        ),
        VoiceEnded::TooLong => t!(
            "Un quart d'heure, c'est le maximum : le micro s'est fermé. Relance-le pour continuer.",
            "Fifteen minutes is the limit: the microphone was turned off. Start it again to go on."
        ),
    };
    Some(Notice {
        text,
        serious: false,
        action: None,
    })
}

// --- Le texte autour de la dictée

/// Où va la dictée : au curseur, ou à la place de ce qui est sélectionné.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    original: String,
    selection: (u32, u32),
    pub before: String,
    pub after: String,
}

/// Le message, une fois la dictée posée.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Filled {
    text: String,
    /// Où elle est, espaces ajoutées comprises.
    range: (u32, u32),
}

impl Place {
    fn new(text: &str, selection: (u32, u32)) -> Self {
        let (from, to) = (selection.0.min(selection.1), selection.0.max(selection.1));
        Self {
            original: text.to_string(),
            selection: (from, to),
            before: text[..byte_at(text, from)].to_string(),
            after: text[byte_at(text, to)..].to_string(),
        }
    }

    /// L'espace à mettre entre ce qui précède et ce qui est dit.
    pub fn space_before(&self, said: &str) -> &'static str {
        space(&self.before, said)
    }

    pub fn space_after(&self, said: &str) -> &'static str {
        space(said, &self.after)
    }

    fn fill(&self, said: &str) -> Filled {
        let (before, after) = (self.space_before(said), self.space_after(said));
        let piece = format!("{before}{said}{after}");
        let from = self.selection.0;
        Filled {
            text: format!("{}{piece}{}", self.before, self.after),
            range: (from, from + utf16(&piece)),
        }
    }
}

/// Une espace entre deux morceaux, sauf s'il y en a déjà une, ou si la ponctuation n'en veut pas.
fn space(left: &str, right: &str) -> &'static str {
    let (Some(last), Some(first)) = (left.chars().last(), right.chars().next()) else {
        return "";
    };
    let opens = last.is_whitespace() || "([{«“‘'’/".contains(last);
    let closes = first.is_whitespace() || ")]}».,;:!?…\"”/".contains(first);
    if opens || closes {
        ""
    } else {
        " "
    }
}

fn utf16(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

/// La place en octets d'une position comptée en UTF-16.
fn byte_at(text: &str, position: u32) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= position {
            return at;
        }
        units += c.len_utf16() as u32;
    }
    text.len()
}

// --- Le texte en direct

/// Ce qui a été dit, en morceaux : seul ce qui change bouge à l'écran, le reste ne clignote pas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pieces {
    list: Vec<Piece>,
    numbers: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Piece {
    number: usize,
    pub text: String,
}

/// Au-delà, les plus anciens morceaux n'en font plus qu'un.
const MOST_PIECES: usize = 24;

impl Pieces {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn all(&self) -> Vec<Piece> {
        self.list.clone()
    }

    pub fn text(&self) -> String {
        self.list.iter().map(|piece| &*piece.text).collect()
    }

    /// Le dernier morceau arrivé.
    pub fn is_last(&self, piece: &Piece) -> bool {
        self.list
            .last()
            .is_some_and(|last| last.number == piece.number)
    }

    /// Remplace le texte, en gardant tels quels les morceaux qui n'ont pas changé.
    fn write(&mut self, next: &str) {
        let now = self.text();
        let same = now
            .char_indices()
            .zip(next.chars())
            .find(|((_, a), b)| a != b)
            .map_or(now.len().min(next.len()), |((at, _), _)| at);

        let mut left = same;
        self.list.retain_mut(|piece| {
            let kept = piece.text.len().min(left);
            left -= kept;
            piece.text.truncate(kept);
            kept > 0
        });
        if self.list.len() >= MOST_PIECES {
            let rest = self.list.split_off(MOST_PIECES / 2);
            let first = self.new_piece(self.text());
            self.list = std::iter::once(first).chain(rest).collect();
        }
        if next.len() > same {
            let last = self.new_piece(next[same..].to_string());
            self.list.push(last);
        }
    }

    fn new_piece(&mut self, text: String) -> Piece {
        self.numbers += 1;
        Piece {
            number: self.numbers,
            text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(text: &str, selection: (u32, u32), said: &str) -> String {
        Place::new(text, selection).fill(said).text
    }

    #[test]
    fn spaces_are_added_only_where_they_are_missing() {
        let said = "Il ne démarre plus.";
        assert_eq!(filled("", (0, 0), said), said);
        assert_eq!(
            filled("Bonjour.", (8, 8), said),
            "Bonjour. Il ne démarre plus."
        );
        assert_eq!(
            filled("Bonjour. ", (9, 9), said),
            "Bonjour. Il ne démarre plus."
        );
        assert_eq!(
            filled("Bonjour. Merci.", (8, 8), said),
            "Bonjour. Il ne démarre plus. Merci."
        );
        assert_eq!(
            filled("Le mot «  », seul", (9, 9), "nginx"),
            "Le mot « nginx », seul"
        );
        assert_eq!(
            filled("L'app plante", (12, 12), ", encore"),
            "L'app plante, encore"
        );
        assert_eq!(filled("Erreur :\n", (9, 9), "502"), "Erreur :\n502");
    }

    /// Le navigateur compte un émoji pour deux.
    #[test]
    fn the_selection_is_replaced_whatever_the_letters() {
        assert_eq!(
            filled("🚀 à voir ici", (3, 9), "mis en ligne"),
            "🚀 mis en ligne ici"
        );
        let place = Place::new("é🚀", (3, 3));
        let done = place.fill("prêt");
        assert_eq!((done.text.as_str(), done.range), ("é🚀 prêt", (3, 8)));
        // Une sélection faite à l'envers, ou plus loin que le texte.
        assert_eq!(filled("un deux trois", (7, 3), "2"), "un 2 trois");
        assert_eq!(filled("un", (99, 99), "deux"), "un deux");
    }

    #[test]
    fn only_what_changes_moves() {
        let mut said = Pieces::default();
        said.write("Mon serveur");
        said.write("Mon serveur ngi");
        let first = said.list[0].clone();
        said.write("Mon serveur nginx ne");
        assert_eq!(said.list[0], first);
        assert_eq!(said.text(), "Mon serveur nginx ne");
        // Le modèle revient sur un mot.
        said.write("Mon serveur Njinx ne démarre");
        assert_eq!(said.list[0], first);
        assert_eq!(said.text(), "Mon serveur Njinx ne démarre");
        assert!(said.is_last(said.list.last().unwrap()));
        said.write("Mon");
        assert_eq!(said.text(), "Mon");
        said.write("");
        assert!(said.is_empty());
    }

    #[test]
    fn a_long_dictation_stays_light() {
        let mut said = Pieces::default();
        let mut text = String::new();
        for word in 0..500 {
            text.push_str(&format!("mot{word} é "));
            said.write(&text);
            assert_eq!(said.text(), text);
            assert!(said.list.len() <= MOST_PIECES);
        }
        let mut numbers: Vec<_> = said.list.iter().map(|piece| piece.number).collect();
        numbers.dedup();
        assert_eq!(numbers.len(), said.list.len());
    }

    #[test]
    fn every_problem_says_what_to_do() {
        let all = [
            VoiceProblem::NotAllowed,
            VoiceProblem::NoMicrophone,
            VoiceProblem::Busy,
            VoiceProblem::NoSound,
            VoiceProblem::Lost,
            VoiceProblem::Microphone,
            VoiceProblem::Model,
            VoiceProblem::Engine,
            VoiceProblem::Gone,
            VoiceProblem::NoEngine,
        ];
        for lang in dbb_types::Lang::ALL {
            dbb_types::with_lang(lang, || {
                let mut texts: Vec<_> = all.map(|problem| failure(problem).text).to_vec();
                texts.dedup();
                assert_eq!(texts.len(), all.len());
                assert_eq!(ending(VoiceEnded::Stopped, false), None);
                assert!(ending(VoiceEnded::Stopped, true).is_some());
            });
        }
    }
}
