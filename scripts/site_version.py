#!/usr/bin/env python3
"""Écrit dans les pages du site la dernière version publiée, et la taille de ses fichiers.

Les pages la suivent déjà toutes seules (site/common.js) : ceci est pour les visiteurs sans
JavaScript. À lancer une fois la version publiée. Les pages des autres langues sont refaites aussi :

    python3 scripts/site_version.py
"""

import json
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = "https://api.github.com/repos/ThomasDlv0/dbb-rs/releases/latest"
# Les pages écrites à la main. Celles des autres langues en viennent (languages.py).
PAGES = ["index.html", "install.html", "server.html"] + [
    f"fr/{name}" for name in ("index.html", "installer.html", "serveur.html")
]


def megabytes(size, is_french):
    """Deux chiffres, comme dans common.js : 11, 4.7, ou 4,7 en français."""
    size /= 1e6
    text = f"{size:.0f}" if size >= 10 else f"{size:.1f}".removesuffix(".0")
    return text.replace(".", ",") if is_french else text


def main():
    with urllib.request.urlopen(RELEASE) as response:
        release = json.load(response)
    version = release["tag_name"].removeprefix("v")
    sizes = {asset["name"]: asset["size"] for asset in release["assets"]}

    for page in PAGES:
        file = ROOT / "site" / page
        html = file.read_text()
        old = re.search(r"\bDBB_(\d+\.\d+\.\d+)_|\bv(\d+\.\d+\.\d+)\b", html)
        old = old[1] or old[2]
        html = re.sub(rf"(?<![\d.]){re.escape(old)}(?![\d.]*\d)", version, html)

        def with_size(match):
            size = megabytes(sizes[match[1]], page.startswith("fr/"))
            return f"{match[1]} · {size}&nbsp;"

        html = re.sub(r"(DBB_[\w.-]+) · [\d.,]+&nbsp;", with_size, html)
        for name in re.findall(r"releases/download/v[\d.]+/([\w.-]+)", html):
            assert name in sizes, f"{page} : {name} n'est pas dans la version {version}"
        file.write_text(html)
        print(f"site/{page} : {old} → {version}", flush=True)

    sys.exit(subprocess.call([sys.executable, ROOT / "scripts" / "languages.py"]))


if __name__ == "__main__":
    main()
