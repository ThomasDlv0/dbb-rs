// Le téléchargement sur la page d'accueil : le bouton propose le fichier du système du visiteur, et
// les trois systèmes deviennent des onglets.
(() => {
  "use strict";

  const { t } = window.dbb;
  const $ = (id) => document.getElementById(id);

  const agent = navigator.userAgent;
  // Un iPad se présente comme un Mac, mais un Mac n'a pas d'écran tactile.
  const phone =
    /Android|iPhone|iPad|iPod/.test(agent) || (/Mac/.test(agent) && navigator.maxTouchPoints > 1);
  const system = phone
    ? null
    : /Windows/.test(agent)
      ? "windows"
      : /Mac/.test(agent)
        ? "mac"
        : /Linux/.test(agent)
          ? "linux"
          : null;

  const panels = [...document.querySelectorAll(".system")];
  const tabs = $("systems");
  const install = tabs.closest("section");

  // -----------------------------------------------------------------------------------------
  // Les trois systèmes, en onglets
  // -----------------------------------------------------------------------------------------

  function choose(id, focus = false) {
    for (const panel of panels) panel.hidden = panel.id !== id;
    for (const tab of tabs.children) {
      const current = tab.dataset.system === id;
      tab.setAttribute("aria-selected", String(current));
      tab.tabIndex = current ? 0 : -1;
      if (current && focus) tab.focus();
    }
  }

  for (const panel of panels) {
    const tab = document.createElement("button");
    tab.type = "button";
    tab.id = `tab-${panel.id}`;
    tab.dataset.system = panel.id;
    tab.textContent = panel.dataset.name;
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-controls", panel.id);
    tab.addEventListener("click", () => choose(panel.id));
    tabs.append(tab);
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
  }
  tabs.setAttribute("role", "tablist");
  tabs.setAttribute("aria-label", t("Ton système", "Your system"));
  tabs.hidden = false;
  tabs.addEventListener("keydown", (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const index = panels.findIndex((panel) => !panel.hidden);
    choose(panels[(index + step + panels.length) % panels.length].id, true);
  });
  choose(system ?? "mac");

  // -----------------------------------------------------------------------------------------
  // Le bouton du premier écran
  // -----------------------------------------------------------------------------------------

  const main = $("download");
  const note = $("download-note");

  /** De « DBB_0.5.4_universal.dmg · 11 Mo », tire la taille et la version. */
  function describe() {
    const panel = $(system);
    const file = panel.querySelector("[data-file]").textContent;
    const [name, size] = file.split(" · ");
    const needs = {
      mac: t("macOS 11 et plus", "macOS 11 or later"),
      windows: t("PC 64 bits", "64-bit PC"),
      linux: t("AppImage, PC 64 bits", "AppImage, 64-bit PC"),
    };
    main.href = panel.querySelector(".button").href;
    const others = document.createElement("a");
    others.href = `#${install.id}`;
    others.textContent = t("Autres systèmes", "Other systems");
    note.replaceChildren(
      `${t("Gratuit", "Free")} · ${needs[system]} · ${size}`,
      document.createElement("br"),
      `${t("Version", "Version")} ${name.split("_")[1]} · `,
      others,
    );
  }

  if (system) {
    main.textContent = t("Télécharger pour {system}", "Download for {system}", {
      system: $(system).dataset.name,
    });
    describe();
    // Une version plus récente est arrivée (common.js).
    addEventListener("release", describe);
    // Le fichier part, et la page montre quoi en faire : le système va se méfier au lancement.
    main.addEventListener("click", () => {
      choose(system);
      install.scrollIntoView();
    });
  } else if (phone) {
    // Rien à télécharger ici : la place va à la démo.
    main.hidden = true;
    note.textContent = t(
      "Gratuit, à installer sur un ordinateur : Mac, Windows ou Linux.",
      "Free, to install on a computer: Mac, Windows or Linux.",
    );
    $("phone-note").hidden = false;
  }

  // Le raccourci, écrit comme sur le clavier du visiteur.
  if (system && system !== "mac") {
    for (const key of document.querySelectorAll("[data-key=alt]")) key.textContent = "Alt";
    for (const text of document.querySelectorAll("[data-shortcut]")) {
      text.textContent = t("Alt\u00a0+\u00a0Espace", "Alt\u00a0+\u00a0Space");
    }
  }
})();
