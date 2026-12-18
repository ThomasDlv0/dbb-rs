//! Les fichiers des sources, sur le disque du serveur : un dossier par compte, et chaque
//! fichier nommé par l'empreinte SHA-256 de son contenu.
//!
//! Un fichier ne change jamais : il est écrit à côté, puis renommé. La sauvegarde peut donc
//! le garder par un simple lien, sans le recopier.

use std::io;
use std::path::PathBuf;

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

#[derive(Clone, Debug)]
pub struct FileStore {
    dir: PathBuf,
}

impl FileStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Vérifie au démarrage qu'on peut écrire dans le dossier.
    pub async fn check(&self) -> io::Result<()> {
        tokio::fs::create_dir_all(&self.dir).await?;
        let probe = self.dir.join(".essai");
        tokio::fs::write(&probe, b"").await?;
        tokio::fs::remove_file(&probe).await
    }

    pub async fn write(&self, user_id: i64, hash: &str, bytes: &[u8]) -> io::Result<()> {
        let dir = self.user_dir(user_id);
        tokio::fs::create_dir_all(&dir).await?;
        let temporary = dir.join(format!(".{hash}.{:016x}", rand::random::<u64>()));
        let written = async {
            let mut file = tokio::fs::File::create(&temporary).await?;
            file.write_all(bytes).await?;
            file.sync_all().await?;
            tokio::fs::rename(&temporary, dir.join(hash)).await
        }
        .await;
        if written.is_err() {
            let _ = tokio::fs::remove_file(&temporary).await;
        }
        written
    }

    pub async fn read(&self, user_id: i64, hash: &str) -> io::Result<Vec<u8>> {
        tokio::fs::read(self.user_dir(user_id).join(hash)).await
    }

    /// Efface des fichiers dont plus aucune source ne se sert.
    pub async fn remove(&self, user_id: i64, hashes: &[String]) {
        for hash in hashes {
            let path = self.user_dir(user_id).join(hash);
            if let Err(err) = tokio::fs::remove_file(&path).await {
                if err.kind() != io::ErrorKind::NotFound {
                    tracing::warn!("fichier {} non effacé : {err}", path.display());
                }
            }
        }
    }

    /// Efface tous les fichiers d'un compte supprimé.
    pub async fn remove_user(&self, user_id: i64) -> io::Result<()> {
        match tokio::fs::remove_dir_all(self.user_dir(user_id)).await {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }

    fn user_dir(&self, user_id: i64) -> PathBuf {
        self.dir.join(user_id.to_string())
    }
}

/// Empreinte SHA-256 d'un contenu, en hexadécimal.
pub fn content_hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
