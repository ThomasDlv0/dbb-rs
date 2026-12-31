//! La dictée de DBB : on parle, le texte s'écrit, et rien ne sort de l'ordinateur.
//!
//! - [`microphone`] ouvre le micro et rend le son ;
//! - `main.rs` est le moteur qui écrit ce qu'il entend, dans un programme à part ;
//! - [`engine`] lance ce programme et lui parle ;
//! - [`dictation`] réunit les trois, du premier mot au texte final ;
//! - [`spacing`] met les espaces que demande la langue parlée ;
//! - [`model`] dit quel fichier il faut au moteur, et à quel rythme il peut suivre la voix.
//!
//! Le moteur est à part pour une raison simple : s'il plante, DBB reste ouvert, garde le son
//! et recommence. Lui seul contient du C++, et il faut le demander (`--features engine`) : DBB
//! et les tests se construisent sans.

pub mod dictation;
pub mod engine;
pub mod microphone;
pub mod model;
pub mod protocol;
pub mod spacing;

pub use dictation::Voice;
pub use engine::Program;

/// Le son du micro, tel que le moteur l'attend : une voie, 16 000 valeurs par seconde.
pub const SAMPLE_RATE: usize = 16_000;
