//! Durée de la recherche sur 1 000 fiches, à lancer à la demande et en release (SQLite
//! compilé sans optimisation ne serait pas représentatif) :
//!
//! ```text
//! cargo test -p dbb-store --release -- --ignored --nocapture
//! ```
//!
//! Sur un Mac M4 Max (décembre 2026) : « d » ≈ 6 ms et « docker » ≈ 1 ms (10 et 2,5 ms
//! avant que l'extrait ne soit calculé qu'aux fiches gardées). En janvier 2027, avec 13 000 mots
//! différents, les fiches proches en demandent 5, et 14 pour sept fautes de frappe d'un coup. Les
//! bornes, environ 5 fois ces durées, repèrent une régression nette, pas une différence entre
//! machines.

use std::time::Instant;

use dbb_store::Store;
use dbb_types::{EntryInput, EntryKind};

const WORDS: [&str; 24] = [
    "docker",
    "nginx",
    "dns",
    "disque",
    "cache",
    "port",
    "réseau",
    "erreur",
    "serveur",
    "fichier",
    "commande",
    "certificat",
    "clé",
    "ssh",
    "git",
    "linux",
    "de",
    "la",
    "le",
    "des",
    "pour",
    "avec",
    "dans",
    "une",
];

/// Tirage pseudo-aléatoire reproductible.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }

    fn words(&mut self, count: usize) -> String {
        (0..count)
            .map(|_| WORDS[self.below(WORDS.len())])
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Des fiches de 300 octets à 8 Ko environ, avec un bloc de code.
fn fill(store: &Store, count: usize) {
    let mut rng = Lcg(42);
    for _ in 0..count {
        let mut body = String::from("## Problème\n\n");
        for _ in 0..2 + rng.below(20) {
            let length = 8 + rng.below(30);
            body.push_str(&rng.words(length));
            body.push_str(".\n\n");
        }
        body.push_str("```bash\nsudo systemctl restart nginx\n```\n");
        let title = rng.words(4);
        let tag = WORDS[rng.below(8)].to_string();
        store
            .save(EntryInput {
                id: None,
                kind: EntryKind::Note,
                title,
                body,
                tags: vec![tag],
            })
            .unwrap();
    }
}

/// Médiane de 15 recherches, en millisecondes.
fn median_ms(store: &Store, query: &str) -> f64 {
    let mut samples: Vec<f64> = (0..15)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(store.search(query, 50).unwrap());
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

/// Ajoute à chaque fiche des mots que les autres n'ont pas, comme de vrais textes : la recherche
/// des fautes de frappe parcourt tous les mots différents.
fn vary(store: &Store, distinct: usize) {
    let mut rng = Lcg(7);
    let syllables = [
        "ka", "ro", "mi", "tel", "gu", "san", "pir", "do", "ve", "lux",
    ];
    let hits = store.search("", 1_000).unwrap();
    for hit in &hits {
        let words: Vec<String> = (0..distinct / hits.len())
            .map(|_| {
                let length = 2 + rng.below(4);
                (0..length)
                    .map(|_| syllables[rng.below(syllables.len())])
                    .collect()
            })
            .collect();
        let entry = store.get(&hit.id).unwrap().unwrap();
        store
            .save(EntryInput {
                id: Some(entry.id),
                kind: entry.kind,
                title: entry.title,
                body: format!("{}\n{}", entry.body, words.join(" ")),
                tags: entry.tags,
            })
            .unwrap();
    }
}

#[test]
#[ignore = "mesure de durée : cargo test -p dbb-store --release -- --ignored --nocapture"]
fn search_stays_fast_with_long_entries() {
    let store = Store::open_in_memory().unwrap();
    let mut rng = Lcg(3);
    for number in 0..4 {
        store
            .save(EntryInput {
                title: format!("Journal {number}"),
                body: rng.words(140_000),
                ..EntryInput::default()
            })
            .unwrap();
    }
    let slack = if cfg!(debug_assertions) { 10.0 } else { 1.0 };
    // Plus d'une seconde quand SQLite marquait lui-même chaque mot trouvé.
    for query in ["d", "nginx", "erreur nginx", "ngnix"] {
        let ms = median_ms(&store, query);
        println!("recherche « {query} » dans quatre fiches de 900 000 lettres : {ms:.1} ms");
        assert!(ms < 150.0 * slack, "« {query} » : {ms:.1} ms");
    }
}

#[test]
#[ignore = "mesure de durée : cargo test -p dbb-store --release -- --ignored --nocapture"]
fn search_stays_fast_with_a_thousand_entries() {
    let store = Store::open_in_memory().unwrap();
    fill(&store, 1_000);
    vary(&store, 30_000);
    // Sans optimisation, tout est bien plus lent : on ne vérifie alors que l'ordre de grandeur.
    let slack = if cfg!(debug_assertions) { 10.0 } else { 1.0 };
    for (query, max_ms) in [
        ("", 2.0),
        ("d", 30.0),
        ("do", 6.0),
        ("docker", 6.0),
        ("erreur nginx", 8.0),
        // Des mots cherchés sous beaucoup d'écritures : « l » ou « ł », « е » ou « ё »…
        ("le parallèle de l'installeur", 25.0),
        ("переопределение", 25.0),
        // Aucun résultat exact : les fiches proches, avec ou sans faute de frappe.
        ("ngnix", 25.0),
        ("comment renouveler le certifcat", 25.0),
        ("dokcer ngnix certifcat résau erreru servuer fichire", 70.0),
    ] {
        let ms = median_ms(&store, query);
        println!("recherche « {query} » sur 1 000 fiches : {ms:.2} ms");
        assert!(
            ms < max_ms * slack,
            "« {query} » : {ms:.2} ms, au-delà de {} ms",
            max_ms * slack
        );
    }
}
