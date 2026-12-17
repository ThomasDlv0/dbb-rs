# DBB

> Tes notes de cours, tes solutions et tes commandes, à un raccourci clavier.

DBB est une app de bureau pour macOS, Windows et Linux, écrite entièrement en Rust. Un raccourci clavier ouvre une barre de recherche façon Spotlight : tu tapes quelques lettres, la fiche apparaît, et **Entrée copie la commande**.

## Fonctionnalités

- **Barre de recherche globale** : <kbd>⌥ Espace</kbd> sur Mac, <kbd>Alt+Espace</kbd> sur Windows et Linux. Le raccourci se change en un clic dans le menu de l'icône ou dans les réglages, qui permettent aussi d'enregistrer n'importe quelle autre combinaison.
- **Menu de l'icône** (barre des menus sur Mac, zone de notification ailleurs) : rechercher, nouvelle fiche, choix du raccourci, lancement à l'ouverture de session, nombre de fiches, accès à la base. `dbb --settings` ouvre directement les réglages, `dbb --new` une nouvelle fiche.
- **Assistant IA** dans l'éditeur (bouton IA de la barre d'outils, ou <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd>), avec **Claude ou ChatGPT** au choix : un panneau de conversation sur tout le côté droit de la fiche, qui garde le fil tant qu'elle est ouverte. Tire le séparateur pour régler sa largeur (DBB la retient ; double-clic pour revenir à la largeur par défaut). Le bouton **+** joint des images (PNG, JPEG, GIF, WebP), des PDF ou des fichiers texte ; on peut aussi les glisser sur la fiche ou coller une capture d'écran (<kbd>⌘/Ctrl</kbd> + <kbd>V</kbd>). L'IA les lit et ils restent dans la conversation, sans être enregistrés nulle part : 20 fichiers et 32 Mo au plus par conversation. Colle des notes brutes, un message d'erreur ou la sortie d'une commande, demande une modification (« ajoute la cause », « plus court ») ou pose une question : l'IA rédige ou modifie la fiche, ou répond simplement. Ce qu'elle a écrit est **surligné** (fond bleuté et barre dans la marge) : tu gardes ou tu annules en un clic. Il faut une clé d'API [Claude](https://platform.claude.com/settings/keys) ou [OpenAI](https://platform.openai.com/api-keys), rangée dans le trousseau du système ; l'API est facturée à l'usage, à part des abonnements Claude et ChatGPT. Le fournisseur et le modèle se choisissent dans les Réglages (onglet Assistant IA), avec le coût estimé par message ; le coût réel s'affiche sous chaque réponse.
- **Recherche instantanée** dans les titres, contenus et tags, sans tenir compte des accents ni des majuscules : `cert` trouve « certificat », `#docker` filtre par tag.
- **Trois types de fiches** : problème → solution, note de cours, commande. Chacun peut les renommer et changer leur modèle (le texte de départ d'une nouvelle fiche) dans Réglages → Fiches : l'éditeur, la recherche et l'assistant IA suivent. Ces noms restent sur l'ordinateur ; les fiches déjà écrites ne changent pas. Le contenu s'écrit en Markdown, avec aperçu.
- **Entrée copie le premier bloc de code** de la fiche sélectionnée ; chaque bloc a aussi son bouton « Copier ».
- **Fonctionne hors ligne** : les fiches sont dans une base SQLite sur ton ordinateur.
- **Synchronisation entre ordinateurs** (facultative) : connecte DBB à ton serveur DBB dans Réglages → Synchro. Chaque modification part au serveur dans les secondes qui suivent, et les fiches modifiées sur tes autres ordinateurs arrivent au démarrage, à l'ouverture de la barre de recherche et toutes les 5 minutes. Si la même fiche est modifiée sur deux ordinateurs, la modification la plus récente gagne. Sans connexion, DBB marche comme avant.
- **Apparence soignée** : sur Mac (macOS 26 et plus), la barre de recherche est posée sur le vrai **Liquid Glass** de macOS, comme Spotlight : une capsule pour le champ, un panneau pour les résultats, qui laissent voir ce qu'il y a derrière. Le verre se règle dans Réglages → Apparence : dépoli ou transparent, avec une teinte de 0 à 100 % pour rendre le texte plus lisible. L'éditeur et les Réglages sont faits de la même façon : une capsule de verre en haut (avec les boutons de la fenêtre) et un panneau de verre dessous, qui flottent. Avant macOS 26, les fenêtres ont un verre dépoli plus léger. Les fenêtres ont une barre de titre intégrée ; sous Windows, Réglages au style de Windows 11. Animations courtes, coupées si le système demande de réduire les animations.
- Thème clair ou sombre selon le système, entièrement utilisable au clavier.

## Installer DBB

Télécharge la dernière version sur la [page des releases](https://github.com/ThomasDlv0/dbb-rs/releases/latest) :

| Système | Fichier |
| --- | --- |
| macOS (Apple Silicon et Intel) | `DBB_…_universal.dmg` : ouvre-le et glisse DBB dans Applications |
| Windows | `DBB_…_x64-setup.exe` |
| Linux | `DBB_…_amd64.AppImage` (à rendre exécutable), ou le `.deb` pour Debian et Ubuntu |

**Premier lancement.** DBB n'est pas signé par un éditeur reconnu (il faut pour cela un compte développeur payant chez Apple et un certificat sous Windows), donc le système se méfie la première fois :

- **macOS** : macOS indique qu'il ne peut pas vérifier l'app. Ferme le message, puis ouvre Réglages Système → Confidentialité et sécurité, et tout en bas clique sur « Ouvrir quand même ». Ou, dans le Terminal : `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows** : SmartScreen affiche « Windows a protégé votre ordinateur » : clique sur « Informations complémentaires », puis sur « Exécuter quand même ».

**Mises à jour.** Ensuite, rien à faire : DBB vérifie au démarrage puis toutes les 6 heures s'il existe une nouvelle version. Si oui, une **pastille orange** apparaît sur son icône dans la barre des menus (dans la zone de notification sous Windows et Linux) : clique sur l'icône, puis sur « Installer la mise à jour ». DBB la télécharge, l'installe et redémarre. Les Réglages montrent aussi la version installée, avec un bouton pour vérifier tout de suite.

Chaque mise à jour est signée : l'app refuse un fichier qui n'a pas été publié par le projet. Sur Mac, après chaque mise à jour, macOS demande une fois l'accès au trousseau, où DBB range tes clés d'API et ton jeton de synchronisation (tous dans un seul élément) : choisis « Toujours autoriser ». DBB n'étant pas signé par un certificat d'Apple, macOS voit chaque nouvelle version comme une autre app. Sous Linux, préfère l'AppImage pour profiter des mises à jour automatiques.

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
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | ouvrir ou fermer la conversation avec l'IA |
| Conversation IA | <kbd>Entrée</kbd> | envoyer le message (<kbd>Maj</kbd> + <kbd>Entrée</kbd> : nouvelle ligne) |

## Feuille de route

- [x] **Étape 1** : app locale (raccourci, recherche, saisie)
- [x] **Étape 2** : serveur Rust sur VPS (PostgreSQL), comptes utilisateurs, synchronisation entre ordinateurs ([déploiement](deploy/README.md))
- [x] **Étape 3** : installeurs Mac, Windows et Linux publiés automatiquement, mises à jour intégrées
- [ ] **Étape 4** : connecteur MCP pour que Claude enregistre et retrouve les fiches

## Développement

Prérequis : [Rust](https://rustup.rs), la cible WebAssembly, [Trunk](https://trunk-rs.github.io/trunk/) et le CLI Tauri.

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
```

Sous Linux, installe aussi les [dépendances système de Tauri](https://tauri.app/start/prerequisites/) et `libdbus-1-dev` (trousseau du système).

```bash
cargo test                          # à la racine : teste le stockage, la recherche et le serveur
DBB_TEST_DATABASE_URL=postgres://utilisateur@localhost:5432/postgres cargo test -p dbb-server
                                    # tests de l'API avec une base PostgreSQL jetable
cd apps/desktop
cargo tauri dev                     # lance l'app en mode développement
cargo tauri build                   # crée l'installeur
trunk serve                         # l'interface seule dans le navigateur, avec des fiches d'exemple
```

### Publier une version

1. Monte `version` dans le `Cargo.toml` de la racine (section `[workspace.package]`) et committe.
2. Crée le tag de cette version, puis envoie le commit et le tag :

```bash
git tag v0.2.0
```

```bash
git push origin main v0.2.0
```

Le workflow [`Release`](.github/workflows/release.yml) construit DBB pour macOS, Windows et Linux, signe les paquets de mise à jour, puis publie la release une fois les trois systèmes prêts. Les DBB déjà installés la proposent d'eux-mêmes.

La clé privée qui signe les mises à jour n'est pas dans le dépôt : elle est dans le secret `TAURI_SIGNING_PRIVATE_KEY` du dépôt GitHub (et sa copie de secours). Sans elle, plus aucune mise à jour ne serait acceptée par les apps installées. Sa clé publique est dans `apps/desktop/src-tauri/tauri.conf.json`.

## Architecture

Tout est en Rust, y compris l'interface :

| Dossier | Rôle |
| --- | --- |
| `crates/dbb-types` | types partagés : fiches, résultats, réglages |
| `crates/dbb-store` | base SQLite locale et recherche plein texte (FTS5) |
| `apps/desktop` | interface en [Leptos](https://leptos.dev), compilée en WebAssembly |
| `apps/desktop/src-tauri` | app native [Tauri](https://tauri.app) : fenêtres, verre de macOS, raccourci global, icône de menu, synchronisation |
| `crates/dbb-server` | serveur de synchronisation : API HTTP ([axum](https://github.com/tokio-rs/axum)), comptes, PostgreSQL |
| `deploy` | déploiement du serveur : Docker Compose, nginx, sauvegardes |

L'interface ne parle qu'aux commandes de l'app native (`src-tauri/src/commands.rs`) ; le Markdown des fiches est affiché sans jamais exécuter de HTML ni de script.

## Où sont mes fiches ?

Dans une base SQLite (`dbb.sqlite3`), dans le dossier de données de l'app :

- macOS : `~/Library/Application Support/io.github.thomasdlv0.dbb/`
- Windows : `%APPDATA%\io.github.thomasdlv0.dbb\`
- Linux : `~/.local/share/io.github.thomasdlv0.dbb/`

Ne range ni mots de passe ni clés d'API dans tes fiches.

## Linux et Wayland

Sous Wayland, certains bureaux bloquent les raccourcis globaux des applications. Dans ce cas, crée un raccourci dans les réglages de ton bureau qui lance la commande `dbb` : si l'app tourne déjà, elle ouvre simplement la barre de recherche.
