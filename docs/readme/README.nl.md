<!-- Écrit par scripts/languages.py : on change README.md ou sa traduction, pas ce fichier. -->

<p align="center">
  <img src="../../assets/icon.svg" width="130" alt="Logo van DBB: een zoekbalk en het bijbehorende paneel">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Je commando's, je oplossingen en je cursusnotities, één sneltoets ver.</strong><br>
  Een desktop-app in tien talen, voor macOS, Windows en Linux.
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
  <a href="README.it.md"><img src="../../site/images/flag-it.svg" width="20" align="absmiddle" alt=""> Italiano</a>
  &nbsp;·&nbsp;
  <img src="../../site/images/flag-nl.svg" width="20" align="absmiddle" alt=""> <strong>Nederlands</strong>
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
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Downloaden</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/nl/">Website</a> ·
  <a href="#dbb-in-beeld">Demo's</a> ·
  <a href="#wat-dbb-kan">Functies</a> ·
  <a href="#sneltoetsen">Sneltoetsen</a> ·
  <a href="#je-gegevens">Je gegevens</a> ·
  <a href="#voor-ontwikkelaars">Ontwikkelen</a>
</p>

DBB bewaart wat je toch altijd weer opnieuw opzoekt: een commando, een probleem met de oplossing, een cursusnotitie. Elk daarvan is een **notitie**.

Druk op <kbd>⌥ Spatie</kbd> (<kbd>Alt+Spatie</kbd> op Windows en Linux): er opent een zoekbalk boven de app waarin je bezig bent. Typ een paar letters, de notitie verschijnt, en <kbd>Enter</kbd> kopieert het commando.

- **Je notities blijven bij jou.** Ze staan op je computer, en DBB werkt zonder internet en zonder account.
- **Een AI kan ze met je schrijven**, online of gewoon op je eigen computer. Je kunt typen, of praten. Dat is optioneel.
- **Claude, ChatGPT en andere AI's kunnen erin zoeken**, als jij dat toestaat.
- **Je computers kunnen dezelfde notities delen**, met een eigen server. Ook dat is optioneel.

## DBB in beeld

### Een commando vinden met een paar letters

![De zoekbalk van DBB: wie “cert” typt, ziet de notitie “Renew a Let's Encrypt certificate” met het voorbeeld, en Enter kopieert het commando](../demos/en/search.gif)

“cert” vindt “certificate” en “certbot”. Het voorbeeld toont de notitie, en <kbd>Enter</kbd> kopieert het eerste codeblok, klaar om in de terminal te plakken.

### Een notitie schrijven

![De editor van DBB: een nieuwe notitie van het type Commando, met de titel, een codeblok, het Markdown-voorbeeld en het opslaan](../demos/en/editor.gif)

<kbd>⌘ N</kbd> opent een nieuwe notitie. Kies het type, en er wordt een sjabloon ingevuld. Je schrijft in Markdown, <kbd>⌘ P</kbd> toont het voorbeeld en <kbd>⌘ S</kbd> slaat op.

### De AI een notitie laten aanvullen

![De AI-assistent van DBB: hij krijgt de oorzaak van een SSH-fout en voegt er een sectie voor toe; de toevoegingen zijn gemarkeerd en worden daarna behouden](../demos/en/assistant.gif)

<kbd>⌘ J</kbd> opent het gesprek met de AI. Geef een fout, ruwe aantekeningen of een instructie: de AI past de notitie aan, en wat hij heeft geschreven blijft gemarkeerd tot je het behoudt of ongedaan maakt.

### Praten in plaats van typen

![De dicteerfunctie van DBB: een klik op de microfoon, de zin verschijnt terwijl je spreekt en gaat dan naar de AI, die een controle aan de notitie toevoegt](../demos/en/dictation.gif)

Klik op de microfoon, spreek en verstuur. De tekst ontstaat op je computer, en je stem verlaat die nooit.

### DBB naar je hand zetten

![De instellingen van DBB: het type “Course note” wordt “Study sheet”, daarna toont de zoekbalk de nieuwe naam](../demos/en/settings.gif)

Hernoem de types notities: hier wordt “Course note” “Study sheet”, en het zoeken volgt. Vanaf macOS 26 kun je ook het glas van de vensters instellen, matglas of helder.

<sub>De demo's gebruiken de echte interface van de app, in het Engels en met voorbeeldnotities. Het typen is versneld, en de antwoorden van de AI zijn voorbeelden. Het dicteren loopt op echte snelheid, met een synthetische stem.</sub>

## DBB installeren

Download het bestand voor je systeem uit de [nieuwste versie](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| Systeem | Bestand |
| --- | --- |
| **Mac**, met Apple-chip of Intel (macOS 11 of nieuwer) | `DBB_…_universal.dmg`: open het en sleep DBB naar Apps |
| **Windows** | `DBB_…_x64-setup.exe`: voer het uit |
| **Linux** | `DBB_…_amd64.AppImage`: maak het uitvoerbaar en start het |

Voor Debian en Ubuntu is er ook een `.deb`. De AppImage is de betere keuze: automatische updates gaan daarmee eenvoudiger.

### De eerste keer openen

Je systeem zal argwanend zijn, want DBB is niet ondertekend door een erkende uitgever: daarvoor heb je een betaald Apple-account nodig, en een certificaat voor Windows. Je doet dit maar één keer:

- **Mac**: sluit de melding, open Systeeminstellingen → Privacy en beveiliging en klik helemaal onderaan op “Open toch”. Of, in Terminal: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: klik op “Meer informatie” en dan op “Toch uitvoeren”.

[De installatiegids](https://thomasdlv0.github.io/dbb-rs/nl/install.html) legt elke stap uit, systeem voor systeem.

### Updates

DBB zoekt bij het opstarten en daarna elke 6 uur naar een nieuwe versie. Als er een is, verschijnt er een **oranje stip** op het pictogram, in de menubalk op de Mac en elders in het systeemvak. Klik op het pictogram en dan op “Update installeren…”: DBB downloadt en installeert de update en start opnieuw.

Elke versie is ondertekend: de app weigert een bestand dat niet door het project is uitgebracht.

## Je eerste stappen

1. Open de zoekbalk met <kbd>⌥ Spatie</kbd> of <kbd>Alt+Spatie</kbd>.
2. Typ wat je wilt noteren, bijvoorbeeld “DNS-cache legen”. Er is nog niets wat erop lijkt, dus <kbd>Enter</kbd> maakt een notitie met deze titel.
3. Kies het type “Commando” en schrijf het jouwe in het codeblok dat er al staat.
4. Sla op met <kbd>⌘ S</kbd> of <kbd>Ctrl+S</kbd>. De zoekbalk komt terug.
5. Typ de volgende keer “dns” en druk op <kbd>Enter</kbd>: je commando is gekopieerd.

## Wat DBB kan

### Vinden

- **Direct zoeken** in titels, inhoud en tags, ongeacht accenten en hoofdletters. `#docker` toont alleen de notities met deze tag.
- **Een zoekfunctie die vergeeft.** Een tikfout, een hele vraag of een half woord is genoeg: “ngnix” vindt Nginx, en “hoe leeg ik de dns” vindt “DNS-cache legen”. Alles gebeurt op je computer, zonder AI en gratis.
- **Je laatste notities eerst.** Voordat je iets typt, toont de balk de notities die je het laatst hebt bekeken.
- **Een balk die opent zoals je hem achterliet**: dezelfde zoekopdracht, dezelfde notitie geselecteerd.
- **Favorieten.** De ster van een notitie voegt hem toe aan je favorieten, en de ster van de balk toont alleen je favorieten.
- **Meerdere commando's in één notitie.** <kbd>Enter</kbd> kopieert het eerste, <kbd>⌘ 2</kbd> of <kbd>Ctrl+2</kbd> het tweede, enzovoort tot en met 9.
- **Een knop “Terminal”** bij elk commando. Hij typt het commando in je terminal zonder het uit te voeren: je leest het na en drukt dan op <kbd>Enter</kbd>. Op de Mac is dat Terminal, of iTerm als die open is; op Windows PowerShell; op Linux opent de terminal en staat het commando klaar om te plakken.
- **Handige kleuren**: het commando, de opties en de paden zijn goed te onderscheiden, en de fouten in een melding vallen op.

### Schrijven

- **Drie types notities**, elk met een eigen sjabloon: probleem → oplossing, cursusnotitie en commando. In Instellingen → Notities wijzig je hun naam, kleur en sjabloon, en sleep je ze in een andere volgorde. Een nieuwe notitie begint met het eerste.
- **Markdown met voorbeeld**: koppen, lijsten, vette tekst, codeblokken.
- **Toegevoegde bestanden**, die DBB bronnen noemt: pdf, afbeeldingen, Word, PowerPoint of iets anders. Zet ze op de notitie neer, plak een schermafbeelding of klik op “Toevoegen”. Eén klik toont een voorbeeld: afbeeldingen, pdf's, tekstbestanden, Word- en PowerPoint-documenten. Een programma wordt nooit uitgevoerd, alleen getoond in zijn map.
- **Een automatisch concept.** Valt je computer uit terwijl je schrijft, dan komt je notitie terug zoals je hem had achtergelaten.
- **Een prullenmand.** Een verwijderde notitie blijft daar 30 dagen staan, met de bijgevoegde bestanden, in Instellingen → Notities.
- **Export en import**, in Instellingen → Notities. De export zet al je notities in een ZIP-archief, met één Markdown-bestand per notitie en de bijgevoegde bestanden. De import leest het weer in, op deze computer of een andere, zonder dubbele notities te maken.

### Hulp van een AI

In de editor opent <kbd>⌘ J</kbd> of <kbd>Ctrl+J</kbd> een gesprek naast je notitie. Je kunt:

- ruwe aantekeningen, een foutmelding of de uitvoer van een commando plakken, en de AI er een notitie van laten maken;
- om een wijziging vragen, zoals “voeg de oorzaak toe” of “korter”;
- een vraag stellen, zonder de notitie aan te raken;
- afbeeldingen, pdf's of tekstbestanden toevoegen, afhankelijk van wat het model kan lezen.

Wat de AI schrijft, is gemarkeerd: je behoudt het of maakt het ongedaan met één klik. En als je om een notitie vraagt die je al hebt, zegt hij dat en stelt hij voor die te openen.

Kies je AI in Instellingen → AI-assistent:

| AI | Wat je nodig hebt |
| --- | --- |
| Claude | een [API-sleutel van Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | een [API-sleutel van OpenAI](https://platform.openai.com/api-keys) |
| Gemini | een [API-sleutel van Google](https://aistudio.google.com/api-keys) |
| Mistral | een [API-sleutel van Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | een [API-sleutel van DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | een [API-sleutel van Kimi](https://platform.kimi.ai/console/api-keys) |
| **Een model op je computer** | [Ollama](https://ollama.com) en een model, bijvoorbeeld met `ollama pull gemma4`. Het is gratis, en er gaat niets over internet |

Een API-sleutel wordt naar gebruik afgerekend, los van de abonnementen van Claude of ChatGPT. DBB toont de geschatte prijs van een bericht, en daarna de werkelijke prijs onder elk antwoord.

### Je berichten dicteren

In het gesprek met de AI schrijft een microfoon op wat je zegt terwijl je spreekt. Alles gebeurt op je computer: je stem verlaat die nooit, en het is gratis.

Zet het aan in Instellingen → AI-assistent → Dicteerfunctie. DBB downloadt een model van 485 MB, maar één keer. Je kiest uit de tien talen welke je spreekt, en er gaat niets weg tot je het bericht verstuurt.

Als je computer je niet kan bijhouden, komt de hele tekst als je stopt met spreken. Je hebt een Mac met Apple-chip nodig, of een Intel- of AMD-processor met AVX2, dat de meeste sinds 2013 hebben. Het model is [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b) van NVIDIA, en de engine is [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Je notities openstellen voor andere AI's

Claude, ChatGPT en andere AI-apps kunnen je notities doorzoeken, lezen en schrijven. Je vraagt ze “wat had ik genoteerd over het certificaat van de server?” of “maak een notitie van wat we net hebben opgelost”, met je gewone abonnement en zonder API-sleutel.

Klik in Instellingen → AI-assistent, onder “Je notities in andere AI's”, op je app:

| App | Wat je nog moet doen |
| --- | --- |
| Claude, de desktop-app | de installatie in Claude bevestigen |
| ChatGPT, de desktop-app | afsluiten en opnieuw openen. Het wordt ook voor Codex toegevoegd |
| LM Studio en VS Code | in de app bevestigen |
| Een andere, zoals Cursor of Jan | in de MCP-instellingen ervan plakken wat DBB net heeft gekopieerd |

Met Claude Code, op Mac: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

De app praat op je computer rechtstreeks met DBB, ook als DBB niet open is. Een online AI stuurt de gelezen notities daarna naar de aanbieder ervan, net als de rest van het gesprek. Een model in LM Studio verstuurt niets. Geen van hen kan een notitie verwijderen, en als een van hen een notitie wijzigt, blijft de vorige versie 30 dagen in de prullenmand.

De web- en mobiele versies van deze AI's zien je notities niet: ze hebben geen toegang tot je computer.

### Aanpassen aan je smaak

- **De sneltoets** wijzig je in Instellingen → Algemeen, of via het pictogram van DBB. Je kunt elke combinatie opnemen die je wilt.
- **Het uiterlijk** stel je in bij Instellingen → Weergave:

  | Systeem | Wat je kunt instellen |
  | --- | --- |
  | macOS 26 en nieuwer | het echte Liquid Glass, matglas of helder, en de tint |
  | oudere versies van macOS | matglas, aan of uit |
  | Windows | de transparantie van de vensters, van 0 tot 100%, en de vervaging |
  | Linux | de transparantie van de vensters, van 0 tot 100% |

- **Het thema**, licht of donker, volgt je systeem.
- **De taal** ook, en er zijn er tien: Duits, Engels, Frans, Italiaans, Nederlands, Oekraïens, Pools, Portugees, Russisch en Spaans. Je kunt een andere kiezen in Instellingen → Algemeen. Je notities worden nooit vertaald, en de AI antwoordt in de taal waarin je schrijft. De vertalingen zijn met een AI geschreven: klinkt een zin verkeerd, [laat het weten](https://github.com/ThomasDlv0/dbb-rs/issues).
- **Het pictogram van DBB**, in de menubalk of het systeemvak, opent de zoekbalk, een nieuwe notitie of de instellingen, en laat je DBB openen bij het inloggen.

## Sneltoetsen

<kbd>⌘</kbd> op de Mac, <kbd>Ctrl</kbd> op Windows en Linux. De hele app werkt met het toetsenbord.

**In de zoekbalk**

| Toetsen | Actie |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | een notitie kiezen |
| <kbd>Enter</kbd> | het commando kopiëren, of de notitie openen als er geen in staat |
| <kbd>⌘/Ctrl</kbd> + <kbd>2</kbd> t/m <kbd>9</kbd> | een ander commando van de notitie kopiëren: het tweede, het derde… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | de notitie bewerken |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nieuwe notitie, met wat je hebt getypt als titel als niets overeenkomt |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | de notitie aan je favorieten toevoegen, of eruit verwijderen |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | je favorieten tonen, of alle notities |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | de instellingen openen |
| <kbd>Esc</kbd> | de zoekopdracht wissen, dan de favorieten verlaten, dan sluiten |

**In de editor**

| Toetsen | Actie |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | opslaan |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | opslaan en sluiten |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | wisselen tussen schrijven en voorbeeld |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | het gesprek met de AI openen of sluiten |
| <kbd>⌘/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | een bericht aan de AI dicteren, of stoppen met dicteren |
| <kbd>Enter</kbd>, in het gesprek | het bericht versturen (<kbd>Shift</kbd> + <kbd>Enter</kbd> voor een nieuwe regel) |
| <kbd>Esc</kbd> | het dicteren of de AI stoppen, dan het gesprek sluiten, dan de notitie |

## Je computers synchroniseren

Heb je meerdere computers, dan kan een kleine eigen server ze allemaal dezelfde notities geven.

1. **Installeer de server** met [de gids](https://thomasdlv0.github.io/dbb-rs/server.html) (in het Engels): Docker, PostgreSQL, HTTPS en back-ups. Niemand kan zichzelf aanmelden, jij maakt de accounts.
2. **Verbind elke computer** in Instellingen → Synchronisatie, met het adres van de server, je gebruikersnaam en je wachtwoord.

De rest gaat vanzelf:

- Wat je wijzigt, wordt binnen enkele seconden verstuurd. Wat van je andere computers komt, komt binnen bij het opstarten, bij het openen van de zoekbalk en elke 5 minuten.
- Notities, favorieten en toegevoegde bestanden gaan mee, tot 30 MB per bestand. Je instellingen en de laatst bekeken notities blijven op elke computer.
- Verandert een notitie tegelijk op twee computers, dan worden beide wijzigingen samengevoegd. Gaan ze over dezelfde regels, dan blijft de recentste staan en komt de andere in een aparte notitie, “(andere versie)”.
- Zonder verbinding werkt DBB zoals altijd en haalt het later de achterstand in.

Vergeet niet je server bij te werken: toegevoegde bestanden vragen versie 0.4.8, en favorieten 0.5.2.

## Je gegevens

Je notities staan in één bestand, `dbb.sqlite3` (een SQLite-database). De toegevoegde bestanden staan ernaast, in de map `sources`, onder hun echte naam.

| Systeem | Map |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Je API-sleutels en je verbinding met de server staan in de sleutelhanger van je systeem, nooit in dit bestand. **Het is niet versleuteld: zet geen wachtwoorden of API-sleutels in je notities.**

Dit is alles wat DBB via internet verstuurt:

| Wanneer | Wat | Naar wie |
| --- | --- | --- |
| er wordt naar een update gezocht | niets uit je notities | GitHub |
| je schrijft aan een online AI | de geopende notitie, je types notities, het gesprek en de bestanden die je toevoegt. Bij een nieuwe notitie ook fragmenten van de 5 meest verwante notities, om te zien of hij al bestaat | de AI die je hebt gekozen |
| je zet de dicteerfunctie aan | niets uit je notities, en ook niet je stem: DBB downloadt zijn model, maar één keer | Hugging Face |
| een AI die je hebt gekoppeld, leest je notities | niets vanuit DBB: de app van die AI verstuurt de notities die hij heeft gelezen | de aanbieder van die app |
| je logt in op een DBB-server | je notities, je favorieten en je toegevoegde bestanden | je server |

DBB verstuurt geen gebruiksstatistieken.

## Als er iets misgaat

- **macOS vraagt na een update om toegang tot de sleutelhanger.** Kies “Sta altijd toe”. DBB heeft geen Apple-certificaat, dus macOS ziet elke versie als een nieuwe app.
- **macOS vraagt na een update opnieuw om de microfoon.** Dat heeft dezelfde reden: sta hem opnieuw toe.
- **macOS vraagt of DBB Terminal mag besturen.** Dat is voor de knop “Terminal”, alleen de eerste keer.
- **De sneltoets reageert niet op Linux.** Met Wayland blokkeren sommige bureaubladomgevingen de sneltoetsen van apps. Maak in de instellingen van je bureaubladomgeving een sneltoets die `dbb` uitvoert: als de app al draait, opent dat de zoekbalk. `dbb --new` opent een nieuwe notitie, en `dbb --settings` de instellingen.
- **Er is geen vervaging op Linux.** Die hoort bij de bureaubladomgeving (GNOME, KDE…): een app kan haar niet zelf aanzetten.
- **De vervaging is niet te zien op Windows.** Controleer “Transparantie-effecten” in Instellingen → Persoonlijke instellingen → Kleuren. Windows zet het ook uit bij batterijbesparing en wanneer het venster niet op de voorgrond staat.
- **Claude of ChatGPT ziet je notities niet.** Sluit de app af en open hem opnieuw. Heb je DBB sindsdien verplaatst, klik dan in Instellingen → AI-assistent nog eens op de knop van die app.
- **Ollama antwoordt niet.** Controleer of het draait. Draait het op een andere computer in je netwerk, vul dan het adres in bij Instellingen → AI-assistent.

## Voor ontwikkelaars

Hoe je DBB bouwt, test en uitbrengt, staat [in de Engelse README](../../README.md#for-developers).

## Licentie

DBB is open source, onder de [MIT-licentie](../../LICENSE). Je mag de code gebruiken, wijzigen en delen, ook in een betaald product, zolang je de copyrightvermelding en de licentietekst bewaart.

Twee dingen vallen er niet onder: de logo's van de AI-aanbieders, die van hun merken zijn ([details](../../apps/desktop/src/logos.rs)), en het lettertype van de website, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), onder de [SIL Open Font License](../../site/fonts/OFL.txt).
