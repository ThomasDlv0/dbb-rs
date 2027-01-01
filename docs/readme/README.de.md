<!-- Écrit par scripts/languages.py : on change README.md ou sa traduction, pas ce fichier. -->

<p align="center">
  <img src="../../assets/icon.svg" width="130" alt="Logo von DBB: eine Suchleiste und ihr Fenster">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Deine Befehle, deine Lösungen und deine Kursnotizen, nur ein Tastenkürzel entfernt.</strong><br>
  Eine Desktop-App in zehn Sprachen, für macOS, Windows und Linux.
</p>

<p align="center">
  <img src="../../site/images/flag-de.svg" width="20" align="absmiddle" alt=""> <strong>Deutsch</strong>
  &nbsp;·&nbsp;
  <a href="../../README.md"><img src="../../site/images/flag-en.svg" width="20" align="absmiddle" alt=""> English</a>
  &nbsp;·&nbsp;
  <a href="README.es.md"><img src="../../site/images/flag-es.svg" width="20" align="absmiddle" alt=""> Español</a>
  &nbsp;·&nbsp;
  <a href="../../README.fr.md"><img src="../../site/images/flag-fr.svg" width="20" align="absmiddle" alt=""> Français</a>
  &nbsp;·&nbsp;
  <a href="README.it.md"><img src="../../site/images/flag-it.svg" width="20" align="absmiddle" alt=""> Italiano</a>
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
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Herunterladen</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/de/">Website</a> ·
  <a href="#dbb-in-bildern">Demos</a> ·
  <a href="#was-dbb-kann">Funktionen</a> ·
  <a href="#tastenkürzel">Tastenkürzel</a> ·
  <a href="#deine-daten">Deine Daten</a> ·
  <a href="#für-entwickler">Entwickeln</a>
</p>

DBB bewahrt auf, was du am Ende doch immer wieder suchst: einen Befehl, ein Problem und seine Lösung, eine Kursnotiz. Jedes davon ist eine **Notiz**.

Drück <kbd>⌥ Leertaste</kbd> (<kbd>Alt+Leertaste</kbd> unter Windows und Linux): Eine Suchleiste öffnet sich über dem Programm, in dem du gerade bist. Tipp ein paar Buchstaben, die Notiz erscheint, und <kbd>Eingabe</kbd> kopiert den Befehl.

- **Deine Notizen bleiben bei dir.** Sie liegen auf deinem Computer, und DBB funktioniert ohne Internet und ohne Konto.
- **Eine KI kann sie mit dir schreiben**, online oder direkt auf deinem Computer. Du kannst ihr schreiben oder mit ihr sprechen. Das ist optional.
- **Claude, ChatGPT und andere KIs können sie durchsuchen**, wenn du es ihnen erlaubst.
- **Deine Computer können dieselben Notizen haben**, mit einem eigenen Server. Auch das ist optional.

## DBB in Bildern

### Einen Befehl mit ein paar Buchstaben finden

![Die Suchleiste von DBB: Die Eingabe „cert“ zeigt die Notiz „Renew a Let's Encrypt certificate“ mit ihrer Vorschau, dann kopiert die Eingabetaste den Befehl](../demos/en/search.gif)

„cert“ findet „certificate“ und „certbot“. Die Vorschau zeigt die Notiz, und <kbd>Eingabe</kbd> kopiert ihren ersten Codeblock, fertig zum Einfügen ins Terminal.

### Eine Notiz schreiben

![Der Editor von DBB: eine neue Notiz der Art „Befehl“, mit ihrem Titel, einem Codeblock, der Markdown-Vorschau und dem Speichern](../demos/en/editor.gif)

<kbd>⌘ N</kbd> öffnet eine neue Notiz. Wähle ihre Art, und eine Vorlage wird eingesetzt. Du schreibst in Markdown, <kbd>⌘ P</kbd> zeigt die Vorschau, und <kbd>⌘ S</kbd> speichert.

### Die KI eine Notiz ergänzen lassen

![Der KI-Assistent von DBB: Er bekommt die Ursache eines SSH-Fehlers und ergänzt die Notiz um einen Abschnitt dazu; das Hinzugefügte ist hervorgehoben und wird dann behalten](../demos/en/assistant.gif)

<kbd>⌘ J</kbd> öffnet die Unterhaltung mit der KI. Gib ihr einen Fehler, rohe Notizen oder eine Anweisung: Sie ändert die Notiz, und was sie geschrieben hat, bleibt hervorgehoben, bis du es behältst oder rückgängig machst.

### Sprechen, statt zu tippen

![Die Diktierfunktion von DBB: ein Klick auf das Mikrofon, der Satz schreibt sich beim Sprechen, dann geht er an die KI, die der Notiz eine Prüfung hinzufügt](../demos/en/dictation.gif)

Klick auf das Mikrofon, sprich, schick ab. Der Text entsteht auf deinem Computer, und deine Stimme verlässt ihn nie.

### DBB nach deinem Geschmack einrichten

![Die Einstellungen von DBB: Die Art „Course note“ wird zu „Study sheet“, danach zeigt die Suche den neuen Namen](../demos/en/settings.gif)

Benenne die Arten von Notizen um: Hier wird aus „Course note“ „Study sheet“, und die Suche zieht mit. Ab macOS 26 lässt sich auch das Glas der Fenster einstellen, milchig oder klar.

<sub>Die Demos laufen in der echten Oberfläche der App, auf Englisch und mit Beispielnotizen. Das Tippen ist beschleunigt, und die Antworten der KI sind Beispiele. Die Diktierfunktion läuft in ihrer echten Geschwindigkeit, mit einer synthetischen Stimme.</sub>

## DBB installieren

Lade die Datei für dein System aus der [neuesten Version](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| System | Datei |
| --- | --- |
| **Mac**, mit Apple-Chip oder Intel (ab macOS 11) | `DBB_…_universal.dmg`: öffnen und DBB in den Ordner „Programme“ ziehen |
| **Windows** | `DBB_…_x64-setup.exe`: ausführen |
| **Linux** | `DBB_…_amd64.AppImage`: ausführbar machen, dann starten |

Für Debian und Ubuntu gibt es auch ein `.deb`. Das AppImage ist die bessere Wahl: Automatische Updates sind damit einfacher.

### Beim ersten Öffnen

Dein System wird misstrauisch sein, denn DBB ist nicht von einem anerkannten Herausgeber signiert: Dafür braucht man ein kostenpflichtiges Apple-Konto und ein Zertifikat für Windows. Das machst du nur einmal:

- **Mac**: Schließ die Meldung, öffne Systemeinstellungen → Datenschutz & Sicherheit und klick ganz unten auf „Dennoch öffnen“. Oder im Terminal: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: Klick auf „Weitere Informationen“, dann auf „Trotzdem ausführen“.

[Die Installationsanleitung](https://thomasdlv0.github.io/dbb-rs/de/install.html) erklärt jeden Schritt, System für System.

### Updates

DBB sucht beim Start und dann alle 6 Stunden nach einer neuen Version. Wenn es eine gibt, erscheint ein **orangefarbener Punkt** auf dem Symbol, in der Menüleiste auf dem Mac und sonst im Infobereich. Klick auf das Symbol, dann auf „Update installieren…“: DBB lädt es, installiert es und startet neu.

Jede Version ist signiert: Die App lehnt eine Datei ab, die nicht vom Projekt veröffentlicht wurde.

## Die ersten Schritte

1. Öffne die Suchleiste mit <kbd>⌥ Leertaste</kbd> oder <kbd>Alt+Leertaste</kbd>.
2. Schreib, was du notieren möchtest, zum Beispiel „DNS-Cache leeren“. Noch passt nichts dazu, also erstellt <kbd>Eingabe</kbd> eine Notiz mit diesem Titel.
3. Wähle die Art „Befehl“ und schreib deinen in den Codeblock, der schon da ist.
4. Speichere mit <kbd>⌘ S</kbd> oder <kbd>Strg+S</kbd>. Die Suchleiste kommt zurück.
5. Beim nächsten Mal tippst du „dns“, dann <kbd>Eingabe</kbd>: Dein Befehl ist kopiert.

## Was DBB kann

### Finden

- **Sofortige Suche** in Titeln, Inhalten und Tags, egal ob mit Akzenten oder großgeschrieben. `#docker` zeigt nur die Notizen mit diesem Tag.
- **Eine Suche, die verzeiht.** Ein Tippfehler, eine ganze Frage oder ein halbes Wort genügen: „ngnix“ findet Nginx, und „wie leere ich den dns cache“ findet „DNS-Cache leeren“. Alles passiert auf deinem Computer, ohne KI und kostenlos.
- **Deine letzten Notizen zuerst.** Bevor du etwas tippst, zeigt die Leiste die, die du zuletzt angesehen hast.
- **Eine Leiste, die sich so öffnet, wie du sie verlassen hast**: dieselbe Suche, dieselbe Notiz.
- **Favoriten.** Der Stern einer Notiz nimmt sie in deine Favoriten auf, und der Stern der Leiste zeigt nur deine Favoriten.
- **Mehrere Befehle in einer Notiz.** <kbd>Eingabe</kbd> kopiert den ersten, <kbd>⌘ 2</kbd> oder <kbd>Strg+2</kbd> den zweiten, und so weiter bis 9.
- **Eine Schaltfläche „Terminal“** an jedem Befehl. Sie schreibt den Befehl in dein Terminal, ohne ihn auszuführen: Du liest ihn noch einmal und drückst dann <kbd>Eingabe</kbd>. Auf dem Mac ist das Terminal, oder iTerm, wenn es offen ist; unter Windows PowerShell; unter Linux öffnet sich das Terminal, und der Befehl ist bereit zum Einfügen.
- **Nützliche Farben**: Der Befehl, seine Optionen und seine Pfade heben sich ab, und Fehler in einer Meldung fallen auf.

### Schreiben

- **Drei Arten von Notizen**, jede mit ihrer Vorlage: Problem → Lösung, Kursnotiz und Befehl. Unter Einstellungen → Notizen änderst du ihren Namen, ihre Farbe und ihre Vorlage und ziehst sie in eine andere Reihenfolge. Eine neue Notiz beginnt mit der ersten.
- **Markdown mit Vorschau**: Überschriften, Listen, fetter Text, Codeblöcke.
- **Angehängte Dateien**, die DBB Quellen nennt: PDF, Bilder, Word, PowerPoint oder alles andere. Leg sie auf der Notiz ab, füge ein Bildschirmfoto ein oder klick auf „Anhängen“. Ein Klick zeigt ihre Vorschau: Bilder, PDFs, Textdateien, Word- und PowerPoint-Dokumente. Ein Programm wird nie ausgeführt, nur in seinem Ordner gezeigt.
- **Ein automatischer Entwurf.** Wenn dein Computer ausgeht, während du schreibst, kommt deine Notiz genau so zurück, wie sie war.
- **Ein Papierkorb.** Eine gelöschte Notiz bleibt dort 30 Tage, mit ihren angehängten Dateien, unter Einstellungen → Notizen.
- **Export und Import**, unter Einstellungen → Notizen. Der Export legt alle deine Notizen in einem ZIP-Archiv ab, mit einer Markdown-Datei pro Notiz und ihren angehängten Dateien. Der Import liest es wieder ein, auf diesem Computer oder einem anderen, ohne Notizen zu verdoppeln.

### Hilfe von einer KI

Im Editor öffnet <kbd>⌘ J</kbd> oder <kbd>Strg+J</kbd> eine Unterhaltung neben deiner Notiz. Du kannst:

- rohe Notizen, eine Fehlermeldung oder die Ausgabe eines Befehls einfügen und die KI eine Notiz daraus machen lassen;
- eine Änderung verlangen, etwa „ergänze die Ursache“ oder „kürzer“;
- eine Frage stellen, ohne die Notiz zu verändern;
- Bilder, PDFs oder Textdateien anhängen, je nachdem, was das Modell lesen kann.

Was die KI schreibt, ist hervorgehoben: Mit einem Klick behältst du es oder machst es rückgängig. Und wenn du eine Notiz verlangst, die du schon hast, sagt sie es dir und bietet an, sie zu öffnen.

Wähle deine KI unter Einstellungen → KI-Assistent:

| KI | Was du brauchst |
| --- | --- |
| Claude | einen [API-Schlüssel von Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | einen [API-Schlüssel von OpenAI](https://platform.openai.com/api-keys) |
| Gemini | einen [API-Schlüssel von Google](https://aistudio.google.com/api-keys) |
| Mistral | einen [API-Schlüssel von Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | einen [API-Schlüssel von DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | einen [API-Schlüssel von Kimi](https://platform.kimi.ai/console/api-keys) |
| **Ein Modell auf deinem Computer** | [Ollama](https://ollama.com) und ein Modell, zum Beispiel mit `ollama pull gemma4`. Es ist kostenlos, und nichts geht über das Internet |

Ein API-Schlüssel wird nach Verbrauch abgerechnet, getrennt von den Abos von Claude oder ChatGPT. DBB zeigt den geschätzten Preis einer Nachricht, dann den echten Preis unter jeder Antwort.

### Deine Nachrichten diktieren

In der Unterhaltung mit der KI schreibt ein Mikrofon mit, was du sagst, während du sprichst. Alles passiert auf deinem Computer: Deine Stimme verlässt ihn nie, und es ist kostenlos.

Schalte es unter Einstellungen → KI-Assistent → Diktierfunktion ein. DBB lädt ein 485 MB großes Modell herunter, nur ein einziges Mal. Du wählst unter den zehn Sprachen die, die du sprichst, und nichts geht raus, bevor du die Nachricht abschickst.

Wenn dein Computer nicht mitkommt, erscheint der ganze Text, sobald du aufhörst zu sprechen. Du brauchst einen Mac mit Apple-Chip oder einen Intel- oder AMD-Prozessor mit AVX2, das die meisten seit 2013 haben. Das Modell ist [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b) von NVIDIA, die Engine [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Deine Notizen für andere KIs öffnen

Claude, ChatGPT und andere KI-Apps können deine Notizen durchsuchen, lesen und schreiben. Du fragst sie „Was habe ich mir zum Zertifikat des Servers notiert?“ oder sagst „Mach eine Notiz aus dem, was wir gerade behoben haben“, mit deinem gewohnten Abo und ohne API-Schlüssel.

Klick in Einstellungen → KI-Assistent unter „Deine Notizen in anderen KIs“ auf deine App:

| App | Was noch zu tun ist |
| --- | --- |
| Claude, die Desktop-App | die Installation in Claude bestätigen |
| ChatGPT, die Desktop-App | beenden und wieder öffnen. Für Codex wird es ebenfalls hinzugefügt |
| LM Studio und VS Code | in der App bestätigen |
| Eine andere, wie Cursor oder Jan | in ihre MCP-Einstellungen einfügen, was DBB gerade kopiert hat |

Mit Claude Code, auf dem Mac: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

Die App spricht auf deinem Computer direkt mit DBB, auch wenn DBB nicht geöffnet ist. Eine Online-KI sendet danach die gelesenen Notizen an ihren Anbieter, wie den Rest der Unterhaltung. Ein Modell in LM Studio sendet nichts. Keine von ihnen kann eine Notiz löschen, und wenn eine davon eine Notiz ändert, bleibt die vorherige Version 30 Tage im Papierkorb.

Die Web- und Handyversionen dieser KIs sehen deine Notizen nicht: Sie haben keinen Zugriff auf deinen Computer.

### An deinen Geschmack anpassen

- **Das Tastenkürzel** änderst du unter Einstellungen → Allgemein oder über das Symbol von DBB. Du kannst jede Kombination aufnehmen, die du möchtest.
- **Das Aussehen** stellst du unter Einstellungen → Darstellung ein:

  | System | Was sich einstellen lässt |
  | --- | --- |
  | ab macOS 26 | das echte Liquid Glass, milchig oder klar, und seine Tönung |
  | ältere Versionen von macOS | Milchglas, an oder aus |
  | Windows | die Transparenz der Fenster, von 0 bis 100 %, und die Unschärfe |
  | Linux | die Transparenz der Fenster, von 0 bis 100 % |

- **Das Design**, hell oder dunkel, folgt deinem System.
- **Die Sprache** auch, und es gibt zehn: Deutsch, Englisch, Französisch, Italienisch, Niederländisch, Polnisch, Portugiesisch, Russisch, Spanisch und Ukrainisch. Du kannst eine andere unter Einstellungen → Allgemein wählen. Deine Notizen werden nie übersetzt, und die KI antwortet in der Sprache, in der du ihr schreibst. Die Übersetzungen sind mit einer KI geschrieben: Wenn ein Satz falsch klingt, [melde ihn](https://github.com/ThomasDlv0/dbb-rs/issues).
- **Das Symbol von DBB**, in der Menüleiste oder im Infobereich, öffnet die Suche, eine neue Notiz oder die Einstellungen. Dort legst du auch fest, dass sich DBB bei der Anmeldung öffnet.

## Tastenkürzel

<kbd>⌘</kbd> auf dem Mac, <kbd>Strg</kbd> unter Windows und Linux. Die ganze App lässt sich mit der Tastatur bedienen.

**In der Suchleiste**

| Tasten | Aktion |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | eine Notiz auswählen |
| <kbd>Eingabe</kbd> | den Befehl kopieren, oder die Notiz öffnen, wenn sie keinen hat |
| <kbd>⌘/Strg</kbd> + <kbd>2</kbd> bis <kbd>9</kbd> | einen anderen Befehl der Notiz kopieren: den zweiten, den dritten… |
| <kbd>⌘/Strg</kbd> + <kbd>Eingabe</kbd> | die Notiz bearbeiten |
| <kbd>⌘/Strg</kbd> + <kbd>N</kbd> | neue Notiz, mit dem Getippten als Titel, wenn nichts dazu passt |
| <kbd>⌘/Strg</kbd> + <kbd>D</kbd> | die Notiz zu den Favoriten hinzufügen oder daraus entfernen |
| <kbd>⌘/Strg</kbd> + <kbd>F</kbd> | deine Favoriten oder alle Notizen zeigen |
| <kbd>⌘/Strg</kbd> + <kbd>,</kbd> | die Einstellungen öffnen |
| <kbd>Esc</kbd> | die Suche leeren, dann die Favoriten verlassen, dann schließen |

**Im Editor**

| Tasten | Aktion |
| --- | --- |
| <kbd>⌘/Strg</kbd> + <kbd>S</kbd> | speichern |
| <kbd>⌘/Strg</kbd> + <kbd>Eingabe</kbd> | speichern und schließen |
| <kbd>⌘/Strg</kbd> + <kbd>P</kbd> | zwischen Schreiben und Vorschau wechseln |
| <kbd>⌘/Strg</kbd> + <kbd>J</kbd> | die Unterhaltung mit der KI öffnen oder schließen |
| <kbd>⌘/Strg</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | eine Nachricht an die KI diktieren, oder das Diktat beenden |
| <kbd>Eingabe</kbd>, in der Unterhaltung | die Nachricht senden (<kbd>Umschalt</kbd> + <kbd>Eingabe</kbd> für eine neue Zeile) |
| <kbd>Esc</kbd> | das Diktat oder die KI beenden, dann die Unterhaltung schließen, dann die Notiz |

## Deine Computer synchronisieren

Wenn du mehrere Computer hast, kann ein kleiner eigener Server allen dieselben Notizen geben.

1. **Installiere den Server** nach [seiner Anleitung](https://thomasdlv0.github.io/dbb-rs/server.html) (auf Englisch): Docker, PostgreSQL, HTTPS und Sicherungen. Niemand kann sich selbst registrieren, du legst die Konten an.
2. **Verbinde jeden Computer** unter Einstellungen → Sync, mit der Adresse des Servers, deinem Benutzernamen und deinem Passwort.

Der Rest geht von allein:

- Was du änderst, wird in Sekunden gesendet. Was von deinen anderen Computern kommt, trifft beim Start ein, beim Öffnen der Suchleiste und alle 5 Minuten.
- Notizen, Favoriten und angehängte Dateien kommen mit, bis zu 30 MB pro Datei. Deine Einstellungen und die zuletzt angesehenen Notizen bleiben auf jedem Computer.
- Wenn sich eine Notiz auf zwei Computern gleichzeitig ändert, werden beide Änderungen zusammengeführt. Betreffen sie dieselben Zeilen, bleibt die neueste, und die andere landet in einer eigenen Notiz, „(andere Version)“.
- Ohne Verbindung funktioniert DBB wie gewohnt und holt später auf.

Denk daran, deinen Server aktuell zu halten: Angehängte Dateien brauchen Version 0.4.8, Favoriten 0.5.2.

## Deine Daten

Deine Notizen stehen in einer einzigen Datei, `dbb.sqlite3` (einer SQLite-Datenbank). Die angehängten Dateien liegen daneben, im Ordner `sources`, unter ihren echten Namen.

| System | Ordner |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Deine API-Schlüssel und deine Verbindung zum Server liegen im Schlüsselbund deines Systems, nie in dieser Datei. **Sie ist nicht verschlüsselt: Schreib keine Passwörter oder API-Schlüssel in deine Notizen.**

Das ist alles, was DBB über das Internet sendet:

| Wann | Was | An wen |
| --- | --- | --- |
| es sucht nach einem Update | nichts aus deinen Notizen | GitHub |
| du schreibst einer Online-KI | die geöffnete Notiz, deine Arten von Notizen, die Unterhaltung und die Dateien, die du anhängst. Bei einer neuen Notiz auch Auszüge aus den 5 ähnlichsten Notizen, um zu sehen, ob es sie schon gibt | die KI deiner Wahl |
| du schaltest die Diktierfunktion ein | nichts aus deinen Notizen und auch nicht deine Stimme: DBB lädt sein Modell herunter, nur ein einziges Mal | Hugging Face |
| eine verbundene KI liest deine Notizen | von DBB aus nichts: Die App dieser KI sendet die Notizen, die sie gelesen hat | der Anbieter dieser App |
| du meldest dich bei einem DBB-Server an | deine Notizen, deine Favoriten und deine angehängten Dateien | dein Server |

DBB sendet keine Nutzungsstatistiken.

## Wenn etwas nicht klappt

- **macOS fragt nach einem Update nach dem Zugriff auf den Schlüsselbund.** Wähle „Immer erlauben“. DBB hat kein Apple-Zertifikat, deshalb sieht macOS in jeder Version ein neues Programm.
- **macOS fragt nach einem Update wieder nach dem Mikrofon.** Das hat denselben Grund: Erlaube es noch einmal.
- **macOS fragt, ob DBB das Terminal steuern darf.** Das ist für die Schaltfläche „Terminal“, nur beim ersten Mal.
- **Das Tastenkürzel reagiert unter Linux nicht.** Mit Wayland blockieren manche Desktops die Tastenkürzel von Programmen. Leg in den Einstellungen deines Desktops ein Tastenkürzel an, das `dbb` startet: Wenn die App schon läuft, öffnet es die Suchleiste. `dbb --new` öffnet eine neue Notiz und `dbb --settings` die Einstellungen.
- **Unter Linux gibt es keine Unschärfe.** Sie ist Sache des Desktops (GNOME, KDE…), ein Programm kann sie nicht selbst einschalten.
- **Unter Windows ist die Unschärfe nicht zu sehen.** Prüf „Transparenzeffekte“ unter Einstellungen → Personalisierung → Farben. Windows schaltet sie auch im Stromsparmodus ab und wenn das Fenster nicht im Vordergrund ist.
- **Claude oder ChatGPT sieht deine Notizen nicht.** Beende die App und öffne sie wieder. Wenn du DBB seitdem verschoben hast, klick unter Einstellungen → KI-Assistent noch einmal auf die Schaltfläche dieser App.
- **Ollama antwortet nicht.** Prüf, ob es läuft. Wenn es auf einem anderen Computer in deinem Netzwerk läuft, gib dessen Adresse unter Einstellungen → KI-Assistent an.

## Für Entwickler

Wie man DBB baut, testet und veröffentlicht, steht [im englischen README](../../README.md#for-developers).

## Lizenz

DBB ist Open Source, unter der [MIT-Lizenz](../../LICENSE). Du darfst den Code benutzen, ändern und weitergeben, auch in einem kostenpflichtigen Produkt, solange du den Urheberrechtsvermerk und den Lizenztext beibehältst.

Zwei Dinge fallen nicht darunter: die Logos der KI-Anbieter, die ihren Marken gehören ([Details](../../apps/desktop/src/logos.rs)), und die Schrift der Website, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), unter der [SIL Open Font License](../../site/fonts/OFL.txt).
