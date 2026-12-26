// Commun à toutes les pages : la couleur de la barre de navigation, les boutons « Copier », et les
// liens de téléchargement, qui suivent la dernière version publiée sur GitHub. Si GitHub ne répond
// pas, ceux de la page restent : une version plus ancienne, qui se met à jour d'elle-même une fois
// installée.
(() => {
  "use strict";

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
        button.textContent = "Copié";
      } catch {
        button.textContent = "Bloqué";
      }
      setTimeout(() => (button.textContent = "Copier"), 1800);
    });
  }

  // -----------------------------------------------------------------------------------------
  // La dernière version publiée
  // -----------------------------------------------------------------------------------------

  const megabytes = new Intl.NumberFormat("fr-FR", { maximumSignificantDigits: 2 });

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
        text.textContent = `${asset.name} · ${megabytes.format(asset.size / 1e6)}\u00a0Mo`;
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
