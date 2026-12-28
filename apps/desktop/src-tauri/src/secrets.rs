//! Les secrets de DBB : clés d'API des fournisseurs d'IA et jeton de synchronisation, dans
//! le trousseau du système (Trousseau d'accès sur Mac, Gestionnaire d'identification sous
//! Windows, Secret Service sous Linux).
//!
//! Ils sont regroupés en un seul élément, lu une seule fois par lancement. DBB n'étant pas
//! signé par un certificat d'Apple, macOS redemande l'accès au trousseau après chaque mise
//! à jour : avec un seul élément, une seule fenêtre. Avant la 0.4.4, chaque secret avait son
//! élément ; ils sont repris puis effacés à la première lecture.

use dbb_types::{t, tf};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Service des éléments du trousseau : l'identifiant de l'app.
const SERVICE: &str = "io.github.thomasdlv0.dbb";
/// L'élément qui contient tous les secrets.
const ACCOUNT: &str = "secrets";

pub const CLAUDE_KEY: &str = "anthropic-api-key";
pub const OPENAI_KEY: &str = "openai-api-key";
pub const GEMINI_KEY: &str = "gemini-api-key";
pub const MISTRAL_KEY: &str = "mistral-api-key";
pub const DEEPSEEK_KEY: &str = "deepseek-api-key";
pub const KIMI_KEY: &str = "kimi-api-key";
pub const SYNC_TOKEN: &str = "sync-token";
/// Les anciens éléments, un par secret.
const LEGACY_ACCOUNTS: [&str; 3] = [CLAUDE_KEY, OPENAI_KEY, SYNC_TOKEN];

type Secrets = BTreeMap<String, String>;

/// Les secrets lus pendant ce lancement.
static CACHE: Mutex<Option<Secrets>> = Mutex::new(None);

/// Un secret, s'il est rangé.
pub fn get(name: &str) -> Result<Option<String>, String> {
    Ok(load(&Keychain, &CACHE)?.get(name).cloned())
}

/// Range un secret (le remplace s'il existait).
pub fn set(name: &str, value: &str) -> Result<(), String> {
    let mut secrets = load(&Keychain, &CACHE)?;
    secrets.insert(name.to_string(), value.to_string());
    save(&Keychain, &CACHE, secrets)
}

/// Efface un secret.
pub fn remove(name: &str) -> Result<(), String> {
    let mut secrets = load(&Keychain, &CACHE)?;
    if secrets.remove(name).is_none() {
        return Ok(());
    }
    save(&Keychain, &CACHE, secrets)
}

/// Où sont rangés les éléments : le trousseau du système, ou la mémoire pour les tests.
trait Vault {
    fn read(&self, account: &str) -> Result<Option<String>, String>;
    fn write(&self, account: &str, value: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<(), String>;
}

struct Keychain;

impl Keychain {
    fn entry(account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, account).map_err(error)
    }
}

impl Vault for Keychain {
    fn read(&self, account: &str) -> Result<Option<String>, String> {
        match Self::entry(account)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(error(err)),
        }
    }

    fn write(&self, account: &str, value: &str) -> Result<(), String> {
        Self::entry(account)?.set_password(value).map_err(error)
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(error(err)),
        }
    }
}

fn error(err: keyring::Error) -> String {
    tf!(
        "Trousseau du système inaccessible : {err}",
        "The system keychain can't be opened: {err}",
        err
    )
}

/// Tous les secrets : lus dans le trousseau la première fois, puis gardés en mémoire.
/// Le verrou est tenu pendant la lecture : si macOS demande l'autorisation, une seule
/// fenêtre s'ouvre, même si plusieurs parties de DBB en ont besoin en même temps.
fn load(vault: &dyn Vault, cache: &Mutex<Option<Secrets>>) -> Result<Secrets, String> {
    let mut cached = cache.lock().map_err(|_| {
        t!(
            "Secrets indisponibles : relance DBB.",
            "Secrets not available: restart DBB."
        )
        .to_string()
    })?;
    if let Some(secrets) = cached.as_ref() {
        return Ok(secrets.clone());
    }
    let secrets = match vault.read(ACCOUNT)? {
        Some(json) => serde_json::from_str(&json).unwrap_or_default(),
        None => migrate(vault)?,
    };
    *cached = Some(secrets.clone());
    Ok(secrets)
}

/// Reprend les anciens éléments (un par secret), les range ensemble, puis les efface.
fn migrate(vault: &dyn Vault) -> Result<Secrets, String> {
    let mut secrets = Secrets::new();
    for account in LEGACY_ACCOUNTS {
        if let Some(value) = vault.read(account)? {
            secrets.insert(account.to_string(), value);
        }
    }
    if !secrets.is_empty() {
        write_all(vault, &secrets)?;
        for account in LEGACY_ACCOUNTS {
            // Un ancien élément qui resterait ne gêne pas : il n'est plus jamais lu.
            let _ = vault.delete(account);
        }
    }
    Ok(secrets)
}

fn write_all(vault: &dyn Vault, secrets: &Secrets) -> Result<(), String> {
    if secrets.is_empty() {
        vault.delete(ACCOUNT)
    } else {
        let json = serde_json::to_string(secrets).map_err(|err| err.to_string())?;
        vault.write(ACCOUNT, &json)
    }
}

fn save(vault: &dyn Vault, cache: &Mutex<Option<Secrets>>, secrets: Secrets) -> Result<(), String> {
    write_all(vault, &secrets)?;
    if let Ok(mut cached) = cache.lock() {
        *cached = Some(secrets);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    use super::*;

    /// Un trousseau en mémoire, qui compte les lectures.
    #[derive(Default)]
    struct Memory {
        items: RefCell<HashMap<String, String>>,
        reads: Cell<usize>,
    }

    impl Vault for Memory {
        fn read(&self, account: &str) -> Result<Option<String>, String> {
            self.reads.set(self.reads.get() + 1);
            Ok(self.items.borrow().get(account).cloned())
        }

        fn write(&self, account: &str, value: &str) -> Result<(), String> {
            self.items
                .borrow_mut()
                .insert(account.to_string(), value.to_string());
            Ok(())
        }

        fn delete(&self, account: &str) -> Result<(), String> {
            self.items.borrow_mut().remove(account);
            Ok(())
        }
    }

    #[test]
    fn old_separate_secrets_are_gathered_into_one_item() {
        let vault = Memory::default();
        vault.write(CLAUDE_KEY, "sk-ant-x").unwrap();
        vault.write(SYNC_TOKEN, "jeton").unwrap();
        let cache = Mutex::new(None);

        let secrets = load(&vault, &cache).unwrap();
        assert_eq!(
            secrets.get(CLAUDE_KEY).map(String::as_str),
            Some("sk-ant-x")
        );
        assert_eq!(secrets.get(SYNC_TOKEN).map(String::as_str), Some("jeton"));
        let items = vault.items.borrow();
        assert_eq!(items.len(), 1, "seul l'élément commun reste : {items:?}");
        assert!(items[ACCOUNT].contains("sk-ant-x"));
    }

    #[test]
    fn the_keychain_is_read_once_per_launch() {
        let vault = Memory::default();
        vault.write(ACCOUNT, r#"{"sync-token":"jeton"}"#).unwrap();
        let cache = Mutex::new(None);

        load(&vault, &cache).unwrap();
        load(&vault, &cache).unwrap();
        load(&vault, &cache).unwrap();
        assert_eq!(vault.reads.get(), 1);
    }

    #[test]
    fn secrets_are_added_and_removed_in_the_one_item() {
        let vault = Memory::default();
        let cache = Mutex::new(None);

        let mut secrets = load(&vault, &cache).unwrap();
        secrets.insert(OPENAI_KEY.into(), "sk-proj-y".into());
        save(&vault, &cache, secrets).unwrap();
        assert!(vault.items.borrow()[ACCOUNT].contains("sk-proj-y"));
        assert_eq!(
            load(&vault, &cache)
                .unwrap()
                .get(OPENAI_KEY)
                .map(String::as_str),
            Some("sk-proj-y")
        );

        let mut secrets = load(&vault, &cache).unwrap();
        secrets.remove(OPENAI_KEY);
        save(&vault, &cache, secrets).unwrap();
        assert!(
            vault.items.borrow().is_empty(),
            "plus de secret, plus d'élément"
        );
    }
}
