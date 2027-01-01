<!-- Écrit par scripts/languages.py : on change README.md ou sa traduction, pas ce fichier. -->

<p align="center">
  <img src="../../assets/icon.svg" width="130" alt="Logo di DBB: una barra di ricerca e il suo pannello">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>I tuoi comandi, le tue soluzioni e i tuoi appunti, a portata di scorciatoia.</strong><br>
  Un'app desktop in dieci lingue, per macOS, Windows e Linux.
</p>

<p align="center">
  <a href="README.de.md"><img src="../../site/images/flag-de.svg" width="20" align="absmiddle" alt=""> Deutsch</a>
  &nbsp;·&nbsp;
  <a href="../../README.md"><img src="../../site/images/flag-en.svg" width="20" align="absmiddle" alt=""> English</a>
  &nbsp;·&nbsp;
  <a href="README.es.md"><img src="../../site/images/flag-es.svg" width="20" align="absmiddle" alt=""> Español</a>
  &nbsp;·&nbsp;
  <a href="../../README.fr.md"><img src="../../site/images/flag-fr.svg" width="20" align="absmiddle" alt=""> Français</a>
  &nbsp;·&nbsp;
  <img src="../../site/images/flag-it.svg" width="20" align="absmiddle" alt=""> <strong>Italiano</strong>
  &nbsp;·&nbsp;
  <a href="README.nl.md"><img src="../../site/images/flag-nl.svg" width="20" align="absmiddle" alt=""> Nederlands</a>
  &nbsp;·&nbsp;
  <a href="README.pl.md"><img src="../../site/images/flag-pl.svg" width="20" align="absmiddle" alt=""> Polski</a>
  &nbsp;·&nbsp;
  <a href="README.pt.md"><img src="../../site/images/flag-pt.svg" width="20" align="absmiddle" alt=""> Português</a>
  &nbsp;·&nbsp;
  <a href="README.ru.md"><img src="../../site/images/flag-ru.svg" width="20" align="absmiddle" alt=""> Русский</a>
  &nbsp;·&nbsp;
  <a href="README.uk.md"><img src="../../site/images/flag-uk.svg" width="20" align="absmiddle" alt=""> Українська</a>
</p>

<p align="center">
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Scarica</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/it/">Sito</a> ·
  <a href="#dbb-in-immagini">Demo</a> ·
  <a href="#che-cosa-sa-fare-dbb">Funzioni</a> ·
  <a href="#scorciatoie-da-tastiera">Scorciatoie</a> ·
  <a href="#i-tuoi-dati">I tuoi dati</a> ·
  <a href="#per-gli-sviluppatori">Sviluppare</a>
</p>

DBB conserva quello che finisci sempre per cercare di nuovo: un comando, un problema e la sua soluzione, degli appunti del corso. Ognuno è una **nota**.

Premi <kbd>⌥ Spazio</kbd> (<kbd>Alt+Spazio</kbd> su Windows e Linux): una barra di ricerca si apre sopra l'app in cui ti trovi. Scrivi qualche lettera, la nota appare, e <kbd>Invio</kbd> copia il comando.

- **Le tue note restano con te.** Sono sul tuo computer, e DBB funziona senza internet e senza account.
- **Un'IA può scriverle con te**, online o direttamente sul tuo computer. Puoi scriverle, o parlarle. È facoltativo.
- **Claude, ChatGPT e altre IA possono cercarci dentro**, se glielo permetti.
- **I tuoi computer possono condividere le stesse note**, con un server tutto tuo. Anche questo è facoltativo.

## DBB in immagini

### Trovare un comando con qualche lettera

![La barra di ricerca di DBB: scrivendo “cert” appare la nota “Renew a Let's Encrypt certificate” con la sua anteprima, poi Invio copia il comando](../demos/en/search.gif)

“cert” trova “certificate” e “certbot”. L'anteprima mostra la nota, e <kbd>Invio</kbd> copia il suo primo blocco di codice, pronto da incollare nel terminale.

### Scrivere una nota

![L'editor di DBB: una nuova nota del tipo Comando, con il titolo, un blocco di codice, l'anteprima Markdown e il salvataggio](../demos/en/editor.gif)

<kbd>⌘ N</kbd> apre una nuova nota. Scegli il tipo, e si inserisce un template. Scrivi in Markdown, <kbd>⌘ P</kbd> mostra l'anteprima e <kbd>⌘ S</kbd> salva.

### Lasciare che l'IA completi una nota

![L'assistente IA di DBB: riceve la causa di un errore SSH e aggiunge una sezione alla nota; le aggiunte sono evidenziate, poi vengono mantenute](../demos/en/assistant.gif)

<kbd>⌘ J</kbd> apre la conversazione con l'IA. Dalle un errore, degli appunti grezzi o un'istruzione: modifica la nota, e quello che ha scritto resta evidenziato finché non lo mantieni o lo annulli.

### Parlare invece di digitare

![La dettatura di DBB: un clic sul microfono, la frase si scrive mentre parli, poi va all'IA, che aggiunge una verifica alla nota](../demos/en/dictation.gif)

Fai clic sul microfono, parla, invia. Il testo si scrive sul tuo computer, e la tua voce non lo lascia mai.

### Configurare DBB a modo tuo

![Le impostazioni di DBB: il tipo “Course note” diventa “Study sheet”, poi la ricerca mostra il nuovo nome](../demos/en/settings.gif)

Rinomina i tipi di nota: qui “Course note” diventa “Study sheet”, e la ricerca si adegua. Da macOS 26 in poi si può regolare anche il vetro delle finestre, satinato o trasparente.

<sub>Le demo usano la vera interfaccia dell'app, in inglese e con note di esempio. La digitazione è accelerata, e le risposte dell'IA sono esempi. La dettatura va alla sua vera velocità, con una voce sintetica.</sub>

## Installare DBB

Scarica il file per il tuo sistema dall'[ultima versione](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| Sistema | File |
| --- | --- |
| **Mac**, con chip Apple o Intel (macOS 11 o successivo) | `DBB_…_universal.dmg`: aprilo e trascina DBB in Applicazioni |
| **Windows** | `DBB_…_x64-setup.exe`: eseguilo |
| **Linux** | `DBB_…_amd64.AppImage`: rendilo eseguibile, poi avvialo |

Per Debian e Ubuntu c'è anche un `.deb`. L'AppImage è la scelta migliore: con lui gli aggiornamenti automatici sono più semplici.

### La prima apertura

Il tuo sistema sarà diffidente, perché DBB non è firmato da un editore riconosciuto: servono un account Apple a pagamento e un certificato per Windows. Lo fai una volta sola:

- **Mac**: chiudi il messaggio, apri Impostazioni di Sistema → Privacy e sicurezza, poi fai clic su “Apri comunque”, in fondo. Oppure, nel Terminale: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: fai clic su “Ulteriori informazioni”, poi su “Esegui comunque”.

[La guida all'installazione](https://thomasdlv0.github.io/dbb-rs/it/install.html) spiega ogni passaggio, sistema per sistema.

### Aggiornamenti

DBB cerca una nuova versione all'avvio, poi ogni 6 ore. Quando ce n'è una, appare un **punto arancione** sulla sua icona, nella barra dei menu su Mac e nell'area di notifica altrove. Fai clic sull'icona, poi su “Installa l'aggiornamento…”: DBB lo scarica, lo installa e si riavvia.

Ogni versione è firmata: l'app rifiuta un file che non sia stato pubblicato dal progetto.

## I primi passi

1. Apri la barra di ricerca con <kbd>⌥ Spazio</kbd> o <kbd>Alt+Spazio</kbd>.
2. Scrivi quello che vuoi annotare, per esempio “svuotare la cache DNS”. Non c'è ancora nulla di simile, quindi <kbd>Invio</kbd> crea una nota con questo titolo.
3. Scegli il tipo “Comando” e scrivi il tuo nel blocco di codice già pronto.
4. Salva con <kbd>⌘ S</kbd> o <kbd>Ctrl+S</kbd>. La barra di ricerca ritorna.
5. La prossima volta scrivi “dns”, poi <kbd>Invio</kbd>: il tuo comando è copiato.

## Che cosa sa fare DBB

### Trovare

- **Ricerca istantanea** nei titoli, nei contenuti e nei tag, senza badare ad accenti e maiuscole. `#docker` mostra solo le note che hanno questo tag.
- **Una ricerca che perdona.** Basta un refuso, una domanda intera o mezza parola: “ngnix” trova Nginx, e “come svuotare il dns” trova “Svuotare la cache DNS”. Succede tutto sul tuo computer, senza IA e gratis.
- **Prima le tue ultime note.** Prima che tu scriva qualcosa, la barra propone quelle che hai guardato per ultime.
- **Una barra che si apre come l'hai lasciata**: la stessa ricerca, la stessa nota selezionata.
- **Preferiti.** La stella di una nota la aggiunge ai tuoi preferiti, e la stella della barra mostra solo i preferiti.
- **Più comandi in una nota.** <kbd>Invio</kbd> copia il primo, <kbd>⌘ 2</kbd> o <kbd>Ctrl+2</kbd> il secondo, e così via fino a 9.
- **Un pulsante “Terminale”** su ogni comando. Scrive il comando nel tuo terminale senza eseguirlo: lo rileggi, poi premi <kbd>Invio</kbd>. Su Mac è Terminale, o iTerm se è aperto; su Windows, PowerShell; su Linux si apre il terminale e il comando è pronto da incollare.
- **Colori utili**: il comando, le sue opzioni e i suoi percorsi si distinguono, e gli errori di un messaggio risaltano.

### Scrivere

- **Tre tipi di nota**, ognuno con il suo template: problema → soluzione, appunti del corso e comando. In Impostazioni → Note cambi il loro nome, il loro colore e il loro template, e li trascini per cambiarne l'ordine. Una nuova nota inizia con il primo.
- **Markdown con anteprima**: titoli, elenchi, grassetto, blocchi di codice.
- **File allegati**, che DBB chiama fonti: PDF, immagini, Word, PowerPoint o qualsiasi altra cosa. Rilasciali sulla nota, incolla uno screenshot o fai clic su “Allega”. Un clic ne mostra l'anteprima: immagini, PDF, file di testo, documenti Word e PowerPoint. Un programma non viene mai eseguito, solo mostrato nella sua cartella.
- **Una bozza automatica.** Se il computer si spegne mentre scrivi, la tua nota torna come l'avevi lasciata.
- **Un cestino.** Una nota eliminata ci resta 30 giorni, con i suoi file allegati, in Impostazioni → Note.
- **Esportazione e importazione**, in Impostazioni → Note. L'esportazione mette tutte le tue note in un archivio ZIP, con un file Markdown per nota e i loro file allegati. L'importazione lo rilegge, su questo computer o su un altro, senza creare duplicati.

### Farsi aiutare da un'IA

Nell'editor, <kbd>⌘ J</kbd> o <kbd>Ctrl+J</kbd> apre una conversazione accanto alla tua nota. Puoi:

- incollare appunti grezzi, un messaggio di errore o l'output di un comando, e lasciare che l'IA ne faccia una nota;
- chiedere una modifica, come “aggiungi la causa” o “più corta”;
- fare una domanda, senza toccare la nota;
- allegare immagini, PDF o file di testo, a seconda di quello che il modello sa leggere.

Quello che scrive l'IA è evidenziato: lo mantieni o lo annulli con un clic. E se chiedi una nota che hai già, te lo dice e ti propone di aprirla.

Scegli la tua IA in Impostazioni → Assistente IA:

| IA | Che cosa ti serve |
| --- | --- |
| Claude | una [chiave API Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | una [chiave API OpenAI](https://platform.openai.com/api-keys) |
| Gemini | una [chiave API Google](https://aistudio.google.com/api-keys) |
| Mistral | una [chiave API Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | una [chiave API DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | una [chiave API Kimi](https://platform.kimi.ai/console/api-keys) |
| **Un modello sul tuo computer** | [Ollama](https://ollama.com) e un modello, per esempio con `ollama pull gemma4`. È gratis, e nulla passa da internet |

Una chiave API si paga in base all'uso, a parte rispetto agli abbonamenti Claude o ChatGPT. DBB mostra il prezzo stimato di un messaggio, poi il prezzo reale sotto ogni risposta.

### Dettare i tuoi messaggi

Nella conversazione con l'IA, un microfono scrive quello che dici mentre parli. Tutto avviene sul tuo computer: la tua voce non lo lascia mai, ed è gratis.

Attivalo in Impostazioni → Assistente IA → Dettatura. DBB scarica un modello da 485 MB, una volta sola. Scegli la lingua che parli, tra le dieci, e non parte nulla finché non invii il messaggio.

Se il tuo computer non riesce a starti dietro, tutto il testo arriva quando smetti di parlare. Serve un Mac con chip Apple, oppure un processore Intel o AMD con AVX2, presente nella maggior parte dal 2013. Il modello è [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b), di NVIDIA, e il motore è [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Aprire le tue note ad altre IA

Claude, ChatGPT e altre app di IA possono cercare, leggere e scrivere le tue note. Chiedi loro “che cosa avevo annotato sul certificato del server?” o “fai una nota di quello che abbiamo appena risolto”, con il tuo solito abbonamento e senza chiave API.

In Impostazioni → Assistente IA, sotto “Le tue note in altre IA”, fai clic sulla tua app:

| App | Che cosa resta da fare |
| --- | --- |
| Claude, l’app desktop | confermare l'installazione in Claude |
| ChatGPT, l’app desktop | chiuderla e riaprirla. Viene aggiunto anche per Codex |
| LM Studio e VS Code | confermare nell'app |
| Un’altra, come Cursor o Jan | incollare nelle sue impostazioni MCP quello che DBB ha appena copiato |

Con Claude Code, su Mac: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

L'app parla direttamente con DBB sul tuo computer, anche quando DBB non è aperto. Poi un'IA online invia al suo fornitore le note che ha letto, come il resto della conversazione. Un modello di LM Studio non invia nulla. Nessuna può eliminare una nota, e quando una di loro ne modifica una, la versione precedente resta 30 giorni nel cestino.

Le versioni web e mobili di queste IA non vedono le tue note: non hanno accesso al tuo computer.

### Adattarlo ai tuoi gusti

- **La scorciatoia** si cambia in Impostazioni → Generale, o dall'icona di DBB. Puoi registrare la combinazione che vuoi.
- **L'aspetto** si regola in Impostazioni → Aspetto:

  | Sistema | Che cosa puoi regolare |
  | --- | --- |
  | macOS 26 e successivi | il vero Liquid Glass, satinato o trasparente, e la sua tinta |
  | macOS precedenti | un vetro satinato, attivo o no |
  | Windows | la trasparenza delle finestre, da 0 a 100%, e la sfocatura |
  | Linux | la trasparenza delle finestre, da 0 a 100% |

- **Il tema**, chiaro o scuro, segue il tuo sistema.
- **La lingua** anche, e ce ne sono dieci: francese, inglese, italiano, olandese, polacco, portoghese, russo, spagnolo, tedesco e ucraino. Puoi sceglierne un'altra in Impostazioni → Generale. Le tue note non vengono mai tradotte, e l'IA risponde nella lingua in cui le scrivi. Le traduzioni sono scritte con un'IA: se una frase suona male, [segnalala](https://github.com/ThomasDlv0/dbb-rs/issues).
- **L'icona di DBB**, nella barra dei menu o nell'area di notifica, apre la ricerca, una nuova nota o le impostazioni, e permette di aprire DBB all'accesso.

## Scorciatoie da tastiera

<kbd>⌘</kbd> su Mac, <kbd>Ctrl</kbd> su Windows e Linux. Tutta l'app si usa dalla tastiera.

**Nella barra di ricerca**

| Tasti | Azione |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | scegliere una nota |
| <kbd>Invio</kbd> | copiare il comando, o aprire la nota se non ne ha |
| <kbd>⌘/Ctrl</kbd> + da <kbd>2</kbd> a <kbd>9</kbd> | copiare un altro comando della nota: il secondo, il terzo… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Invio</kbd> | modificare la nota |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nuova nota, con quello che hai scritto come titolo se non corrisponde a nulla |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | aggiungere la nota ai preferiti, o toglierla |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | mostrare i preferiti, o tutte le note |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | aprire le impostazioni |
| <kbd>Esc</kbd> | cancellare la ricerca, poi uscire dai preferiti, poi chiudere |

**Nell'editor**

| Tasti | Azione |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | salvare |
| <kbd>⌘/Ctrl</kbd> + <kbd>Invio</kbd> | salvare e chiudere |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | passare dalla scrittura all'anteprima |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | aprire o chiudere la conversazione con l'IA |
| <kbd>⌘/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | dettare un messaggio all'IA, o terminare la dettatura |
| <kbd>Invio</kbd>, nella conversazione | inviare il messaggio (<kbd>Maiusc</kbd> + <kbd>Invio</kbd> per una nuova riga) |
| <kbd>Esc</kbd> | terminare la dettatura o fermare l'IA, poi chiudere la conversazione, poi la nota |

## Sincronizzare i tuoi computer

Se hai più computer, un piccolo server tutto tuo può dare a tutti le stesse note.

1. **Installa il server** seguendo [la sua guida](https://thomasdlv0.github.io/dbb-rs/server.html) (in inglese): Docker, PostgreSQL, HTTPS e backup. Nessuno può registrarsi da solo: gli account li crei tu.
2. **Connetti ogni computer** in Impostazioni → Sincronizzazione, con l'indirizzo del server, il tuo nome utente e la tua password.

Il resto è automatico:

- Quello che cambi viene inviato in pochi secondi. Quello che viene dagli altri tuoi computer arriva all'avvio, all'apertura della barra di ricerca e ogni 5 minuti.
- Note, preferiti e file allegati seguono, fino a 30 MB per file. Le impostazioni e le ultime note guardate restano su ogni computer.
- Se una nota cambia su due computer allo stesso tempo, le due modifiche vengono unite. Quando riguardano le stesse righe, resta la più recente, e l'altra viene conservata in una nota a parte, “(altra versione)”.
- Senza connessione, DBB funziona come al solito e recupera più tardi.

Ricordati di tenere aggiornato il server: i file allegati richiedono la versione 0.4.8, i preferiti la 0.5.2.

## I tuoi dati

Le tue note sono in un solo file, `dbb.sqlite3` (un database SQLite). I file allegati sono accanto, nella cartella `sources`, con i loro veri nomi.

| Sistema | Cartella |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Le tue chiavi API e la connessione al server sono nel portachiavi del sistema, mai in questo file. **Non è cifrato: non mettere password o chiavi API nelle tue note.**

Ecco tutto quello che DBB invia su internet:

| Quando | Che cosa | A chi |
| --- | --- | --- |
| cerca un aggiornamento | nulla delle tue note | GitHub |
| scrivi a un'IA online | la nota aperta, i tuoi tipi di nota, la conversazione e i file che le alleghi. Per una nuova nota, anche estratti delle 5 note più simili, per vedere se esiste già | l'IA che hai scelto |
| attivi la dettatura | niente delle tue note, né la tua voce: DBB scarica il suo modello, una volta sola | Hugging Face |
| un'IA che hai collegato legge le tue note | nulla da parte di DBB: è l'app di quell'IA a inviare le note che ha letto | il fornitore di quell'app |
| accedi a un server DBB | le tue note, i tuoi preferiti e i tuoi file allegati | il tuo server |

DBB non invia nessuna statistica d'uso.

## Se qualcosa non va

- **macOS chiede l'accesso al portachiavi dopo un aggiornamento.** Scegli “Sempre”. DBB non ha un certificato Apple, quindi macOS vede ogni versione come una nuova app.
- **macOS chiede di nuovo il microfono dopo un aggiornamento.** Il motivo è lo stesso: autorizzalo di nuovo.
- **macOS chiede se DBB può controllare Terminale.** È per il pulsante “Terminale”, solo la prima volta.
- **La scorciatoia non risponde su Linux.** Con Wayland, alcuni desktop bloccano le scorciatoie delle app. Nelle impostazioni del tuo desktop, crea una scorciatoia che esegua `dbb`: se l'app è già avviata, apre la barra di ricerca. `dbb --new` apre una nuova nota, e `dbb --settings` le impostazioni.
- **Non c'è sfocatura su Linux.** Dipende dal desktop (GNOME, KDE…): un'app non può attivarla da sola.
- **La sfocatura non si vede su Windows.** Controlla “Effetti di trasparenza” in Impostazioni → Personalizzazione → Colori. Windows la disattiva anche con il risparmio batteria e quando la finestra non è in primo piano.
- **Claude o ChatGPT non vede le tue note.** Chiudi l'app e riaprila. Se nel frattempo hai spostato DBB, fai di nuovo clic sul pulsante di quell'app in Impostazioni → Assistente IA.
- **Ollama non risponde.** Controlla che sia avviato. Se gira su un altro computer della tua rete, indica il suo indirizzo in Impostazioni → Assistente IA.

## Per gli sviluppatori

Come compilare, testare e pubblicare DBB è spiegato [nel README in inglese](../../README.md#for-developers).

## Licenza

DBB è open source, con la [licenza MIT](../../LICENSE). Puoi usare, modificare e condividere il suo codice, anche in un prodotto a pagamento, purché conservi l'avviso di copyright e il testo della licenza.

Due cose non ne fanno parte: i loghi dei fornitori di IA, che appartengono ai loro marchi ([dettagli](../../apps/desktop/src/logos.rs)), e il font del sito, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), con la [SIL Open Font License](../../site/fonts/OFL.txt).
