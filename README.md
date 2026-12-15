# DBB

> Tes notes de cours, tes solutions et tes commandes, à un raccourci clavier.

DBB est une app de bureau pour macOS, Windows et Linux, écrite entièrement en Rust. Un raccourci clavier ouvre une barre de recherche façon Spotlight : tu tapes quelques lettres, la fiche apparaît, et **Entrée copie la commande**.

## Fonctionnalités

- **Barre de recherche globale** : <kbd>⌥ Espace</kbd> sur Mac, <kbd>Alt+Espace</kbd> sur Windows et Linux. Le raccourci se change dans les réglages.
- **Recherche instantanée** dans les titres, contenus et tags, sans tenir compte des accents ni des majuscules : `cert` trouve « certificat », `#docker` filtre par tag.
- **Trois types de fiches** : problème → solution, note de cours, commande. Le contenu s'écrit en Markdown, avec aperçu.
- **Entrée copie le premier bloc de code** de la fiche sélectionnée ; chaque bloc a aussi son bouton « Copier ».
- **Fonctionne hors ligne** : les fiches sont dans une base SQLite sur ton ordinateur.
- Thème clair ou sombre selon le système, entièrement utilisable au clavier.

## Raccourcis

| Où | Touches | Action |
| --- | --- | --- |
| Recherche | <kbd>↑</kbd> <kbd>↓</kbd> | naviguer dans les résultats |
| Recherche | <kbd>Entrée</kbd> | copier la commande de la fiche (ou l'ouvrir si elle n'a pas de code) |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>Entrée</kbd> | modifier la fiche |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nouvelle fiche |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | réglages |
| Recherche | <kbd>Échap</kbd> | effacer la recherche, puis fermer |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | enregistrer |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>Entrée</kbd> | enregistrer et fermer |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | basculer entre écriture et aperçu |

## Feuille de route

- [x] **Étape 1** : app locale (raccourci, recherche, saisie)
- [ ] **Étape 2** : serveur Rust sur VPS, comptes utilisateurs, synchronisation entre ordinateurs
- [ ] **Étape 3** : installeurs Mac, Windows et Linux publiés automatiquement, mises à jour intégrées
- [ ] **Étape 4** : connecteur MCP pour que Claude enregistre et retrouve les fiches

## Développement

Prérequis : [Rust](https://rustup.rs), la cible WebAssembly, [Trunk](https://trunk-rs.github.io/trunk/) et le CLI Tauri.

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
```

Sous Linux, installe aussi les [dépendances système de Tauri](https://tauri.app/start/prerequisites/).

```bash
cargo test                          # à la racine : teste le stockage et la recherche
cd apps/desktop
cargo tauri dev                     # lance l'app en mode développement
cargo tauri build                   # crée l'installeur
trunk serve                         # l'interface seule dans le navigateur, avec des fiches d'exemple
```

## Architecture

Tout est en Rust, y compris l'interface :

| Dossier | Rôle |
| --- | --- |
| `crates/dbb-types` | types partagés : fiches, résultats, réglages |
| `crates/dbb-store` | base SQLite locale et recherche plein texte (FTS5) |
| `apps/desktop` | interface en [Leptos](https://leptos.dev), compilée en WebAssembly |
| `apps/desktop/src-tauri` | app native [Tauri](https://tauri.app) : fenêtres, raccourci global, icône de menu |

L'interface ne parle qu'aux commandes de l'app native (`src-tauri/src/commands.rs`) ; le Markdown des fiches est affiché sans jamais exécuter de HTML ni de script.

## Où sont mes fiches ?

Dans une base SQLite (`dbb.sqlite3`), dans le dossier de données de l'app :

- macOS : `~/Library/Application Support/io.github.thomasdlv0.dbb/`
- Windows : `%APPDATA%\io.github.thomasdlv0.dbb\`
- Linux : `~/.local/share/io.github.thomasdlv0.dbb/`

Ne range ni mots de passe ni clés d'API dans tes fiches.

## Linux et Wayland

Sous Wayland, certains bureaux bloquent les raccourcis globaux des applications. Dans ce cas, crée un raccourci dans les réglages de ton bureau qui lance la commande `dbb` : si l'app tourne déjà, elle ouvre simplement la barre de recherche.
