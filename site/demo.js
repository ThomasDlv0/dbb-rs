// Les deux démos de la page : la barre de recherche, qu'on peut vraiment utiliser, et l'IA qui
// complète une fiche. Elles se jouent toutes seules une fois, sauf si le visiteur a demandé moins
// d'animations : elles montrent alors directement leur dernière image.
(() => {
  "use strict";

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
    playing: ["Pause", "M8 5v14M16 5v14"],
    paused: ["Reprendre", "M8 5l11 7-11 7z"],
    done: ["Rejouer", "M4 5v5h5M4.6 14.5a8 8 0 1 0 1.6-8.3L4 10"],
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
        ${terminal ? '<button type="button" class="run-button"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5 7 5 5-5 5M13 18h6"/></svg>Terminal</button>' : ""}
        <button type="button" class="copy-button">Copier</button>
      </span></div>
      <pre><code>${html}</code></pre>
    </div>`;
  const heading = (text) => `<p class="heading">${text}</p>`;

  const KINDS = {
    fix: ["Solution", "Problème → solution"],
    note: ["Cours", "Note de cours"],
    snippet: ["Cmd", "Commande"],
  };

  // Les fiches d'exemple, de la dernière consultée à la plus ancienne.
  const ENTRIES = [
    {
      kind: "fix",
      title: "Nginx ne démarre pas : port 80 déjà utilisé",
      tags: ["nginx", "linux"],
      age: "il y a 5 h",
      html: `${heading("Problème")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
        ${heading("Cause")}<p>Apache tournait encore sur le serveur.</p>
        ${heading("Solution")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
    },
    {
      kind: "snippet",
      title: "Lister tous les conteneurs Docker",
      tags: ["docker"],
      age: "hier",
      html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
        ${heading("À quoi ça sert")}<p>Voir tous les conteneurs, même arrêtés, avec leur état.</p>`,
    },
    {
      kind: "fix",
      title: "SSH : Permission denied (publickey)",
      tags: ["ssh", "linux"],
      age: "hier",
      html: `${heading("Problème")}<p><code>ssh moi@serveur</code> répond <code>Permission denied (publickey)</code>, alors que ma clé est bien dans <code>~/.ssh/authorized_keys</code> sur le serveur.</p>
        ${heading("Solution")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
    },
    {
      kind: "snippet",
      title: "Renouveler un certificat Let's Encrypt",
      tags: ["ssl", "certbot", "nginx"],
      age: "il y a 2 jours",
      html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
        ${heading("À quoi ça sert")}<p>Renouvelle les certificats qui expirent dans moins de 30 jours. Certbot recharge nginx tout seul s'il l'a configuré.</p>
        ${heading("À savoir")}<ul><li><code>sudo certbot renew --dry-run</code> teste sans rien changer.</li></ul>`,
    },
    {
      kind: "snippet",
      title: "Git : annuler le dernier commit",
      tags: ["git"],
      age: "il y a 2 jours",
      html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
        ${heading("À quoi ça sert")}<p>Retire le dernier commit et garde ses modifications, prêtes à être committées de nouveau.</p>`,
    },
    {
      kind: "snippet",
      title: "Nginx : rediriger HTTP vers HTTPS",
      tags: ["nginx", "ssl"],
      age: "il y a 3 jours",
      html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
        ${heading("À quoi ça sert")}<p>Envoie toutes les visites en HTTPS. Le certificat se déclare dans le bloc <code>listen 443 ssl</code>, avec <code>ssl_certificate</code> et <code>ssl_certificate_key</code>.</p>`,
    },
    {
      kind: "snippet",
      title: "Vider le cache DNS",
      tags: ["dns", "réseau"],
      age: "il y a 3 jours",
      html: `<p>Sur Mac :</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
        <p>Sous Windows :</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
    },
    {
      kind: "note",
      title: "Cours réseau : le modèle OSI",
      tags: ["réseau", "cours"],
      age: "il y a 4 jours",
      html: `${heading("Résumé")}<p>Le modèle OSI découpe une communication réseau en <strong>7 couches</strong>, de la plus matérielle à la plus proche de l'application.</p>
        ${heading("Points clés")}<ul><li>Couche 1, physique : câbles, ondes</li><li>Couche 2, liaison : Ethernet, adresses MAC</li><li>Couche 3, réseau : IP, routage</li><li>Couche 4, transport : TCP et UDP</li><li>Couche 7, application : HTTP, DNS, SSH</li></ul>`,
    },
    {
      kind: "snippet",
      title: "Compresser un dossier",
      tags: ["linux"],
      age: "il y a 4 jours",
      html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">dossier/</i>')}
        ${heading("À quoi ça sert")}<p>Crée une archive compressée du dossier.</p>`,
    },
  ];

  /** Les mots d'un texte, sans accents ni majuscules, comme la recherche de l'app. */
  const words = (text) =>
    text
      .normalize("NFD")
      .replace(/\p{M}/gu, "")
      .toLowerCase()
      .match(/[\p{L}\p{N}]+/gu) ?? [];

  for (const entry of ENTRIES) {
    const page = document.createElement("template");
    page.innerHTML = entry.html;
    // Le texte brut de la fiche, pour y chercher et en montrer un extrait.
    entry.text = [...page.content.querySelectorAll("p, li, pre")]
      .map((block) => block.textContent.trim().replace(/\s+/g, " "))
      .join(" · ");
    entry.command = page.content.querySelector("pre")?.textContent;
    entry.words = { title: words(entry.title), tags: words(entry.tags.join(" ")), text: words(entry.text) };
  }

  const input = $("search");
  const list = $("results");
  const preview = $("preview");
  const toast = $("toast");
  const chips = [...document.querySelectorAll("[data-query]")];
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

  /** Un extrait de la fiche, à partir du premier mot trouvé, avec ces mots surlignés. */
  function snippet(entry, query) {
    const asked = query.split(/\s+/).filter((word) => !word.startsWith("#")).flatMap(words);
    // Un mot sur deux morceaux : les autres sont les espaces et la ponctuation entre eux.
    const pieces = entry.text.split(/([\p{L}\p{N}]+)/u);
    const found = (piece) => words(piece).some((word) => asked.some((start) => word.startsWith(start)));
    const first = pieces.findIndex(found);
    const from = first > 9 ? first - 6 : 0;
    const nodes = pieces
      .slice(from, from + 40)
      .map((piece) => (found(piece) ? make("mark", "", piece) : piece));
    return make("div", "result-snippet", from ? "… " : "", ...nodes);
  }

  const STAR =
    '<svg viewBox="0 0 24 24"><path d="m12 2.6 2.9 5.9 6.5.9-4.7 4.6 1.1 6.4-5.8-3-5.8 3 1.1-6.4L2.6 9.4l6.5-.9z"/></svg>';

  function row(entry, index) {
    // Comme dans l'app, l'étoile s'utilise à la souris : elle n'arrête pas la touche Tab.
    const star = make("button", stars.has(entry) ? "star on" : "star");
    star.type = "button";
    star.tabIndex = -1;
    star.title = stars.has(entry) ? "Retirer des favoris" : "Ajouter aux favoris";
    star.setAttribute("aria-hidden", "true");
    star.innerHTML = STAR;
    star.addEventListener("click", (event) => {
      event.stopPropagation();
      if (!stars.delete(entry)) stars.add(entry);
      star.classList.toggle("on", stars.has(entry));
    });

    const kind = make("span", `kind kind-${entry.kind}`, KINDS[entry.kind][0]);
    const title = make("span", "result-title", entry.title);
    const item = make(
      "li",
      "result",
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
        ? "toutes les fiches"
        : "créer la fiche"
      : entry.command
        ? "copier la commande"
        : "ouvrir";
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
        ? `Aucun résultat pour « ${text} »`
        : text
          ? `Aucun favori pour « ${text} »`
          : "Aucun favori pour l'instant";
      $("empty").querySelector(".empty-help").textContent = favoritesOnly
        ? "Clique sur l'étoile à droite d'une fiche : tu la retrouveras ici."
        : "Dans l'app, Entrée crée une fiche avec ce titre.";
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
      say("Ton navigateur bloque la copie.");
    }
  }

  /** Entrée, comme dans l'app : copie le premier bloc de code, ou ouvre la fiche. Sans résultat
      dans les favoris, elle cherche dans toutes les fiches. */
  function activate() {
    const entry = hits[selected];
    if (!entry && favoritesOnly) {
      onlyFavorites(false);
      show(input.value);
    } else if (!entry) say("Dans l'app, Entrée crée une fiche avec ce titre.");
    else if (entry.command) copy(entry.command, "Commande copiée");
    else say("Dans l'app, Entrée ouvre cette fiche : elle n'a pas de commande à copier.");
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
        for (const [index, letter] of [..."cert"].entries()) {
          show(input.value + letter);
          press(steps[1][index]);
          await wait(190);
        }
        press();
        await wait(1000);
        press(...steps[2]);
        await wait(250);
        say("Commande copiée");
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
      copy(button.closest(".code-block").querySelector("pre").textContent, "Copié dans le presse-papiers");
    } else if (button.matches(".run-button")) {
      takeOver();
      say("Dans l'app, la commande s'écrit dans ton terminal, sans se lancer.");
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
    show("cert");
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
  function setScene(step, text = "Réponds, ou demande une autre modification…", typed = false) {
    scene.dataset.step = step;
    composerText.textContent = text;
    composer.classList.toggle("filled", typed);
  }

  if (!calm) {
    const sheet = scene.querySelector(".sheet");
    const request = scene.querySelector(".message.user").textContent.trim().replace(/\s+/g, " ");
    const invitation = "Dis ce qu'il faut changer, ou pose une question…";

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
        status.textContent = "Fiche modifiée · ajouts surlignés";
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
    answer("kept", "Ajouts gardés. Il reste à enregistrer la fiche."),
  );
  $("ai-undo").addEventListener("click", () =>
    answer("undone", "La fiche est revenue à son état d'avant."),
  );
})();
