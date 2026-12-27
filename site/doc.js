// Les pages de documentation : le sommaire suit la lecture, les commandes sont en couleurs, et
// elles prennent l'adresse et les noms que le visiteur écrit.
(() => {
  "use strict";

  // -----------------------------------------------------------------------------------------
  // Le sommaire
  // -----------------------------------------------------------------------------------------

  const toc = document.querySelector(".toc");
  const links = [...toc.querySelectorAll("a")];
  const sections = links.map((link) => document.querySelector(link.getAttribute("href")));
  const narrow = matchMedia("(max-width: 960px)");

  /** Replié en haut de la page sur un petit écran, toujours ouvert à gauche sinon. */
  const fold = () => (toc.open = !narrow.matches);
  narrow.addEventListener("change", fold);
  fold();
  toc.addEventListener("click", (event) => {
    if (narrow.matches && event.target.closest("a")) toc.open = false;
  });

  function follow() {
    // La dernière rubrique passée sous la barre ; tout en bas de la page, la dernière.
    const end = innerHeight + scrollY >= document.documentElement.scrollHeight - 2;
    const passed = sections.filter((section) => section.getBoundingClientRect().top < 180).length;
    const current = end ? links.length - 1 : Math.max(0, passed - 1);
    links.forEach((link, index) => {
      if (index !== current) {
        link.removeAttribute("aria-current");
      } else if (!link.hasAttribute("aria-current")) {
        link.setAttribute("aria-current", "location");
        // Le sommaire défile seul, sans entraîner la page.
        const top = link.offsetTop - toc.offsetTop;
        if (top < toc.scrollTop || top > toc.scrollTop + toc.clientHeight - 60) {
          toc.scrollTop = top - 80;
        }
      }
    });
  }
  addEventListener("scroll", follow, { passive: true });
  follow();

  // -----------------------------------------------------------------------------------------
  // Les couleurs des commandes, comme dans l'app
  // -----------------------------------------------------------------------------------------

  /** Colore les commandes et leurs options, sans changer le texte : il reste copiable tel quel. */
  function colour(code) {
    let command = true;
    const walker = document.createTreeWalker(code, NodeFilter.SHOW_TEXT);
    const nodes = [];
    while (walker.nextNode()) nodes.push(walker.currentNode);
    for (const node of nodes) {
      // Une valeur du visiteur ou un numéro de version : jamais une commande.
      if (node.parentElement !== code) {
        command = false;
        continue;
      }
      const pieces = node.textContent.split(/(\s+)/).map((piece) => {
        if (/^\s*$/.test(piece)) {
          if (piece.includes("\n")) command = true;
          return piece;
        }
        let kind = "";
        if (["|", "&&", "do", "done", "for"].includes(piece)) {
          kind = "op";
          command = piece !== "for";
        } else if (command) {
          kind = "cmd";
          command = piece === "sudo";
        } else if (/^--?[a-z]/i.test(piece)) {
          kind = "flag";
        }
        if (!kind) return piece;
        const token = document.createElement("i");
        token.className = kind;
        token.textContent = piece;
        return token;
      });
      node.replaceWith(...pieces);
    }
  }
  for (const code of document.querySelectorAll(".code-block:not([data-plain]) pre code")) colour(code);

  // -----------------------------------------------------------------------------------------
  // Adapter les commandes au serveur du visiteur
  // -----------------------------------------------------------------------------------------

  const form = document.getElementById("adapt");
  if (!form) return;

  const { t } = window.dbb;
  const STORE = "dbb-doc";
  const note = form.querySelector(".adapt-note");
  const quiet = note.textContent;
  const fill = (name, value) => {
    for (const text of document.querySelectorAll(`[data-fill="${name}"]`)) text.textContent = value;
  };

  function adapt() {
    let refused = false;
    for (const input of form.elements) {
      // Une adresse collée depuis un navigateur : on n'en garde que le nom.
      const typed = input.value
        .trim()
        .toLowerCase()
        .replace(/^https?:\/\//, "")
        .replace(/\/.*$/, "");
      // Ces valeurs finissent dans des commandes : seuls les caractères attendus passent.
      const valid = new RegExp(`^(?:${input.pattern})$`).test(typed);
      input.setAttribute("aria-invalid", String(typed !== "" && !valid));
      refused ||= typed !== "" && !valid;
      const value = valid ? typed : input.placeholder;
      fill(input.name, value);
      if (input.name === "domain") fill("subdomain", value.split(".").slice(0, -2).join(".") || "@");
    }
    note.textContent = refused
      ? t(
          "La case entourée de rouge n'a pas la bonne forme : les commandes gardent l'exemple.",
          "The box outlined in red isn't in the right form: the commands keep the example.",
        )
      : quiet;
  }

  try {
    const saved = JSON.parse(localStorage.getItem(STORE) ?? "{}");
    for (const input of form.elements) input.value = saved[input.name] ?? "";
  } catch {
    // Sans stockage, les cases repartent vides.
  }
  form.hidden = false;
  form.addEventListener("submit", (event) => event.preventDefault());
  form.addEventListener("input", () => {
    adapt();
    try {
      localStorage.setItem(STORE, JSON.stringify(Object.fromEntries(new FormData(form))));
    } catch {
      // Rien à faire : les commandes sont adaptées quand même.
    }
  });
  adapt();
})();
