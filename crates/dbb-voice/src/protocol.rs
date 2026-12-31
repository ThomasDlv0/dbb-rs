//! Ce que DBB et son moteur de dictée se disent.
//!
//! Le moteur tourne dans un programme à part. Les deux s'écrivent par ses entrées et sorties :
//! un message en JSON précédé de sa longueur, puis le son qui l'accompagne.

use std::io::{self, Read, Write};
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::model::Pace;
use crate::SAMPLE_RATE;

/// Au-delà, ce n'est plus un message : la lecture s'est décalée.
const LONGEST_JSON: usize = 4 * 1024 * 1024;
const LONGEST_SOUND: usize = SAMPLE_RATE * 60 * 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Request {
    Load {
        path: PathBuf,
        /// N'approche pas de la carte graphique, même pour demander si elle est là.
        processor_only: bool,
    },
    /// Commence un texte en direct.
    Begin { language: String, pace: Pace },
    /// La suite du son, pour le texte en direct.
    Feed,
    /// Le son est fini : rend le texte complet.
    Finish,
    /// Abandonne le texte en direct.
    Forget,
    /// Écrit tout un enregistrement d'un bloc.
    Whole { language: String },
}

/// Chaque demande reçoit une réponse, et une seule, dans l'ordre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    /// Le modèle est prêt. `trial_ms` est le temps qu'il a mis à lire
    /// [`trial`](crate::model::trial).
    Loaded {
        trial_ms: u64,
    },
    Begun,
    Forgotten,
    /// Ce morceau de son est entendu. Le texte n'est là que s'il a changé.
    Heard {
        samples: usize,
        text: Option<String>,
    },
    /// Le texte d'un enregistrement, en direct ou d'un bloc.
    Written {
        text: String,
    },
    Failed {
        why: String,
    },
}

pub fn write(to: &mut impl Write, message: &impl Serialize, sound: &[f32]) -> io::Result<()> {
    let json = serde_json::to_vec(message)?;
    let mut bytes = Vec::with_capacity(8 + json.len() + sound.len() * 4);
    bytes.extend_from_slice(&(json.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&json);
    bytes.extend_from_slice(&(sound.len() as u32).to_le_bytes());
    for sample in sound {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    to.write_all(&bytes)?;
    to.flush()
}

/// Le message suivant. `None` si l'autre côté a fermé entre deux messages.
pub fn read<T: DeserializeOwned>(from: &mut impl Read) -> io::Result<Option<(T, Vec<f32>)>> {
    let Some(length) = read_length(from)? else {
        return Ok(None);
    };
    let mut json = vec![0; within(length, LONGEST_JSON)?];
    from.read_exact(&mut json)?;
    let message = serde_json::from_slice(&json)?;

    let length = read_length(from)?.ok_or(io::ErrorKind::UnexpectedEof)?;
    let mut bytes = vec![0; within(length, LONGEST_SOUND)? * 4];
    from.read_exact(&mut bytes)?;
    let sound = bytes
        .chunks_exact(4)
        .map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]]))
        .collect();
    Ok(Some((message, sound)))
}

fn within(length: usize, longest: usize) -> io::Result<usize> {
    if length > longest {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message trop long",
        ));
    }
    Ok(length)
}

fn read_length(from: &mut impl Read) -> io::Result<Option<usize>> {
    let mut bytes = [0; 4];
    let mut read = 0;
    while read < bytes.len() {
        match from.read(&mut bytes[read..]) {
            Ok(0) if read == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => read += count,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(Some(u32::from_le_bytes(bytes) as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_come_back_whole_and_in_order() {
        let mut bytes = Vec::new();
        let sound: Vec<f32> = (0..1000).map(|n| (n as f32 / 100.0).sin()).collect();
        let whole = Request::Whole {
            language: "fr".into(),
        };
        write(&mut bytes, &Request::Feed, &sound).unwrap();
        write(&mut bytes, &whole, &[]).unwrap();

        let mut from = bytes.as_slice();
        assert_eq!(read(&mut from).unwrap(), Some((Request::Feed, sound)));
        assert_eq!(read(&mut from).unwrap(), Some((whole, Vec::new())));
        assert_eq!(read::<Request>(&mut from).unwrap(), None);
    }

    /// Un moteur qui meurt au milieu d'une réponse est une panne, pas une fin normale.
    #[test]
    fn a_message_cut_short_is_an_error() {
        let mut bytes = Vec::new();
        write(&mut bytes, &Reply::Begun, &[0.5; 10]).unwrap();
        for length in [2, 6, bytes.len() - 1] {
            assert!(read::<Reply>(&mut &bytes[..length]).is_err(), "{length}");
        }
    }

    /// Une ligne écrite par erreur sur la sortie ne doit pas faire réserver des gigaoctets.
    #[test]
    fn nonsense_is_refused() {
        assert!(read::<Reply>(&mut b"ggml_metal_init: found device".as_slice()).is_err());
    }
}
