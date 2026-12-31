//! La dictée : ce que l'app raconte à l'interface.

use serde::{Deserialize, Serialize};

use crate::Lang;

/// La taille du modèle à télécharger, en octets.
pub const VOICE_MODEL_SIZE: u64 = 485_229_440;

/// La dictée, telle que les Réglages la montrent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceStatus {
    /// Le processeur de cet ordinateur en est capable.
    pub supported: bool,
    /// La personne veut le micro dans la zone de message de l'IA.
    pub on: bool,
    pub model: VoiceModel,
    /// La langue parlée. `None` : celle de DBB.
    pub language: Option<Lang>,
    /// Pourquoi le téléchargement s'est arrêté, à afficher tel quel.
    pub error: Option<String>,
}

impl VoiceStatus {
    /// On peut dicter tout de suite.
    pub fn ready(&self) -> bool {
        self.supported && self.on && self.model == VoiceModel::Ready
    }
}

/// Où en est le fichier du modèle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceModel {
    #[default]
    Missing,
    /// En octets, sur [`VOICE_MODEL_SIZE`].
    Downloading(u64),
    /// Tout est là : on vérifie que rien n'est abîmé.
    Checking,
    Ready,
}

/// Ce qui se passe pendant une dictée, dans l'ordre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceUpdate {
    /// Le système demande à la personne si elle accepte le micro.
    Asking,
    /// Le micro s'ouvre : il ne capte pas encore.
    Opening,
    /// Il capte : on peut parler.
    Listening,
    /// Le volume de la voix, de 0 à 1.
    Level(f32),
    /// Le texte jusqu'ici. La fin peut encore changer.
    Text(String),
    /// Le micro n'envoie que du silence absolu (`true`), ou se remet à capter.
    Mute(bool),
    /// L'ordinateur ne suit pas la voix : le texte viendra à la fin.
    Later,
    /// Le micro est fermé, le texte se termine.
    Finishing,
    /// Fini. Le texte est vide si personne n'a parlé.
    Done {
        text: String,
        ended: VoiceEnded,
    },
    Cancelled,
    /// Rien à attendre de plus. `text` est ce qui a pu être sauvé.
    Failed {
        problem: VoiceProblem,
        text: String,
    },
}

/// Ce qui a mis fin à une dictée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceEnded {
    Stopped,
    /// Arrêtée avant même que le micro capte : il n'y avait rien à écrire.
    Early,
    /// Le micro s'est arrêté tout seul.
    Lost,
    /// Plus un mot depuis longtemps.
    Quiet,
    TooLong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceProblem {
    /// Les réglages du système refusent le micro à DBB.
    NotAllowed,
    NoMicrophone,
    /// Une autre app l'utilise à elle seule.
    Busy,
    /// Il s'ouvre, mais n'envoie rien.
    NoSound,
    /// Débranché, ou l'ordinateur s'est mis en veille.
    Lost,
    /// Autre chose du côté du micro.
    Microphone,
    /// Le fichier du modèle manque ou est abîmé.
    Model,
    /// Le moteur s'arrête à chaque essai. L'enregistrement est gardé : on peut le faire relire.
    Engine,
    /// L'enregistrement à relire n'est plus là : une autre dictée l'a remplacé.
    Gone,
    /// Le programme du moteur ne se lance pas : un antivirus l'a retiré, ou bloqué.
    NoEngine,
}

/// Une page des réglages du système à propos du micro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicrophonePage {
    /// Quelles apps ont le droit de s'en servir.
    Access,
    /// Lequel sert, et à quel volume.
    Choice,
}
