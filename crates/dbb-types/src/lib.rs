//! Types partagés par l'app de bureau, son interface (compilée en WebAssembly)
//! et, plus tard, le serveur de synchronisation.
//!
//! Cette crate ne dépend que de `serde` pour pouvoir être compilée partout.

use serde::{Deserialize, Serialize};

mod dates;
mod excerpt;
mod lang;
mod letters;
mod merge;
mod voice;

pub use dates::{calendar, iso_date, parse_date};
pub use excerpt::{excerpt, mark_words};
pub use lang::{filled, lang, set_lang, translated, with_lang, Lang, Text};
pub use letters::{plain as without_special_letters, spellings};
pub use merge::{common_lines, merge, merge_entries, Merged};
pub use voice::{
    MicrophonePage, VoiceEnded, VoiceModel, VoiceProblem, VoiceStatus, VoiceUpdate,
    VOICE_MODEL_SIZE,
};

/// Marque le début d'un passage trouvé dans [`SearchHit::snippet`].
pub const HIGHLIGHT_START: char = '\u{2}';
/// Marque la fin d'un passage trouvé dans [`SearchHit::snippet`].
pub const HIGHLIGHT_END: char = '\u{3}';

/// Raccourci clavier par défaut pour ouvrir la barre de recherche.
pub const DEFAULT_SHORTCUT: &str = "Alt+Space";

/// Raccourcis proposés dans le menu et les réglages. Ils utilisent la barre d'espace, au
/// même endroit sur tous les claviers (AZERTY, QWERTY…), et évitent ceux réservés par les
/// systèmes (⌘ Espace : Spotlight, ⌃ Espace : changement de langue du clavier sur Mac).
pub const SHORTCUT_PRESETS: [&str; 3] = [
    DEFAULT_SHORTCUT,
    "Alt+Shift+Space",
    "Shift+CommandOrControl+Space",
];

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
            EntryKind::Fix => t!("Problème → solution", "Problem → fix"),
            EntryKind::Note => t!("Note de cours", "Course note"),
            EntryKind::Snippet => t!("Commande", "Command"),
        }
    }

    /// Nom court, affiché dans les résultats de recherche.
    pub fn short_label(self) -> &'static str {
        match self {
            EntryKind::Fix => t!("Solution", "Fix"),
            EntryKind::Note => t!("Cours", "Course"),
            EntryKind::Snippet => t!("Cmd", "Cmd"),
        }
    }

    /// Modèle de contenu proposé pour une nouvelle fiche.
    pub fn template(self) -> &'static str {
        match self {
            EntryKind::Fix => t!(
                "## Problème\n\n\n## Cause\n\n\n## Solution\n\n```bash\n\n```\n",
                "## Problem\n\n\n## Cause\n\n\n## Fix\n\n```bash\n\n```\n"
            ),
            EntryKind::Note => t!(
                "## Résumé\n\n\n## Points clés\n\n- \n",
                "## Summary\n\n\n## Key points\n\n- \n"
            ),
            EntryKind::Snippet => t!(
                "```bash\n\n```\n\n## À quoi ça sert\n\n",
                "```bash\n\n```\n\n## What it does\n\n"
            ),
        }
    }
}

/// Longueur maximale du nom d'un type de fiche, en caractères.
pub const KIND_LABEL_MAX: usize = 32;
/// Longueur maximale du nom court d'un type, affiché dans les résultats de recherche.
pub const KIND_SHORT_LABEL_MAX: usize = 16;
/// Longueur maximale du modèle d'un type, en caractères.
pub const KIND_TEMPLATE_MAX: usize = 20_000;

/// Ce que la personne a changé dans un type de fiche. `None` : la valeur d'origine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// Couleur de son nom dans la recherche (`#rrggbb`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl KindCustom {
    /// Rien n'a été changé dans ce type.
    pub fn is_empty(&self) -> bool {
        self.label.is_none()
            && self.short_label.is_none()
            && self.template.is_none()
            && self.color.is_none()
    }
}

/// Les noms, les couleurs, les modèles et l'ordre des trois types de fiche, que chacun adapte
/// dans les réglages.
/// Seul ce qui a été changé est gardé : le reste suit les valeurs d'origine.
///
/// Les fiches gardent l'identifiant de leur type (`fix`, `note`, `snippet`) : renommer un
/// type ne change rien en base, ni sur le serveur de synchronisation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kinds {
    #[serde(default, skip_serializing_if = "KindCustom::is_empty")]
    pub fix: KindCustom,
    #[serde(default, skip_serializing_if = "KindCustom::is_empty")]
    pub note: KindCustom,
    #[serde(default, skip_serializing_if = "KindCustom::is_empty")]
    pub snippet: KindCustom,
    /// L'ordre choisi (voir [`Kinds::ordered`]). Vide : celui d'origine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    order: Vec<EntryKind>,
}

impl Kinds {
    /// Ce qui a été changé dans un type.
    pub fn custom(&self, kind: EntryKind) -> &KindCustom {
        match kind {
            EntryKind::Fix => &self.fix,
            EntryKind::Note => &self.note,
            EntryKind::Snippet => &self.snippet,
        }
    }

    fn custom_mut(&mut self, kind: EntryKind) -> &mut KindCustom {
        match kind {
            EntryKind::Fix => &mut self.fix,
            EntryKind::Note => &mut self.note,
            EntryKind::Snippet => &mut self.snippet,
        }
    }

    /// Nom complet, affiché dans l'éditeur.
    pub fn label(&self, kind: EntryKind) -> &str {
        self.custom(kind).label.as_deref().unwrap_or(kind.label())
    }

    /// Nom court, affiché dans les résultats de recherche. Tant qu'on n'en choisit pas, un
    /// type renommé y montre son nouveau nom.
    pub fn short_label(&self, kind: EntryKind) -> &str {
        let custom = self.custom(kind);
        custom
            .short_label
            .as_deref()
            .unwrap_or_else(|| self.default_short_label(kind))
    }

    /// Le nom court affiché quand on n'en choisit pas.
    pub fn default_short_label(&self, kind: EntryKind) -> &str {
        self.custom(kind)
            .label
            .as_deref()
            .unwrap_or(kind.short_label())
    }

    /// Modèle de contenu proposé pour une nouvelle fiche.
    pub fn template(&self, kind: EntryKind) -> &str {
        self.custom(kind)
            .template
            .as_deref()
            .unwrap_or(kind.template())
    }

    /// Couleur choisie pour le nom du type dans la recherche (`#rrggbb`). `None` : celle
    /// d'origine, qui suit le thème clair ou sombre.
    pub fn color(&self, kind: EntryKind) -> Option<&str> {
        self.custom(kind).color.as_deref()
    }

    /// Les types dans l'ordre choisi.
    pub fn ordered(&self) -> Vec<EntryKind> {
        if self.order.is_empty() {
            EntryKind::ALL.to_vec()
        } else {
            self.order.clone()
        }
    }

    /// Le premier type : celui d'une nouvelle fiche.
    pub fn first(&self) -> EntryKind {
        self.order.first().copied().unwrap_or_default()
    }

    /// Change l'ordre des types. Ceux qui manquent suivent, dans l'ordre d'origine.
    pub fn set_order(&mut self, order: &[EntryKind]) {
        let mut all = Vec::new();
        for kind in order.iter().copied().chain(EntryKind::ALL) {
            if !all.contains(&kind) {
                all.push(kind);
            }
        }
        self.order = if all == EntryKind::ALL {
            Vec::new()
        } else {
            all
        };
    }

    /// Aucun type n'a été changé.
    pub fn is_default(&self) -> bool {
        self.order.is_empty()
            && EntryKind::ALL
                .into_iter()
                .all(|kind| self.custom(kind).is_empty())
    }

    /// Enregistre ce qui a été saisi pour un type, nettoyé. Un nom vide reprend celui
    /// d'origine ; un nom court vide suit le nom ; ce qui est identique à l'origine n'est
    /// pas gardé, pour suivre les valeurs d'origine si elles changent un jour. La couleur
    /// ne change pas.
    pub fn set(&mut self, kind: EntryKind, label: &str, short_label: &str, template: &str) {
        let label = one_line(label, KIND_LABEL_MAX);
        let label = (!label.is_empty() && label != kind.label()).then_some(label);
        let short_label = one_line(short_label, KIND_SHORT_LABEL_MAX);
        let default_short_label = label.as_deref().unwrap_or(kind.short_label());
        let short_label =
            (!short_label.is_empty() && short_label != default_short_label).then_some(short_label);
        let template = template_text(template);
        let template = (template != kind.template()).then_some(template);
        let custom = self.custom_mut(kind);
        custom.label = label;
        custom.short_label = short_label;
        custom.template = template;
    }

    /// Change la couleur du nom. `None`, ou autre chose qu'un `#rrggbb` : celle d'origine.
    pub fn set_color(&mut self, kind: EntryKind, color: Option<&str>) {
        self.custom_mut(kind).color = color.and_then(hex_color);
    }

    /// Remet un type comme à l'origine.
    pub fn reset(&mut self, kind: EntryKind) {
        *self.custom_mut(kind) = KindCustom::default();
    }

    /// Les mêmes réglages, nettoyés comme à la saisie : utile pour relire ceux qui ont été
    /// enregistrés (valeurs trop longues ou retouchées à la main).
    pub fn cleaned(&self) -> Kinds {
        let mut cleaned = Kinds::default();
        for kind in EntryKind::ALL {
            cleaned.set(
                kind,
                self.label(kind),
                self.custom(kind).short_label.as_deref().unwrap_or_default(),
                self.template(kind),
            );
            cleaned.set_color(kind, self.color(kind));
        }
        cleaned.set_order(&self.order);
        cleaned
    }
}

/// Un nom sur une ligne : espaces superflus retirés, longueur limitée.
fn one_line(text: &str, max: usize) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// Un modèle : fins de ligne unifiées, longueur limitée.
fn template_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .take(KIND_TEMPLATE_MAX)
        .collect()
}

/// Une couleur `#rrggbb`, en minuscules. Tout le reste est refusé : elle finit dans le
/// style de la page.
fn hex_color(text: &str) -> Option<String> {
    let digits = text.trim().strip_prefix('#')?;
    (digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| format!("#{}", digits.to_ascii_lowercase()))
}

/// Luminance relative d'une couleur `#rrggbb`, de 0 (noir) à 1 (blanc), selon WCAG.
fn luminance(color: &str) -> f64 {
    let channel = |start: usize| {
        let value = color
            .get(start..start + 2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            .unwrap_or_default();
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

/// La couleur du texte posé sur un fond `#rrggbb` : noir ou blanc, ce qui se lit le mieux.
/// Le contraste dépasse ainsi toujours 4,5:1 (WCAG AA).
pub fn text_on(background: &str) -> &'static str {
    // À cette luminance, le noir et le blanc contrastent autant.
    if luminance(background) > 0.179 {
        "#000000"
    } else {
        "#ffffff"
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
    /// La fiche a une étoile.
    pub favorite: bool,
    /// Elle ne contient pas exactement ce qui est cherché, mais s'en approche.
    #[serde(default)]
    pub close: bool,
}

/// Ce que devient une fiche qu'on enregistre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedEntry {
    Saved(Entry),
    /// Rien n'est enregistré : elle a changé depuis qu'on l'a ouverte, sur un autre ordinateur par
    /// exemple. La voici telle qu'elle est devenue.
    Changed(Entry),
}

/// Un texte pas encore enregistré, gardé de côté au cas où DBB s'arrêterait d'un coup.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Draft {
    pub entry: EntryInput,
    /// La version enregistrée dont on est parti. Rien pour une nouvelle fiche.
    pub base: Option<Entry>,
}

/// Ce qu'on s'apprêtait à faire alors qu'une fiche n'était pas enregistrée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leaving {
    /// Fermer sa fenêtre.
    Close,
    /// Quitter DBB.
    Quit,
    /// Installer une mise à jour, qui relance DBB.
    Update,
}

/// Combien de jours une fiche supprimée reste dans la corbeille.
pub const TRASH_DAYS: i64 = 30;

/// Ce qu'a donné un import, en nombre de fiches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ImportReport {
    /// Ajoutées, sorties de la corbeille, mises à jour ou complétées.
    pub imported: usize,
    /// Déjà là, telles quelles ou dans une version plus récente.
    pub kept: usize,
    /// Illisibles : un fichier abîmé, ou beaucoup trop long.
    pub unreadable: usize,
}

/// Une fiche de la corbeille.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashedEntry {
    pub id: String,
    pub kind: EntryKind,
    pub title: String,
    /// Extrait du contenu, sur une ligne.
    pub snippet: String,
    /// Date de suppression, en millisecondes depuis le 1er janvier 1970 (UTC).
    pub deleted_at: i64,
}

/// Les réglages de l'app, tels qu'affichés dans la fenêtre Réglages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub shortcut: String,
    pub autostart: bool,
    /// Dossier où l'app range sa base de données.
    pub data_dir: String,
    pub version: String,
    /// Nombre de fiches enregistrées.
    pub entry_count: i64,
    /// Nom de la touche du raccourci tel qu'il est écrit sur le clavier de l'utilisateur
    /// (sur un clavier AZERTY, la touche notée `KeyZ` porte un « W »).
    pub shortcut_label: Option<String>,
    /// Réglages de l'assistant IA (Claude ou ChatGPT).
    pub ai: AiSettings,
    /// Fenêtres en verre sur Mac, transparentes sous Windows et Linux.
    #[serde(default)]
    pub glass: bool,
    /// Le système a le vrai Liquid Glass (macOS 26 et plus) : la barre de recherche est
    /// alors posée sur de vraies pièces de verre, réglables.
    #[serde(default)]
    pub glass_native: bool,
    /// Le verre des fenêtres : dépoli (avec du flou, sous Windows) ou transparent.
    #[serde(default)]
    pub glass_style: GlassStyle,
    /// Teinte posée sur ce verre, de 0 (verre nu) à 100 (le plus couvrant). Sous Windows et
    /// Linux, l'opacité du fond des fenêtres.
    #[serde(default = "default_glass_tint")]
    pub glass_tint: u8,
    /// Noms et modèles des types de fiche, tels que la personne les a choisis.
    #[serde(default)]
    pub kinds: Kinds,
    /// La langue choisie. `None` : celle du système.
    #[serde(default)]
    pub language: Option<Lang>,
    /// Celle du système, que donne le choix « Automatique ».
    #[serde(default)]
    pub system_language: Lang,
}

/// Teinte du verre par défaut : assez pour que le texte reste lisible sur un fond clair.
pub const DEFAULT_GLASS_TINT: u8 = 20;
/// Opacité par défaut des fenêtres transparentes de Windows et de Linux, où rien d'autre que
/// cette teinte ne rend le texte lisible.
pub const DEFAULT_WINDOW_TINT: u8 = 70;

fn default_glass_tint() -> u8 {
    DEFAULT_GLASS_TINT
}

/// Comment une commande de fiche est arrivée dans le terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalOpened {
    /// Écrite dans le terminal : il reste à appuyer sur Entrée.
    Typed,
    /// Le terminal est ouvert et la commande copiée : il reste à la coller.
    Copied,
}

/// Les deux verres de macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassStyle {
    /// Dépoli, comme Spotlight : le texte reste lisible sur n'importe quel fond.
    #[default]
    Regular,
    /// Transparent : on voit nettement ce qu'il y a derrière.
    Clear,
}

impl GlassStyle {
    pub const ALL: [GlassStyle; 2] = [GlassStyle::Regular, GlassStyle::Clear];

    /// Nom affiché dans les réglages.
    pub fn label(self) -> &'static str {
        match self {
            GlassStyle::Regular => t!("Dépoli", "Frosted"),
            GlassStyle::Clear => t!("Transparent", "Clear"),
        }
    }

    /// Valeur enregistrée dans les réglages et passée aux fenêtres.
    pub fn as_str(self) -> &'static str {
        match self {
            GlassStyle::Regular => "regular",
            GlassStyle::Clear => "clear",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.as_str() == value)
    }
}

/// Envoyé à chaque fenêtre quand l'effet verre change dans les réglages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlassState {
    /// L'effet est activé.
    pub enabled: bool,
    /// La barre de recherche est posée sur le vrai verre de macOS.
    pub native: bool,
    pub style: GlassStyle,
    /// Sous Windows et Linux, l'opacité du fond, que la page peint elle-même (0 à 100).
    pub tint: u8,
}

/// Une pièce de verre posée sous la page : rectangle aux coins arrondis, en points depuis
/// le coin haut gauche de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GlassShape {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
    /// Comment la pièce suit la fenêtre quand on la redimensionne, en attendant que la page
    /// envoie sa nouvelle forme.
    #[serde(default)]
    pub anchor: GlassAnchor,
}

/// Où une pièce de verre est accrochée dans sa fenêtre (attribut `data-glass` de la page).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlassAnchor {
    /// En haut à gauche, taille fixe.
    #[default]
    TopLeft,
    /// En haut, s'étire avec la largeur de la fenêtre (une capsule).
    TopStretch,
    /// S'étire avec la fenêtre dans les deux sens (un panneau).
    Fill,
}

impl GlassAnchor {
    /// Valeur de l'attribut `data-glass` (vide : en haut à gauche).
    pub fn parse(value: &str) -> Self {
        match value {
            "top-stretch" => GlassAnchor::TopStretch,
            "fill" => GlassAnchor::Fill,
            _ => GlassAnchor::TopLeft,
        }
    }
}

// ---------------------------------------------------------------------------------------
// Sources : les fichiers joints à une fiche (PDF, images, documents…)
// ---------------------------------------------------------------------------------------

/// Taille maximale d'un fichier ajouté à une fiche.
pub const SOURCE_MAX_BYTES: u64 = 200 * 1024 * 1024;
/// Au-delà, le fichier reste sur l'ordinateur où il a été ajouté : les autres ne reçoivent
/// que son nom. Sous les 32 Mo par requête acceptés par nginx.
pub const SOURCE_SYNC_MAX_BYTES: u64 = 30 * 1024 * 1024;
/// Nombre maximal de sources par fiche.
pub const SOURCES_PER_ENTRY: usize = 50;

/// Une source d'une fiche, telle que l'interface l'affiche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    /// Nom du fichier, avec son extension.
    pub name: String,
    pub size: u64,
    /// Le fichier est sur cet ordinateur. Sinon, il arrive avec la synchronisation, ou il
    /// est resté sur l'ordinateur où il a été ajouté (trop gros).
    pub here: bool,
}

/// Le texte d'une source, pour son aperçu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceText {
    pub text: String,
    /// Le texte est du Markdown (document Word, présentation, fichier `.md`).
    pub markdown: bool,
}

/// Ce que DBB sait montrer d'une source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    Image,
    Pdf,
    /// Document dont DBB extrait le texte : Word et PowerPoint.
    Document,
    Text,
    /// Pas d'aperçu : le fichier s'ouvre avec son app.
    Other,
}

impl SourceKind {
    pub fn of(name: &str) -> Self {
        match extension(name).as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "avif" | "heic" | "heif" | "svg"
            | "ico" | "tif" | "tiff" => SourceKind::Image,
            "pdf" => SourceKind::Pdf,
            "docx" | "pptx" => SourceKind::Document,
            extension if TEXT_EXTENSIONS.contains(&extension) => SourceKind::Text,
            _ => SourceKind::Other,
        }
    }
}

/// L'extension d'un nom de fichier, en minuscules et sans le point ; vide s'il n'y en a pas.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default()
}

/// Un fichier qui lance un programme ou change le système quand on l'ouvre. DBB le montre
/// dans son dossier au lieu de l'ouvrir : il a pu arriver d'un autre ordinateur.
pub fn launches_code(name: &str) -> bool {
    const LAUNCHABLE: [&str; 80] = [
        "app",
        "appimage",
        "appinstaller",
        "applescript",
        "application",
        "appref-ms",
        "appx",
        "appxbundle",
        "bash",
        "bat",
        "chm",
        "cmd",
        "com",
        "command",
        "cpl",
        "csh",
        "deb",
        "desktop",
        "diagcab",
        "dmg",
        "exe",
        "fileloc",
        "fish",
        "flatpakref",
        "flatpakrepo",
        "gadget",
        "hta",
        "img",
        "inetloc",
        "inf",
        "iso",
        "jar",
        "jnlp",
        "js",
        "jse",
        "ksh",
        "library-ms",
        "lnk",
        "mobileconfig",
        "mpkg",
        "msc",
        "msi",
        "msix",
        "msixbundle",
        "msp",
        "mst",
        "osax",
        "pif",
        "pkg",
        "prefpane",
        "ps1",
        "psm1",
        "py",
        "rdp",
        "reg",
        "rpm",
        "run",
        "saver",
        "scf",
        "scpt",
        "scptd",
        "scr",
        "search-ms",
        "settingcontent-ms",
        "sh",
        "snap",
        "terminal",
        "tool",
        "url",
        "vbe",
        "vbs",
        "vhd",
        "vhdx",
        "webloc",
        "workflow",
        "ws",
        "wsf",
        "wsh",
        "xll",
        "zsh",
    ];
    let extension = extension(name);
    LAUNCHABLE.contains(&extension.as_str())
}

/// Une source telle qu'elle est enregistrée et voyage entre un ordinateur et le serveur ; le
/// contenu du fichier voyage à part, désigné par son empreinte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSource {
    pub id: String,
    pub entry_id: String,
    pub name: String,
    pub size: u64,
    /// Empreinte SHA-256 du contenu, en hexadécimal.
    pub hash: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

impl SyncSource {
    /// Ce qui cloche dans une source reçue du réseau ; `None` si elle est valable. Son
    /// identifiant et son empreinte servent de noms de fichiers : rien d'autre que des
    /// lettres, des chiffres et des tirets.
    pub fn problem(&self) -> Option<&'static str> {
        if !is_id(&self.id) || !is_id(&self.entry_id) {
            return Some(t!(
                "Source invalide : identifiant inattendu.",
                "Invalid source: unexpected identifier."
            ));
        }
        if !is_content_hash(&self.hash) {
            return Some(t!(
                "Source invalide : empreinte inattendue.",
                "Invalid source: unexpected fingerprint."
            ));
        }
        if self.name.trim().is_empty()
            || self.name.chars().count() > 255
            || self.name.chars().any(char::is_control)
        {
            return Some(t!(
                "Source invalide : nom de fichier inattendu.",
                "Invalid source: unexpected file name."
            ));
        }
        if self.size > SOURCE_MAX_BYTES || self.created_at < 0 || self.updated_at < 0 {
            return Some(t!(
                "Source invalide : taille ou date inattendue.",
                "Invalid source: unexpected size or date."
            ));
        }
        None
    }
}

/// Un identifiant de fiche ou de source : des lettres, des chiffres et des tirets ?
pub fn is_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
}

/// Une empreinte SHA-256 en hexadécimal minuscule ?
pub fn is_content_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .chars()
            .all(|letter| letter.is_ascii_digit() || ('a'..='f').contains(&letter))
}

/// Un échange de sources : celles modifiées sur cet ordinateur, et la dernière révision
/// déjà reçue (`POST /api/v1/sources`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SourcesRequest {
    pub since: i64,
    pub changes: Vec<SyncSource>,
}

/// La réponse du serveur : les sources modifiées depuis `since`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SourcesResponse {
    pub sources: Vec<SyncSource>,
    pub cursor: i64,
    pub has_more: bool,
    /// Empreintes des fichiers que le serveur attend encore.
    pub missing: Vec<String>,
}

// ---------------------------------------------------------------------------------------
// Synchronisation avec le serveur DBB
// ---------------------------------------------------------------------------------------

/// Version du protocole de synchronisation, vérifiée à la connexion.
pub const SYNC_API_VERSION: u32 = 1;
/// Nombre maximal de fiches envoyées ou reçues par échange.
pub const SYNC_BATCH: usize = 200;

/// Une fiche telle qu'elle voyage entre un ordinateur et le serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEntry {
    pub id: String,
    pub kind: EntryKind,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub created_at: i64,
    /// Date de la dernière modification : le serveur garde la plus récente.
    pub updated_at: i64,
    /// Date de suppression : la fiche est alors supprimée sur tous les ordinateurs. Effacée de la
    /// corbeille, elle n'a plus ni titre ni contenu.
    pub deleted_at: Option<i64>,
}

/// Ce que le serveur accepte d'une fiche, en caractères. L'app le vérifie en enregistrant : une
/// fiche refusée resterait sur cet ordinateur.
pub const TITLE_MAX_CHARS: usize = 500;
pub const BODY_MAX_CHARS: usize = 1_000_000;
pub const TAG_MAX_CHARS: usize = 64;
/// Nombre maximal de tags par fiche.
pub const TAGS_MAX: usize = 50;

/// Pourquoi le serveur refuserait cette fiche ; `None` s'il l'accepte.
pub fn entry_problem(title: &str, body: &str, tags: &[String]) -> Option<&'static str> {
    // Compter les lettres d'une longue fiche prend du temps, pas ses octets.
    let exceeds = |text: &str, most: usize| text.len() > most && text.chars().count() > most;
    if exceeds(title, TITLE_MAX_CHARS) {
        return Some(t!(
            "Ce titre est trop long : 500 caractères au plus.",
            "This title is too long: 500 characters at most."
        ));
    }
    if exceeds(body, BODY_MAX_CHARS) {
        return Some(t!(
            "Ce texte est trop long : 1 million de caractères au plus. Joins-le plutôt en fichier.",
            "This text is too long: 1 million characters at most. Attach it as a file instead."
        ));
    }
    if tags.iter().any(|tag| exceeds(tag, TAG_MAX_CHARS)) {
        return Some(t!(
            "Un des tags est trop long : 64 caractères au plus.",
            "One of the tags is too long: 64 characters at most."
        ));
    }
    if tags.len() > TAGS_MAX {
        return Some(t!(
            "Il y a trop de tags : 50 au plus.",
            "There are too many tags: 50 at most."
        ));
    }
    None
}

/// Le début d'un texte, de `most` caractères au plus.
pub fn cut(text: &str, most: usize) -> &str {
    text.char_indices()
        .nth(most)
        .map_or(text, |(end, _)| &text[..end])
}

impl SyncEntry {
    /// Pourquoi le serveur refuserait cette fiche ; `None` s'il l'accepte.
    pub fn problem(&self) -> Option<&'static str> {
        entry_problem(&self.title, &self.body, &self.tags)
    }

    /// La même fiche, ramenée à ce que le serveur accepte.
    pub fn shortened(mut self) -> Self {
        self.title = cut(&self.title, TITLE_MAX_CHARS).to_string();
        self.body = cut(&self.body, BODY_MAX_CHARS).to_string();
        self.tags.retain(|tag| tag.chars().count() <= TAG_MAX_CHARS);
        self.tags.truncate(TAGS_MAX);
        self
    }
}

/// Un échange de synchronisation : les fiches modifiées sur cet ordinateur, et la
/// dernière révision déjà reçue du serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SyncRequest {
    pub since: i64,
    pub changes: Vec<SyncEntry>,
}

/// La réponse du serveur : les fiches modifiées depuis `since` (ailleurs ou ici).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SyncResponse {
    pub entries: Vec<SyncEntry>,
    /// À renvoyer comme `since` au prochain échange.
    pub cursor: i64,
    /// Il reste des fiches à recevoir : refaire un échange tout de suite.
    pub has_more: bool,
}

/// L'étoile d'une fiche favorite. Elle voyage à part de la fiche : la mettre ne change ni le
/// contenu de la fiche, ni sa date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncFavorite {
    pub entry_id: String,
    /// Faux si l'étoile a été retirée : les autres ordinateurs doivent l'apprendre.
    pub favorite: bool,
    /// Date du dernier changement : en cas de conflit, le plus récent gagne.
    pub updated_at: i64,
}

impl SyncFavorite {
    /// Une étoile reçue du réseau est-elle valable ?
    pub fn is_valid(&self) -> bool {
        is_id(&self.entry_id) && self.updated_at >= 0
    }
}

/// Un échange de favoris : les étoiles changées sur cet ordinateur, et la dernière révision
/// déjà reçue (`POST /api/v1/favorites`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FavoritesRequest {
    pub since: i64,
    pub changes: Vec<SyncFavorite>,
}

/// La réponse du serveur : les étoiles changées depuis `since`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FavoritesResponse {
    pub favorites: Vec<SyncFavorite>,
    pub cursor: i64,
    pub has_more: bool,
}

/// Connexion d'un ordinateur à un compte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    /// Nom de l'ordinateur, pour reconnaître ses connexions.
    pub device: String,
}

/// Jeton de connexion de cet ordinateur, à garder dans le trousseau du système.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginResponse {
    pub token: String,
    pub username: String,
}

/// Ce que le serveur dit de lui-même (`GET /api/v1/info`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    /// Toujours `dbb` : permet de vérifier qu'on parle bien à un serveur DBB.
    pub name: String,
    pub version: String,
    pub api: u32,
}

/// Erreur renvoyée par le serveur, avec un message lisible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
}

/// Où en est la synchronisation de cet ordinateur, pour les Réglages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SyncStatus {
    /// Adresse du serveur, par exemple `https://dbb.exemple.fr`.
    pub server: Option<String>,
    /// Compte connecté ; aucun si cet ordinateur n'est pas connecté.
    pub username: Option<String>,
    /// Vrai pendant un échange avec le serveur.
    pub syncing: bool,
    /// Date de la dernière synchronisation réussie, en millisecondes depuis 1970.
    pub last_sync: Option<i64>,
    /// Fiches modifiées ici et pas encore envoyées.
    pub pending: i64,
    /// Dernière erreur, à afficher telle quelle.
    pub error: Option<String>,
    /// Le serveur est trop ancien pour garder les sources des fiches.
    #[serde(default)]
    pub sources_unsupported: bool,
    /// Le serveur est trop ancien pour garder les favoris.
    #[serde(default)]
    pub favorites_unsupported: bool,
}

/// Où en sont les mises à jour de l'app (publiées sur GitHub Releases).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UpdateStatus {
    /// Version installée.
    pub current: String,
    /// Version plus récente disponible, s'il y en a une.
    pub available: Option<String>,
    /// Notes de la nouvelle version.
    pub notes: Option<String>,
    /// Vrai pendant une vérification.
    pub checking: bool,
    /// Vrai pendant le téléchargement et l'installation.
    pub installing: bool,
    /// Dernière erreur, à afficher telle quelle.
    pub error: Option<String>,
    /// Date de la dernière vérification réussie, en millisecondes depuis 1970.
    pub checked_at: Option<i64>,
}

/// Une app d'IA à qui ouvrir les fiches (voir la bibliothèque `dbb-mcp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiApp {
    Claude,
    ChatGpt,
    LmStudio,
    VsCode,
    /// N'importe quelle autre, à régler soi-même.
    Other,
}

impl AiApp {
    pub const ALL: [AiApp; 5] = [
        AiApp::Claude,
        AiApp::ChatGpt,
        AiApp::LmStudio,
        AiApp::VsCode,
        AiApp::Other,
    ];

    /// Ce qui est écrit sur son bouton.
    pub fn label(self) -> &'static str {
        match self {
            AiApp::Claude => "Claude",
            AiApp::ChatGpt => "ChatGPT",
            AiApp::LmStudio => "LM Studio",
            AiApp::VsCode => "VS Code",
            AiApp::Other => t!("Copier pour une autre app", "Copy for another app"),
        }
    }
}

/// Fournisseur de l'assistant IA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    /// Claude, d'Anthropic.
    #[default]
    Claude,
    /// ChatGPT (modèles GPT), d'OpenAI.
    Openai,
    /// Gemini, de Google.
    Gemini,
    /// Les modèles de Mistral AI.
    Mistral,
    /// Les modèles de DeepSeek.
    Deepseek,
    /// Kimi, de Moonshot AI.
    Kimi,
    /// Des modèles qui tournent sur l'ordinateur, avec Ollama.
    Ollama,
}

/// L'adresse habituelle d'Ollama sur l'ordinateur.
pub const OLLAMA_URL: &str = "http://127.0.0.1:11434";

impl AiProvider {
    pub const ALL: [AiProvider; 7] = [
        AiProvider::Claude,
        AiProvider::Openai,
        AiProvider::Gemini,
        AiProvider::Mistral,
        AiProvider::Deepseek,
        AiProvider::Kimi,
        AiProvider::Ollama,
    ];

    /// Identifiant stable, utilisé dans les réglages.
    pub fn as_str(self) -> &'static str {
        match self {
            AiProvider::Claude => "claude",
            AiProvider::Openai => "openai",
            AiProvider::Gemini => "gemini",
            AiProvider::Mistral => "mistral",
            AiProvider::Deepseek => "deepseek",
            AiProvider::Kimi => "kimi",
            AiProvider::Ollama => "ollama",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == value)
    }

    /// Nom affiché.
    pub fn label(self) -> &'static str {
        match self {
            AiProvider::Claude => "Claude",
            AiProvider::Openai => "ChatGPT",
            AiProvider::Gemini => "Gemini",
            AiProvider::Mistral => "Mistral",
            AiProvider::Deepseek => "DeepSeek",
            AiProvider::Kimi => "Kimi",
            AiProvider::Ollama => "Ollama",
        }
    }

    /// Entreprise qui reçoit le texte envoyé.
    pub fn company(self) -> &'static str {
        match self {
            AiProvider::Claude => "Anthropic",
            AiProvider::Openai => "OpenAI",
            AiProvider::Gemini => "Google",
            AiProvider::Mistral => "Mistral AI",
            AiProvider::Deepseek => "DeepSeek",
            AiProvider::Kimi => "Moonshot AI",
            AiProvider::Ollama => "Ollama",
        }
    }

    /// Faut-il une clé d'API ? Ollama tourne sur l'ordinateur : il n'en demande pas.
    pub fn uses_key(self) -> bool {
        self != AiProvider::Ollama
    }

    /// Début de toute clé d'API de ce fournisseur, quand elles en ont un en commun.
    pub fn key_prefix(self) -> &'static str {
        match self {
            AiProvider::Claude => "sk-ant-",
            AiProvider::Openai | AiProvider::Deepseek | AiProvider::Kimi => "sk-",
            AiProvider::Gemini | AiProvider::Mistral | AiProvider::Ollama => "",
        }
    }

    /// Page où l'on crée une clé d'API ; pour Ollama, celle où on le télécharge.
    pub fn keys_url(self) -> &'static str {
        match self {
            AiProvider::Claude => "https://platform.claude.com/settings/keys",
            AiProvider::Openai => "https://platform.openai.com/api-keys",
            AiProvider::Gemini => "https://aistudio.google.com/api-keys",
            AiProvider::Mistral => "https://console.mistral.ai/api-keys",
            AiProvider::Deepseek => "https://platform.deepseek.com/api_keys",
            AiProvider::Kimi => "https://platform.kimi.ai/console/api-keys",
            AiProvider::Ollama => "https://ollama.com/download",
        }
    }

    /// Le site de cette page, sans le chemin (`platform.openai.com`).
    pub fn keys_site(self) -> &'static str {
        self.keys_url()
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or_default()
    }

    /// Modèle utilisé tant qu'on n'en a pas choisi d'autre. Vide pour Ollama : ses modèles
    /// sont ceux que la personne a installés.
    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::Claude => "claude-opus-5-5",
            AiProvider::Openai => "gpt-6.2-sol",
            AiProvider::Gemini => "gemini-4-hydrogen",
            AiProvider::Mistral => "mistral-large-4-0",
            AiProvider::Deepseek => "deepseek-flash",
            AiProvider::Kimi => "kimi-k3.1-pro",
            AiProvider::Ollama => "",
        }
    }

    /// Le nom d'un modèle, tel qu'on l'affiche. Ceux d'Ollama gardent le leur, sans
    /// `:latest`.
    pub fn model_name(self, id: &str) -> String {
        match AiModel::known(self, id) {
            Some(model) => model.name.to_string(),
            None => id.strip_suffix(":latest").unwrap_or(id).to_string(),
        }
    }
}

/// Modèles proposés, du plus capable au plus économique, avec leur prix en dollars par
/// million de tokens (entrée, sortie) et les fichiers qu'ils lisent. DeepSeek : le prix des
/// heures pleines.
pub const AI_MODELS: [AiModel; 16] = [
    AiModel {
        provider: AiProvider::Claude,
        id: "claude-opus-5-5",
        name: "Claude Opus 5.5",
        description: Text::new("le plus capable", "the most capable"),
        input_price: 4.0,
        output_price: 20.0,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Claude,
        id: "claude-sonnet-5-5",
        name: "Claude Sonnet 5.5",
        description: Text::new("équilibré", "balanced"),
        input_price: 2.0,
        output_price: 10.0,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Claude,
        id: "claude-haiku-5-5",
        name: "Claude Haiku 5.5",
        description: Text::new(
            "le plus rapide et le moins cher",
            "the fastest and cheapest",
        ),
        input_price: 0.10,
        output_price: 0.50,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Openai,
        id: "gpt-6.3-astra",
        name: "GPT-6.3 Astra",
        description: Text::new("le plus capable", "the most capable"),
        input_price: 8.0,
        output_price: 40.0,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Openai,
        id: "gpt-6.2-sol",
        name: "GPT-6.2 Sol",
        description: Text::new("équilibré", "balanced"),
        input_price: 2.0,
        output_price: 10.0,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Openai,
        id: "gpt-6-luna",
        name: "GPT-6 Luna",
        description: Text::new(
            "le plus rapide et le moins cher",
            "the fastest and cheapest",
        ),
        input_price: 0.10,
        output_price: 0.50,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Gemini,
        id: "gemini-4-carbon",
        name: "Gemini 4 Carbon",
        description: Text::new("le plus capable", "the most capable"),
        input_price: 4.0,
        output_price: 20.0,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Gemini,
        id: "gemini-4-hydrogen",
        name: "Gemini 4 Hydrogen",
        description: Text::new("équilibré", "balanced"),
        input_price: 1.5,
        output_price: 7.5,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Gemini,
        id: "gemini-3.5-flash-lite",
        name: "Gemini 3.5 Flash-Lite",
        description: Text::new(
            "le plus rapide et le moins cher",
            "the fastest and cheapest",
        ),
        input_price: 0.30,
        output_price: 2.50,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Mistral,
        id: "mistral-large-4-0",
        name: "Mistral Large 4",
        description: Text::new("le plus capable", "the most capable"),
        input_price: 0.70,
        output_price: 2.10,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Mistral,
        id: "mistral-5-flash",
        name: "Mistral 5 Flash",
        description: Text::new(
            "tout nouveau, encore en aperçu",
            "brand new, still in preview",
        ),
        input_price: 0.21,
        output_price: 0.60,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Mistral,
        id: "mistral-small-2603",
        name: "Mistral Small 4",
        description: Text::new(
            "le plus rapide et le moins cher",
            "the fastest and cheapest",
        ),
        input_price: 0.15,
        output_price: 0.60,
        images: true,
        pdfs: true,
    },
    AiModel {
        provider: AiProvider::Deepseek,
        id: "deepseek-v4-pro",
        name: "DeepSeek V4 Pro",
        description: Text::new("le plus capable", "the most capable"),
        input_price: 1.32,
        output_price: 3.96,
        images: false,
        pdfs: false,
    },
    AiModel {
        provider: AiProvider::Deepseek,
        id: "deepseek-flash",
        name: "DeepSeek Flash",
        description: Text::new(
            "le plus rapide et le moins cher",
            "the fastest and cheapest",
        ),
        input_price: 0.30,
        output_price: 1.20,
        images: true,
        pdfs: false,
    },
    AiModel {
        provider: AiProvider::Kimi,
        id: "kimi-k3.1-pro",
        name: "Kimi K3.1 Pro",
        description: Text::new(
            "le plus récent et le plus capable",
            "the newest and most capable",
        ),
        input_price: 2.0,
        output_price: 10.0,
        images: true,
        pdfs: false,
    },
    AiModel {
        provider: AiProvider::Kimi,
        id: "kimi-k3",
        name: "Kimi K3",
        description: Text::new("la version précédente", "the previous version"),
        input_price: 3.0,
        output_price: 15.0,
        images: true,
        pdfs: false,
    },
];

/// Un modèle d'IA proposé dans les réglages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiModel {
    pub provider: AiProvider,
    pub id: &'static str,
    pub name: &'static str,
    pub description: Text,
    /// Prix en dollars par million de tokens envoyés.
    pub input_price: f64,
    /// Prix en dollars par million de tokens produits.
    pub output_price: f64,
    /// Lit les images jointes.
    pub images: bool,
    /// Lit les PDF joints.
    pub pdfs: bool,
}

impl AiModel {
    /// Les modèles d'un fournisseur, dans l'ordre d'affichage.
    pub fn of(provider: AiProvider) -> impl Iterator<Item = AiModel> {
        AI_MODELS
            .into_iter()
            .filter(move |model| model.provider == provider)
    }

    /// Un modèle proposé, par son identifiant, même daté (`gpt-6.2-sol-2026-06-01`).
    pub fn known(provider: AiProvider, id: &str) -> Option<AiModel> {
        Self::of(provider).find(|model| id == model.id || id.starts_with(&format!("{}-", model.id)))
    }

    /// Un modèle par son identifiant ; à défaut, celui par défaut du fournisseur. `None`
    /// pour Ollama : ses modèles sont ceux que la personne a installés.
    pub fn find(provider: AiProvider, id: &str) -> Option<AiModel> {
        Self::known(provider, id).or_else(|| Self::known(provider, provider.default_model()))
    }

    /// Ce que le modèle ne sait pas lire, s'il y a lieu.
    pub fn limits(&self) -> Option<&'static str> {
        match (self.images, self.pdfs) {
            (true, true) => None,
            (true, false) => Some(t!("ne lit pas les PDF", "can't read PDFs")),
            (false, true) => Some(t!("ne lit pas les images", "can't read images")),
            (false, false) => Some(t!(
                "ne lit ni les images ni les PDF",
                "can't read images or PDFs"
            )),
        }
    }

    /// Coût en dollars d'un appel.
    pub fn cost(&self, input_tokens: u64, output_tokens: u64) -> f64 {
        (input_tokens as f64 * self.input_price + output_tokens as f64 * self.output_price)
            / 1_000_000.0
    }
}

/// Réglages d'un fournisseur, tels qu'affichés dans la fenêtre Réglages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProviderSettings {
    /// Vrai si une clé d'API est enregistrée (la clé elle-même ne quitte jamais l'app native).
    pub has_key: bool,
    /// Les 4 derniers caractères de la clé, pour la reconnaître.
    pub key_hint: Option<String>,
    /// Identifiant du modèle choisi. Vide tant qu'on n'en a pas choisi dans Ollama.
    pub model: String,
}

/// Un modèle installé dans Ollama.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaModel {
    pub name: String,
    /// Son nombre de paramètres, tel qu'Ollama l'écrit (`8.0B`). Vide s'il ne le dit pas.
    pub parameters: String,
    /// Lit les images jointes.
    pub images: bool,
}

/// Réglages de l'assistant IA.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AiSettings {
    /// Fournisseur utilisé par le bouton IA de l'éditeur.
    pub provider: AiProvider,
    /// Les réglages de chaque fournisseur, dans l'ordre de [`AiProvider::ALL`].
    pub providers: [ProviderSettings; AiProvider::ALL.len()],
    /// Adresse du serveur Ollama.
    pub ollama_url: String,
}

impl AiSettings {
    pub fn get(&self, provider: AiProvider) -> &ProviderSettings {
        &self.providers[provider as usize]
    }

    pub fn get_mut(&mut self, provider: AiProvider) -> &mut ProviderSettings {
        &mut self.providers[provider as usize]
    }

    /// Un fournisseur est prêt quand il a sa clé ou, pour Ollama, un modèle choisi.
    pub fn ready(&self, provider: AiProvider) -> bool {
        let settings = self.get(provider);
        if provider.uses_key() {
            settings.has_key
        } else {
            !settings.model.is_empty()
        }
    }

    /// Ollama tourne-t-il sur cet ordinateur ? Sinon, les fiches partent sur le réseau.
    pub fn ollama_is_local(&self) -> bool {
        let address = self.ollama_url.split("://").nth(1).unwrap_or_default();
        let address = address.split('/').next().unwrap_or_default();
        let host = match address.rsplit_once(':') {
            Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
            _ => address,
        };
        matches!(host, "127.0.0.1" | "localhost" | "[::1]")
    }
}

/// Qui parle dans la conversation avec l'IA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiRole {
    User,
    Assistant,
}

/// Un message de la conversation avec l'IA, dans l'éditeur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiMessage {
    pub role: AiRole,
    pub text: String,
    /// Fichiers joints au message (images, PDF, fichiers texte). Ils restent dans la
    /// conversation : l'IA peut y revenir aux messages suivants.
    #[serde(default)]
    pub attachments: Vec<AiAttachment>,
}

/// Un fichier joint à un message pour l'IA. Il sert seulement à la conversation : il n'est
/// enregistré ni dans la fiche ni sur le serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAttachment {
    /// Nom du fichier, montré à l'IA et dans la conversation.
    pub name: String,
    /// `image/png`, `image/jpeg`, `image/gif`, `image/webp`, `application/pdf` ou
    /// `text/plain`.
    pub media_type: String,
    /// Le contenu : en base64 pour une image ou un PDF, le texte lui-même pour un fichier
    /// texte.
    pub data: String,
    /// Taille du fichier d'origine, en octets.
    pub size: u64,
}

/// Ce que l'IA sait lire dans un fichier joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Image,
    Pdf,
    Text,
}

impl AttachmentKind {
    pub fn of(media_type: &str) -> Option<Self> {
        match media_type {
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" => Some(AttachmentKind::Image),
            "application/pdf" => Some(AttachmentKind::Pdf),
            "text/plain" => Some(AttachmentKind::Text),
            _ => None,
        }
    }

    /// Taille maximale d'un fichier de ce genre. Une image passe en base64 sous les 10 Mo
    /// acceptés par Claude ; un PDF ou un texte reste raisonnable à renvoyer à chaque
    /// message.
    pub fn max_bytes(self) -> u64 {
        match self {
            AttachmentKind::Image => 7 * 1024 * 1024,
            AttachmentKind::Pdf => 25 * 1024 * 1024,
            AttachmentKind::Text => 300 * 1024,
        }
    }
}

impl AiAttachment {
    pub fn kind(&self) -> Option<AttachmentKind> {
        AttachmentKind::of(&self.media_type)
    }
}

/// Au plus 20 fichiers joints par conversation, et 32 Mo en tout : chaque message les
/// renvoie à l'IA, et OpenAI refuse plus de 50 Mo de fichiers par demande.
pub const MAX_ATTACHMENTS: usize = 20;
pub const MAX_ATTACHMENTS_BYTES: u64 = 32 * 1024 * 1024;

/// Extensions des fichiers lus comme du texte, même quand le système ne leur donne pas de
/// type.
const TEXT_EXTENSIONS: [&str; 40] = [
    "txt", "md", "markdown", "log", "json", "jsonl", "csv", "tsv", "yaml", "yml", "toml", "ini",
    "conf", "cfg", "xml", "html", "htm", "css", "scss", "sql", "sh", "bash", "zsh", "fish", "ps1",
    "bat", "py", "rs", "js", "ts", "tsx", "jsx", "java", "kt", "go", "rb", "php", "c", "cpp", "h",
];

/// Le type à donner à un fichier qu'on joint, d'après le type annoncé par le système et son
/// nom ; un message clair s'il ne peut pas être envoyé à l'IA.
pub fn attachment_media_type(name: &str, mime: &str, size: u64) -> Result<&'static str, String> {
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default();
    let media_type = match (mime, extension.as_str()) {
        ("image/png", _) | (_, "png") => "image/png",
        ("image/jpeg", _) | (_, "jpg" | "jpeg") => "image/jpeg",
        ("image/gif", _) | (_, "gif") => "image/gif",
        ("image/webp", _) | (_, "webp") => "image/webp",
        ("application/pdf", _) | (_, "pdf") => "application/pdf",
        ("image/heic" | "image/heif", _) | (_, "heic" | "heif") => {
            return Err(tf!(
                "« {name} » : les photos HEIC ne sont pas lues par l'IA. Exporte-la en JPEG ou en PNG.",
                "“{name}”: the AI can't read HEIC photos. Export it as JPEG or PNG.",
                name
            ))
        }
        (_, extension) if TEXT_EXTENSIONS.contains(&extension) => "text/plain",
        (mime, _) if mime.starts_with("text/") => "text/plain",
        _ => {
            return Err(tf!(
                "« {name} » : l'IA ne sait lire que les images (PNG, JPEG, GIF, WebP), les PDF et les fichiers texte.",
                "“{name}”: the AI can only read images (PNG, JPEG, GIF, WebP), PDFs and text files.",
                name
            ))
        }
    };
    let kind = AttachmentKind::of(media_type).unwrap_or(AttachmentKind::Text);
    if size == 0 {
        return Err(tf!("« {name} » est vide.", "“{name}” is empty.", name));
    }
    if size > kind.max_bytes() {
        return Err(tf!(
            "« {name} » est trop gros ({size}) : {limit} au plus pour ce genre de fichier.",
            "“{name}” is too big ({size}): {limit} at most for this kind of file.",
            name,
            size = readable_size(size),
            limit = readable_size(kind.max_bytes())
        ));
    }
    Ok(media_type)
}

/// Une taille lisible : « 850 Ko », « 3,2 Mo » (« 850 KB », « 3.2 MB » en anglais).
pub fn readable_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let bytes = bytes as f64;
    if bytes < KB * KB {
        tf!(
            "{kilobytes} Ko",
            "{kilobytes} KB",
            kilobytes = (bytes / KB).ceil() as u64
        )
    } else {
        let megabytes = decimal(format!("{:.1}", bytes / (KB * KB)));
        tf!("{megabytes} Mo", "{megabytes} MB", megabytes)
    }
}

/// Un nombre écrit avec un point (`3.2`), à l'écriture de la langue : une virgule partout, sauf en
/// anglais.
pub fn decimal(number: String) -> String {
    match lang() {
        Lang::En => number,
        _ => number.replace('.', ","),
    }
}

/// Ce que l'éditeur envoie à l'IA : la conversation, dont le dernier message est la
/// nouvelle demande, et la fiche telle qu'elle est à l'écran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AiRequest {
    pub messages: Vec<AiMessage>,
    /// La fiche en cours d'édition, si elle a déjà du contenu.
    pub current: Option<EntryInput>,
    /// Pour une fiche à écrire de zéro : celles qui existent déjà et s'en approchent le plus.
    /// L'IA dit si l'une d'elles suffit.
    #[serde(default)]
    pub known: Vec<KnownEntry>,
}

/// Une fiche existante, résumée pour l'IA : quelques dizaines de tokens, pas tout son contenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownEntry {
    pub id: String,
    pub kind: EntryKind,
    pub title: String,
    pub tags: Vec<String>,
    /// La première ligne de son premier bloc de code, abrégée. Vide s'il n'y en a pas.
    pub command: String,
}

impl KnownEntry {
    const COMMAND_CHARS: usize = 80;

    pub fn of(entry: &Entry) -> Self {
        let mut code = entry
            .body
            .lines()
            .map(str::trim)
            .skip_while(|line| !line.starts_with("```"))
            .skip(1)
            .skip_while(|line| line.is_empty());
        let command = code
            .next()
            .filter(|line| !line.starts_with("```"))
            .unwrap_or_default();
        KnownEntry {
            id: entry.id.clone(),
            kind: entry.kind,
            title: entry.title.clone(),
            tags: entry.tags.clone(),
            command: command.chars().take(Self::COMMAND_CHARS).collect(),
        }
    }
}

/// La fiche réécrite par l'IA, à relire avant d'enregistrer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiEntry {
    pub kind: EntryKind,
    pub title: String,
    pub tags: Vec<String>,
    pub body: String,
}

/// La réponse de l'IA à un message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiReply {
    /// Ce que l'IA a fait, ou sa réponse, en une ou deux phrases.
    pub reply: String,
    /// La fiche modifiée, ou rien si l'IA a seulement répondu.
    pub entry: Option<AiEntry>,
    /// La fiche demandée existe déjà : l'IA n'en a pas écrit d'autre.
    #[serde(default)]
    pub existing: Option<KnownEntry>,
    pub provider: AiProvider,
    /// Modèle qui a répondu.
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Coût estimé de l'appel, en dollars.
    pub cost_usd: f64,
}

/// Rend un raccourci lisible, dans l'ordre habituel du système :
/// `Alt+Space` devient `⌥ Espace` sur Mac et `Alt+Espace` ailleurs.
pub fn pretty_shortcut(accelerator: &str, mac: bool) -> String {
    pretty_shortcut_labeled(accelerator, None, mac)
}

/// Comme [`pretty_shortcut`], avec le nom de la touche tel qu'il est écrit sur le clavier
/// de l'utilisateur quand on le connaît (`KeyZ` affiché « W » sur un clavier AZERTY).
pub fn pretty_shortcut_labeled(accelerator: &str, key_label: Option<&str>, mac: bool) -> String {
    let (modifiers, keys) = shortcut_parts(accelerator, mac);
    let mut parts = modifiers;
    match key_label.map(str::trim).filter(|label| !label.is_empty()) {
        Some(label) if !keys.is_empty() => parts.push(label.to_uppercase()),
        _ => parts.extend(keys),
    }
    parts.join(if mac { " " } else { "+" })
}

/// Sépare un raccourci en touches de modification (dans l'ordre du système) et touches.
fn shortcut_parts(accelerator: &str, mac: bool) -> (Vec<String>, Vec<String>) {
    let mut modifiers: Vec<(u8, &str)> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for part in accelerator
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let modifier = match part.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => Some((0, if mac { "⌃" } else { t!("Ctrl", "Ctrl") })),
            "alt" | "option" => Some((1, if mac { "⌥" } else { "Alt" })),
            "shift" => Some((2, if mac { "⇧" } else { t!("Maj", "Shift") })),
            "command" | "cmd" | "super" | "meta" => Some((3, if mac { "⌘" } else { "Win" })),
            "commandorcontrol" | "commandorctrl" | "cmdorctrl" | "cmdorcontrol" => Some(if mac {
                (3, "⌘")
            } else {
                (0, t!("Ctrl", "Ctrl"))
            }),
            _ => None,
        };
        match modifier {
            Some(modifier) if !modifiers.contains(&modifier) => modifiers.push(modifier),
            Some(_) => {}
            None => keys.push(key_label(part)),
        }
    }
    modifiers.sort_by_key(|(rank, _)| *rank);
    let modifiers = modifiers
        .into_iter()
        .map(|(_, label)| label.to_string())
        .collect();
    (modifiers, keys)
}

/// Vrai si deux raccourcis désignent la même combinaison, quels que soient l'ordre et
/// l'écriture (`Shift+Alt+Space` = `alt+shift+space`).
pub fn same_shortcut(a: &str, b: &str, mac: bool) -> bool {
    canonical_shortcut(a, mac) == canonical_shortcut(b, mac)
}

fn canonical_shortcut(accelerator: &str, mac: bool) -> Vec<String> {
    let mut parts: Vec<String> = accelerator
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let lower = part.to_ascii_lowercase();
            let canonical = match lower.as_str() {
                "control" | "ctrl" => "control",
                "alt" | "option" => "alt",
                "shift" => "shift",
                "command" | "cmd" | "super" | "meta" => "super",
                "commandorcontrol" | "commandorctrl" | "cmdorctrl" | "cmdorcontrol" => {
                    if mac {
                        "super"
                    } else {
                        "control"
                    }
                }
                other => other
                    .strip_prefix("key")
                    .or_else(|| other.strip_prefix("digit"))
                    .unwrap_or(other),
            };
            canonical.to_string()
        })
        .collect();
    parts.sort();
    parts.dedup();
    parts
}

/// Nom affiché d'une touche (`Space` → `Espace`, `KeyK` → `K`, `Comma` → `,`…).
fn key_label(key: &str) -> String {
    let label = match key.to_ascii_lowercase().as_str() {
        "space" => t!("Espace", "Space"),
        "enter" | "return" => t!("Entrée", "Enter"),
        "backquote" => "`",
        "minus" => "-",
        "equal" => "=",
        "bracketleft" => "[",
        "bracketright" => "]",
        "backslash" => "\\",
        "semicolon" => ";",
        "quote" => "'",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        "arrowup" | "up" => "↑",
        "arrowdown" | "down" => "↓",
        "arrowleft" | "left" => "←",
        "arrowright" | "right" => "→",
        "home" => t!("Début", "Home"),
        "end" => t!("Fin", "End"),
        "pageup" => t!("Page ↑", "Page Up"),
        "pagedown" => t!("Page ↓", "Page Down"),
        _ => {
            let name = key
                .strip_prefix("Key")
                .or_else(|| key.strip_prefix("Digit"))
                .unwrap_or(key);
            return name.to_uppercase();
        }
    };
    label.to_string()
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

/// Découpe une saisie comme `docker, nginx #linux` en tags normalisés. `c#` garde son `#`. Un point à
/// la fin d'un tag est celui que macOS écrit à la place de deux espaces.
pub fn parse_tags(input: &str) -> Vec<String> {
    let words = input.split(|c: char| c == ',' || c == ';' || c.is_whitespace());
    let tags = words.flat_map(|word| {
        let word = word.trim_end_matches('.');
        let name = word.trim_end_matches('#');
        let mut tags: Vec<&str> = name.split('#').collect();
        // Le `#` qui suit le dernier en fait partie.
        if let Some(last) = tags.last_mut().filter(|last| !last.is_empty()) {
            *last = &word[name.len() - last.len()..];
        }
        tags
    });
    normalize_tags(tags)
}

#[cfg(test)]
mod tests {
    use super::{is_content_hash, launches_code, SourceKind, SyncSource};

    #[test]
    fn a_source_is_shown_according_to_its_name() {
        for (name, kind) in [
            ("Schéma OSI.PNG", SourceKind::Image),
            ("cours.réseau.pdf", SourceKind::Pdf),
            ("TP 3.docx", SourceKind::Document),
            ("notes.md", SourceKind::Text),
            ("tableur.xlsx", SourceKind::Other),
            ("sans extension", SourceKind::Other),
            (".pdf", SourceKind::Other),
        ] {
            assert_eq!(SourceKind::of(name), kind, "{name}");
        }
        assert!(launches_code("Installer.EXE"));
        assert!(launches_code("facture.pdf.command"));
        assert!(!launches_code("facture.pdf"));
    }

    #[test]
    fn a_source_from_the_network_is_checked() {
        let good = SyncSource {
            id: "0199-a".into(),
            entry_id: "0199-b".into(),
            name: "cours.pdf".into(),
            size: 10,
            hash: "a".repeat(64),
            created_at: 1,
            updated_at: 1,
            deleted_at: None,
        };
        assert_eq!(good.problem(), None);
        for bad in [
            SyncSource {
                id: "../../etc".into(),
                ..good.clone()
            },
            SyncSource {
                entry_id: String::new(),
                ..good.clone()
            },
            SyncSource {
                hash: "../x".into(),
                ..good.clone()
            },
            SyncSource {
                name: "a\nb".into(),
                ..good.clone()
            },
            SyncSource {
                name: "  ".into(),
                ..good.clone()
            },
            SyncSource {
                size: u64::MAX,
                ..good.clone()
            },
        ] {
            assert!(bad.problem().is_some(), "{bad:?}");
        }
        assert!(!is_content_hash(&"A".repeat(64)));
    }

    use super::GlassStyle;

    #[test]
    fn glass_styles_are_saved_and_read_back() {
        for style in GlassStyle::ALL {
            assert_eq!(GlassStyle::parse(style.as_str()), Some(style));
        }
        assert_eq!(GlassStyle::parse("frosted"), None);
        assert_eq!(GlassStyle::default(), GlassStyle::Regular);
    }

    #[test]
    fn only_files_the_ai_can_read_are_attached() {
        use super::{attachment_media_type, readable_size};
        assert_eq!(
            attachment_media_type("capture.png", "image/png", 10),
            Ok("image/png")
        );
        assert_eq!(attachment_media_type("photo.JPG", "", 10), Ok("image/jpeg"));
        assert_eq!(
            attachment_media_type("cours.pdf", "", 10),
            Ok("application/pdf")
        );
        assert_eq!(attachment_media_type("nginx.log", "", 10), Ok("text/plain"));
        assert_eq!(
            attachment_media_type("notes", "text/markdown", 10),
            Ok("text/plain")
        );
        assert!(attachment_media_type("photo.heic", "image/heic", 10)
            .unwrap_err()
            .contains("JPEG"));
        assert!(
            attachment_media_type("setup.exe", "application/octet-stream", 10)
                .unwrap_err()
                .contains("setup.exe")
        );
        assert!(attachment_media_type("vide.txt", "text/plain", 0)
            .unwrap_err()
            .contains("vide"));
        assert!(
            attachment_media_type("immense.png", "image/png", 8 * 1024 * 1024)
                .unwrap_err()
                .contains("trop gros")
        );
        assert_eq!(readable_size(850 * 1024), "850 Ko");
        assert_eq!(readable_size(3_355_443), "3,2 Mo");
    }

    #[test]
    fn glass_anchors_come_from_the_page_attribute() {
        use super::GlassAnchor;
        assert_eq!(GlassAnchor::parse("fill"), GlassAnchor::Fill);
        assert_eq!(GlassAnchor::parse("top-stretch"), GlassAnchor::TopStretch);
        assert_eq!(GlassAnchor::parse(""), GlassAnchor::TopLeft);
        assert_eq!(GlassAnchor::parse("n'importe quoi"), GlassAnchor::TopLeft);
    }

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
    fn typed_tags_keep_their_signs() {
        assert_eq!(
            parse_tags("c#, F# node.js .net"),
            ["c#", "f#", "node.js", ".net"]
        );
        assert_eq!(parse_tags("#docker#linux #c#"), ["docker", "linux", "c#"]);
        // macOS a remplacé deux espaces par un point.
        assert_eq!(parse_tags("docker. linux"), ["docker", "linux"]);
        assert!(parse_tags(" # ## ... , ;").is_empty());
    }

    #[test]
    fn an_entry_fits_what_the_server_accepts() {
        let tags = |count: usize| -> Vec<String> { (0..count).map(|n| format!("t{n}")).collect() };
        // Des caractères, pas des octets.
        let title = "é".repeat(TITLE_MAX_CHARS);
        assert_eq!(entry_problem(&title, "texte", &tags(TAGS_MAX)), None);
        for (title, body, tags) in [
            (title.clone() + "é", "texte".to_string(), tags(1)),
            (title.clone(), "é".repeat(BODY_MAX_CHARS + 1), tags(1)),
            (title.clone(), "texte".into(), tags(TAGS_MAX + 1)),
            (
                title.clone(),
                "texte".into(),
                vec!["é".repeat(TAG_MAX_CHARS + 1)],
            ),
        ] {
            let entry = SyncEntry {
                id: "a".into(),
                kind: EntryKind::Note,
                title,
                body,
                tags,
                created_at: 0,
                updated_at: 0,
                deleted_at: None,
            };
            assert!(entry.problem().is_some());
            assert_eq!(entry.shortened().problem(), None);
        }
        // Les limites sont écrites en toutes lettres dans les messages.
        let said =
            |title: &str, body: &str, tags: &[String]| entry_problem(title, body, tags).unwrap();
        assert!(said(&"a".repeat(501), "", &[]).contains(&TITLE_MAX_CHARS.to_string()));
        assert!(said("", "", &["a".repeat(65)]).contains(&TAG_MAX_CHARS.to_string()));
        assert!(said("", "", &tags(51)).contains(&TAGS_MAX.to_string()));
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

    #[test]
    fn kinds_keep_their_original_names_until_renamed() {
        use super::Kinds;
        let kinds = Kinds::default();
        assert!(kinds.is_default());
        for kind in EntryKind::ALL {
            assert_eq!(kinds.label(kind), kind.label());
            assert_eq!(kinds.short_label(kind), kind.short_label());
            assert_eq!(kinds.template(kind), kind.template());
        }
    }

    #[test]
    fn a_renamed_kind_shows_its_new_name_everywhere() {
        use super::Kinds;
        let mut kinds = Kinds::default();
        let template = "## Ingrédients\r\n\r\n## Étapes\r\n";
        kinds.set(EntryKind::Fix, "  Recette   de cuisine ", "", template);
        assert_eq!(kinds.label(EntryKind::Fix), "Recette de cuisine");
        // Sans nom court choisi, la recherche montre le nouveau nom.
        assert_eq!(kinds.short_label(EntryKind::Fix), "Recette de cuisine");
        assert_eq!(
            kinds.template(EntryKind::Fix),
            "## Ingrédients\n\n## Étapes\n"
        );
        // Les autres types ne bougent pas.
        assert_eq!(kinds.label(EntryKind::Note), "Note de cours");
        assert!(!kinds.is_default());

        let template = kinds.template(EntryKind::Fix).to_string();
        kinds.set(EntryKind::Fix, "Recette de cuisine", "Recette", &template);
        assert_eq!(kinds.short_label(EntryKind::Fix), "Recette");
        assert_eq!(kinds.template(EntryKind::Fix), template);

        kinds.reset(EntryKind::Fix);
        assert!(kinds.is_default());
    }

    #[test]
    fn a_known_entry_shows_its_first_command_only() {
        use super::{Entry, KnownEntry};
        let command = |body: &str| {
            let entry = Entry {
                id: "1".into(),
                kind: EntryKind::Snippet,
                title: "Ports".into(),
                body: body.into(),
                tags: vec!["réseau".into()],
                created_at: 0,
                updated_at: 0,
            };
            KnownEntry::of(&entry).command
        };
        assert_eq!(
            command("Texte\n\n```bash\n\n  lsof -i :80\nsudo kill 1\n```\n\n```\nautre\n```"),
            "lsof -i :80"
        );
        assert_eq!(command("Une note sans commande"), "");
        assert_eq!(command("```bash\n\n```\n\n## À quoi ça sert"), "");
        let long = format!("```\n{}\n```", "é".repeat(200));
        assert_eq!(command(&long).chars().count(), 80);
    }

    #[test]
    fn kinds_follow_the_chosen_order() {
        use super::Kinds;
        use EntryKind::{Fix, Note, Snippet};
        let mut kinds = Kinds::default();
        assert_eq!(kinds.ordered(), EntryKind::ALL);
        assert_eq!(kinds.first(), Fix);

        kinds.set_order(&[Snippet, Fix, Note]);
        assert_eq!(kinds.ordered(), [Snippet, Fix, Note]);
        assert_eq!(kinds.first(), Snippet);
        assert!(!kinds.is_default());
        // Remettre un type à l'origine ne touche pas à l'ordre.
        kinds.set(Snippet, "Extrait", "", "");
        kinds.reset(Snippet);
        assert_eq!(kinds.first(), Snippet);
        assert_eq!(kinds.cleaned(), kinds);

        // En double ou oublié : chaque type reste une fois et une seule.
        kinds.set_order(&[Note, Note]);
        assert_eq!(kinds.ordered(), [Note, Fix, Snippet]);
        kinds.set_order(&EntryKind::ALL);
        assert!(kinds.is_default());
    }

    #[test]
    fn kind_names_are_cleaned_and_limited() {
        use super::{Kinds, KIND_LABEL_MAX, KIND_SHORT_LABEL_MAX};
        let mut kinds = Kinds::default();
        // Vide ou identique à l'origine : rien n'est gardé.
        kinds.set(EntryKind::Note, "   ", "", EntryKind::Note.template());
        assert!(kinds.custom(EntryKind::Note).is_empty());
        kinds.set(
            EntryKind::Note,
            "Note de cours",
            "Cours",
            EntryKind::Note.template(),
        );
        assert!(kinds.is_default());
        // Un nom court identique au nouveau nom suit ce nom.
        kinds.set(EntryKind::Note, "Idée", "Idée", "");
        assert_eq!(kinds.custom(EntryKind::Note).short_label, None);
        // Un modèle vide est un choix : une fiche qui part de rien.
        assert_eq!(kinds.template(EntryKind::Note), "");

        let long = "x".repeat(100);
        kinds.set(
            EntryKind::Snippet,
            &long,
            &long,
            EntryKind::Snippet.template(),
        );
        assert_eq!(kinds.label(EntryKind::Snippet).len(), KIND_LABEL_MAX);
        assert_eq!(
            kinds.short_label(EntryKind::Snippet).len(),
            KIND_SHORT_LABEL_MAX
        );
        kinds.set(EntryKind::Snippet, "Ligne\nsuivante", "", "");
        assert_eq!(kinds.label(EntryKind::Snippet), "Ligne suivante");

        // Des réglages retouchés à la main sont remis en ordre.
        let mut edited = Kinds::default();
        edited.fix.label = Some(format!("  {long}  "));
        edited.note.label = Some("Note de cours".into());
        let cleaned = edited.cleaned();
        assert_eq!(cleaned.label(EntryKind::Fix).len(), KIND_LABEL_MAX);
        assert!(cleaned.custom(EntryKind::Note).is_empty());
    }

    #[test]
    fn a_kind_keeps_its_color_until_it_is_reset() {
        use super::Kinds;
        let snippet = EntryKind::Snippet;
        let mut kinds = Kinds::default();
        assert_eq!(kinds.color(snippet), None);
        kinds.set_color(snippet, Some("#1D4ED8"));
        assert_eq!(kinds.color(snippet), Some("#1d4ed8"));
        assert!(!kinds.is_default());
        // Renommer le type ou relire les réglages ne la perd pas.
        kinds.set(snippet, "Commande", "Shell", snippet.template());
        assert_eq!(kinds.cleaned().color(snippet), Some("#1d4ed8"));
        kinds.set_color(snippet, None);
        assert_eq!(kinds.color(snippet), None);
        assert_eq!(kinds.short_label(snippet), "Shell");

        // Autre chose qu'une couleur n'arrive jamais dans le style de la page.
        for wrong in ["", "red", "#fff", "#12345g", "#é1234", "#1d4ed8;top:0"] {
            kinds.set_color(snippet, Some(wrong));
            assert_eq!(kinds.color(snippet), None, "{wrong}");
        }
    }

    #[test]
    fn text_is_readable_on_every_color() {
        use super::{luminance, text_on};
        for red in (0..=255).step_by(5) {
            for green in (0..=255).step_by(5) {
                for blue in (0..=255).step_by(5) {
                    let color = format!("#{red:02x}{green:02x}{blue:02x}");
                    let (a, b) = (luminance(&color), luminance(text_on(&color)));
                    let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(contrast >= 4.5, "{color} : {contrast:.2}");
                }
            }
        }
    }

    #[test]
    fn shortcuts_are_shown_like_the_system_does() {
        assert_eq!(pretty_shortcut("Alt+Space", true), "⌥ Espace");
        assert_eq!(pretty_shortcut("Alt+Space", false), "Alt+Espace");
        assert_eq!(
            pretty_shortcut("Shift+CommandOrControl+Space", true),
            "⇧ ⌘ Espace"
        );
        assert_eq!(
            pretty_shortcut("Shift+CommandOrControl+Space", false),
            "Ctrl+Maj+Espace"
        );
        assert_eq!(pretty_shortcut("Command+Control+KeyK", true), "⌃ ⌘ K");
        assert_eq!(pretty_shortcut("Control+Alt+Comma", false), "Ctrl+Alt+,");
    }

    #[test]
    fn names_and_units_follow_the_language() {
        with_lang(Lang::En, || {
            assert_eq!(EntryKind::Fix.label(), "Problem → fix");
            assert_eq!(Kinds::default().short_label(EntryKind::Note), "Course");
            assert!(EntryKind::Snippet.template().contains("## What it does"));
            assert_eq!(pretty_shortcut("Alt+Space", true), "⌥ Space");
            assert_eq!(
                pretty_shortcut("Shift+CommandOrControl+Space", false),
                "Ctrl+Shift+Space"
            );
            assert_eq!(readable_size(850 * 1024), "850 KB");
            assert_eq!(readable_size(3_355_443), "3.2 MB");
            assert_eq!(
                attachment_media_type("empty.txt", "text/plain", 0),
                Err("“empty.txt” is empty.".into())
            );
            let model = AiModel::known(AiProvider::Claude, "claude-sonnet-5-5").unwrap();
            assert_eq!(model.description.get(), "balanced");
        });
    }

    #[test]
    fn a_renamed_kind_keeps_its_name_in_every_language() {
        let mut kinds = Kinds::default();
        kinds.set(EntryKind::Fix, "Recette", "", "## Étapes\n");
        with_lang(Lang::En, || {
            let kinds = kinds.cleaned();
            assert_eq!(kinds.label(EntryKind::Fix), "Recette");
            assert_eq!(kinds.template(EntryKind::Fix), "## Étapes\n");
            // Les types d'origine, eux, suivent la langue.
            assert_eq!(kinds.label(EntryKind::Note), "Course note");
        });
    }

    #[test]
    fn shortcuts_compare_regardless_of_order_and_case() {
        assert!(same_shortcut("Alt+Shift+Space", "shift+ALT+space", true));
        assert!(same_shortcut(
            "Shift+CommandOrControl+Space",
            "Command+Shift+Space",
            true
        ));
        assert!(!same_shortcut(
            "Shift+CommandOrControl+Space",
            "Super+Shift+Space",
            false
        ));
        assert!(same_shortcut("Control+Alt+KeyK", "Control+Alt+K", false));
        assert!(!same_shortcut("Alt+Space", "Alt+Shift+Space", true));
    }

    #[test]
    fn shortcut_label_follows_the_keyboard_layout() {
        assert_eq!(
            pretty_shortcut_labeled("Command+Shift+Z", Some("w"), true),
            "⇧ ⌘ W"
        );
        assert_eq!(
            pretty_shortcut_labeled("Control+Alt+KeyQ", None, false),
            "Ctrl+Alt+Q"
        );
        assert_eq!(
            pretty_shortcut_labeled("Alt+Space", Some(" "), true),
            "⌥ Espace"
        );
    }

    #[test]
    fn ai_cost_is_computed_per_million_tokens() {
        let id = |provider, id| AiModel::find(provider, id).map(|model| model.id);
        let haiku = AiModel::known(AiProvider::Claude, "claude-haiku-5-5").unwrap();
        assert!((haiku.cost(2_000, 1_000) - 0.0007).abs() < 1e-9);
        assert_eq!(id(AiProvider::Claude, "inconnu"), Some("claude-opus-5-5"));
        assert_eq!(
            id(AiProvider::Openai, "gpt-6.2-sol-2026-06-01"),
            Some("gpt-6.2-sol")
        );
        assert_eq!(id(AiProvider::Openai, "inconnu"), Some("gpt-6.2-sol"));
        assert_eq!(id(AiProvider::Kimi, "kimi-k3"), Some("kimi-k3"));
        assert_eq!(id(AiProvider::Ollama, "gemma4:latest"), None);
        assert_eq!(AiModel::of(AiProvider::Openai).count(), 3);
    }

    #[test]
    fn every_provider_is_complete() {
        for (index, provider) in AiProvider::ALL.into_iter().enumerate() {
            // Les réglages sont rangés dans cet ordre.
            assert_eq!(provider as usize, index);
            assert_eq!(AiProvider::parse(provider.as_str()), Some(provider));
            assert!(provider.keys_url().starts_with("https://"));
            assert_eq!(
                AiModel::known(provider, provider.default_model()).is_some(),
                provider.uses_key(),
                "{provider:?}"
            );
        }
        assert_eq!(AiProvider::Kimi.keys_site(), "platform.kimi.ai");
        assert_eq!(AiProvider::Kimi.model_name("kimi-k3"), "Kimi K3");
        assert_eq!(AiProvider::Ollama.model_name("gemma4:latest"), "gemma4");
        assert_eq!(AiProvider::Ollama.model_name("qwen3:8b"), "qwen3:8b");
    }

    #[test]
    fn a_provider_is_ready_with_its_key_or_its_local_model() {
        use super::AiSettings;
        let mut ai = AiSettings::default();
        ai.get_mut(AiProvider::Mistral).has_key = true;
        assert!(ai.ready(AiProvider::Mistral) && !ai.ready(AiProvider::Gemini));
        assert!(!ai.ready(AiProvider::Ollama));
        ai.get_mut(AiProvider::Ollama).model = "gemma4:latest".into();
        assert!(ai.ready(AiProvider::Ollama));

        for (url, local) in [
            (super::OLLAMA_URL, true),
            ("http://localhost:11434", true),
            ("http://[::1]:11434/ollama", true),
            ("http://192.168.1.20:11434", false),
            ("https://localhost.exemple.fr", false),
        ] {
            ai.ollama_url = url.into();
            assert_eq!(ai.ollama_is_local(), local, "{url}");
        }
    }
}
