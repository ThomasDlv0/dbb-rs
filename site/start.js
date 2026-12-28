// Dans l'en-tête de chaque page, avant qu'elle s'affiche.
(() => {
  "use strict";

  const { documentElement: root, currentScript } = document;
  // Sans JavaScript, la page montre tout d'emblée : la démo déjà remplie, les trois systèmes.
  root.classList.add("js");

  // Le visiteur a choisi une autre langue (common.js) : il la retrouve en revenant. L'en-tête donne
  // l'adresse de la page dans chaque langue où elle existe : le guide du serveur n'en a que deux.
  try {
    const language = localStorage.getItem("dbb-language");
    const link = document.querySelector(`link[hreflang="${language}"]`);
    if (link && language !== root.lang) {
      const page = link.href.replace("https://thomasdlv0.github.io/dbb-rs/", "./");
      location.replace(new URL(page, currentScript.src));
    }
  } catch {
    // Sans stockage, la page reste dans sa langue.
  }
})();
