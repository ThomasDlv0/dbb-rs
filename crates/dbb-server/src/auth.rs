//! Mots de passe, jetons de connexion et limitation des essais.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand::RngCore;
use sha2::{Digest, Sha256};

/// Longueur minimale d'un mot de passe.
pub const MIN_PASSWORD_CHARS: usize = 10;

/// Empreinte du mot de passe (Argon2id, sel aléatoire). Lent exprès : à appeler hors du
/// fil des requêtes (`spawn_blocking`).
pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("Argon2 avec ses réglages par défaut")
        .to_string()
}

/// Vérifie un mot de passe. Sans compte (`hash` absent), fait le même calcul sur une
/// empreinte factice : la réponse prend le même temps, et ne trahit pas les comptes
/// existants.
pub fn verify_password(password: &str, hash: Option<&str>) -> bool {
    static DUMMY: LazyLock<String> = LazyLock::new(|| hash_password("compte inexistant"));
    let (stored, exists) = match hash {
        Some(hash) => (hash, true),
        None => (DUMMY.as_str(), false),
    };
    let matches = PasswordHash::new(stored).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    });
    matches && exists
}

/// Nouveau jeton de connexion : 256 bits aléatoires.
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    format!("dbb_{}", hex::encode(bytes))
}

/// Seule l'empreinte du jeton est stockée : une fuite de la base ne donne accès à rien.
pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Un identifiant : 2 à 32 caractères parmi a-z, 0-9, « . », « _ » et « - ».
pub fn normalize_username(username: &str) -> Option<String> {
    let username = username.trim().to_lowercase();
    let valid = (2..=32).contains(&username.chars().count())
        && username
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && username
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    valid.then_some(username)
}

/// Limite les essais de mot de passe ratés, par adresse et par compte.
pub struct RateLimiter {
    max_failures: u32,
    window: Duration,
    failures: Mutex<HashMap<String, (u32, Instant)>>,
}

impl RateLimiter {
    pub fn new(max_failures: u32, window: Duration) -> Self {
        Self {
            max_failures,
            window,
            failures: Mutex::new(HashMap::new()),
        }
    }

    /// Vrai si cette clé (adresse ou compte) a trop d'échecs récents.
    pub fn is_blocked(&self, key: &str) -> bool {
        let mut failures = self.lock();
        let window = self.window;
        failures.retain(|_, (_, since)| since.elapsed() < window);
        failures
            .get(key)
            .is_some_and(|(count, _)| *count >= self.max_failures)
    }

    pub fn record_failure(&self, key: &str) {
        let mut failures = self.lock();
        let entry = failures
            .entry(key.to_string())
            .or_insert((0, Instant::now()));
        if entry.1.elapsed() >= self.window {
            *entry = (0, Instant::now());
        }
        entry.0 += 1;
    }

    pub fn reset(&self, key: &str) {
        self.lock().remove(key);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, (u32, Instant)>> {
        self.failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_are_hashed_and_checked() {
        let hash = hash_password("correct horse battery");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery", Some(&hash)));
        assert!(!verify_password("mauvais mot de passe", Some(&hash)));
        assert!(!verify_password("correct horse battery", None));
    }

    #[test]
    fn tokens_are_random_and_only_their_hash_is_kept() {
        let token = new_token();
        assert!(token.starts_with("dbb_"));
        assert_eq!(token.len(), 4 + 64);
        assert_ne!(token, new_token());
        assert_eq!(token_hash(&token).len(), 64);
        assert_ne!(token_hash(&token), token);
    }

    #[test]
    fn usernames_are_simple_and_lowercase() {
        assert_eq!(normalize_username(" Thomas "), Some("thomas".into()));
        assert_eq!(
            normalize_username("jean.dupont-2"),
            Some("jean.dupont-2".into())
        );
        assert_eq!(normalize_username("a"), None);
        assert_eq!(normalize_username("-thomas"), None);
        assert_eq!(normalize_username("thomas dupont"), None);
        assert_eq!(normalize_username("éloïse"), None);
    }

    #[test]
    fn too_many_failures_block_for_a_while() {
        let limiter = RateLimiter::new(3, Duration::from_secs(60));
        for _ in 0..3 {
            assert!(!limiter.is_blocked("ip:1.2.3.4"));
            limiter.record_failure("ip:1.2.3.4");
        }
        assert!(limiter.is_blocked("ip:1.2.3.4"));
        assert!(!limiter.is_blocked("ip:5.6.7.8"));
        limiter.reset("ip:1.2.3.4");
        assert!(!limiter.is_blocked("ip:1.2.3.4"));

        let short = RateLimiter::new(1, Duration::from_millis(1));
        short.record_failure("user:x");
        std::thread::sleep(Duration::from_millis(5));
        assert!(!short.is_blocked("user:x"));
    }
}
