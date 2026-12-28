#!/usr/bin/env python3
"""Écrit le site et le README dans les huit langues qu'on n'écrit pas à la main.

Le français et l'anglais s'écrivent à la main. Les autres langues viennent des pages et du README
anglais, et de `scripts/languages/<langue>.json`, qui donne la traduction de chaque texte. On change
donc la page anglaise ou une traduction, jamais une page de `site/de`, puis on lance ce script :

    python3 scripts/languages.py            écrit les pages, les textes des scripts et les README
    python3 scripts/languages.py --check    n'écrit rien : dit ce qui manque ou n'est plus à jour

Dans une traduction, la mise en forme est abrégée. Elle garde les mêmes marques que l'anglais :

    ‹Enter›      une touche             `dbb`        du code
    **mot**      en gras                ==mot==      surligné, dans un titre
    [mot]()      un lien                {mot}        un bout de phrase qui a son propre style

Les liens et les touches gardent l'ordre de l'anglais. Sinon, un lien donne son numéro : [mot](2).
Un accent grave que la page montre s'écrit \\`.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
WEB = "https://thomasdlv0.github.io/dbb-rs/"
ISSUES = "https://github.com/ThomasDlv0/dbb-rs/issues"

# Le code de chaque langue, son nom, et sa région pour les aperçus de liens.
LANGUAGES = {
    "de": ("Deutsch", "de_DE"),
    "en": ("English", "en_US"),
    "es": ("Español", "es_ES"),
    "fr": ("Français", "fr_FR"),
    "it": ("Italiano", "it_IT"),
    "nl": ("Nederlands", "nl_NL"),
    "pl": ("Polski", "pl_PL"),
    "pt": ("Português", "pt_BR"),
    "ru": ("Русский", "ru_RU"),
    "uk": ("Українська", "uk_UA"),
}
WRITTEN_BY_HAND = ("en", "fr")
# Les pages traduites, et leur nom français.
PAGES = {"index.html": "index.html", "install.html": "installer.html"}
SCRIPTS = ("common.js", "demo.js", "download.js")
# La police du site n'a pas toutes leurs lettres : elles prennent celle de l'ordinateur (style.css).
WITHOUT_THE_FONT = ("pl", "ru", "uk")

# Ces textes sont les mêmes partout, sauf si une traduction dit le contraire.
NAMES = set(
    """#certbot #dns #nginx #ssl #ssh #windows Alt ChatGPT Claude Cmd Ctrl DBB DOCX DeepSeek Enter Esc
    Gemini Git GitHub Kimi Linux MB Mac Mistral PDF PNG Shift Terminal Version Windows **Linux**
    **Windows** bash cert certbot cmd dns docker git linux macOS nginx renew ssh ssl sudo
    ⌘/Ctrl""".split()
) | {"Linux, .deb", "Linux, AppImage", "\\`\\`\\`bash", "chmod 700 ~/.ssh", "chmod 600 ~/.ssh/authorized_keys"}

# Ce que seules les traductions disent.
WRITTEN_WITH_AN_AI = (
    "This page was translated with an AI. If a sentence sounds wrong, [report it]()."
)
FOR_DEVELOPERS = "How to build, test and publish DBB is explained [in the English README]()."


class Translations:
    """Les traductions d'une langue. Retient celles qui manquent et celles qui ont servi."""

    def __init__(self, language):
        self.language = language
        self.file = ROOT / "scripts" / "languages" / f"{language}.json"
        self.texts = json.loads(self.file.read_text()) if self.file.exists() else {}
        self.missing = {}
        self.used = set()

    def get(self, english):
        self.used.add(english)
        if english in self.texts:
            return self.texts[english]
        is_address = re.fullmatch(r"[\w.-]+\.(com|ai)", english)
        if english not in NAMES and not is_address:
            self.missing[english] = None
        return english

    def problems(self):
        where = self.file.relative_to(ROOT)
        yield from (f"{where}, à traduire : {text}" for text in self.missing)
        yield from (f"{where}, ne sert plus : {text}" for text in self.texts if text not in self.used)


# ------------------------------------------------------------------------------------------------
# Lire une page
# ------------------------------------------------------------------------------------------------

# Un commentaire, un bloc qu'on ne traduit pas, une balise, ou du texte.
TOKEN = re.compile(r"<!--.*?-->|<(script|svg|pre)\b.*?</\1\s*>|<[^>]+>|[^<]+", re.S)
# Dans une phrase, ces balises suivent les mots. Toutes les autres la terminent.
MARKS = {
    "a": ("[", "]()"),
    "b": ("**", "**"),
    "code": ("`", "`"),
    "kbd": ("‹", "›"),
    "mark": ("==", "=="),
    "span": ("{", "}"),
    "strong": ("__", "__"),
}
WORD = re.compile(r"[A-Za-z]{2}")


class Node:
    """Un morceau de page : du texte (`tag` vide), une balise et ses enfants, ou un bloc à part."""

    def __init__(self, tag, start, opening=""):
        self.tag = tag
        self.start = start
        self.end = start + len(opening)
        self.opening = opening
        self.children = []


def parse(html):
    root = Node("page", 0)
    stack = [root]
    for match in TOKEN.finditer(html):
        text = match[0]
        if text.startswith("</"):
            stack.pop().end = match.end()
            continue
        name = re.match(r"<([\w-]+)", text)
        tag = "" if not text.startswith("<") else match[1] or (name[1] if name else "comment")
        node = Node(tag, match.start(), text)
        stack[-1].children.append(node)
        has_children = name and not match[1] and not text.endswith("/>")
        if has_children:
            stack.append(node)
    assert stack == [root], f"balise jamais fermée : {stack[-1].opening}"
    return root


def shortened(node):
    """Le texte d'un morceau, avec sa mise en forme abrégée."""
    if not node.tag:
        return re.sub(r"\s+", " ", node.opening).replace("&amp;", "&").replace("`", "\\`")
    before, after = MARKS[node.tag]
    return before + "".join(map(shortened, node.children)) + after


def is_inline(node):
    """Fait partie d'une phrase : un bouton avec son dessin, par exemple, n'en est pas une."""
    return not node.tag or node.tag in MARKS and all(map(is_inline, node.children))


def sentences(node):
    """Les textes d'une page, chacun avec ses morceaux."""
    # Les langues et les fichiers à télécharger ne se traduisent pas.
    if re.search(r"\b(hreflang|data-file|data-filename)=", node.opening):
        return
    run = []
    for child in [*node.children, None]:
        if child and is_inline(child):
            run.append(child)
            continue
        if any(not part.tag and WORD.search(part.opening) for part in run):
            while not run[0].opening.strip():
                run.pop(0)
            while not run[-1].opening.strip():
                run.pop()
            yield run
        else:
            for part in run:
                if part.tag != "code":
                    yield from sentences(part)
        run = []
        if child:
            yield from sentences(child)


def bounds(run):
    """Où commence et finit une phrase, sans les espaces qui l'entourent."""
    first, last = run[0], run[-1]
    spaces = 0 if first.tag else len(first.opening) - len(first.opening.lstrip())
    end = last.end if last.tag else last.start + len(last.opening.rstrip())
    return first.start + spaces, end


# ------------------------------------------------------------------------------------------------
# Écrire dans une autre langue
# ------------------------------------------------------------------------------------------------


def escaped(text):
    return re.sub(r"&(?!\w+;)", "&amp;", text)


def formatted(text, run, tag_of=lambda opening: opening):
    """Une traduction avec les balises de sa phrase anglaise : l'inverse de `shortened`."""
    openings = {tag: [] for tag in MARKS}

    def collect(node):
        if node.tag:
            openings[node.tag].append(tag_of(node.opening))
        for child in node.children:
            collect(child)

    for node in run:
        collect(node)

    used = {tag: 0 for tag in MARKS}

    def element(tag, inside, number=""):
        used[tag] += 1
        wanted = int(number or used[tag])
        assert wanted <= len(openings[tag]), f"une marque de trop : {text}"
        return f"{openings[tag][wanted - 1]}{inside}</{tag}>"

    codes = []

    def code(match):
        codes.append(element("code", escaped(match[1])))
        return f"\0{len(codes) - 1}\0"

    html = escaped(re.sub(r"(?<!\\)`([^`]*)`", code, text)).replace("\\`", "`")
    html = re.sub(r"‹([^›]*)›", lambda m: element("kbd", m[1]), html)
    html = re.sub(r"\[([^\]]*)\]\((\d?)\)", lambda m: element("a", m[1], m[2]), html)
    html = re.sub(r"\{([^}]*)\}", lambda m: element("span", m[1]), html)
    html = re.sub(r"\*\*(.*?)\*\*", lambda m: element("b", m[1]), html)
    html = re.sub(r"__(.*?)__", lambda m: element("strong", m[1]), html)
    # Dans un extrait de recherche, les mots trouvés ne sont pas les mêmes d'une langue à l'autre.
    html = re.sub(r"==(.*?)==", r"<mark>\1</mark>", html)
    html = re.sub("\0(\\d+)\0", lambda m: codes[int(m[1])], html)
    del openings["mark"]
    for tag, expected in openings.items():
        assert used[tag] == len(expected), f"il manque une marque ({tag}) : {text}"
    return html


def wrapped(text, indent):
    """Le texte sur des lignes de 100 caractères. Une balise ne se coupe pas."""
    lines = [indent]
    for word in re.findall(r"(?:<[^>]*>|[^\s<])+", text):
        if lines[-1] == indent:
            lines[-1] += word
        elif len(lines[-1]) + 1 + len(word) <= 100:
            lines[-1] += f" {word}"
        else:
            lines.append(indent + word)
    return "\n".join(lines)


def laid_out(text, before, after):
    """Le texte à sa place dans la page, coupé en lignes s'il le faut."""
    line = before[before.rfind("\n") + 1 :]
    if not line.strip():
        return wrapped(text, line).lstrip()
    block = re.search(r"<([a-z]+[1-6]?)\b[^<>]*>$", line)
    is_whole = block and block[1] not in MARKS and after.startswith(f"</{block[1]}>")
    if not is_whole or len(line + text + after.split("\n")[0]) <= 100:
        return text
    indent = " " * (len(line) - len(line.lstrip()))
    return f"\n{wrapped(text, indent + '  ')}\n{indent}"


class Page:
    """Une page anglaise, à écrire dans une autre langue."""

    def __init__(self, name, translations):
        self.name = name
        self.translations = translations
        self.language = translations.language

    def write(self):
        html = (SITE / self.name).read_text()
        out, at = "", 0
        for run in sentences(parse(html)):
            start, end = bounds(run)
            out += self.with_its_tags(html[at:start])
            english = "".join(map(shortened, run)).strip()
            text = formatted(self.translations.get(english), run, self.tag)
            out += laid_out(text, out, html[end:])
            at = end
        return self.finished(out + self.with_its_tags(html[at:]))

    def with_its_tags(self, html):
        return TOKEN.sub(lambda match: self.tag(match[0]), html)

    def tag(self, tag):
        """Une balise : ses textes traduits, et ses adresses vues du dossier de la langue."""
        if not tag.startswith("<") or tag.startswith(("</", "<!", "<svg", "<pre")):
            return tag
        region = LANGUAGES[self.language][1]
        if "og:locale" in tag:
            swapped = {"en_US": region, region: "en_US"}
            return re.sub(r'content="(\w+)"', lambda m: f'content="{swapped.get(m[1], m[1])}"', tag)
        if 'rel="canonical"' in tag or "og:url" in tag:
            return tag.replace(WEB, f"{WEB}{self.language}/")
        texts = "alt|aria-label|data-label|data-query|data-say|placeholder|title|value"
        if re.search(r"(description|og:title)\"", tag):
            texts += "|content"
        tag = re.sub(rf'\b({texts})="([^"]+)"', self.attribute, tag)
        return re.sub(r'\b(href|src)="([^"]*)"', self.address, tag)

    def attribute(self, match):
        name, english = match.groups()
        if not WORD.search(english):
            return match[0]
        return f'{name}="{escaped(self.translations.get(english))}"'

    def address(self, match):
        name, address = match.groups()
        if re.match(r"https?:|#", address) or address.startswith(tuple(PAGES)):
            return match[0]
        return f'{name}="../{address}"'

    def finished(self, html):
        """Ce qui ne se traduit pas mot à mot : la langue, son menu, les scripts et les tailles."""
        language = self.language

        def link(match):
            other = match[1]
            folder = {"en": "../", language: ""}.get(other, f"../{other}/")
            name = PAGES[self.name] if other == "fr" else self.name
            current = ' aria-current="true"' if other == language else ""
            return f'<a href="{folder}{name}" lang="{other}" hreflang="{other}"{current}'

        letters = "".join(f"<kbd>{letter}</kbd>" for letter in self.translations.get("cert"))
        megabytes = self.translations.get("MB")
        note = self.translations.get(WRITTEN_WITH_AN_AI)
        note = re.sub(r"\[(.*?)\]\(\)", rf'<a href="{ISSUES}">\1</a>', note)
        script = '<script src="../common.js"'
        for pattern, new in [
            (r"^<!doctype html>\n", f"\\g<0>{written_by(f'site/{self.name}')}\n"),
            (r'<html lang="en">', f'<html lang="{language}">'),
            (r'<a href="[^"]*" lang="(\w+)" hreflang="\w+"(?: aria-current="true")?', link),
            (r'(<summary[^>]*>\s*<img src="\.\./images/flag-)en', rf"\g<1>{language}"),
            (re.escape(script), f'<script src="../texts.{language}.js" defer></script>\n    {script}'),
            (r"sample-notes\.en\.js", f"sample-notes.{language}.js"),
            (r"<kbd>c</kbd><kbd>e</kbd><kbd>r</kbd><kbd>t</kbd>", letters),
            (r"([\d.]+)&nbsp;MB", lambda m: f"{m[1].replace('.', ',')}&nbsp;{megabytes}"),
            (r'(blob/main/LICENSE">.*?</p>\n)', rf"\g<1>          <p>{note}</p>\n"),
        ]:
            html = re.sub(pattern, new, html, flags=re.S)
        if language in WITHOUT_THE_FONT:
            html = re.sub(r'    <link\n      rel="preload".*?/>\n', "", html, flags=re.S)
        return html


def written_by(source):
    return f"<!-- Écrit par scripts/languages.py : on change {source} ou sa traduction, pas ce fichier. -->"


# ------------------------------------------------------------------------------------------------
# Les textes des scripts et les fiches d'exemple
# ------------------------------------------------------------------------------------------------


def quoted(text):
    return json.dumps(text, ensure_ascii=False)


def script_texts(translations):
    """Les textes de `t("Copié", "Copied")`, que common.js cherche ici par leur texte anglais."""
    literal = r'"(?:[^"\\]|\\.)*"'
    lines = {}
    for name in SCRIPTS:
        for english in re.findall(rf"\bt\(\s*{literal},\s*({literal})", (SITE / name).read_text()):
            text = translations.get(json.loads(english))
            if text != json.loads(english):
                lines[f"  {english}: {quoted(text)},"] = None
    return "\n".join(
        [
            "// Écrit par scripts/languages.py : les textes des scripts, dans la langue de la page.",
            "window.dbbTexts = {",
            *lines,
            "};\n",
        ]
    )


def sample_notes(translations):
    code = (SITE / "sample-notes.en.js").read_text()

    def text(match):
        return match[1] + quoted(translations.get(json.loads(match[2])))

    def tags(match):
        words = [quoted(translations.get(word)) for word in json.loads(match[1])]
        return f"tags: [{', '.join(words)}]"

    def block(match):
        run = parse(match[2]).children
        if not any(not part.tag and WORD.search(part.opening) for part in run):
            return match[0]
        english = "".join(map(shortened, run))
        return f"<{match[1]}>{formatted(translations.get(english), run)}</{match[1]}>"

    code = re.sub(r'((?:title|age): |heading\()("[^"]*")', text, code)
    code = re.sub(r"tags: (\[.*?\])", tags, code)
    code = re.sub(r"<(p|li)>(.*?)</\1>", block, code)
    first = "// Écrit par scripts/languages.py, à partir de sample-notes.en.js."
    return re.sub(r"^//.*", first, code)


# ------------------------------------------------------------------------------------------------
# Le README
# ------------------------------------------------------------------------------------------------


def readme_file(language):
    return {"en": "README.md", "fr": "README.fr.md"}.get(language, f"docs/readme/README.{language}.md")


def anchor(title):
    """L'adresse que GitHub donne à un titre."""
    return "#" + re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-")


class Readme:
    """Le README anglais, à écrire dans une autre langue. La partie des développeurs y renvoie."""

    def __init__(self, translations):
        self.translations = translations
        self.language = translations.language

    def write(self):
        text = (ROOT / "README.md").read_text()
        text = re.sub(r"## For developers\n.*?(?=## License\n)", "", text, flags=re.S)
        titles = {anchor(title): title for title in re.findall(r"^#+ (.*)$", text, re.M)}
        lines, in_code = [], False
        for line in text.split("\n"):
            in_code ^= line.strip().startswith("```")
            lines.append(line if in_code or line.strip().startswith("```") else self.line(line))
        text = "\n".join(lines)

        developers = self.translations.get("For developers")
        note = self.translations.get(FOR_DEVELOPERS)
        note = note.replace("]()", "](../../README.md#for-developers)")
        license_title = f"## {self.translations.get('License')}\n"
        text = text.replace(license_title, f"## {developers}\n\n{note}\n\n{license_title}")

        def title_link(match):
            title = titles.get(match[1])
            return f'href="{anchor(self.translations.get(title)) if title else anchor(developers)}"'

        text = re.sub(r'href="(#[^"]*)"', title_link, text)
        for old, new in [
            (r'(src="|\]\()(assets|apps|site)/', r"\1../../\2/"),
            (r"\]\(docs/demos/", "](../demos/"),
            (r"\]\(LICENSE\)", "](../../LICENSE)"),
            (rf"{WEB}(?=install|\")", f"{WEB}{self.language}/"),
        ]:
            text = re.sub(old, new, text)
        return f"{written_by('README.md')}\n\n{text}"

    def line(self, line):
        if not WORD.search(line.replace("&nbsp;", "")):
            return line
        if "flag-" in line:
            return self.language_link(line)
        if table := re.fullmatch(r"(\s*)\| (.*) \|", line):
            cells = [self.text(cell) for cell in table[2].split(" | ")]
            return f"{table[1]}| {' | '.join(cells)} |"
        if line.lstrip().startswith("<") and "<kbd>" not in line:
            line = re.sub(r'alt="([^"]+)"', lambda m: f'alt="{self.text(m[1])}"', line)
            return re.sub(r">([^<>]*[A-Za-z]{2}[^<>]*)<", lambda m: f">{self.text(m[1])}<", line)
        image = re.fullmatch(r"!\[(.*)\](\(.*\))", line)
        if image:
            return f"![{self.text(image[1])}]{image[2]}"
        start, text = re.fullmatch(r"(\s*(?:#+ |- |\d+\. )?)(.*)", line).groups()
        return start + self.text(text)

    def text(self, english):
        """Un texte du README, avec ses touches, et ses liens dans l'ordre."""
        keys = re.sub(r"<kbd>(.*?)</kbd>", r"‹\1›", english)
        if not WORD.search(re.sub(r"`[^`]*`|‹[^›]*›", "", keys)):
            return re.sub(r"(?<=<kbd>)[^<]*[A-Za-z]{2}[^<]*", lambda m: self.translations.get(m[0]), english)
        addresses = re.findall(r"\]\(([^)]*)\)", keys)
        text = self.translations.get(re.sub(r"\]\([^)]*\)", "]()", keys))
        assert text.count("](") == len(addresses), f"les liens ne vont pas : {text}"
        rest = iter(addresses)
        text = re.sub(
            r"\]\((\d?)\)", lambda m: f"]({addresses[int(m[1]) - 1] if m[1] else next(rest)})", text
        )
        return re.sub(r"‹(.*?)›", r"<kbd>\1</kbd>", text)

    def language_link(self, line):
        """Une ligne du choix de la langue, vue de `docs/readme`."""
        code = re.search(r"flag-(\w+)", line)[1]
        name = LANGUAGES[code][0]
        flag = f'<img src="site/images/flag-{code}.svg" width="20" align="absmiddle" alt="">'
        if code == self.language:
            return f"  {flag} <strong>{name}</strong>"
        folder = "../../" if code in WRITTEN_BY_HAND else ""
        file = readme_file(code).split("/")[-1]
        return f'  <a href="{folder}{file}">{flag} {name}</a>'


# ------------------------------------------------------------------------------------------------
# Tout écrire, ou tout vérifier
# ------------------------------------------------------------------------------------------------


def skeleton(file):
    """Les balises d'une page, sans ses textes : les mêmes, dans le même ordre, en français."""
    html = (SITE / file).read_text()
    body = TOKEN.sub(lambda m: "" if m[1] or m[0].startswith("<!") else m[0], html)
    tags = re.findall(r'<([a-z]+[1-6]?)\b(?:[^>]*?\bclass="([^"]*)")?', body)
    return [f"{tag}.{classes}" if classes else tag for tag, classes in tags if tag not in MARKS]


def main():
    check = "--check" in sys.argv
    problems = []
    for name, french in PAGES.items():
        if skeleton(name) != skeleton(f"fr/{french}"):
            problems.append(f"site/{name} et site/fr/{french} n'ont pas la même structure")

    for language in LANGUAGES:
        if language in WRITTEN_BY_HAND:
            continue
        translations = Translations(language)
        files = {f"site/{language}/{name}": Page(name, translations).write() for name in PAGES}
        files[f"site/texts.{language}.js"] = script_texts(translations)
        files[f"site/sample-notes.{language}.js"] = sample_notes(translations)
        files[readme_file(language)] = Readme(translations).write()
        problems += translations.problems()
        for name, content in files.items():
            file = ROOT / name
            if check:
                if not file.exists() or file.read_text() != content:
                    problems.append(f"{name} n'est plus à jour : python3 scripts/languages.py")
            else:
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(content)

    print("\n".join(problems) or "Les dix langues sont à jour.")
    sys.exit(bool(problems))


if __name__ == "__main__":
    main()
