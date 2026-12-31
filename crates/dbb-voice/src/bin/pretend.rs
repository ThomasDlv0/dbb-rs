//! Un faux moteur, pour les essais : il n'écrit que ce qu'il a compté, et tombe en panne sur
//! commande.
//!
//! `pretend <fichier>` : chaque lancement prend la première ligne du fichier, et l'enlève.
//! - `ok` travaille bien ;
//! - `crash 5` s'arrête à la 5e demande, `hang 5` ne répond plus à partir d'elle ;
//! - `stumble` s'arrête quand on lui demande de tout relire d'un bloc ;
//! - `slow 2` met deux secondes par seconde de son ;
//! - `freeze 5` n'écrit plus rien de neuf en direct après la 5e demande ;
//! - `load 2` met deux secondes à se charger ;
//! - `trial 900` dit que l'ordinateur met 900 ms à lire l'essai, au lieu de 40 ;
//! - `refuse` ne trouve pas son modèle.
//!
//! Son numéro de programme est écrit à côté, dans `<fichier>.pid`.

use std::fs;
use std::io::{self, BufReader};
use std::thread;
use std::time::Duration;

use dbb_voice::protocol::{read, write, Reply, Request};
use dbb_voice::SAMPLE_RATE;

/// Ce qu'un son contient : sa longueur, et une somme qui trahit un morceau perdu ou doublé.
fn count(sound: &[f32]) -> (usize, i64) {
    let sum = sound
        .iter()
        .enumerate()
        .map(|(at, sample)| (at as i64 % 97 + 1) * (sample * 1000.0).round() as i64)
        .sum();
    (sound.len(), sum)
}

fn main() {
    let file = std::env::args().nth(1).expect("le fichier des consignes");
    let orders = fs::read_to_string(&file).unwrap_or_default();
    let (order, rest) = orders.split_once('\n').unwrap_or((&orders, ""));
    fs::write(&file, rest).expect("les consignes suivantes");
    fs::write(format!("{file}.pid"), std::process::id().to_string()).expect("le numéro");
    let mut words = order.split_whitespace();
    let what = words.next().unwrap_or("ok").to_string();
    let when: f32 = words.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);

    let mut from = BufReader::new(io::stdin().lock());
    let mut to = io::stdout().lock();
    let (mut heard, mut asked, mut frozen) = (Vec::<f32>::new(), 0.0, None);
    while let Ok(Some((request, sound))) = read::<Request>(&mut from) {
        asked += 1.0;
        let rereads = matches!(request, Request::Whole { .. });
        if asked >= when && what == "crash" || rereads && what == "stumble" {
            eprintln!("GGML_ASSERT: une panne pour essayer");
            std::process::abort();
        }
        if asked >= when && what == "hang" {
            thread::sleep(Duration::from_secs(3600));
        }
        if what == "load" && matches!(request, Request::Load { .. }) {
            thread::sleep(Duration::from_secs_f32(when));
        }
        if what == "slow" {
            let seconds = sound.len() as f32 / SAMPLE_RATE as f32;
            // D'un bloc, un moteur va bien plus vite qu'en direct.
            let faster = if rereads { 20.0 } else { 1.0 };
            thread::sleep(Duration::from_secs_f32(seconds * when / faster));
        }
        let reply = match request {
            Request::Load { .. } if what == "refuse" => Reply::Failed {
                why: "pas de modèle".into(),
            },
            Request::Load { .. } => Reply::Loaded {
                trial_ms: if what == "trial" { when as u64 } else { 40 },
            },
            Request::Begin { .. } => {
                heard.clear();
                Reply::Begun
            }
            Request::Feed => {
                heard.extend_from_slice(&sound);
                let mut text = format!("{} valeurs", heard.len());
                if what == "freeze" && asked >= when {
                    text = frozen.get_or_insert(text).clone();
                }
                Reply::Heard {
                    samples: sound.len(),
                    text: Some(text),
                }
            }
            Request::Finish => Reply::Written {
                text: frozen
                    .clone()
                    .unwrap_or_else(|| format!("direct {:?}", count(&heard))),
            },
            Request::Forget => Reply::Forgotten,
            Request::Whole { .. } => Reply::Written {
                text: format!("bloc {:?}", count(&sound)),
            },
        };
        write(&mut to, &reply, &[]).expect("DBB écoute");
    }
}
