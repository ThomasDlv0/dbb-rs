<!-- Écrit par scripts/languages.py : on change README.md ou sa traduction, pas ce fichier. -->

<p align="center">
  <img src="../../assets/icon.svg" width="130" alt="Logo DBB: pasek wyszukiwania i jego panel">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Twoje polecenia, rozwiązania i notatki z kursów pod jednym skrótem klawiszowym.</strong><br>
  Aplikacja na komputer w dziesięciu językach, dla macOS, Windows i Linuksa.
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
  <a href="README.nl.md"><img src="../../site/images/flag-nl.svg" width="20" align="absmiddle" alt=""> Nederlands</a>
  &nbsp;·&nbsp;
  <img src="../../site/images/flag-pl.svg" width="20" align="absmiddle" alt=""> <strong>Polski</strong>
  &nbsp;·&nbsp;
  <a href="README.pt.md"><img src="../../site/images/flag-pt.svg" width="20" align="absmiddle" alt=""> Português</a>
  &nbsp;·&nbsp;
  <a href="README.ru.md"><img src="../../site/images/flag-ru.svg" width="20" align="absmiddle" alt=""> Русский</a>
  &nbsp;·&nbsp;
  <a href="README.uk.md"><img src="../../site/images/flag-uk.svg" width="20" align="absmiddle" alt=""> Українська</a>
</p>

<p align="center">
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Pobierz</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/pl/">Strona</a> ·
  <a href="#dbb-w-obrazach">Dema</a> ·
  <a href="#co-potrafi-dbb">Funkcje</a> ·
  <a href="#skróty-klawiszowe">Skróty</a> ·
  <a href="#twoje-dane">Twoje dane</a> ·
  <a href="#dla-programistów">Programowanie</a>
</p>

DBB przechowuje to, czego i tak zawsze szukasz od nowa: polecenie, problem i jego rozwiązanie, notatkę z kursu. Każda z tych rzeczy to **notatka**.

Naciśnij <kbd>⌥ Spacja</kbd> (<kbd>Alt+Spacja</kbd> w Windows i Linuksie): nad aplikacją, w której jesteś, otworzy się pasek wyszukiwania. Wpisz kilka liter, notatka się pojawi, a <kbd>Enter</kbd> skopiuje polecenie.

- **Twoje notatki zostają u ciebie.** Są na twoim komputerze, a DBB działa bez internetu i bez konta.
- **AI może pisać je razem z tobą**, online albo prosto na twoim komputerze. Możesz do niego pisać albo mówić. To opcja.
- **Claude, ChatGPT i inne AI mogą je przeszukiwać**, jeśli im na to pozwolisz.
- **Twoje komputery mogą mieć te same notatki**, dzięki twojemu własnemu serwerowi. To też opcja.

## DBB w obrazach

### Znajdź polecenie po kilku literach

![Pasek wyszukiwania DBB: po wpisaniu „cert” pojawia się notatka „Renew a Let's Encrypt certificate” z podglądem, a potem Enter kopiuje polecenie](../demos/en/search.gif)

„cert” znajduje „certificate” i „certbot”. Podgląd pokazuje notatkę, a <kbd>Enter</kbd> kopiuje jej pierwszy blok kodu, gotowy do wklejenia w terminalu.

### Napisz notatkę

![Edytor DBB: nowa notatka typu „Polecenie” z tytułem, blokiem kodu, podglądem Markdowna i zapisem](../demos/en/editor.gif)

<kbd>⌘ N</kbd> otwiera nową notatkę. Wybierz jej typ, a szablon wstawi się sam. Piszesz w Markdownie, <kbd>⌘ P</kbd> pokazuje podgląd, a <kbd>⌘ S</kbd> zapisuje.

### Pozwól AI uzupełnić notatkę

![Asystent AI w DBB: dostaje przyczynę błędu SSH i dodaje do notatki sekcję na ten temat; dodane fragmenty są wyróżnione, a potem zachowane](../demos/en/assistant.gif)

<kbd>⌘ J</kbd> otwiera rozmowę z AI. Podaj błąd, surowe notatki lub instrukcję: AI zmieni notatkę, a to, co napisze, pozostanie wyróżnione, dopóki tego nie zachowasz lub nie cofniesz.

### Mów zamiast pisać

![Dyktowanie w DBB: kliknięcie mikrofonu, zdanie powstaje w trakcie mówienia, a potem trafia do AI, które dodaje do notatki sposób sprawdzenia](../demos/en/dictation.gif)

Kliknij mikrofon, mów, wyślij. Tekst powstaje na twoim komputerze, a twój głos nigdy go nie opuszcza.

### Ustaw DBB po swojemu

![Ustawienia DBB: typ „Course note” zmienia się w „Study sheet”, a wyszukiwanie pokazuje nową nazwę](../demos/en/settings.gif)

Zmień nazwy typów notatek: tutaj „Course note” staje się „Study sheet”, a wyszukiwanie to uwzględnia. Od macOS 26 można też dostosować szkło okien, matowe lub przejrzyste.

<sub>Dema działają na prawdziwym interfejsie aplikacji, po angielsku i z przykładowymi notatkami. Pisanie jest przyspieszone, a odpowiedzi AI są przykładami. Dyktowanie ma prawdziwe tempo, z głosem syntetycznym.</sub>

## Zainstaluj DBB

Pobierz plik dla swojego systemu z [najnowszej wersji](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| System | Plik |
| --- | --- |
| **Mac** z układem Apple lub Intel (macOS 11 lub nowszy) | `DBB_…_universal.dmg`: otwórz go i przeciągnij DBB do folderu Aplikacje |
| **Windows** | `DBB_…_x64-setup.exe`: uruchom go |
| **Linux** | `DBB_…_amd64.AppImage`: nadaj mu prawo wykonywania i uruchom |

Dla Debiana i Ubuntu jest też plik `.deb`. AppImage to lepszy wybór: automatyczne aktualizacje są z nim prostsze.

### Pierwsze otwarcie

System będzie nieufny, bo DBB nie jest podpisany przez uznanego wydawcę: do tego trzeba płatnego konta Apple i certyfikatu dla Windows. Robisz to tylko raz:

- **Mac**: zamknij komunikat, otwórz Ustawienia systemowe → Prywatność i ochrona, a potem kliknij „Otwórz mimo to” na samym dole. Albo w Terminalu: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: kliknij „Więcej informacji”, a potem „Uruchom mimo to”.

[Przewodnik instalacji](https://thomasdlv0.github.io/dbb-rs/pl/install.html) opisuje każdy krok, system po systemie.

### Aktualizacje

DBB szuka nowej wersji przy uruchomieniu, a potem co 6 godzin. Gdy jest dostępna, na ikonie pojawia się **pomarańczowa kropka**: na Macu na pasku menu, a w innych systemach w zasobniku. Kliknij ikonę, a potem „Zainstaluj aktualizację…”: DBB pobierze ją, zainstaluje i uruchomi się ponownie.

Każda wersja jest podpisana: aplikacja odrzuca plik, którego nie opublikował projekt.

## Pierwsze kroki

1. Otwórz pasek wyszukiwania klawiszami <kbd>⌥ Spacja</kbd> lub <kbd>Alt+Spacja</kbd>.
2. Wpisz to, co chcesz zanotować, na przykład „wyczyść pamięć podręczną DNS”. Nic jeszcze nie pasuje, więc <kbd>Enter</kbd> tworzy notatkę z tym tytułem.
3. Wybierz typ „Polecenie” i wpisz swoje w bloku kodu, który już tam jest.
4. Zapisz klawiszami <kbd>⌘ S</kbd> lub <kbd>Ctrl+S</kbd>. Pasek wyszukiwania wraca.
5. Następnym razem wpisz „dns”, a potem <kbd>Enter</kbd>: polecenie jest skopiowane.

## Co potrafi DBB

### Znajdowanie

- **Natychmiastowe wyszukiwanie** w tytułach, treści i tagach, bez względu na znaki diakrytyczne i wielkość liter. `#docker` pokazuje tylko notatki z tym tagiem.
- **Wyszukiwanie, które wybacza.** Wystarczy literówka, całe pytanie albo pół słowa: „ngnix” znajduje Nginx, a „jak wyczyścić dns” znajduje „Wyczyścić pamięć DNS”. Wszystko dzieje się na twoim komputerze, bez AI i za darmo.
- **Najpierw ostatnie notatki.** Zanim cokolwiek wpiszesz, pasek podpowiada te, które były oglądane ostatnio.
- **Pasek otwiera się tak, jak go zostawiasz**: to samo wyszukiwanie, ta sama wybrana notatka.
- **Ulubione.** Gwiazdka notatki dodaje ją do ulubionych, a gwiazdka paska pokazuje tylko ulubione.
- **Kilka poleceń w jednej notatce.** <kbd>Enter</kbd> kopiuje pierwsze, <kbd>⌘ 2</kbd> lub <kbd>Ctrl+2</kbd> drugie, i tak dalej do 9.
- **Przycisk „Terminal”** przy każdym poleceniu. Wpisuje polecenie w twoim terminalu, ale go nie uruchamia: czytasz je jeszcze raz i naciskasz <kbd>Enter</kbd>. Na Macu to Terminal albo iTerm, jeśli jest otwarty; w Windows PowerShell; w Linuksie otwiera się terminal, a polecenie jest gotowe do wklejenia.
- **Przydatne kolory**: polecenie, jego opcje i ścieżki dobrze się odróżniają, a błędy w komunikacie rzucają się w oczy.

### Pisanie

- **Trzy typy notatek**, każdy z własnym szablonem: problem → rozwiązanie, notatka z kursu i polecenie. W Ustawieniach → Notatki zmieniasz ich nazwę, kolor i szablon oraz przeciągasz je, aby zmienić kolejność. Nowa notatka zaczyna się od pierwszego.
- **Markdown z podglądem**: nagłówki, listy, pogrubienie, bloki kodu.
- **Dołączone pliki**, które DBB nazywa źródłami: PDF, obrazy, Word, PowerPoint lub cokolwiek innego. Upuść je na notatkę, wklej zrzut ekranu albo kliknij „Dołącz”. Jedno kliknięcie pokazuje podgląd: obrazów, plików PDF, plików tekstowych, dokumentów Worda i PowerPointa. Program nigdy nie jest uruchamiany, tylko pokazywany w folderze.
- **Automatyczna wersja robocza.** Jeśli komputer wyłączy się w trakcie pisania, notatka wróci w tym samym stanie.
- **Kosz.** Usunięta notatka zostaje w nim przez 30 dni, razem z dołączonymi plikami, w Ustawienia → Notatki.
- **Eksport i import**, w Ustawienia → Notatki. Eksport umieszcza wszystkie notatki w archiwum ZIP, z jednym plikiem Markdown na notatkę i dołączonymi plikami. Import odczytuje je z powrotem, na tym lub innym komputerze, bez tworzenia duplikatów.

### Pomoc AI

W edytorze <kbd>⌘ J</kbd> lub <kbd>Ctrl+J</kbd> otwiera rozmowę obok notatki. Możesz:

- wkleić surowe notatki, komunikat o błędzie lub wynik polecenia i pozwolić, aby AI zrobiła z tego notatkę;
- poprosić o zmianę, na przykład „dodaj przyczynę” albo „krócej”;
- zadać pytanie, nie ruszając notatki;
- dołączyć obrazy, pliki PDF lub pliki tekstowe, zależnie od tego, co potrafi czytać model.

To, co pisze AI, jest wyróżnione: zachowujesz to lub cofasz jednym kliknięciem. A jeśli prosisz o notatkę, którą już masz, AI o tym powie i zaproponuje jej otwarcie.

Wybierz swoje AI w Ustawieniach → Asystent AI:

| AI | Czego potrzebujesz |
| --- | --- |
| Claude | [klucz API Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | [klucz API OpenAI](https://platform.openai.com/api-keys) |
| Gemini | [klucz API Google](https://aistudio.google.com/api-keys) |
| Mistral | [klucz API Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | [klucz API DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | [klucz API Kimi](https://platform.kimi.ai/console/api-keys) |
| **Model na twoim komputerze** | [Ollama](https://ollama.com) i model, na przykład poleceniem `ollama pull gemma4`. Za darmo i bez wysyłania czegokolwiek przez internet |

Klucz API jest rozliczany według użycia, osobno od subskrypcji Claude czy ChatGPT. DBB pokazuje szacowaną cenę wiadomości, a potem prawdziwą cenę pod każdą odpowiedzią.

### Dyktuj wiadomości

W rozmowie z AI mikrofon zapisuje to, co mówisz, na bieżąco. Wszystko dzieje się na twoim komputerze: twój głos nigdy go nie opuszcza i nic to nie kosztuje.

Włącz go w Ustawieniach → Asystent AI → Dyktowanie. DBB pobierze model o rozmiarze 485 MB, tylko raz. Wybierasz jeden z dziesięciu języków, w którym mówisz, i nic nie zostanie wysłane, dopóki nie wyślesz wiadomości.

Jeśli komputer nie nadąża, cały tekst pojawia się, gdy skończysz mówić. Potrzebny jest Mac z układem Apple albo procesor Intel lub AMD z AVX2, które ma większość modeli od 2013 roku. Model to [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b) firmy NVIDIA, a silnik to [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Udostępnij notatki innym AI

Claude, ChatGPT i inne aplikacje AI mogą przeszukiwać, czytać i pisać twoje notatki. Pytasz je „co mam zapisane o certyfikacie serwera?” albo prosisz „zrób notatkę z tego, co właśnie naprawiliśmy”, w ramach zwykłego abonamentu i bez klucza API.

W Ustawienia → Asystent AI, pod nagłówkiem „Twoje notatki w innych AI”, kliknij swoją aplikację:

| Aplikacja | Co jeszcze zrobić |
| --- | --- |
| Claude, aplikacja na komputer | potwierdź instalację w Claude |
| ChatGPT, aplikacja na komputer | zamknij ją i otwórz ponownie. Dodaje się to także w Codexie |
| LM Studio i VS Code | potwierdź w aplikacji |
| Inna, na przykład Cursor lub Jan | wklej w jej ustawieniach MCP to, co DBB właśnie skopiował |

Z Claude Code, na Macu: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

Aplikacja rozmawia z DBB bezpośrednio na twoim komputerze, nawet gdy DBB nie jest otwarty. AI działające online wysyła potem przeczytane notatki do swojego dostawcy, tak jak resztę rozmowy. Model w LM Studio niczego nie wysyła. Żadne z nich nie może usunąć notatki, a gdy któreś zmieni notatkę, poprzednia wersja zostaje w koszu przez 30 dni.

Wersje internetowe i mobilne tych AI nie widzą twoich notatek: nie mają dostępu do twojego komputera.

### Dopasuj go do siebie

- **Skrót** zmienisz w Ustawieniach → Ogólne albo z ikony DBB. Możesz zapisać dowolną kombinację.
- **Wygląd** ustawisz w Ustawieniach → Wygląd:

  | System | Co można ustawić |
  | --- | --- |
  | macOS 26 i nowsze | prawdziwe Liquid Glass, matowe lub przejrzyste, i jego odcień |
  | starsze wersje macOS | matowe szkło, włączone lub nie |
  | Windows | przezroczystość okien, od 0 do 100%, i rozmycie |
  | Linux | przezroczystość okien, od 0 do 100% |

- **Motyw**, jasny lub ciemny, dopasowuje się do systemu.
- **Język** też, a jest ich dziesięć: angielski, francuski, hiszpański, niderlandzki, niemiecki, polski, portugalski, rosyjski, ukraiński i włoski. Możesz wybrać inny w Ustawieniach → Ogólne. Twoje notatki nigdy nie są tłumaczone, a AI odpowiada w języku, w którym do niej piszesz. Tłumaczenia napisano z pomocą AI: jeśli jakieś zdanie brzmi źle, [zgłoś to](https://github.com/ThomasDlv0/dbb-rs/issues).
- **Ikona DBB**, na pasku menu lub w zasobniku systemowym, otwiera wyszukiwanie, nową notatkę lub ustawienia i pozwala otwierać DBB przy logowaniu.

## Skróty klawiszowe

<kbd>⌘</kbd> na Macu, <kbd>Ctrl</kbd> w Windows i Linuksie. Całą aplikację można obsługiwać z klawiatury.

**Na pasku wyszukiwania**

| Klawisze | Działanie |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | wybierz notatkę |
| <kbd>Enter</kbd> | skopiuj polecenie albo otwórz notatkę, jeśli go nie ma |
| <kbd>⌘/Ctrl</kbd> + od <kbd>2</kbd> do <kbd>9</kbd> | skopiuj inne polecenie z notatki: drugie, trzecie… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | edytuj notatkę |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nowa notatka, z wpisanym tekstem jako tytułem, jeśli nic do niego nie pasuje |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | dodaj notatkę do ulubionych albo ją usuń |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | pokaż ulubione albo wszystkie notatki |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | otwórz ustawienia |
| <kbd>Esc</kbd> | wyczyść wyszukiwanie, potem opuść ulubione, potem zamknij |

**W edytorze**

| Klawisze | Działanie |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | zapisz |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | zapisz i zamknij |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | przełącz między pisaniem a podglądem |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | otwórz lub zamknij rozmowę z AI |
| <kbd>⌘/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | podyktuj wiadomość do AI albo zakończ dyktowanie |
| <kbd>Enter</kbd>, w rozmowie | wyślij wiadomość (<kbd>Shift</kbd> + <kbd>Enter</kbd> — nowy wiersz) |
| <kbd>Esc</kbd> | zakończyć dyktowanie lub zatrzymać AI, potem zamknąć rozmowę, potem notatkę |

## Synchronizuj swoje komputery

Jeśli masz kilka komputerów, mały własny serwer może dać im wszystkim te same notatki.

1. **Zainstaluj serwer** według [jego przewodnika](https://thomasdlv0.github.io/dbb-rs/server.html) (po angielsku): Docker, PostgreSQL, HTTPS i kopie zapasowe. Nikt nie może zarejestrować się sam, konta tworzysz ty.
2. **Połącz każdy komputer** w Ustawieniach → Synchronizacja, podając adres serwera, nazwę użytkownika i hasło.

Reszta dzieje się sama:

- To, co zmieniasz, jest wysyłane w ciągu kilku sekund. To, co przychodzi z innych komputerów, dociera przy uruchomieniu, przy otwarciu paska wyszukiwania i co 5 minut.
- Notatki, ulubione i dołączone pliki są synchronizowane, do 30 MB na plik. Ustawienia i ostatnio oglądane notatki zostają na każdym komputerze.
- Jeśli notatka zmieni się na dwóch komputerach naraz, obie zmiany zostaną połączone. Gdy dotyczą tych samych wierszy, zostaje nowsza, a druga trafia do osobnej notatki, „(inna wersja)”.
- Bez połączenia DBB działa jak zwykle i nadrabia później.

Pamiętaj o aktualizowaniu serwera: dołączone pliki wymagają wersji 0.4.8, a ulubione 0.5.2.

## Twoje dane

Notatki są w jednym pliku, `dbb.sqlite3` (baza danych SQLite). Dołączone pliki są obok, w folderze `sources`, pod swoimi prawdziwymi nazwami.

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Klucze API i połączenie z serwerem są w pęku kluczy systemu, nigdy w tym pliku. **Nie jest on zaszyfrowany: nie zapisuj w notatkach haseł ani kluczy API.**

Oto wszystko, co DBB wysyła przez internet:

| Kiedy | Co | Do kogo |
| --- | --- | --- |
| szuka aktualizacji | nic z twoich notatek | GitHub |
| piszesz do AI online | otwarta notatka, twoje typy notatek, rozmowa i pliki, które dołączasz. Przy nowej notatce także fragmenty 5 najbardziej podobnych, aby sprawdzić, czy już istnieje | wybrane przez ciebie AI |
| włączasz dyktowanie | nic z twoich notatek ani twojego głosu: DBB pobiera swój model, tylko raz | Hugging Face |
| połączone przez ciebie AI czyta twoje notatki | nic ze strony DBB: to aplikacja tego AI wysyła notatki, które przeczytała | dostawca tej aplikacji |
| logujesz się na serwerze DBB | twoje notatki, ulubione i dołączone pliki | twój serwer |

DBB nie wysyła żadnych statystyk użycia.

## Jeśli coś nie działa

- **Po aktualizacji macOS prosi o dostęp do pęku kluczy.** Wybierz „Zawsze pozwalaj”. DBB nie ma certyfikatu Apple, więc macOS widzi każdą wersję jako nową aplikację.
- **macOS po aktualizacji znów prosi o mikrofon.** Powód jest ten sam: zezwól na niego ponownie.
- **macOS pyta, czy DBB może sterować Terminalem.** To dla przycisku „Terminal”, tylko za pierwszym razem.
- **Skrót nie działa w Linuksie.** Przy Waylandzie niektóre środowiska graficzne blokują skróty aplikacji. W ustawieniach środowiska utwórz skrót uruchamiający `dbb`: jeśli aplikacja już działa, otworzy pasek wyszukiwania. `dbb --new` otwiera nową notatkę, a `dbb --settings` ustawienia.
- **W Linuksie nie ma rozmycia.** Zależy ono od środowiska graficznego (GNOME, KDE…): aplikacja nie może włączyć go sama.
- **W Windows nie widać rozmycia.** Sprawdź „Efekty przezroczystości” w Ustawieniach → Personalizacja → Kolory. Windows wyłącza je też przy oszczędzaniu baterii i gdy okno nie jest na pierwszym planie.
- **Claude lub ChatGPT nie widzi twoich notatek.** Zamknij aplikację i otwórz ją ponownie. Jeśli od tego czasu DBB zmienił miejsce, kliknij jeszcze raz przycisk tej aplikacji w Ustawieniach → Asystent AI.
- **Ollama nie odpowiada.** Sprawdź, czy jest uruchomiona. Jeśli działa na innym komputerze w twojej sieci, podaj jego adres w Ustawieniach → Asystent AI.

## Dla programistów

Jak zbudować, testować i publikować DBB, opisuje [angielski README](../../README.md#for-developers).

## Licencja

DBB jest projektem open source na [licencji MIT](../../LICENSE). Możesz używać kodu, zmieniać go i udostępniać, nawet w płatnym produkcie, o ile zachowasz informację o prawach autorskich i tekst licencji.

Dwie rzeczy jej nie podlegają: loga dostawców AI, które należą do ich marek ([szczegóły](../../apps/desktop/src/logos.rs)), oraz krój pisma strony, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), na licencji [SIL Open Font License](../../site/fonts/OFL.txt).
