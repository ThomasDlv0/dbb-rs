<p align="center">
  <img src="assets/icon.svg" width="130" alt="Le logo de DBB : une barre de recherche et son panneau">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Tes commandes, tes solutions et tes cours, à un raccourci clavier.</strong><br>
  Une app de bureau en dix langues, pour macOS, Windows et Linux.
</p>

<p align="center">
  <a href="docs/readme/README.de.md"><img src="site/images/flag-de.svg" width="20" align="absmiddle" alt=""> Deutsch</a>
  &nbsp;·&nbsp;
  <a href="README.md"><img src="site/images/flag-en.svg" width="20" align="absmiddle" alt=""> English</a>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.es.md"><img src="site/images/flag-es.svg" width="20" align="absmiddle" alt=""> Español</a>
  &nbsp;·&nbsp;
  <img src="site/images/flag-fr.svg" width="20" align="absmiddle" alt=""> <strong>Français</strong>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.it.md"><img src="site/images/flag-it.svg" width="20" align="absmiddle" alt=""> Italiano</a>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.nl.md"><img src="site/images/flag-nl.svg" width="20" align="absmiddle" alt=""> Nederlands</a>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.pl.md"><img src="site/images/flag-pl.svg" width="20" align="absmiddle" alt=""> Polski</a>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.pt.md"><img src="site/images/flag-pt.svg" width="20" align="absmiddle" alt=""> Português</a>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.ru.md"><img src="site/images/flag-ru.svg" width="20" align="absmiddle" alt=""> Русский</a>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.uk.md"><img src="site/images/flag-uk.svg" width="20" align="absmiddle" alt=""> Українська</a>
</p>

<p align="center">
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Télécharger</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/fr/">Site</a> ·
  <a href="#en-images">Démos</a> ·
  <a href="#ce-que-dbb-sait-faire">Fonctions</a> ·
  <a href="#raccourcis-clavier">Raccourcis</a> ·
  <a href="#tes-données">Tes données</a> ·
  <a href="#pour-les-développeurs">Développer</a>
</p>

DBB garde ce que tu finis toujours par rechercher : une commande, un problème et sa solution, une note de cours. Chacune est une **fiche**.

Appuie sur <kbd>⌥ Espace</kbd> (<kbd>Alt+Espace</kbd> sous Windows et Linux) : une barre de recherche s'ouvre par-dessus l'app où tu es. Tape quelques lettres, la fiche apparaît, et <kbd>Entrée</kbd> copie la commande.

- **Tes fiches restent chez toi.** Elles sont sur ton ordinateur, et DBB marche sans internet ni compte.
- **Une IA peut les rédiger avec toi**, en ligne ou directement sur ton ordinateur. Tu peux lui écrire, ou lui parler. C'est facultatif.
- **Claude, ChatGPT et d'autres IA peuvent y chercher**, si tu les y autorises.
- **Tes ordinateurs peuvent partager les mêmes fiches**, avec ton propre serveur. C'est facultatif aussi.

## En images

### Retrouver une commande en quelques lettres

![La barre de recherche de DBB : on tape « cert », la fiche « Renouveler un certificat Let's Encrypt » s'affiche avec son aperçu, puis Entrée copie la commande](docs/demos/recherche.gif)

« cert » trouve « certificat » et « certbot ». L'aperçu montre la fiche, et <kbd>Entrée</kbd> copie son premier bloc de code, prêt à coller dans le terminal.

### Écrire une fiche

![L'éditeur de DBB : une nouvelle fiche de type Commande, avec son titre, un bloc de code, l'aperçu Markdown, puis l'enregistrement](docs/demos/editeur.gif)

<kbd>⌘ N</kbd> ouvre une nouvelle fiche. Choisis son type, et un modèle se remplit. Tu écris en Markdown, <kbd>⌘ P</kbd> montre l'aperçu et <kbd>⌘ S</kbd> enregistre.

### Laisser l'IA compléter une fiche

![L'assistant IA de DBB : on lui donne la cause d'une erreur SSH, il ajoute une section Cause à la fiche, ses ajouts sont surlignés, puis on les garde](docs/demos/assistant-ia.gif)

<kbd>⌘ J</kbd> ouvre la conversation avec l'IA. Donne-lui une erreur, des notes en vrac ou une consigne : elle modifie la fiche, et ce qu'elle a écrit reste surligné jusqu'à ce que tu le gardes ou l'annules.

### Parler au lieu de taper

![La dictée de DBB : on clique sur le micro, la phrase s'écrit pendant qu'on parle, puis elle part à l'IA, qui ajoute une vérification à la fiche](docs/demos/dictee.gif)

Clique sur le micro, parle, envoie. Le texte s'écrit sur ton ordinateur, et ta voix n'en sort pas.

### Régler DBB à ton goût

![Les Réglages de DBB : le type « Note de cours » devient « Fiche de révision », puis la recherche montre le nouveau nom](docs/demos/reglages.gif)

Renomme les types de fiche : ici, « Note de cours » devient « Fiche de révision », et la recherche suit. Le verre de macOS se règle aussi, dépoli ou transparent.

<sub>Démos jouées par l'interface de l'app elle-même, avec des fiches d'exemple. La frappe y est accélérée, et les réponses de l'IA sont des exemples. La dictée va à sa vraie vitesse, avec une voix de synthèse.</sub>

## Installer DBB

Télécharge le fichier de ton système dans la [dernière version](https://github.com/ThomasDlv0/dbb-rs/releases/latest) :

| Système | Fichier |
| --- | --- |
| **Mac**, Apple Silicon ou Intel (macOS 11 et plus) | `DBB_…_universal.dmg` : ouvre-le et glisse DBB dans Applications |
| **Windows** | `DBB_…_x64-setup.exe` : lance-le |
| **Linux** | `DBB_…_amd64.AppImage` : rends-le exécutable, puis lance-le |

Pour Debian et Ubuntu, il y a aussi un `.deb`. L'AppImage est préférable : elle suit plus simplement les mises à jour automatiques.

### Au premier lancement

Ton système va se méfier, car DBB n'est pas signé par un éditeur reconnu : il faudrait un compte payant chez Apple et un certificat pour Windows. À faire une seule fois :

- **Mac** : ferme le message, ouvre Réglages Système → Confidentialité et sécurité, puis clique tout en bas sur « Ouvrir quand même ». Ou, dans le Terminal : `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows** : clique sur « Informations complémentaires », puis sur « Exécuter quand même ».

[Le guide d'installation](https://thomasdlv0.github.io/dbb-rs/fr/installer.html) détaille chaque étape, système par système.

### Les mises à jour

DBB cherche une nouvelle version au démarrage, puis toutes les 6 heures. Quand il y en a une, une **pastille orange** apparaît sur son icône, dans la barre des menus sur Mac et dans la zone de notification ailleurs. Clique sur l'icône, puis sur « Installer la mise à jour… » : DBB la télécharge, l'installe et redémarre.

Chaque version est signée : l'app refuse un fichier qui n'a pas été publié par le projet.

## Tes premiers pas

1. Ouvre la barre de recherche avec <kbd>⌥ Espace</kbd> ou <kbd>Alt+Espace</kbd>.
2. Tape ce que tu veux noter, par exemple « vider le cache DNS ». Rien ne correspond encore, alors <kbd>Entrée</kbd> crée une fiche avec ce titre.
3. Choisis le type « Commande », et écris la tienne dans le bloc de code déjà prêt.
4. Enregistre avec <kbd>⌘ S</kbd> ou <kbd>Ctrl+S</kbd>. La barre de recherche revient.
5. La prochaine fois, tape « dns », puis <kbd>Entrée</kbd> : ta commande est copiée.

## Ce que DBB sait faire

### Retrouver

- **Une recherche instantanée** dans les titres, les contenus et les tags, sans s'occuper des accents ni des majuscules. `#docker` ne montre que les fiches qui ont ce tag.
- **Une recherche qui pardonne.** Une faute de frappe, une question entière ou un bout de mot suffisent : « ngnix » trouve Nginx, et « comment vider le dns » trouve « Vider le cache DNS ». Tout se passe sur ton ordinateur, sans IA et gratuitement.
- **Tes dernières fiches d'abord.** Sans rien taper, la barre propose celles que tu as consultées en dernier.
- **Une barre qui se rouvre comme tu l'as laissée** : même recherche, même fiche choisie.
- **Des favoris.** L'étoile d'une fiche la met en favori, celle de la barre n'affiche que tes favoris.
- **Plusieurs commandes dans une fiche.** <kbd>Entrée</kbd> copie la première, <kbd>⌘ 2</kbd> ou <kbd>Ctrl+2</kbd> la deuxième, et ainsi de suite jusqu'à 9.
- **Un bouton « Terminal »** sur chaque commande. Il l'écrit dans ton terminal sans la lancer : tu la relis, puis tu appuies sur <kbd>Entrée</kbd>. Sur Mac, c'est Terminal, ou iTerm s'il est ouvert ; sous Windows, PowerShell ; sous Linux, le terminal s'ouvre et la commande est prête à coller.
- **Des couleurs utiles** : la commande, ses options et ses chemins se distinguent, et les erreurs d'un message ressortent.

### Écrire

- **Trois types de fiche**, chacun avec son modèle : problème → solution, note de cours et commande. Dans Réglages → Fiches, tu changes leur nom, leur couleur et leur modèle, et tu les glisses pour changer leur ordre. Le premier est celui d'une nouvelle fiche.
- **Du Markdown avec aperçu** : titres, listes, texte en gras, blocs de code.
- **Des fichiers joints**, que DBB appelle des sources : PDF, images, Word, PowerPoint ou autre. Glisse-les sur la fiche, colle une capture d'écran ou clique sur « Joindre ». Un clic en montre l'aperçu : images, PDF, textes, documents Word et PowerPoint. Un programme n'est jamais lancé, seulement montré dans son dossier.
- **Un brouillon automatique.** Si ton ordinateur s'éteint pendant que tu écris, ta fiche revient comme tu l'avais laissée.
- **Une corbeille.** Une fiche supprimée y reste 30 jours, avec ses fichiers joints, dans Réglages → Fiches.
- **Un export et un import**, dans Réglages → Fiches. L'export met toutes tes fiches dans une archive ZIP, avec un fichier Markdown par fiche et leurs fichiers joints. L'import la relit, sur cet ordinateur ou un autre, sans créer de doublon.

### Te faire aider par une IA

Dans l'éditeur, <kbd>⌘ J</kbd> ou <kbd>Ctrl+J</kbd> ouvre une conversation à côté de ta fiche. Tu peux :

- coller des notes en vrac, un message d'erreur ou la sortie d'une commande, pour que l'IA en fasse une fiche ;
- demander une modification, comme « ajoute la cause » ou « plus court » ;
- poser une question, sans toucher à la fiche ;
- joindre des images, des PDF ou des fichiers texte, selon ce que le modèle sait lire.

Ce que l'IA écrit est surligné : tu gardes ou tu annules en un clic. Et si tu demandes une fiche que tu as déjà, elle te le dit et te propose de l'ouvrir.

Choisis ton IA dans Réglages → Assistant IA :

| IA | Ce qu'il te faut |
| --- | --- |
| Claude | une [clé d'API Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | une [clé d'API OpenAI](https://platform.openai.com/api-keys) |
| Gemini | une [clé d'API Google](https://aistudio.google.com/api-keys) |
| Mistral | une [clé d'API Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | une [clé d'API DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | une [clé d'API Kimi](https://platform.kimi.ai/console/api-keys) |
| **Un modèle sur ton ordinateur** | [Ollama](https://ollama.com) et un modèle, par exemple avec `ollama pull gemma4`. C'est gratuit, et rien ne part sur internet |

Une clé d'API se paie à l'usage, à part des abonnements à Claude ou à ChatGPT. DBB affiche le prix estimé d'un message, puis le prix réel sous chaque réponse.

### Dicter tes messages

Dans la conversation avec l'IA, un micro écrit ce que tu dis pendant que tu parles. Tout se passe sur ton ordinateur : ta voix n'en sort pas, et c'est gratuit.

Active-le dans Réglages → Assistant IA → Dictée. DBB télécharge un modèle de 485 Mo, une seule fois. Tu choisis la langue que tu parles, parmi les dix, et rien ne part tant que tu n'envoies pas le message.

Si ton ordinateur ne suit pas, tout le texte arrive quand tu arrêtes de parler. Il faut un Mac à puce Apple, ou un processeur Intel ou AMD avec AVX2, présent sur la plupart depuis 2013. Le modèle est [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b), de NVIDIA, et le moteur [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Ouvrir tes fiches à d'autres IA

Claude, ChatGPT et d'autres apps d'IA peuvent chercher, lire et écrire tes fiches. Tu leur demandes « qu'est-ce que j'avais noté sur le certificat du serveur ? » ou « fais une fiche de ce qu'on vient de régler », avec ton abonnement habituel et sans clé d'API.

Dans Réglages → Assistant IA, sous « Tes fiches dans d'autres IA », clique sur ton app :

| App | Ce qu'il te reste à faire |
| --- | --- |
| Claude, l'app de bureau | confirmer l'installation dans Claude |
| ChatGPT, l'app de bureau | la fermer, puis la rouvrir. C'est ajouté pour Codex aussi |
| LM Studio et VS Code | confirmer dans l'app |
| Une autre, comme Cursor ou Jan | coller dans ses réglages MCP ce que DBB vient de copier |

Avec Claude Code, sur Mac : `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

L'app parle directement à DBB sur ton ordinateur, même s'il n'est pas ouvert. Une IA en ligne envoie ensuite à son éditeur les fiches qu'elle a lues, comme le reste de la conversation. Un modèle de LM Studio n'envoie rien. Aucune ne peut supprimer une fiche, et quand l'une d'elles en change une, la version d'avant reste 30 jours dans la corbeille.

Les versions web et mobiles de ces IA ne voient pas tes fiches : elles n'ont pas accès à ton ordinateur.

### L'adapter à tes goûts

- **Le raccourci** se change dans Réglages → Général, ou depuis l'icône de DBB. Tu peux enregistrer la combinaison de ton choix.
- **L'apparence** se règle dans Réglages → Apparence :

  | Système | Ce que tu peux régler |
  | --- | --- |
  | macOS 26 et plus | le vrai Liquid Glass, dépoli ou transparent, et sa teinte |
  | macOS plus ancien | un verre dépoli, à activer ou non |
  | Windows | la transparence des fenêtres, de 0 à 100 %, et le flou |
  | Linux | la transparence des fenêtres, de 0 à 100 % |

- **Le thème**, clair ou sombre, suit celui de ton système.
- **La langue** aussi, parmi dix : allemand, anglais, espagnol, français, italien, néerlandais, polonais, portugais, russe et ukrainien. Tu peux en choisir une dans Réglages → Général. Tes fiches ne sont jamais traduites, et l'IA répond dans la langue où tu lui écris. Les traductions sont écrites avec une IA : si une phrase sonne faux, [signale-la](https://github.com/ThomasDlv0/dbb-rs/issues).
- **L'icône de DBB**, dans la barre des menus ou la zone de notification, ouvre la recherche, une nouvelle fiche ou les Réglages, et permet de lancer DBB à l'ouverture de ta session.

## Raccourcis clavier

<kbd>⌘</kbd> sur Mac, <kbd>Ctrl</kbd> sous Windows et Linux. Toute l'app s'utilise au clavier.

**Dans la barre de recherche**

| Touches | Action |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | choisir une fiche |
| <kbd>Entrée</kbd> | copier la commande, ou ouvrir la fiche si elle n'en a pas |
| <kbd>⌘/Ctrl</kbd> + <kbd>2</kbd> à <kbd>9</kbd> | copier une autre commande de la fiche : la deuxième, la troisième… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Entrée</kbd> | modifier la fiche |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nouvelle fiche, avec ce que tu as tapé pour titre si rien n'y correspond |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | mettre la fiche en favori, ou l'en retirer |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | afficher les favoris, ou toutes les fiches |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | ouvrir les Réglages |
| <kbd>Échap</kbd> | effacer la recherche, puis quitter les favoris, puis fermer |

**Dans l'éditeur**

| Touches | Action |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | enregistrer |
| <kbd>⌘/Ctrl</kbd> + <kbd>Entrée</kbd> | enregistrer et fermer |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | passer de l'écriture à l'aperçu |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | ouvrir ou fermer la conversation avec l'IA |
| <kbd>⌘/Ctrl</kbd> + <kbd>Maj</kbd> + <kbd>M</kbd> | dicter un message à l'IA, ou arrêter la dictée |
| <kbd>Entrée</kbd>, dans la conversation | envoyer le message (<kbd>Maj</kbd> + <kbd>Entrée</kbd> pour aller à la ligne) |
| <kbd>Échap</kbd> | arrêter la dictée ou l'IA, puis fermer la conversation, puis la fiche |

## Synchroniser tes ordinateurs

Si tu as plusieurs ordinateurs, un petit serveur à toi peut leur faire partager les mêmes fiches.

1. **Installe le serveur** en suivant [son guide](deploy/README.md) : Docker, PostgreSQL, HTTPS et sauvegardes. Personne ne peut s'y inscrire seul, c'est toi qui crées les comptes.
2. **Connecte chaque ordinateur** dans Réglages → Synchro, avec l'adresse du serveur, ton identifiant et ton mot de passe.

Le reste est automatique :

- Ce que tu modifies part en quelques secondes. Ce qui vient de tes autres ordinateurs arrive au démarrage, quand tu ouvres la barre de recherche, et toutes les 5 minutes.
- Les fiches, les favoris et les fichiers joints suivent, jusqu'à 30 Mo par fichier. Tes réglages et tes dernières fiches consultées restent propres à chaque ordinateur.
- Si une fiche change sur deux ordinateurs à la fois, les deux modifications sont réunies. Quand elles portent sur les mêmes lignes, la plus récente reste, et l'autre est gardée dans une fiche à part, « (autre version) ».
- Sans connexion, DBB marche comme d'habitude et rattrape son retard ensuite.

Pense à garder ton serveur à jour : les fichiers joints demandent la version 0.4.8, et les favoris la 0.5.2.

## Tes données

Tes fiches sont dans un seul fichier, `dbb.sqlite3` (une base SQLite). Les fichiers joints sont à côté, dans le dossier `sources`, avec leur vrai nom.

| Système | Dossier |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Tes clés d'API et ta connexion au serveur sont dans le trousseau de ton système, jamais dans ce fichier. **Il n'est pas chiffré : ne mets ni mot de passe ni clé d'API dans tes fiches.**

Voici tout ce que DBB envoie sur internet :

| Quand | Quoi | À qui |
| --- | --- | --- |
| il cherche une mise à jour | rien de tes fiches | GitHub |
| tu écris à une IA en ligne | la fiche ouverte, tes types de fiche, la conversation et les fichiers que tu y joins. Pour une nouvelle fiche, aussi un aperçu des 5 fiches les plus proches, pour voir si elle existe déjà | l'IA que tu as choisie |
| tu actives la dictée | rien de tes fiches, ni ta voix : DBB télécharge son modèle, une seule fois | Hugging Face |
| une IA que tu as branchée lit tes fiches | rien de la part de DBB : c'est l'app de cette IA qui envoie les fiches qu'elle a lues | l'éditeur de cette app |
| tu te connectes à un serveur DBB | tes fiches, tes favoris et tes fichiers joints | ton serveur |

DBB n'envoie aucune statistique d'usage.

## En cas de souci

- **macOS demande l'accès au trousseau après une mise à jour.** Choisis « Toujours autoriser ». DBB n'a pas de certificat Apple, donc macOS voit chaque version comme une nouvelle app.
- **macOS redemande l'accès au micro après une mise à jour.** C'est pour la même raison : autorise-le de nouveau.
- **macOS demande si DBB peut contrôler Terminal.** C'est pour le bouton « Terminal », la première fois seulement.
- **Le raccourci ne répond pas sous Linux.** Avec Wayland, certains bureaux bloquent les raccourcis des apps. Dans les réglages de ton bureau, crée un raccourci qui lance `dbb` : si l'app tourne déjà, elle ouvre la barre de recherche. `dbb --new` ouvre une nouvelle fiche, et `dbb --settings` les Réglages.
- **Il n'y a pas de flou sous Linux.** Il appartient au bureau (GNOME, KDE…), une app ne peut pas l'activer elle-même.
- **Le flou ne s'affiche pas sous Windows.** Vérifie « Effets de transparence » dans Paramètres → Personnalisation → Couleurs. Windows le coupe aussi en économie d'énergie, et quand la fenêtre n'est pas au premier plan.
- **Claude ou ChatGPT ne voit pas tes fiches.** Ferme l'app et rouvre-la. Si tu as déplacé DBB depuis, clique de nouveau sur le bouton de cette app dans Réglages → Assistant IA.
- **Ollama ne répond pas.** Vérifie qu'il est lancé. S'il tourne sur un autre ordinateur de ton réseau, donne son adresse dans Réglages → Assistant IA.

## Pour les développeurs

DBB est écrit entièrement en Rust, interface comprise.

| Dossier | Rôle |
| --- | --- |
| `apps/desktop` | l'interface, en [Leptos](https://leptos.dev), compilée en WebAssembly |
| `apps/desktop/src-tauri` | l'app native, avec [Tauri](https://tauri.app) : fenêtres, raccourci global, icône, IA, synchronisation |
| `crates/dbb-store` | la base SQLite locale et la recherche plein texte (FTS5) |
| `crates/dbb-mcp` | le connecteur des autres IA, avec [MCP](https://modelcontextprotocol.io) : leur app lance `dbb --mcp` |
| `crates/dbb-voice` | la dictée : le micro, et le moteur qui écrit ce qu'on dit, avec [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) |
| `crates/dbb-types` | les types partagés par l'app et le serveur |
| `crates/dbb-server` | le serveur de synchronisation, avec [axum](https://github.com/tokio-rs/axum) et PostgreSQL |
| `deploy` | l'installation du serveur : Docker Compose, nginx, sauvegardes |
| `site` | [le site](https://thomasdlv0.github.io/dbb-rs/) et sa documentation, avec un dossier par langue, sauf l'anglais : du HTML, du CSS et du JavaScript, sans rien à compiler |
| `docs` | le README dans les autres langues, les démos, et un [exemple d'utilisation de l'API du serveur](docs/lifeos-recuperer-les-fiches-dbb.md) par une autre app |
| `assets` | le logo et l'icône de la barre des menus |
| `scripts` | l'outil qui écrit le site et le README dans les autres langues, et ses traductions |

L'interface ne parle qu'aux [commandes de l'app native](apps/desktop/src-tauri/src/commands.rs). Le Markdown des fiches s'affiche sans jamais exécuter de HTML ni de script.

### Lancer le projet

Il faut [Rust](https://rustup.rs) avec la cible WebAssembly, [Trunk](https://trunk-rs.github.io/trunk/) et le CLI Tauri :

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
```

> [!NOTE]
> Prends une version de Rust entre 1.85 et 1.100. Avec la 1.101, `wasm-opt` refuse l'interface compilée. Les versions publiées sont construites avec la 1.100.1.

Sous Linux, ajoute les [dépendances de Tauri](https://tauri.app/start/prerequisites/), `libdbus-1-dev`, pour le trousseau, et `libasound2-dev`, pour le micro.

Puis, depuis `apps/desktop` :

```bash
cargo tauri dev      # l'app, en mode développement
cargo tauri build    # l'installeur de ton système, sans la dictée
trunk serve          # l'interface seule dans le navigateur, avec des fiches d'exemple
```

- `cargo tauri dev` utilise les mêmes fiches que ton DBB installé : quitte-le d'abord.
- `trunk serve` répond sur <http://localhost:1420>. Ajoute `?platform=windows` ou `?platform=linux` à l'adresse pour voir l'allure des autres systèmes. `?lang=en` ou `?lang=de`, par exemple, choisit la langue.

### Construire la dictée

Le moteur de dictée est un programme à part, `dbb-voice`, livré à côté de l'app : tout le reste se construit sans lui. Il demande [CMake](https://cmake.org) et un compilateur C++.

Pour dicter avec `cargo tauri dev`, construis-le une fois :

```bash
cargo build -p dbb-voice --features engine
```

Pour l'emballer dans l'installeur, lance `scripts/voice-engine.sh`, puis, depuis `apps/desktop` :

```bash
cargo tauri build --config src-tauri/tauri.voice.conf.json
```

### Écrire un texte de l'app

DBB existe en dix langues. Le français et l'anglais sont écrits côte à côte dans le code, avec les macros de [`dbb-types`](crates/dbb-types/src/lang.rs) : `t!("Fermer", "Close")`, ou `tf!("{count} fiches", "{count} notes", count)` quand il contient des valeurs.

Les huit autres langues ont chacune [leur fichier](crates/dbb-types/src/lang), où le texte anglais est suivi de sa traduction : `("Close", "Schließen")`. Un mot qui s'accorde avec un nombre donne chacune de ses formes : `{count|Notiz|Notizen}`. Un texte pas encore traduit s'affiche en anglais, et `cargo test -p dbb-types` le signale.

Une langue, ce n'est pas que des textes. DBB connaît aussi les lettres que l'on tape autrement ([`letters.rs`](crates/dbb-types/src/letters.rs) : `usluga` trouve `usługa`), les petits mots qui ne disent rien d'une fiche ([`search.rs`](crates/dbb-store/src/search.rs)), et ceux qui annoncent une erreur dans un terminal ([`highlight.rs`](apps/desktop/src/highlight.rs)).

Le serveur, lui, répond toujours en français : l'app [traduit ses messages](apps/desktop/src-tauri/src/server_messages.rs), et un test vérifie qu'il n'en manque aucun.

### Corriger une traduction

- **Dans l'app** : change la phrase dans le fichier de sa langue, dans [`crates/dbb-types/src/lang`](crates/dbb-types/src/lang).
- **Sur le site ou dans le README** : change-la dans [`scripts/languages`](scripts/languages), puis lance `python3 scripts/languages.py`. Il réécrit les pages à partir des pages anglaises, et dit s'il manque une traduction.

Le site et le README français s'écrivent à la main, comme les anglais : un changement se fait dans les deux. Le guide du serveur et cette partie n'existent qu'en français et en anglais.

### Tester

```bash
cargo test                              # le stockage, la recherche et le serveur
cargo test -p dbb-ui -p dbb-desktop     # l'interface et l'app native
cargo test -p dbb-voice                 # la dictée, avec un faux micro et un faux moteur
cargo fmt --all --check
cargo clippy -p dbb-ui --target wasm32-unknown-unknown -- -D warnings
```

Les tests de l'API du serveur ont besoin d'une base PostgreSQL jetable :

```bash
DBB_TEST_DATABASE_URL=postgres://utilisateur@localhost:5432/postgres cargo test -p dbb-server
```

### Publier une version

1. Monte `version` dans le `Cargo.toml` de la racine, puis lance `cargo update --workspace`.
2. Committe, puis envoie le commit et son tag, qui doit porter la même version :

```bash
git tag vX.Y.Z
git push origin main vX.Y.Z
```

Le workflow [Release](.github/workflows/release.yml) construit DBB pour les trois systèmes, signe les paquets, les vérifie et publie la version quand tout est prêt. Les DBB installés la proposent d'eux-mêmes.

Une fois la version en ligne, `python3 scripts/site_version.py` écrit son numéro et la taille de ses fichiers dans les pages du site, pour les visiteurs sans JavaScript.

La clé privée qui signe les mises à jour n'est pas dans le dépôt. Elle est dans le secret GitHub `TAURI_SIGNING_PRIVATE_KEY`, avec une copie de secours ailleurs : sans elle, les apps installées refuseraient toute mise à jour.

### Refaire les démos

Les GIF de [`docs/demos`](docs/demos) jouent l'interface seule dans un navigateur, avec des fiches d'exemple et la vraie recherche. Ceux du README anglais sont dans [`docs/demos/en`](docs/demos/en).

Pour filmer l'app elle-même, avec le verre de macOS par exemple, utilise une copie de DBB qui a son propre dossier de fiches, `io.github.thomasdlv0.dbb.demo` : les tiennes n'y apparaissent jamais. Depuis `apps/desktop` :

```bash
cargo tauri build --debug --bundles app --config '{"identifier":"io.github.thomasdlv0.dbb.demo","productName":"DBB Demo"}'
```

Quatre précautions :

- Quitte ton DBB pendant les prises : les deux réagiraient au même raccourci.
- Couvre tout l'écran d'un fond uni : ce qui est derrière le verre se voit à travers.
- Ne touche ni à l'onglet Assistant IA ni à l'onglet Synchro : la copie partage le trousseau de ton vrai DBB.
- N'installe pas de mise à jour, elle remplacerait la copie par le vrai DBB. Pour l'empêcher, donne-lui une clé jetable dans `plugins.updater.pubkey`, créée avec `cargo tauri signer generate`.

Les GIF sont faits avec [gifski](https://gif.ski).

## Licence

DBB est open source, sous [licence MIT](LICENSE). Tu peux utiliser, modifier et partager son code, même dans un produit payant, à condition de garder la mention de copyright et le texte de la licence.

Elle ne couvre pas deux choses : les logos des IA, qui appartiennent à leurs marques ([détails](apps/desktop/src/logos.rs)), et la police du site, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), sous [SIL Open Font License](site/fonts/OFL.txt).
