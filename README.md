<p align="center">
  <img src="assets/icon.svg" width="130" alt="DBB's logo: a search bar and its panel">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Your commands, your fixes and your course notes, one keyboard shortcut away.</strong><br>
  A desktop app in ten languages, for macOS, Windows and Linux.
</p>

<p align="center">
  <a href="docs/readme/README.de.md"><img src="site/images/flag-de.svg" width="20" align="absmiddle" alt=""> Deutsch</a>
  &nbsp;·&nbsp;
  <img src="site/images/flag-en.svg" width="20" align="absmiddle" alt=""> <strong>English</strong>
  &nbsp;·&nbsp;
  <a href="docs/readme/README.es.md"><img src="site/images/flag-es.svg" width="20" align="absmiddle" alt=""> Español</a>
  &nbsp;·&nbsp;
  <a href="README.fr.md"><img src="site/images/flag-fr.svg" width="20" align="absmiddle" alt=""> Français</a>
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
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Download</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/">Website</a> ·
  <a href="#see-it-in-action">Demos</a> ·
  <a href="#what-dbb-can-do">Features</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#your-data">Your data</a> ·
  <a href="#for-developers">Develop</a>
</p>

DBB keeps what you always end up looking for again: a command, a problem and its fix, a course note. Each one is a **note**.

Press <kbd>⌥ Space</kbd> (<kbd>Alt+Space</kbd> on Windows and Linux): a search bar opens on top of the app you're in. Type a few letters, the note appears, and <kbd>Enter</kbd> copies the command.

- **Your notes stay with you.** They're on your computer, and DBB works with no internet and no account.
- **An AI can write them with you**, online or right on your computer. You can type to it, or speak. It's optional.
- **Claude, ChatGPT and other AIs can search them**, if you let them.
- **Your computers can share the same notes**, with a server of your own. That's optional too.

## See it in action

### Find a command in a few letters

![DBB's search bar: typing “cert” shows the note “Renew a Let's Encrypt certificate” with its preview, then Enter copies the command](docs/demos/en/search.gif)

“cert” finds “certificate” and “certbot”. The preview shows the note, and <kbd>Enter</kbd> copies its first code block, ready to paste into the terminal.

### Write a note

![DBB's editor: a new note of the Command type, with its title, a code block, the Markdown preview, then saving](docs/demos/en/editor.gif)

<kbd>⌘ N</kbd> opens a new note. Choose its type, and a template fills in. You write in Markdown, <kbd>⌘ P</kbd> shows the preview and <kbd>⌘ S</kbd> saves.

### Let the AI complete a note

![DBB's AI assistant: given the cause of an SSH error, it adds a Cause section to the note, its additions are highlighted, then they are kept](docs/demos/en/assistant.gif)

<kbd>⌘ J</kbd> opens the conversation with the AI. Give it an error, rough notes or an instruction: it edits the note, and what it wrote stays highlighted until you keep it or undo it.

### Speak instead of typing

![DBB's dictation: a click on the microphone, the sentence writes itself as you speak, then it goes to the AI, which adds a check to the note](docs/demos/en/dictation.gif)

Click the microphone, speak, send. The text is written on your computer, and your voice never leaves it.

### Set DBB up your way

![DBB's settings: the “Course note” type becomes “Study sheet”, then the search shows the new name](docs/demos/en/settings.gif)

Rename the note types: here, “Course note” becomes “Study sheet”, and the search follows. On macOS 26 and later, the glass of the windows can be adjusted too, frosted or clear.

<sub>Demos played by the app's own interface, with sample notes. Typing is sped up, and the AI's replies are examples. Dictation runs at its real speed, with a synthetic voice.</sub>

## Install DBB

Download the file for your system from the [latest version](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| System | File |
| --- | --- |
| **Mac**, Apple silicon or Intel (macOS 11 or later) | `DBB_…_universal.dmg`: open it and drag DBB into Applications |
| **Windows** | `DBB_…_x64-setup.exe`: run it |
| **Linux** | `DBB_…_amd64.AppImage`: make it executable, then run it |

For Debian and Ubuntu, there's also a `.deb`. The AppImage is the better choice: automatic updates are simpler with it.

### The first time you open it

Your system will be wary, because DBB isn't signed by a recognized publisher: that takes a paid Apple account, and a certificate for Windows. You only do this once:

- **Mac**: close the message, open System Settings → Privacy & Security, then click “Open Anyway” at the very bottom. Or, in Terminal: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: click “More info”, then “Run anyway”.

[The installation guide](https://thomasdlv0.github.io/dbb-rs/install.html) covers every step, system by system.

### Updates

DBB looks for a new version at startup, then every 6 hours. When there is one, an **orange dot** appears on its icon, in the menu bar on Mac and in the notification area elsewhere. Click the icon, then “Install the update…”: DBB downloads it, installs it and restarts.

Every version is signed: the app refuses a file that wasn't published by the project.

## Your first steps

1. Open the search bar with <kbd>⌥ Space</kbd> or <kbd>Alt+Space</kbd>.
2. Type what you want to note down, for example “flush the DNS cache”. Nothing matches yet, so <kbd>Enter</kbd> creates a note with this title.
3. Choose the “Command” type, and write yours in the code block that's already there.
4. Save with <kbd>⌘ S</kbd> or <kbd>Ctrl+S</kbd>. The search bar comes back.
5. Next time, type “dns”, then <kbd>Enter</kbd>: your command is copied.

## What DBB can do

### Find

- **Instant search** in titles, contents and tags, whatever the accents and capitals. `#docker` only shows the notes that have this tag.
- **A forgiving search.** A typo, a whole question or half a word is enough: “ngnix” finds Nginx, and “how do I flush dns” finds “Flush the DNS cache”. It all happens on your computer, with no AI and at no cost.
- **Your latest notes first.** Before you type anything, the bar offers the ones you looked at last.
- **A bar that opens the way you left it**: same search, same note selected.
- **Favorites.** A note's star adds it to your favorites, and the bar's star shows only your favorites.
- **Several commands in one note.** <kbd>Enter</kbd> copies the first, <kbd>⌘ 2</kbd> or <kbd>Ctrl+2</kbd> the second, and so on up to 9.
- **A “Terminal” button** on every command. It types the command in your terminal without running it: you read it over, then press <kbd>Enter</kbd>. On Mac, that's Terminal, or iTerm if it's open; on Windows, PowerShell; on Linux, the terminal opens and the command is ready to paste.
- **Useful colors**: the command, its options and its paths stand apart, and the errors in a message stand out.

### Write

- **Three types of notes**, each with its template: problem → fix, course note and command. In Settings → Notes, you change their name, their color and their template, and drag them to change their order. A new note starts with the first one.
- **Markdown with a preview**: headings, lists, bold text, code blocks.
- **Attached files**, which DBB calls sources: PDF, images, Word, PowerPoint or anything else. Drop them on the note, paste a screenshot or click “Attach”. One click previews them: images, PDFs, text files, Word and PowerPoint documents. A program is never run, only shown in its folder.
- **An automatic draft.** If your computer turns off while you're writing, your note comes back the way you left it.
- **A trash.** A deleted note stays there for 30 days, with its attached files, in Settings → Notes.
- **Export and import**, in Settings → Notes. The export puts all your notes in a ZIP archive, with one Markdown file per note and their attached files. The import reads it back, on this computer or another one, without creating duplicates.

### Get help from an AI

In the editor, <kbd>⌘ J</kbd> or <kbd>Ctrl+J</kbd> opens a conversation next to your note. You can:

- paste rough notes, an error message or the output of a command, and let the AI turn it into a note;
- ask for a change, like “add the cause” or “shorter”;
- ask a question, without touching the note;
- attach images, PDFs or text files, depending on what the model can read.

What the AI writes is highlighted: you keep it or undo it in one click. And if you ask for a note you already have, it tells you and offers to open it.

Choose your AI in Settings → AI assistant:

| AI | What you need |
| --- | --- |
| Claude | an [Anthropic API key](https://platform.claude.com/settings/keys) |
| ChatGPT | an [OpenAI API key](https://platform.openai.com/api-keys) |
| Gemini | a [Google API key](https://aistudio.google.com/api-keys) |
| Mistral | a [Mistral API key](https://console.mistral.ai/api-keys) |
| DeepSeek | a [DeepSeek API key](https://platform.deepseek.com/api_keys) |
| Kimi | a [Kimi API key](https://platform.kimi.ai/console/api-keys) |
| **A model on your computer** | [Ollama](https://ollama.com) and a model, for example with `ollama pull gemma4`. It's free, and nothing goes over the internet |

An API key is billed as you use it, separately from Claude or ChatGPT subscriptions. DBB shows the estimated price of a message, then the real price under each reply.

### Dictate your messages

In the conversation with the AI, a microphone writes what you say as you speak. Everything happens on your computer: your voice never leaves it, and it's free.

Turn it on in Settings → AI assistant → Dictation. DBB downloads a 485 MB model, only once. You choose the language you speak, among the ten, and nothing goes out until you send the message.

If your computer can't keep up, the whole text comes when you stop speaking. You need a Mac with Apple silicon, or an Intel or AMD processor with AVX2, found in most of them since 2013. The model is [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b), by NVIDIA, and the engine [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Open your notes to other AIs

Claude, ChatGPT and other AI apps can search, read and write your notes. You ask them “what did I write down about the server's certificate?” or “make a note of what we just fixed”, with your usual subscription and no API key.

In Settings → AI assistant, under “Your notes in other AIs”, click your app:

| App | What's left to do |
| --- | --- |
| Claude, the desktop app | confirm the installation in Claude |
| ChatGPT, the desktop app | quit it, then open it again. It's added for Codex too |
| LM Studio and VS Code | confirm in the app |
| Another one, like Cursor or Jan | paste what DBB just copied into its MCP settings |

With Claude Code, on Mac: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

The app talks to DBB directly on your computer, even when DBB isn't open. An online AI then sends the notes it read to its publisher, like the rest of the conversation. A model in LM Studio sends nothing. None of them can delete a note, and when one of them changes a note, the previous version stays in the trash for 30 days.

The web and mobile versions of these AIs can't see your notes: they have no access to your computer.

### Adapt it to your taste

- **The shortcut** can be changed in Settings → General, or from DBB's icon. You can record any combination you like.
- **The look** is set in Settings → Appearance:

  | System | What you can set |
  | --- | --- |
  | macOS 26 and later | the real Liquid Glass, frosted or clear, and its tint |
  | Older macOS | frosted glass, on or off |
  | Windows | how transparent the windows are, from 0 to 100%, and the blur |
  | Linux | how transparent the windows are, from 0 to 100% |

- **The theme**, light or dark, follows your system.
- **The language** does too. There are ten: Dutch, English, French, German, Italian, Polish, Portuguese, Russian, Spanish and Ukrainian. You can choose another one in Settings → General. Your notes are never translated, and the AI replies in the language you write to it in. The translations are written with an AI: if a sentence sounds wrong, [report it](https://github.com/ThomasDlv0/dbb-rs/issues).
- **DBB's icon**, in the menu bar or the notification area, opens the search, a new note or the settings, and lets you open DBB when you log in.

## Keyboard shortcuts

<kbd>⌘</kbd> on Mac, <kbd>Ctrl</kbd> on Windows and Linux. The whole app works from the keyboard.

**In the search bar**

| Keys | Action |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | choose a note |
| <kbd>Enter</kbd> | copy the command, or open the note if it has none |
| <kbd>⌘/Ctrl</kbd> + <kbd>2</kbd> to <kbd>9</kbd> | copy another command of the note: the second, the third… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | edit the note |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | new note, titled with what you typed if nothing matches it |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | add the note to your favorites, or remove it |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | show your favorites, or all notes |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | open the settings |
| <kbd>Esc</kbd> | clear the search, then leave the favorites, then close |

**In the editor**

| Keys | Action |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | save |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | save and close |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | switch between writing and preview |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | open or close the conversation with the AI |
| <kbd>⌘/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | dictate a message to the AI, or stop dictating |
| <kbd>Enter</kbd>, in the conversation | send the message (<kbd>Shift</kbd> + <kbd>Enter</kbd> for a new line) |
| <kbd>Esc</kbd> | stop dictating or the AI, then close the conversation, then the note |

## Sync your computers

If you have several computers, a small server of your own can give them the same notes.

1. **Install the server** by following [its guide](https://thomasdlv0.github.io/dbb-rs/server.html): Docker, PostgreSQL, HTTPS and backups. Nobody can sign up on their own, you're the one who creates the accounts.
2. **Connect each computer** in Settings → Sync, with the server's address, your username and your password.

The rest is automatic:

- What you change is sent within seconds. What comes from your other computers arrives at startup, when you open the search bar, and every 5 minutes.
- Notes, favorites and attached files follow, up to 30 MB per file. Your settings and the notes you viewed last stay on each computer.
- If a note changes on two computers at once, both changes are combined. When they touch the same lines, the most recent one stays, and the other is kept in a separate note, “(other version)”.
- Without a connection, DBB works as usual and catches up later.

Remember to keep your server up to date: attached files need version 0.4.8, and favorites 0.5.2.

## Your data

Your notes are in a single file, `dbb.sqlite3` (an SQLite database). Attached files are next to it, in the `sources` folder, under their real names.

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Your API keys and your connection to the server are in your system's keychain, never in this file. **It isn't encrypted: don't put passwords or API keys in your notes.**

Here is everything DBB sends over the internet:

| When | What | To whom |
| --- | --- | --- |
| it looks for an update | nothing from your notes | GitHub |
| you write to an online AI | the open note, your note types, the conversation and the files you attach to it. For a new note, also a glimpse of the 5 most similar notes, to see if it already exists | the AI you chose |
| you turn on dictation | nothing from your notes, nor your voice: DBB downloads its model, only once | Hugging Face |
| an AI you connected reads your notes | nothing from DBB: that AI's app is what sends the notes it read | the publisher of that app |
| you sign in to a DBB server | your notes, your favorites and your attached files | your server |

DBB sends no usage statistics.

## If something goes wrong

- **macOS asks for access to the keychain after an update.** Choose “Always Allow”. DBB has no Apple certificate, so macOS sees each version as a new app.
- **macOS asks for the microphone again after an update.** It's for the same reason: allow it again.
- **macOS asks if DBB can control Terminal.** That's for the “Terminal” button, the first time only.
- **The shortcut doesn't respond on Linux.** With Wayland, some desktops block the shortcuts of apps. In your desktop's settings, create a shortcut that runs `dbb`: if the app is already running, it opens the search bar. `dbb --new` opens a new note, and `dbb --settings` the settings.
- **There's no blur on Linux.** It belongs to the desktop (GNOME, KDE…), an app can't turn it on by itself.
- **The blur doesn't show on Windows.** Check “Transparency effects” in Settings → Personalization → Colors. Windows also turns it off in battery saver, and when the window isn't in front.
- **Claude or ChatGPT doesn't see your notes.** Quit the app and open it again. If you moved DBB since then, click that app's button again in Settings → AI assistant.
- **Ollama isn't responding.** Check that it's running. If it runs on another computer on your network, give its address in Settings → AI assistant.

## For developers

DBB is written entirely in Rust, interface included. The comments and the commit messages are in French.

| Folder | Role |
| --- | --- |
| `apps/desktop` | the interface, in [Leptos](https://leptos.dev), compiled to WebAssembly |
| `apps/desktop/src-tauri` | the native app, with [Tauri](https://tauri.app): windows, global shortcut, icon, AI, sync |
| `crates/dbb-store` | the local SQLite database and the full-text search (FTS5) |
| `crates/dbb-mcp` | the connector for other AIs, with [MCP](https://modelcontextprotocol.io): their app runs `dbb --mcp` |
| `crates/dbb-voice` | dictation: the microphone, and the engine that writes what you say, with [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) |
| `crates/dbb-types` | the types shared by the app and the server |
| `crates/dbb-server` | the sync server, with [axum](https://github.com/tokio-rs/axum) and PostgreSQL |
| `deploy` | how the server is installed: Docker Compose, nginx, backups |
| `site` | [the website](https://thomasdlv0.github.io/dbb-rs/) and its docs, with a folder for each language except English: HTML, CSS and JavaScript, with nothing to compile |
| `docs` | the README in the other languages, the demos, and [an example of using the server's API](docs/lifeos-recuperer-les-fiches-dbb.md) from another app (in French) |
| `assets` | the logo and the menu bar icon |
| `scripts` | the tool that writes the website and the README in the other languages, and its translations |

The interface only talks to the [native app's commands](apps/desktop/src-tauri/src/commands.rs). The Markdown of the notes is displayed without ever running any HTML or script.

### Run the project

You need [Rust](https://rustup.rs) with the WebAssembly target, [Trunk](https://trunk-rs.github.io/trunk/) and the Tauri CLI:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
```

> [!NOTE]
> Use a version of Rust between 1.85 and 1.100. With 1.101, `wasm-opt` refuses the compiled interface. The published versions are built with 1.100.1.

On Linux, add [Tauri's dependencies](https://tauri.app/start/prerequisites/), `libdbus-1-dev`, for the keychain, and `libasound2-dev`, for the microphone.

Then, from `apps/desktop`:

```bash
cargo tauri dev      # the app, in development mode
cargo tauri build    # the installer for your system, without dictation
trunk serve          # the interface alone in the browser, with sample notes
```

- `cargo tauri dev` uses the same notes as your installed DBB: quit it first.
- `trunk serve` answers on <http://localhost:1420>. Add `?platform=windows` or `?platform=linux` to the address to see how it looks on the other systems, and `?lang=de`, for example, to choose the language.

### Build the dictation

The dictation engine is a program of its own, `dbb-voice`, shipped next to the app: everything else builds without it. It needs [CMake](https://cmake.org) and a C++ compiler.

To dictate with `cargo tauri dev`, build it once:

```bash
cargo build -p dbb-voice --features engine
```

To put it in the installer, run `scripts/voice-engine.sh`, then, from `apps/desktop`:

```bash
cargo tauri build --config src-tauri/tauri.voice.conf.json
```

### Write text for the app

DBB exists in ten languages. French and English are written side by side in the code, with the macros of [`dbb-types`](crates/dbb-types/src/lang.rs): `t!("Fermer", "Close")`, or `tf!("{count} fiches", "{count} notes", count)` when it contains values. French comes first.

The eight other languages each have [their file](crates/dbb-types/src/lang), where the English text is followed by its translation: `("Close", "Schließen")`. A word that agrees with a number gives each of its forms: `{count|Notiz|Notizen}`. A text that isn't translated yet appears in English, and `cargo test -p dbb-types` lists it.

A language is more than its texts. DBB also knows the letters people type differently ([`letters.rs`](crates/dbb-types/src/letters.rs): `usluga` finds `usługa`), the small words that say nothing about a note ([`search.rs`](crates/dbb-store/src/search.rs)), and those that announce an error in a terminal ([`highlight.rs`](apps/desktop/src/highlight.rs)).

The server always answers in French: the app [translates its messages](apps/desktop/src-tauri/src/server_messages.rs), and a test checks that none is missing.

### Correct a translation

- **In the app**: change the sentence in the file of its language, in [`crates/dbb-types/src/lang`](crates/dbb-types/src/lang).
- **On the website or in the README**: change it in [`scripts/languages`](scripts/languages), then run `python3 scripts/languages.py`. It writes the pages again from the English ones, and tells you if a translation is missing.

The French website and README are written by hand, like the English ones: a change goes in both. The server guide and this section only exist in English and French.

### Test

```bash
cargo test                              # the storage, the search and the server
cargo test -p dbb-ui -p dbb-desktop     # the interface and the native app
cargo test -p dbb-voice                 # dictation, with a pretend microphone and engine
cargo fmt --all --check
cargo clippy -p dbb-ui --target wasm32-unknown-unknown -- -D warnings
```

The tests of the server's API need a throwaway PostgreSQL database:

```bash
DBB_TEST_DATABASE_URL=postgres://user@localhost:5432/postgres cargo test -p dbb-server
```

### Publish a version

1. Raise `version` in the `Cargo.toml` at the root, then run `cargo update --workspace`.
2. Commit, then push the commit and its tag, which must carry the same version:

```bash
git tag vX.Y.Z
git push origin main vX.Y.Z
```

The [Release](.github/workflows/release.yml) workflow builds DBB for the three systems, signs the packages, checks them and publishes the version when everything is ready. Installed copies of DBB offer it on their own.

Once the version is out, `python3 scripts/site_version.py` writes its number and the size of its files in the website's pages, for visitors without JavaScript.

The private key that signs the updates isn't in the repository. It's in the GitHub secret `TAURI_SIGNING_PRIVATE_KEY`, with a backup copy elsewhere: without it, installed apps would refuse any update.

### Redo the demos

The GIFs in [`docs/demos/en`](docs/demos/en) play the interface alone in a browser, with sample notes and the app's real search. Those of the French README are in [`docs/demos`](docs/demos).

To film the app itself, with the glass of macOS for example, use a copy of DBB that has its own folder of notes, `io.github.thomasdlv0.dbb.demo`: yours never appear in it. From `apps/desktop`:

```bash
cargo tauri build --debug --bundles app --config '{"identifier":"io.github.thomasdlv0.dbb.demo","productName":"DBB Demo"}'
```

Four precautions:

- Quit your DBB while recording: both would react to the same shortcut.
- Cover the whole screen with a plain background: what is behind the glass shows through it.
- Don't touch the AI assistant and Sync tabs: the copy shares the keychain of your real DBB.
- Don't install an update, it would replace the copy with the real DBB. To prevent it, give the copy a throwaway key in `plugins.updater.pubkey`, created with `cargo tauri signer generate`.

The GIFs are made with [gifski](https://gif.ski).

## License

DBB is open source, under the [MIT license](LICENSE). You can use, change and share its code, even in a paid product, as long as you keep the copyright notice and the license text.

Two things aren't covered by it: the logos of the AI providers, which belong to their brands ([details](apps/desktop/src/logos.rs)), and the website's font, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), under the [SIL Open Font License](site/fonts/OFL.txt).
