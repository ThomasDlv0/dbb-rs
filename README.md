# DBB

> Tes notes de cours, tes solutions et tes commandes, à un raccourci clavier.

DBB range tes fiches : un problème et sa solution, une note de cours, la commande que tu oublies à chaque fois. Un raccourci clavier ouvre une barre de recherche façon Spotlight, par-dessus n'importe quelle app : tu tapes quelques lettres, la fiche apparaît, et **Entrée copie la commande**.

C'est une app de bureau pour macOS, Windows et Linux, écrite entièrement en Rust. Tes fiches restent sur ton ordinateur, et DBB marche hors ligne. Un assistant IA (Claude, ChatGPT, Gemini, Mistral, DeepSeek, Kimi, ou un modèle local avec Ollama) t'aide à les rédiger, et une synchronisation facultative les partage entre tes ordinateurs.

## En images

### Retrouver une commande en quelques lettres

![La barre de recherche de DBB : on tape « cert », la fiche « Renouveler un certificat Let's Encrypt » s'affiche avec son aperçu, puis Entrée copie la commande](docs/demos/recherche.gif)

<kbd>⌥ Espace</kbd> ouvre la barre de recherche. « cert » trouve « certificat » et « certbot », l'aperçu montre la fiche, et Entrée copie son premier bloc de code, prêt à coller dans le terminal.

### Écrire une fiche en Markdown

![L'éditeur de DBB : une nouvelle fiche de type Commande, avec son titre, un bloc de code, l'aperçu Markdown, puis l'enregistrement](docs/demos/editeur.gif)

<kbd>⌘</kbd> <kbd>N</kbd> ouvre une nouvelle fiche. Choisis son type et le modèle se remplit : tu écris en Markdown, <kbd>⌘</kbd> <kbd>P</kbd> montre l'aperçu et <kbd>⌘</kbd> <kbd>S</kbd> enregistre.

### Laisser l'assistant IA compléter la fiche

![L'assistant IA de DBB : on lui donne la cause d'une erreur SSH, il ajoute une section Cause à la fiche, ses ajouts sont surlignés, puis on les garde](docs/demos/assistant-ia.gif)

<kbd>⌘</kbd> <kbd>J</kbd> ouvre la conversation avec l'IA. Donne-lui une erreur, des notes brutes ou une consigne : elle modifie la fiche, et ce qu'elle a écrit reste surligné jusqu'à ce que tu le gardes ou l'annules. Le coût réel s'affiche sous chaque réponse.

### Régler DBB à ton goût

![Les Réglages de DBB : le type « Note de cours » devient « Fiche de révision », puis le verre passe en transparent, visible sur la barre de recherche](docs/demos/reglages.gif)

Renomme les types de fiche (ici, « Note de cours » devient « Fiche de révision ») : la recherche, l'éditeur et l'assistant suivent. Le verre de macOS se règle aussi : dépoli ou transparent, avec sa teinte.

<sub>Démos enregistrées sur macOS avec des fiches d'exemple. La frappe y est parfois accélérée ; les réponses de l'IA, non.</sub>

## Ce que DBB sait faire

- **Barre de recherche globale** : <kbd>⌥ Espace</kbd> sur Mac, <kbd>Alt+Espace</kbd> sur Windows et Linux. Le raccourci se change en un clic dans le menu de l'icône ou dans les Réglages, qui permettent aussi d'enregistrer n'importe quelle autre combinaison.
- **Recherche instantanée** dans les titres, contenus et tags, sans tenir compte des accents ni des majuscules : `cert` trouve « certificat », `#docker` filtre par tag.
- **Tes dernières fiches consultées d'abord** : sans rien taper, la barre propose les fiches dont tu t'es servi (Entrée, « Copier », « Terminal ») ou qui étaient affichées quand tu l'as fermée, la plus récente en haut. Les autres suivent. Chaque ordinateur a les siennes.
- **Entrée copie le premier bloc de code** de la fiche sélectionnée ; chaque bloc a aussi son bouton « Copier ».
- **Un bouton « Terminal » sur chaque commande** : il ouvre le terminal et y écrit la commande, sans la lancer. Tu la relis, puis Entrée. Sur Mac, il utilise Terminal, ou iTerm s'il est déjà ouvert (macOS demande ton accord la première fois) ; sous Windows, PowerShell ; sous Linux, le terminal s'ouvre avec la commande dans le presse-papiers.
- **Des favoris** : un clic sur l'étoile, à droite d'une fiche, la met en favori. L'étoile de la barre de recherche, à côté du <kbd>+</kbd>, n'affiche que tes favoris, et tu peux y chercher en tapant. Connecté à ton serveur, tu retrouves les mêmes sur tous tes ordinateurs.
- **Des sources sur chaque fiche** : joins un PDF, une image, un Word, un PowerPoint ou n'importe quel fichier, avec le bouton « Joindre », en le glissant sur la fiche ou en collant une capture d'écran. Les sources restent épinglées en bas de la fiche, dans l'éditeur comme dans la barre de recherche, et un clic en ouvre l'aperçu : images, PDF, texte, et le contenu des documents Word et PowerPoint. « Ouvrir » les ouvre avec leur app ; si tu modifies le fichier, DBB garde la nouvelle version. Un programme (`.exe`, `.dmg`, `.sh`…) n'est jamais lancé, seulement montré dans son dossier.
- **Commandes et messages en couleurs** : la commande, ses options, les chemins et les variables se distinguent d'un coup d'œil, et les erreurs et avertissements d'un message ressortent.
- **Trois types de fiches** : problème → solution, note de cours, commande. Tu peux les renommer, choisir leur couleur dans la recherche, changer leur modèle (le texte de départ d'une nouvelle fiche) et leur ordre, en les faisant glisser (le premier est celui d'une nouvelle fiche), dans Réglages → Fiches : l'éditeur, la recherche et l'assistant IA suivent. Ces réglages restent sur l'ordinateur ; les fiches déjà écrites ne changent pas. Le contenu s'écrit en Markdown, avec aperçu.
- **Assistant IA** dans l'éditeur (bouton IA de la barre d'outils, ou <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd>), avec **Claude, ChatGPT, Gemini, Mistral, DeepSeek ou Kimi**, ou un modèle qui tourne **sur ton ordinateur avec Ollama** :
  - un panneau de conversation sur tout le côté droit de la fiche, qui garde le fil tant qu'elle est ouverte. Tire le séparateur pour régler sa largeur : DBB la retient, et un double-clic revient à la largeur par défaut ;
  - colle des notes brutes, un message d'erreur ou la sortie d'une commande, demande une modification (« ajoute la cause », « plus court ») ou pose une question : l'IA rédige ou modifie la fiche, ou répond simplement. Ce qu'elle a écrit est **surligné** (fond bleuté et barre dans la marge) : tu gardes ou tu annules en un clic ;
  - le bouton **+** joint des images (PNG, JPEG, GIF, WebP), des PDF ou des fichiers texte ; tu peux aussi les glisser sur le panneau de l'IA ou y coller une capture d'écran (<kbd>⌘/Ctrl</kbd> + <kbd>V</kbd>). L'IA les lit et ils restent dans la conversation, sans être enregistrés nulle part : 20 fichiers et 32 Mo au plus par conversation. Tous les modèles ne lisent pas tout : DBB te prévient avant l'envoi ;
  - pour une nouvelle fiche, DBB cherche d'abord sur ton ordinateur les 5 fiches les plus proches de ta demande et les montre à l'IA (titre, tags et première commande). Si l'une y répond déjà, elle te le dit et tu l'ouvres en un clic, ou tu crées la tienne **quand même**. Une seule fois par conversation, pour environ 300 tokens ;
  - il faut une clé d'API [Claude](https://platform.claude.com/settings/keys), [OpenAI](https://platform.openai.com/api-keys), [Gemini](https://aistudio.google.com/api-keys), [Mistral](https://console.mistral.ai/api-keys), [DeepSeek](https://platform.deepseek.com/api_keys) ou [Kimi](https://platform.kimi.ai/console/api-keys), rangée dans le trousseau du système. L'API est facturée à l'usage, à part des abonnements Claude et ChatGPT. Le fournisseur et le modèle se choisissent dans Réglages → Assistant IA, avec le coût estimé par message ; le coût réel s'affiche sous chaque réponse ;
  - avec [Ollama](https://ollama.com), pas de clé : installe un modèle (`ollama pull gemma4`), et DBB le propose dans Réglages → Assistant IA. C'est gratuit, et tes fiches ne partent pas sur internet. Ollama peut aussi tourner sur un autre ordinateur de ton réseau : donne son adresse.
- **Menu de l'icône** (barre des menus sur Mac, zone de notification ailleurs) : rechercher, nouvelle fiche, choix du raccourci, lancement à l'ouverture de session, nombre de fiches, accès à la base. `dbb --settings` ouvre directement les Réglages, `dbb --new` une nouvelle fiche.
- **Fonctionne hors ligne** : les fiches sont dans une base SQLite sur ton ordinateur. La [synchronisation](#synchroniser-tes-ordinateurs) entre ordinateurs est facultative.
- **Le vrai Liquid Glass sur Mac** (macOS 26 et plus), comme Spotlight : la barre de recherche est une capsule pour le champ et un panneau pour les résultats, qui laissent voir ce qu'il y a derrière. L'éditeur et les Réglages sont faits de la même façon : une capsule de verre en haut (avec les boutons de la fenêtre) et un panneau de verre dessous, qui flottent. Le verre se règle dans Réglages → Apparence : dépoli ou transparent, avec une teinte de 0 à 100 % pour rendre le texte plus lisible. Avant macOS 26, les fenêtres ont un verre dépoli plus léger.
- **Des fenêtres transparentes sous Windows et Linux**, si tu veux : Réglages → Apparence règle la transparence de 0 à 100 %. Sous Windows, un interrupteur floute ce qu'il y a derrière ; sous Linux, le flou appartient au bureau (GNOME, KDE…), une app ne peut pas l'activer. Coupées par défaut.
- **À l'aise sur chaque système** : barre de titre intégrée, Réglages au style de Windows 11 sous Windows, thème clair ou sombre selon le système, animations courtes (coupées si le système demande de réduire les animations), et tout est utilisable au clavier.

## Feuille de route

- [x] **Étape 1** : app locale (raccourci, recherche, saisie)
- [x] **Étape 2** : serveur Rust sur VPS (PostgreSQL), comptes utilisateurs, synchronisation entre ordinateurs ([déploiement](deploy/README.md))
- [x] **Étape 3** : installeurs Mac, Windows et Linux publiés automatiquement, mises à jour intégrées
- [ ] **Étape 4** : connecteur MCP pour que Claude enregistre et retrouve les fiches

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

**Mises à jour.** Ensuite, rien à faire : DBB vérifie au démarrage puis toutes les 6 heures s'il existe une nouvelle version. Si oui, une **pastille orange** apparaît sur son icône dans la barre des menus (dans la zone de notification sous Windows et Linux) : clique sur l'icône, puis sur « Installer la mise à jour… », en tête du menu. DBB la télécharge, l'installe et redémarre. Les Réglages montrent aussi la version installée, avec un bouton pour vérifier tout de suite.

Chaque mise à jour est signée : l'app refuse un fichier qui n'a pas été publié par le projet. Sur Mac, après chaque mise à jour, macOS demande une fois l'accès au trousseau, où DBB range tes clés d'API et ton jeton de synchronisation (tous dans un seul élément) : choisis « Toujours autoriser ». DBB n'étant pas signé par un certificat d'Apple, macOS voit chaque nouvelle version comme une autre app. Sous Linux, préfère l'AppImage pour profiter des mises à jour automatiques.

## Raccourcis

| Où | Touches | Action |
| --- | --- | --- |
| Recherche | <kbd>↑</kbd> <kbd>↓</kbd> | naviguer dans les résultats |
| Recherche | <kbd>Entrée</kbd> | copier la commande de la fiche (ou l'ouvrir si elle n'a pas de code) |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>Entrée</kbd> | modifier la fiche |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nouvelle fiche |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | mettre la fiche sélectionnée en favori, ou l'en retirer |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | afficher les favoris, ou revenir à toutes les fiches |
| Recherche | <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | réglages |
| Recherche | <kbd>Échap</kbd> | effacer la recherche, quitter les favoris, puis fermer |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | enregistrer (une nouvelle fiche se ferme et la barre de recherche revient) |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>Entrée</kbd> | enregistrer et fermer |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | basculer entre écriture et aperçu |
| Éditeur | <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | ouvrir ou fermer la conversation avec l'IA |
| Conversation IA | <kbd>Entrée</kbd> | envoyer le message (<kbd>Maj</kbd> + <kbd>Entrée</kbd> : nouvelle ligne) |

## Synchroniser tes ordinateurs

La synchronisation est facultative : sans elle, DBB marche entièrement en local.

1. Installe un serveur DBB : le guide [deploy/README.md](deploy/README.md) explique tout (Docker Compose, PostgreSQL, nginx pour le HTTPS, sauvegardes). Personne ne peut s'inscrire seul : c'est l'administrateur du serveur qui crée les comptes.
2. Dans DBB, ouvre Réglages → Synchro et connecte-toi avec l'adresse du serveur, ton identifiant et ton mot de passe.

Ensuite, chaque modification part au serveur dans les secondes qui suivent, et les fiches modifiées sur tes autres ordinateurs arrivent au démarrage, à l'ouverture de la barre de recherche et toutes les 5 minutes. Si la même fiche est modifiée sur deux ordinateurs, la modification la plus récente gagne. Sans connexion, DBB marche comme avant. Les sources des fiches suivent aussi, jusqu'à 30 Mo par fichier ; un fichier plus gros reste sur l'ordinateur où tu l'as ajouté, et les autres ne voient que son nom. Il faut pour cela un serveur à jour (0.4.8 ou plus). Les favoris suivent de la même façon, avec un serveur 0.5.2 ou plus. Le jeton de connexion est rangé dans le trousseau du système, avec tes clés d'API.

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
2. Crée le tag de cette version (ici 0.4.8), puis envoie le commit et le tag :

```bash
git tag v0.4.8
```

```bash
git push origin main v0.4.8
```

Le workflow [`Release`](.github/workflows/release.yml) construit DBB pour macOS, Windows et Linux, signe les paquets de mise à jour, puis publie la release une fois les trois systèmes prêts. Les DBB déjà installés la proposent d'eux-mêmes.

**La clé privée qui signe les mises à jour n'est pas dans le dépôt** : elle est dans le secret `TAURI_SIGNING_PRIVATE_KEY` du dépôt GitHub (et sa copie de secours). Sans elle, plus aucune mise à jour ne serait acceptée par les apps installées. Sa clé publique est dans `apps/desktop/src-tauri/tauri.conf.json`.

### Refaire les démos

Les GIF de [`docs/demos`](docs/demos) viennent d'une version de démo construite avec un autre identifiant. Elle a son propre dossier de fiches (`~/Library/Application Support/io.github.thomasdlv0.dbb.demo/`), où l'on met des fiches d'exemple : les tiennes n'y apparaissent jamais. Depuis `apps/desktop` :

```bash
cargo tauri build --debug --bundles app --config '{"identifier":"io.github.thomasdlv0.dbb.demo","productName":"DBB Demo"}'
```

Quitte ton DBB pendant les prises : les deux réagiraient à <kbd>⌥ Espace</kbd>. Attention aussi : la démo partage le trousseau du vrai DBB (clés d'API et jeton de synchronisation), donc n'y touche ni à l'onglet Assistant IA ni à l'onglet Synchro. Et son bouton « Installer la mise à jour » la remplacerait par le vrai DBB : donne-lui une clé publique de mise à jour jetable (créée avec `cargo tauri signer generate`) dans `plugins.updater.pubkey`, pour qu'elle refuse toute mise à jour. Les GIF sont faits avec [gifski](https://gif.ski).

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
| `docs/demos` | les GIF de ce README |

L'interface ne parle qu'aux commandes de l'app native (`src-tauri/src/commands.rs`) ; le Markdown des fiches est affiché sans jamais exécuter de HTML ni de script.

## Où sont mes fiches ?

Dans une base SQLite (`dbb.sqlite3`), dans le dossier de données de l'app :

- macOS : `~/Library/Application Support/io.github.thomasdlv0.dbb/`
- Windows : `%APPDATA%\io.github.thomasdlv0.dbb\`
- Linux : `~/.local/share/io.github.thomasdlv0.dbb/`

Les fichiers joints aux fiches (sources) sont à côté, dans `sources/`, avec leur vrai nom.

Ne range ni mots de passe ni clés d'API dans tes fiches.

## Linux et Wayland

Sous Wayland, certains bureaux bloquent les raccourcis globaux des applications. Dans ce cas, crée un raccourci dans les réglages de ton bureau qui lance la commande `dbb` : si l'app tourne déjà, elle ouvre simplement la barre de recherche.
