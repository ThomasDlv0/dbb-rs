//! Le modèle de dictée, et le rythme qu'il peut tenir sur cet ordinateur.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::SAMPLE_RATE;

/// Nemotron, de NVIDIA, sous licence libre (OpenMDW-1.1) : vingt-cinq langues d'Europe, avec la
/// ponctuation.
pub const FILE: &str = "nemotron-labs-unified-asr-0.6b-Q4_K_M.gguf";
/// L'adresse désigne une version précise du fichier, qui ne changera plus.
pub const ADDRESS: &str = "https://huggingface.co/handy-computer/nemotron-labs-unified-asr-0.6b-gguf/resolve/b4e9896606dea32ab54d35ad8751e54864fb1af2/nemotron-labs-unified-asr-0.6b-Q4_K_M.gguf";
pub const BYTES: u64 = dbb_types::VOICE_MODEL_SIZE;
pub const SHA256: &str = "60135c7fea8cfcce6df60da3edfc2de7cd372238b6dc32f8308d1e1b78eb3e21";

/// Le rythme du direct, en millisecondes. À chaque pas, le modèle relit les dernières secondes et
/// attend un peu de la suite : c'est ce qui le rend juste, et ce qui demande du calcul.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pace {
    pub step: u32,
    pub ahead: u32,
}

/// Ce que le modèle relit avant chaque pas.
pub const BEFORE: u32 = 5600;
/// Le texte avance toutes les demi-secondes.
const QUICK: Pace = Pace {
    step: 560,
    ahead: 560,
};
/// Toutes les secondes, pour presque deux fois moins de calcul.
const CALM: Pace = Pace {
    step: 1040,
    ahead: 1040,
};

impl Pace {
    /// Le rythme que tient un ordinateur, d'après le temps qu'il met à lire [`trial`]. `None` :
    /// même le plus calme irait trop vite pour lui.
    pub fn for_computer(trial: Duration) -> Option<Self> {
        // De quoi absorber les mots eux-mêmes, et une autre app qui travaille à côté.
        [(QUICK, 1.8), (CALM, 1.25)]
            .into_iter()
            .find(|(pace, margin)| pace.cost(trial) * margin <= pace.step as f32 / 1000.0)
            .map(|(pace, _)| pace)
    }

    fn window(self) -> f32 {
        (BEFORE + self.step + self.ahead) as f32
    }

    /// Le temps d'un pas, en secondes.
    fn cost(self, trial: Duration) -> f32 {
        trial.as_secs_f32() * self.window() / QUICK.window()
    }
}

/// Du silence, de la longueur que le modèle relit à chaque pas : de quoi mesurer l'ordinateur.
pub fn trial() -> Vec<f32> {
    vec![0.0; QUICK.window() as usize * SAMPLE_RATE / 1000]
}

/// Le temps de relire tout cet enregistrement d'un bloc.
pub fn whole_cost(trial: Duration, samples: usize) -> Duration {
    let seconds = samples as f32 / SAMPLE_RATE as f32;
    trial.mul_f32(seconds / (QUICK.window() / 1000.0))
}

/// Le moteur demande un processeur Intel ou AMD de 2013 ou plus récent, et même alors, les plus
/// modestes n'ont pas ce qu'il faut. Sur les puces ARM, rien de spécial.
pub fn supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        is_x86_feature_detected!("avx2")
            && is_x86_feature_detected!("fma")
            && is_x86_feature_detected!("f16c")
            && is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mesuré sur un Mac récent (carte graphique, puis processeur), et sur ce qui donne la
    /// vitesse d'un portable de 2020.
    #[test]
    fn each_computer_gets_the_pace_it_can_hold() {
        let pace = |ms| Pace::for_computer(Duration::from_millis(ms));
        assert_eq!(pace(38), Some(QUICK));
        assert_eq!(pace(170), Some(QUICK));
        assert_eq!(pace(590), Some(CALM));
        assert_eq!(pace(1500), None);
    }

    #[test]
    fn reading_again_costs_what_the_recording_is_worth() {
        let trial = Duration::from_millis(672);
        assert_eq!(whole_cost(trial, 10 * SAMPLE_RATE).as_millis(), 1000);
    }
}
