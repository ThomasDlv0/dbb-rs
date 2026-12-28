// Commun à toutes les pages : le choix de la langue, la couleur de la barre de navigation, les
// boutons « Copier », et les liens de téléchargement, qui suivent la dernière version publiée sur
// GitHub. Si GitHub ne répond pas, ceux de la page restent : une version plus ancienne, qui se met à
// jour d'elle-même une fois installée.
(() => {
  "use strict";

  // -----------------------------------------------------------------------------------------
  // La langue : une page par langue, et ces scripts servent à toutes
  // -----------------------------------------------------------------------------------------

  const language = document.documentElement.lang;

  /**
   * Le texte dans la langue de la page : `t("Copié", "Copied")`, ou avec une valeur
   * `t("Télécharger pour {system}", "Download for {system}", { system })`. Les autres langues ont
   * leur fichier (texts.de.js…), où l'on cherche le texte anglais.
   */
  const t = (fr, en, values = {}) => {
    const text = language === "fr" ? fr : (window.dbbTexts?.[en] ?? en);
    return text.replace(/\{(\w+)\}/g, (_, name) => values[name]);
  };
  window.dbb = { t };

  /** Les rubriques sont les mêmes, dans le même ordre, d'une langue à l'autre. */
  const sections = [...document.querySelectorAll("main > section")];

  // Le choix est retenu : la prochaine visite s'ouvre dans cette langue (voir l'en-tête des pages).
  // La page s'ouvre aussi là où on en était.
  function remember(event) {
    const passed = sections.filter((section) => section.getBoundingClientRect().top < 180);
    try {
      localStorage.setItem("dbb-language", event.currentTarget.lang);
      if (passed.length > 1) sessionStorage.setItem("dbb-section", passed.length - 1);
    } catch {
      // Sans stockage, le lien change de langue quand même.
    }
  }
  for (const link of document.querySelectorAll("a[hreflang]")) {
    link.addEventListener("click", remember);
    link.addEventListener("auxclick", remember);
  }
  try {
    const section = sections[sessionStorage.getItem("dbb-section") ?? -1];
    sessionStorage.removeItem("dbb-section");
    section?.scrollIntoView({ behavior: "instant" });
  } catch {
    // Rien à retrouver.
  }

  // Le menu des langues se referme comme les autres menus : un clic à côté, Échap, ou le clavier qui
  // en sort.
  const menu = document.querySelector(".languages");
  addEventListener("click", (event) => {
    if (!menu.contains(event.target)) menu.open = false;
  });
  menu.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !menu.open) return;
    menu.open = false;
    menu.querySelector("summary").focus();
  });
  menu.addEventListener("focusout", (event) => {
    if (event.relatedTarget && !menu.contains(event.relatedTarget)) menu.open = false;
  });

  // -----------------------------------------------------------------------------------------
  // La barre de navigation : noire au-dessus de l'indigo, indigo au-dessus de la page
  // -----------------------------------------------------------------------------------------

  const topbar = document.querySelector(".topbar");
  const fields = document.querySelectorAll(".hero, .doc-head, .site-footer");

  function tint() {
    const middle = topbar.offsetTop + topbar.offsetHeight / 2;
    const over = [...fields].some((field) => {
      const { top, bottom } = field.getBoundingClientRect();
      return top < middle && bottom > middle;
    });
    topbar.classList.toggle("on-field", over);
  }
  addEventListener("scroll", tint, { passive: true });
  addEventListener("resize", tint);
  tint();

  // -----------------------------------------------------------------------------------------
  // Copier une commande
  // -----------------------------------------------------------------------------------------

  for (const button of document.querySelectorAll("[data-copy]")) {
    button.addEventListener("click", async () => {
      const command = button.closest(".code-block").querySelector("pre").textContent;
      try {
        await navigator.clipboard.writeText(command.trimEnd());
        button.textContent = t("Copié", "Copied");
      } catch {
        button.textContent = t("Bloqué", "Blocked");
      }
      setTimeout(() => (button.textContent = t("Copier", "Copy")), 1800);
    });
  }

  // -----------------------------------------------------------------------------------------
  // La dernière version publiée
  // -----------------------------------------------------------------------------------------

  const megabytes = new Intl.NumberFormat(language, { maximumSignificantDigits: 2 });

  /** Écrit la version, les noms de fichiers et leurs liens partout où la page les donne. */
  async function update() {
    const response = await fetch("https://api.github.com/repos/ThomasDlv0/dbb-rs/releases/latest");
    if (!response.ok) return;
    const { tag_name: version, assets } = await response.json();
    const find = (end) => assets.find(({ name }) => name.endsWith(end));

    for (const link of document.querySelectorAll("[data-asset]")) {
      const asset = find(link.dataset.asset);
      if (asset) link.href = asset.browser_download_url;
    }
    for (const text of document.querySelectorAll("[data-file]")) {
      const asset = find(text.dataset.file);
      if (asset) {
        text.textContent = `${asset.name} · ${megabytes.format(asset.size / 1e6)}\u00a0${t("Mo", "MB")}`;
      }
    }
    for (const text of document.querySelectorAll("[data-filename]")) {
      const asset = find(text.dataset.filename);
      if (asset) text.textContent = asset.name;
    }
    for (const text of document.querySelectorAll("[data-version]")) {
      text.textContent = text.dataset.version === "number" ? version.replace("v", "") : version;
    }
    dispatchEvent(new Event("release"));
  }
  update().catch(() => {});
})();
