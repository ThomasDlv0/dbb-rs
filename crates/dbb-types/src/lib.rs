//! Types partagés par l'app de bureau, son interface (compilée en WebAssembly)
//! et, plus tard, le serveur de synchronisation.
//!
//! Cette crate ne dépend que de `serde` pour pouvoir être compilée partout.

use serde::{Deserialize, Serialize};

/// Marque le début d'un passage trouvé dans [`SearchHit::snippet`].
pub const HIGHLIGHT_START: char = '\u{2}';
/// Marque la fin d'un passage trouvé dans [`SearchHit::snippet`].
pub const HIGHLIGHT_END: char = '\u{3}';

/// Raccourci clavier par défaut pour ouvrir la barre de recherche.
pub const DEFAULT_SHORTCUT: &str = "Alt+Space";

/// Le type d'une fiche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// Fiche « problème → solution ».
    #[default]
    Fix,
    /// Note de cours.
    Note,
    /// Commande ou extrait de code à retrouver vite.
    Snippet,
}

impl EntryKind {
    /// Tous les types, dans l'ordre d'affichage.
    pub const ALL: [EntryKind; 3] = [EntryKind::Fix, EntryKind::Note, EntryKind::Snippet];

    /// Identifiant stable, utilisé en base et dans les échanges.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Fix => "fix",
            EntryKind::Note => "note",
            EntryKind::Snippet => "snippet",
        }
    }

    /// Inverse de [`EntryKind::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// Nom complet, affiché dans l'éditeur.
    pub fn label(self) -> &'static str {
        match self {
            EntryKind::Fix => "Problème → solution",
            EntryKind::Note => "Note de cours",
            EntryKind::Snippet => "Commande",
        }
    }

    /// Nom court, affiché dans les résultats de recherche.
    pub fn short_label(self) -> &'static str {
        match self {
            EntryKind::Fix => "Solution",
            EntryKind::Note => "Cours",
            EntryKind::Snippet => "Cmd",
        }
    }

    /// Modèle de contenu proposé pour une nouvelle fiche.
    pub fn template(self) -> &'static str {
        match self {
            EntryKind::Fix => "## Problème\n\n\n## Cause\n\n\n## Solution\n\n```bash\n\n```\n",
            EntryKind::Note => "## Résumé\n\n\n## Points clés\n\n- \n",
            EntryKind::Snippet => "```bash\n\n```\n\n## À quoi ça sert\n\n",
        }
    }
}

/// Une fiche enregistrée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub kind: EntryKind,
    pub title: String,
    /// Contenu en Markdown.
    pub body: String,
    pub tags: Vec<String>,
    /// Date de création, en millisecondes depuis le 1er janvier 1970 (UTC).
    pub created_at: i64,
    /// Date de dernière modification, en millisecondes depuis le 1er janvier 1970 (UTC).
    pub updated_at: i64,
}

/// Ce que l'interface envoie pour créer une fiche (`id` absent) ou la modifier.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EntryInput {
    pub id: Option<String>,
    pub kind: EntryKind,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
}

/// Un résultat de recherche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: String,
    pub kind: EntryKind,
    pub title: String,
    pub tags: Vec<String>,
    /// Extrait du contenu, sur une ligne. Les passages trouvés sont entourés de
    /// [`HIGHLIGHT_START`] et [`HIGHLIGHT_END`].
    pub snippet: String,
    pub updated_at: i64,
}

/// Les réglages de l'app, tels qu'affichés dans la fenêtre Réglages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub shortcut: String,
    pub autostart: bool,
    /// Dossier où l'app range sa base de données.
    pub data_dir: String,
    pub version: String,
}

/// Normalise des tags : minuscules, sans `#`, espaces remplacés par `-`, sans doublons.
pub fn normalize_tags<I, S>(tags: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut normalized: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.as_ref().trim().trim_start_matches('#');
        let tag = tag
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase();
        if !tag.is_empty() && !normalized.contains(&tag) {
            normalized.push(tag);
        }
    }
    normalized
}

/// Découpe une saisie comme `docker, nginx #linux` en tags normalisés.
pub fn parse_tags(input: &str) -> Vec<String> {
    normalize_tags(input.split(|c: char| c == ',' || c == ';' || c == '#' || c.is_whitespace()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tags_splits_and_normalizes() {
        assert_eq!(
            parse_tags("Docker, nginx #Linux  docker;réseau"),
            vec!["docker", "nginx", "linux", "réseau"]
        );
        assert!(parse_tags("  , # ;").is_empty());
    }

    #[test]
    fn normalize_tags_joins_words() {
        assert_eq!(
            normalize_tags(["Base de  Données", "#rust"]),
            vec!["base-de-données", "rust"]
        );
    }

    #[test]
    fn kind_roundtrip() {
        for kind in EntryKind::ALL {
            assert_eq!(EntryKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(EntryKind::parse("autre"), None);
    }
}
