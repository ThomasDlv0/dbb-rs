// Les deux démos de la page : la barre de recherche, qu'on peut vraiment utiliser, et l'IA qui
// complète une fiche. Elles se jouent toutes seules une fois, sauf si le visiteur a demandé moins
// d'animations : elles montrent alors directement leur dernière image.
(() => {
  "use strict";

  const { t } = window.dbb;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (id) => document.getElementById(id);

  /** Crée un élément avec sa classe et son contenu : du texte, jamais du HTML. */
  function make(tag, className, ...children) {
    const element = document.createElement(tag);
    element.className = className;
    element.append(...children);
    return element;
  }

  // -----------------------------------------------------------------------------------------
  // Jouer une scène, avec un bouton pour la mettre en pause, la reprendre et la rejouer
  // -----------------------------------------------------------------------------------------

  const BUTTONS = {
    playing: [t("Pause", "Pause"), "M8 5v14M16 5v14"],
    paused: [t("Reprendre", "Resume"), "M8 5l11 7-11 7z"],
    done: [t("Rejouer", "Replay"), "M4 5v5h5M4.6 14.5a8 8 0 1 0 1.6-8.3L4 10"],
  };

  /**
   * `scenario` est une fonction asynchrone : elle reçoit `wait(ms)`, qui attend en respectant la
   * pause. Une scène interrompue reste suspendue à son dernier `wait`, et ne reprend jamais.
   */
  function player(button, scenario, onPause = () => {}) {
    let state = "done";
    let timer = 0;
    let resume = null;
    let left = 0;
    let since = 0;

    const show = (value) => {
      state = value;
      const [label, icon] = BUTTONS[value];
      button.querySelector("span").textContent = label;
      button.querySelector("path").setAttribute("d", icon);
      onPause(value === "paused");
    };
    const count = () => {
      since = performance.now();
      timer = setTimeout(resume, left);
    };
    const wait = (ms) =>
      new Promise((resolve) => {
        resume = resolve;
        left = ms;
        count();
      });

    const play = async () => {
      clearTimeout(timer);
      show("playing");
      await scenario(wait);
      show("done");
    };
    const stop = () => {
      clearTimeout(timer);
      if (state !== "done") show("done");
    };

    button.hidden = false;
    button.addEventListener("click", () => {
      if (state === "playing") {
        clearTimeout(timer);
        left -= performance.now() - since;
        show("paused");
      } else if (state === "paused") {
        show("playing");
        count();
      } else {
        play();
      }
    });
    return { play, stop };
  }

  /** Appelle `callback` la première fois que l'élément est bien visible. */
  function whenSeen(element, callback) {
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry.isIntersecting) return;
        observer.disconnect();
        callback();
      },
      { threshold: 0.25 },
    );
    observer.observe(element);
  }

  // -----------------------------------------------------------------------------------------
  // La barre de recherche
  // -----------------------------------------------------------------------------------------

  /** Un bloc de code comme dans l'app. `terminal` : c'est une commande, pas un fichier. */
  const code = (language, html, terminal = true) => `
    <div class="code-block">
      <div class="code-head">${language}<span class="code-actions">
        ${terminal ? '<button type="button" class="run-button"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5 7 5 5-5 5M13 18h6"/></svg>' + t("Terminal", "Terminal") + "</button>" : ""}
        <button type="button" class="copy-button">${t("Copier", "Copy")}</button>
      </span></div>
      <pre><code>${html}</code></pre>
    </div>`;
  const heading = (text) => `<p class="heading">${text}</p>`;

  const KINDS = {
    fix: [t("Solution", "Fix"), t("Problème → solution", "Problem → fix")],
    note: [t("Cours", "Course"), t("Note de cours", "Course note")],
    snippet: [t("Cmd", "Cmd"), t("Commande", "Command")],
  };

  // Les fiches d'exemple, dans la langue de la page (sample-notes.*.js).
  const ENTRIES = window.dbb.sampleNotes({ code, heading });

  // Des lettres que l'on tape souvent autrement, et qui ne sont pas un simple accent.
  const LETTERS = { ł: "l", ґ: "г", ß: "ss", œ: "oe", æ: "ae" };

  /** Les mots d'un texte, sans accents ni majuscules, comme la recherche de l'app. */
  const words = (text) =>
    text
      .toLowerCase()
      .replace(/[łґßœæ]/g, (letter) => LETTERS[letter])
      .normalize("NFD")
      .replace(/\p{M}/gu, "")
      .match(/[\p{L}\p{N}]+/gu) ?? [];

  for (const entry of ENTRIES) {
    const page = document.createElement("template");
    page.innerHTML = entry.html;
    // Les lignes de la fiche, sans mise en forme, pour y chercher et en montrer un extrait.
    entry.lines = [...page.content.querySelectorAll("p, li, pre")].flatMap((block) => {
      const lines = block.matches("pre") ? block.textContent.trim().split("\n") : [block.textContent];
      const heading = block.matches(".heading");
      return lines.map((line) => ({ heading, text: line.trim().replace(/\s+/g, " ") }));
    });
    entry.command = page.content.querySelector("pre")?.textContent;
    entry.words = { title: words(entry.title), tags: words(entry.tags.join(" ")), text: entry.lines.flatMap(({ text }) => words(text)) };
  }

  const input = $("search");
  const list = $("results");
  const preview = $("preview");
  const toast = $("toast");
  const chips = [...document.querySelectorAll("[data-query]")];
  /** Le mot que tape la démo : le premier des essais proposés. */
  const WORD = chips[0].dataset.query;
  const stars = new Set();
  let favoritesOnly = false;
  let hits = [];
  let selected = 0;
  let toastTimer = 0;

  function onlyFavorites(only) {
    favoritesOnly = only;
    $("favorites").setAttribute("aria-pressed", String(only));
  }

  /** Chaque mot tapé doit commencer un mot de la fiche. Le titre compte plus que le reste. */
  function search(query) {
    const pool = favoritesOnly ? ENTRIES.filter((entry) => stars.has(entry)) : ENTRIES;
    const asked = query.split(/\s+/).flatMap((word) => {
      const tagOnly = word.startsWith("#");
      return words(word).map((start) => ({ start, tagOnly }));
    });
    const score = (entry) =>
      asked.reduce((total, { start, tagOnly }) => {
        const found = (where) => entry.words[where].some((word) => word.startsWith(start));
        const points =
          (found("tags") && 4) + (!tagOnly && (found("title") && 8) + (found("text") && 1));
        return points ? total + points : -Infinity;
      }, 0);
    return pool
      .map((entry) => ({ entry, score: score(entry) }))
      .filter((hit) => hit.score >= 0)
      .sort((a, b) => b.score - a.score)
      .map((hit) => hit.entry);
  }

  /** Comme dans l'app : ce qu'on voit à coup sûr d'un extrait, en octets, et sa longueur. */
  const VISIBLE = 60;
  const LONGEST = 160;
  const isVisible = (text) => new TextEncoder().encode(text).length <= VISIBLE;

  /** Où commence un extrait : au plus tôt, tant que les mots trouvés se voient. */
  function beginning(text, lineStarts, found, asked) {
    // Le premier groupe de mots proches qui réunit le plus de mots cherchés.
    let best;
    for (const first of found) {
      const near = found.filter(({ to }) => to > first.from && isVisible(text.slice(first.from, to)));
      const seen = asked.flatMap((start) => near.find(({ word }) => word.startsWith(start)) ?? []);
      const to = Math.max(first.to, ...seen.map((passage) => passage.to));
      if (!best || seen.length > best.count) best = { from: first.from, to, count: seen.length };
    }
    if (!best) return 0;
    const isClose = (at) => at <= best.from && isVisible(text.slice(at, best.to));
    const wordStarts = [...text.matchAll(/ (?=\S*[\p{L}\p{N}])/gu)].map(({ index }) => index + 1);
    return lineStarts.find(isClose) ?? wordStarts.find(isClose) ?? best.from;
  }

  /**
   * Un extrait de la fiche, comme dans l'app : ses lignes à la suite, avec les mots trouvés
   * surlignés. Un titre de section n'y est que si l'un d'eux s'y trouve.
   */
  function snippet(entry, query) {
    const asked = query.split(/\s+/).filter((word) => !word.startsWith("#")).flatMap(words);
    const isFound = (piece) => words(piece).some((word) => asked.some((start) => word.startsWith(start)));
    // Un mot sur deux morceaux : les autres sont les espaces et la ponctuation entre eux.
    const pieces = (text) => text.split(/([\p{L}\p{N}]+)/u);

    let text = "";
    const lineStarts = [];
    for (const line of entry.lines) {
      if (line.heading && !pieces(line.text).some(isFound)) continue;
      if (text) text += " · ";
      if (words(line.text).length) lineStarts.push(text.length);
      text += line.text;
    }

    let at = 0;
    const parts = pieces(text).map((piece) => {
      const from = at;
      at += piece.length;
      return { isFound: isFound(piece), word: words(piece)[0], from, to: at };
    });
    const start = beginning(text, lineStarts, parts.filter((part) => part.isFound), asked);
    const end = start + LONGEST;
    const nodes = parts
      .filter(({ from, to }) => to > start && from < end)
      .map(({ isFound, from, to }) => {
        const shown = text.slice(Math.max(from, start), Math.min(to, end));
        return isFound ? make("mark", "", shown) : shown;
      });
    return make("div", "result-snippet", start ? "…" : "", ...nodes, text.length > end ? "…" : "");
  }

  const STAR =
    '<svg viewBox="0 0 24 24"><path d="m12 2.6 2.9 5.9 6.5.9-4.7 4.6 1.1 6.4-5.8-3-5.8 3 1.1-6.4L2.6 9.4l6.5-.9z"/></svg>';

  function row(entry, index) {
    // Comme dans l'app, l'étoile s'utilise à la souris : elle n'arrête pas la touche Tab.
    const star = make("button", stars.has(entry) ? "star on" : "star");
    star.type = "button";
    star.tabIndex = -1;
    star.title = stars.has(entry)
      ? t("Retirer des favoris", "Remove from favorites")
      : t("Ajouter aux favoris", "Add to favorites");
    star.setAttribute("aria-hidden", "true");
    star.innerHTML = STAR;
    star.addEventListener("click", (event) => {
      event.stopPropagation();
      if (!stars.delete(entry)) stars.add(entry);
      star.classList.toggle("on", stars.has(entry));
      item.classList.toggle("starred", stars.has(entry));
    });

    const kind = make("span", `kind kind-${entry.kind}`, KINDS[entry.kind][0]);
    const title = make("span", "result-title", entry.title);
    const item = make(
      "li",
      stars.has(entry) ? "result starred" : "result",
      make("div", "result-top", kind, title, star),
      snippet(entry, input.value),
    );
    item.id = `result-${index}`;
    item.setAttribute("role", "option");
    item.addEventListener("click", () => select(index));
    return item;
  }

  function select(index) {
    selected = index;
    const entry = hits[index];
    [...list.children].forEach((item, position) =>
      item.setAttribute("aria-selected", String(position === index)),
    );
    // Garde la ligne visible dans sa liste, sans faire défiler la page.
    const item = list.children[index];
    if (item) {
      list.scrollTop = Math.min(
        Math.max(list.scrollTop, item.offsetTop + item.offsetHeight + 8 - list.clientHeight),
        item.offsetTop - 8,
      );
    }
    input.setAttribute("aria-activedescendant", entry ? `result-${index}` : "");
    $("enter-label").textContent = !entry
      ? favoritesOnly
        ? t("toutes les fiches", "all notes")
        : t("créer la fiche", "create the note")
      : entry.command
        ? t("copier la commande", "copy the command")
        : t("ouvrir", "open");
    if (!entry) return;

    const meta = make(
      "p",
      "preview-meta",
      make("span", `kind kind-${entry.kind}`, KINDS[entry.kind][1]),
      ...entry.tags.map((tag) => make("span", "", `#${tag}`)),
      make("span", "age", entry.age),
    );
    const body = make("div", "markdown");
    body.innerHTML = entry.html;
    preview.replaceChildren(make("p", "preview-title", entry.title), meta, body);
    preview.scrollTop = 0;
  }

  function show(query) {
    input.value = query;
    hits = search(query);
    list.replaceChildren(...hits.map(row));
    list.scrollTop = 0;
    for (const chip of chips) chip.classList.toggle("current", chip.dataset.query === query);

    const empty = hits.length === 0;
    $("palette-body").hidden = empty;
    $("empty").hidden = !empty;
    if (empty) {
      const text = query.trim();
      $("empty").querySelector(".empty-title").textContent = !favoritesOnly
        ? t("Aucun résultat pour « {text} »", "No results for “{text}”", { text })
        : text
          ? t("Aucun favori pour « {text} »", "No favorites for “{text}”", { text })
          : t("Aucun favori pour l'instant", "No favorites yet");
      $("empty").querySelector(".empty-help").textContent = favoritesOnly
        ? t(
            "Clique sur l'étoile à droite d'une fiche : tu la retrouveras ici.",
            "Click the star to the right of a note: you'll find it here.",
          )
        : CREATES;
    }
    select(0);
  }

  function say(message) {
    clearTimeout(toastTimer);
    toast.textContent = message;
    toastTimer = setTimeout(() => (toast.textContent = ""), 2600);
  }

  async function copy(text, done) {
    try {
      await navigator.clipboard.writeText(text);
      say(done);
    } catch {
      say(t("Ton navigateur bloque la copie.", "Your browser blocks copying."));
    }
  }

  const CREATES = t(
    "Dans l'app, Entrée crée une fiche avec ce titre.",
    "In the app, Enter creates a note with this title.",
  );
  const COPIED = t("Commande copiée", "Command copied");

  /** Entrée, comme dans l'app : copie le premier bloc de code, ou ouvre la fiche. Sans résultat
      dans les favoris, elle cherche dans toutes les fiches. */
  function activate() {
    const entry = hits[selected];
    if (!entry && favoritesOnly) {
      onlyFavorites(false);
      show(input.value);
    } else if (!entry) say(CREATES);
    else if (entry.command) copy(entry.command, COPIED);
    else {
      say(
        t(
          "Dans l'app, Entrée ouvre cette fiche : elle n'a pas de commande à copier.",
          "In the app, Enter opens this note: it has no command to copy.",
        ),
      );
    }
  }

  // Les trois gestes, sous la démo : leurs touches s'enfoncent en même temps que la scène avance.
  const steps = [...$("steps").children].map((step) => [...step.querySelectorAll("kbd")]);
  const press = (...keys) => {
    for (const key of steps.flat()) key.classList.toggle("down", keys.includes(key));
  };

  let opening = true;
  const demo = calm
    ? { play() {}, stop() {} }
    : player($("demo-playback"), async (wait) => {
        // La scène ne copie rien : son message ne s'adresse pas aux lecteurs d'écran.
        toast.setAttribute("aria-live", "off");
        toast.textContent = "";
        onlyFavorites(false);
        show("");
        press(...steps[0]);
        // La première fois, le logo prend d'abord sa place (voir style.css).
        await wait(opening ? 1900 : 900);
        opening = false;
        press();
        for (const [index, letter] of [...WORD].entries()) {
          show(input.value + letter);
          press(steps[1][index]);
          await wait(190);
        }
        press();
        await wait(1000);
        press(...steps[2]);
        await wait(250);
        say(COPIED);
        await wait(900);
        press();
      });

  /** Le visiteur prend la main : la scène s'arrête là où elle en est. */
  function takeOver() {
    toast.setAttribute("aria-live", "polite");
    opening = false;
    demo.stop();
    press();
  }

  input.addEventListener("focus", takeOver);
  input.addEventListener("input", () => {
    takeOver();
    show(input.value);
  });
  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    const last = hits.length - 1;
    const actions = {
      ArrowDown: () => select(Math.min(selected + 1, last)),
      ArrowUp: () => select(Math.max(selected - 1, 0)),
      Enter: activate,
      Escape: () => show(""),
    };
    if (!actions[event.key] || (last < 0 && event.key.startsWith("Arrow"))) return;
    event.preventDefault();
    actions[event.key]();
  });

  for (const chip of chips) {
    chip.addEventListener("click", () => {
      takeOver();
      onlyFavorites(false);
      show(chip.dataset.query);
    });
  }

  $("favorites").addEventListener("click", () => {
    takeOver();
    onlyFavorites(!favoritesOnly);
    show(input.value);
  });

  $("demo").addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (!button) return;
    if (button.dataset.say) {
      takeOver();
      say(button.dataset.say);
    } else if (button.matches(".copy-button")) {
      takeOver();
      const command = button.closest(".code-block").querySelector("pre").textContent;
      copy(command, t("Copié dans le presse-papiers", "Copied to the clipboard"));
    } else if (button.matches(".run-button")) {
      takeOver();
      say(
        t(
          "Dans l'app, la commande s'écrit dans ton terminal, sans se lancer.",
          "In the app, the command is typed in your terminal, without running.",
        ),
      );
    }
  });
  list.addEventListener("pointerdown", takeOver);

  // Le vrai raccourci de DBB marche aussi sur la page. Sur Mac seulement : ailleurs, Alt+Espace
  // ouvre le menu de la fenêtre.
  if (/Mac/.test(navigator.userAgent)) {
    addEventListener("keydown", (event) => {
      if (event.code !== "Space" || !event.altKey) return;
      event.preventDefault();
      input.focus();
      input.select();
    });
  }

  if (calm) {
    show(WORD);
  } else {
    show("");
    whenSeen($("demo"), demo.play);
  }

  // -----------------------------------------------------------------------------------------
  // L'IA complète une fiche
  // -----------------------------------------------------------------------------------------

  const scene = $("ai-scene");
  const composer = scene.querySelector(".composer");
  const composerText = scene.querySelector(".composer-text");
  const status = $("ai-status");

  /** `step` : ask, writing, done, kept ou undone (voir style.css). */
  const REPLY = composerText.textContent;
  function setScene(step, text = REPLY, typed = false) {
    scene.dataset.step = step;
    composerText.textContent = text;
    composer.classList.toggle("filled", typed);
  }

  if (!calm) {
    const sheet = scene.querySelector(".sheet");
    const request = scene.querySelector(".message.user").textContent.trim().replace(/\s+/g, " ");
    const invitation = t(
      "Dis ce qu'il faut changer, ou pose une question…",
      "Say what to change, or ask a question…",
    );
    const edited = status.textContent;

    const film = player(
      $("ai-playback"),
      async (wait) => {
        status.setAttribute("aria-live", "off");
        // La fenêtre prend d'emblée sa taille finale : la page ne bouge pas quand l'IA écrit.
        sheet.style.minHeight = "";
        setScene("done");
        sheet.style.minHeight = `${sheet.offsetHeight}px`;
        setScene("ask", invitation);
        await wait(700);
        for (let end = 3; end < request.length + 3; end += 3) {
          setScene("ask", request.slice(0, end), true);
          await wait(40);
        }
        await wait(400);
        setScene("writing");
        await wait(1500);
        status.textContent = edited;
        setScene("done");
        await wait(700);
      },
      (paused) => scene.classList.toggle("paused", paused),
    );
    addEventListener("resize", () => (sheet.style.minHeight = ""));
    whenSeen(scene, film.play);
  }

  function answer(step, message) {
    setScene(step);
    status.setAttribute("aria-live", "polite");
    status.textContent = message;
  }
  $("ai-keep").addEventListener("click", () =>
    answer(
      "kept",
      t("Ajouts gardés. Il reste à enregistrer la fiche.", "Additions kept. The note still needs saving."),
    ),
  );
  $("ai-undo").addEventListener("click", () =>
    answer("undone", t("La fiche est revenue à son état d'avant.", "The note is back as it was.")),
  );
})();
