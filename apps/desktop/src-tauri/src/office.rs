//! Le texte des documents Word (`.docx`) et PowerPoint (`.pptx`), converti en Markdown pour
//! l'aperçu d'une source. Ces fichiers sont des archives ZIP qui contiennent du XML : on y
//! lit les titres, les paragraphes, les listes et les tableaux, pas les images.

use dbb_types::{t, tf};
use std::io::{Cursor, Read};

use roxmltree::{Document, Node};
use zip::ZipArchive;

/// Une petite archive peut en cacher une énorme : on ne décompresse pas plus que ça.
const MAX_PART_BYTES: u64 = 30 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 400_000;
/// Tableaux et blocs imbriqués : au-delà, le contenu est ignoré.
const MAX_DEPTH: usize = 20;

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// Le contenu d'un document en Markdown.
pub fn markdown(extension: &str, bytes: &[u8]) -> Result<String, String> {
    let unreadable = || {
        t!(
            "DBB n'arrive pas à lire ce document : ouvre-le avec son app.",
            "DBB can't read this document: open it with its app."
        )
        .to_string()
    };
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| unreadable())?;
    let blocks = match extension {
        "pptx" => slides(&mut archive),
        _ => word(&mut archive),
    }
    .ok_or_else(unreadable)?;
    let mut text = join(&blocks);
    if text.trim().is_empty() {
        return Err(t!(
            "Ce document ne contient pas de texte : ouvre-le avec son app.",
            "This document has no text: open it with its app."
        )
        .into());
    }
    if let Some((cut, _)) = text.char_indices().nth(MAX_TEXT_CHARS) {
        text.truncate(cut);
        text.push_str(t!(
            "\n\n*(La suite est dans le document : ouvre-le pour tout lire.)*",
            "\n\n*(The rest is in the document: open it to read everything.)*"
        ));
    }
    Ok(text)
}

/// Un bloc de Markdown ; les éléments d'une liste se suivent sans ligne vide.
enum Block {
    Text(String),
    Item(String),
}

fn join(blocks: &[Block]) -> String {
    let mut text = String::new();
    let mut previous_item = false;
    for block in blocks {
        let (content, item) = match block {
            Block::Text(content) => (content, false),
            Block::Item(content) => (content, true),
        };
        if !text.is_empty() {
            text.push_str(if item && previous_item { "\n" } else { "\n\n" });
        }
        text.push_str(content);
        previous_item = item;
    }
    text
}

fn part(archive: &mut Archive<'_>, name: &str) -> Option<String> {
    let mut text = String::new();
    let file = archive.by_name(name).ok()?;
    let length = file
        .take(MAX_PART_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    (length as u64 <= MAX_PART_BYTES).then_some(text)
}

fn named<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| child.tag_name().name() == name)
}

fn attribute<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|attribute| attribute.name() == name)
        .map(|attribute| attribute.value())
}

// ---------------------------------------------------------------------------------------
// Word
// ---------------------------------------------------------------------------------------

fn word(archive: &mut Archive<'_>) -> Option<Vec<Block>> {
    let xml = part(archive, "word/document.xml")?;
    let document = Document::parse(xml.trim_start_matches('\u{feff}')).ok()?;
    let body = document
        .descendants()
        .find(|node| node.tag_name().name() == "body")?;
    let mut blocks = Vec::new();
    word_blocks(body, 0, &mut blocks);
    Some(blocks)
}

fn word_blocks(parent: Node<'_, '_>, depth: usize, blocks: &mut Vec<Block>) {
    if depth > MAX_DEPTH {
        return;
    }
    for node in parent.children() {
        match node.tag_name().name() {
            "p" => blocks.extend(word_paragraph(node)),
            "tbl" => word_table(node, depth, blocks),
            "sdt" => {
                if let Some(content) = named(node, "sdtContent") {
                    word_blocks(content, depth + 1, blocks);
                }
            }
            _ => {}
        }
    }
}

fn word_paragraph(paragraph: Node<'_, '_>) -> Option<Block> {
    let text = inline(paragraph);
    if text.trim().is_empty() {
        return None;
    }
    let properties = named(paragraph, "pPr");
    let style = properties
        .and_then(|properties| named(properties, "pStyle"))
        .and_then(|style| attribute(style, "val"))
        .unwrap_or_default();
    if let Some(level) = heading_level(style) {
        let title = text.replace("\\\n", " ");
        return Some(Block::Text(format!(
            "{} {}",
            "#".repeat(level),
            title.trim()
        )));
    }
    let list = properties
        .and_then(|properties| named(properties, "numPr"))
        .filter(|list| named(*list, "numId").and_then(|id| attribute(id, "val")) != Some("0"));
    Some(match list {
        Some(list) => {
            let level = named(list, "ilvl")
                .and_then(|level| attribute(level, "val"))
                .and_then(|level| level.parse().ok())
                .unwrap_or(0);
            item(level, &text)
        }
        None => Block::Text(protect_start(text.trim())),
    })
}

/// Le niveau d'un style de titre : `Heading2`, `Titre2`… Les noms suivent la langue de Word.
fn heading_level(style: &str) -> Option<usize> {
    let style = style.to_lowercase();
    if ["subtitle", "sous-titre", "soustitre"].contains(&style.as_str()) {
        return Some(2);
    }
    [
        "heading",
        "titre",
        "title",
        "überschrift",
        "berschrift",
        "título",
        "titolo",
    ]
    .iter()
    .any(|name| style.starts_with(name))
    .then(|| {
        style
            .trim_start_matches(|letter: char| !letter.is_ascii_digit())
            .parse::<usize>()
            .map_or(1, |level| level.clamp(1, 6))
    })
}

fn word_table(table: Node<'_, '_>, depth: usize, blocks: &mut Vec<Block>) {
    let rows: Vec<Vec<Node<'_, '_>>> = table
        .children()
        .filter(|node| node.tag_name().name() == "tr")
        .map(|row| {
            row.children()
                .filter(|node| node.tag_name().name() == "tc")
                .collect()
        })
        .collect();
    // Une seule case : un cadre de mise en page, pas un tableau.
    if let [row] = rows.as_slice() {
        if let [cell] = row.as_slice() {
            word_blocks(*cell, depth + 1, blocks);
            return;
        }
    }
    let rows: Vec<Vec<String>> = rows
        .into_iter()
        .map(|row| row.into_iter().map(cell_text).collect())
        .collect();
    blocks.extend(markdown_table(&rows));
}

/// Le texte d'une case, sur une ligne (les tableaux imbriqués compris).
fn cell_text(cell: Node<'_, '_>) -> String {
    cell.descendants()
        .filter(|node| node.tag_name().name() == "p")
        .map(inline)
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace("\\\n", " ")
}

fn markdown_table(rows: &[Vec<String>]) -> Option<Block> {
    let columns = rows.iter().map(Vec::len).max().filter(|count| *count > 0)?;
    let line = |cells: &[String]| {
        let cells: Vec<&str> = (0..columns)
            .map(|index| cells.get(index).map_or("", |cell| cell.trim()))
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut lines = vec![line(&rows[0]), format!("|{}", " --- |".repeat(columns))];
    lines.extend(rows[1..].iter().map(|row| line(row)));
    Some(Block::Text(lines.join("\n")))
}

// ---------------------------------------------------------------------------------------
// PowerPoint
// ---------------------------------------------------------------------------------------

fn slides(archive: &mut Archive<'_>) -> Option<Vec<Block>> {
    let names = slide_order(archive).unwrap_or_else(|| {
        let mut names: Vec<(u32, String)> = archive
            .file_names()
            .flatten()
            .filter_map(|name| {
                let number = name
                    .strip_prefix("ppt/slides/slide")?
                    .strip_suffix(".xml")?
                    .parse()
                    .ok()?;
                Some((number, name.to_string()))
            })
            .collect();
        names.sort();
        names.into_iter().map(|(_, name)| name).collect()
    });
    let mut blocks = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let Some(xml) = part(archive, name) else {
            continue;
        };
        if let Ok(document) = Document::parse(xml.trim_start_matches('\u{feff}')) {
            slide(index + 1, &document, &mut blocks);
        }
    }
    (!blocks.is_empty()).then_some(blocks)
}

/// Les diapositives dans l'ordre de la présentation.
fn slide_order(archive: &mut Archive<'_>) -> Option<Vec<String>> {
    let presentation = part(archive, "ppt/presentation.xml")?;
    let relations = part(archive, "ppt/_rels/presentation.xml.rels")?;
    let presentation = Document::parse(&presentation).ok()?;
    let relations = Document::parse(&relations).ok()?;
    let names: Vec<String> = presentation
        .descendants()
        .filter(|node| node.tag_name().name() == "sldId")
        .filter_map(|slide| {
            // `r:id`, pas l'attribut `id` sans préfixe.
            let id = slide
                .attributes()
                .find(|attribute| attribute.name() == "id" && attribute.namespace().is_some())?
                .value();
            let target = relations
                .descendants()
                .find(|node| attribute(*node, "Id") == Some(id))
                .and_then(|node| attribute(node, "Target"))?;
            Some(match target.strip_prefix('/') {
                Some(absolute) => absolute.to_string(),
                None => format!("ppt/{target}"),
            })
        })
        .collect();
    (!names.is_empty()).then_some(names)
}

fn slide(number: usize, document: &Document<'_>, blocks: &mut Vec<Block>) {
    let mut title = String::new();
    let mut content = Vec::new();
    let shapes = document
        .descendants()
        .filter(|node| matches!(node.tag_name().name(), "sp" | "tbl"));
    for shape in shapes {
        if shape.tag_name().name() == "tbl" {
            let rows: Vec<Vec<String>> = shape
                .children()
                .filter(|node| node.tag_name().name() == "tr")
                .map(|row| {
                    row.children()
                        .filter(|node| node.tag_name().name() == "tc")
                        .map(cell_text)
                        .collect()
                })
                .collect();
            if !rows.is_empty() {
                content.extend(markdown_table(&rows));
            }
            continue;
        }
        let role = shape
            .descendants()
            .find(|node| node.tag_name().name() == "ph")
            .and_then(|node| attribute(node, "type"))
            .unwrap_or_default();
        // Numéro, date et pied de page : pas du contenu.
        if matches!(role, "sldNum" | "dt" | "ftr") {
            continue;
        }
        let paragraphs = shape
            .descendants()
            .filter(|node| node.tag_name().name() == "p");
        for paragraph in paragraphs {
            let text = inline(paragraph);
            if text.trim().is_empty() {
                continue;
            }
            if matches!(role, "title" | "ctrTitle") {
                if !title.is_empty() {
                    title.push(' ');
                }
                title.push_str(text.replace("\\\n", " ").trim());
                continue;
            }
            let level = named(paragraph, "pPr")
                .and_then(|properties| attribute(properties, "lvl"))
                .and_then(|level| level.parse().ok())
                .unwrap_or(0);
            content.push(item(level, &text));
        }
    }
    let title = if title.is_empty() {
        tf!("## Diapositive {number}", "## Slide {number}", number)
    } else {
        format!("## {number}\\. {title}")
    };
    blocks.push(Block::Text(title));
    blocks.extend(content);
}

// ---------------------------------------------------------------------------------------
// Texte
// ---------------------------------------------------------------------------------------

struct Run {
    text: String,
    bold: bool,
    italic: bool,
}

/// Le texte d'un paragraphe, avec son gras et son italique.
fn inline(paragraph: Node<'_, '_>) -> String {
    let mut runs: Vec<Run> = Vec::new();
    collect_runs(paragraph, 0, &mut runs);
    let mut merged: Vec<Run> = Vec::new();
    for run in runs {
        match merged.last_mut() {
            Some(last) if (last.bold, last.italic) == (run.bold, run.italic) => {
                last.text.push_str(&run.text);
            }
            _ => merged.push(run),
        }
    }
    let mut output = String::new();
    for run in merged {
        let core = run.text.trim();
        if core.is_empty() {
            output.push_str(&run.text);
            continue;
        }
        let mark = match (run.bold, run.italic) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            (false, false) => "",
        };
        // Les marques se collent au texte, les espaces restent dehors.
        let start = run.text.len() - run.text.trim_start().len();
        let end = run.text.trim_end().len();
        output.push_str(&run.text[..start]);
        output.push_str(mark);
        output.push_str(&escape(core));
        output.push_str(mark);
        output.push_str(&run.text[end..]);
    }
    output
}

fn collect_runs(parent: Node<'_, '_>, depth: usize, runs: &mut Vec<Run>) {
    if depth > MAX_DEPTH {
        return;
    }
    for node in parent.children() {
        match node.tag_name().name() {
            "r" | "fld" => runs.extend(read_run(node)),
            "hyperlink" | "ins" | "moveTo" | "smartTag" | "sdtContent" | "sdt" => {
                collect_runs(node, depth + 1, runs);
            }
            "br" => runs.push(Run {
                text: "\n".into(),
                bold: false,
                italic: false,
            }),
            // Formule : son texte, sans la mise en forme.
            "oMath" | "oMathPara" => runs.push(Run {
                text: node
                    .descendants()
                    .filter(|node| node.tag_name().name() == "t")
                    .filter_map(|node| node.text())
                    .collect(),
                bold: false,
                italic: false,
            }),
            _ => {}
        }
    }
}

fn read_run(run: Node<'_, '_>) -> Option<Run> {
    let mut text = String::new();
    for node in run.children() {
        match node.tag_name().name() {
            "t" => text.push_str(node.text().unwrap_or_default()),
            "tab" => text.push(' '),
            "br" if attribute(node, "type") != Some("page") => text.push('\n'),
            "cr" => text.push('\n'),
            "noBreakHyphen" => text.push('-'),
            _ => {}
        }
    }
    if text.is_empty() {
        return None;
    }
    let properties = named(run, "rPr");
    // Word écrit `<w:b/>`, PowerPoint `<a:rPr b="1">`.
    let on = |name: &str| {
        properties.is_some_and(|properties| {
            let off = |value: &str| matches!(value, "0" | "false" | "off" | "none");
            named(properties, name).is_some_and(|node| !attribute(node, "val").is_some_and(off))
                || attribute(properties, name).is_some_and(|value| !off(value))
        })
    };
    Some(Run {
        text,
        bold: on("b"),
        italic: on("i"),
    })
}

fn item(level: usize, text: &str) -> Block {
    Block::Item(format!(
        "{}- {}",
        "  ".repeat(level.min(6)),
        text.trim().replace("\\\n", " ")
    ))
}

/// Le texte du document reste du texte : rien n'y devient du Markdown par accident.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '\n' => escaped.push_str("\\\n"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '~' | '|' | '&' => {
                escaped.push('\\');
                escaped.push(letter);
            }
            letter => escaped.push(letter),
        }
    }
    escaped
}

/// « 1. », « - » ou « === » en début de paragraphe ne font ni liste ni titre.
fn protect_start(text: &str) -> String {
    if text.starts_with(['-', '+', '=']) {
        return format!("\\{text}");
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && text[digits..].starts_with(['.', ')']) {
        return format!("{}\\{}", &text[..digits], &text[digits..]);
    }
    text.to_string()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    use super::*;

    fn archive(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, content) in parts {
            writer.start_file(*name, options).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn word_document(body: &str) -> Vec<u8> {
        let xml = format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
        );
        archive(&[("word/document.xml", &xml)])
    }

    #[test]
    fn a_word_document_becomes_markdown() {
        let bytes = word_document(
            r#"<w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:r><w:t>Le modèle OSI</w:t></w:r></w:p>
            <w:p><w:r><w:t xml:space="preserve">Sept </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">couches </w:t></w:r><w:r><w:rPr><w:b w:val="0"/><w:i/></w:rPr><w:t>réseau</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; *plus*</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Physique</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Câbles</w:t></w:r></w:p>
            <w:p/>
            <w:p><w:r><w:t>1. pas une liste</w:t></w:r><w:del><w:r><w:delText>effacé</w:delText></w:r></w:del></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Port</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Service</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>80</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>HTTP | web</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        );
        assert_eq!(
            markdown("docx", &bytes).unwrap(),
            "# Le modèle OSI\n\nSept **couches** *réseau* \\& \\*plus\\*\n\n\
             - Physique\n  - Câbles\n\n1\\. pas une liste\n\n\
             | Port | Service |\n| --- | --- |\n| 80 | HTTP \\| web |"
        );
    }

    #[test]
    fn slides_follow_the_order_of_the_presentation() {
        let slide = |title: &str, text: &str| {
            format!(
                r#"<p:sld xmlns:p="p" xmlns:a="a"><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>{title}</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:txBody><a:p><a:pPr lvl="1"/><a:r><a:rPr b="1"/><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:fld><a:t>7</a:t></a:fld></a:p></p:txBody></p:sp></p:sld>"#
            )
        };
        let bytes = archive(&[
            (
                "ppt/presentation.xml",
                r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst><p:sldId id="256" r:id="rId3"/><p:sldId id="257" r:id="rId2"/></p:sldIdLst></p:presentation>"#,
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<Relationships><Relationship Id="rId2" Target="slides/slide1.xml"/><Relationship Id="rId3" Target="slides/slide2.xml"/></Relationships>"#,
            ),
            ("ppt/slides/slide1.xml", &slide("Adresses", "IPv4")),
            ("ppt/slides/slide2.xml", &slide("Introduction", "Plan")),
        ]);
        assert_eq!(
            markdown("pptx", &bytes).unwrap(),
            "## 1\\. Introduction\n\n  - **Plan**\n\n## 2\\. Adresses\n\n  - **IPv4**"
        );
    }

    #[test]
    fn broken_or_empty_documents_say_so() {
        assert!(markdown("docx", b"pas une archive").is_err());
        assert!(markdown("docx", &archive(&[("autre.xml", "<a/>")])).is_err());
        assert!(markdown("docx", &word_document("<w:p/>"))
            .unwrap_err()
            .contains("pas de texte"));
        // Entités en cascade (« billion laughs ») : refusées.
        let bomb = r#"<!DOCTYPE a [<!ENTITY x "ha">]><a>&x;</a>"#;
        assert!(markdown("docx", &archive(&[("word/document.xml", bomb)])).is_err());
    }

    /// Un vrai fichier Word, produit par l'outil de macOS.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_document_made_by_macos_is_read() {
        let dir = std::env::temp_dir().join(format!("dbb-docx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (html, docx) = (dir.join("cours.html"), dir.join("cours.docx"));
        std::fs::write(
            &html,
            "<meta charset=utf-8><p>Le <b>port 80</b> est pris &lt;nginx&gt;</p><p>Fin</p>",
        )
        .unwrap();
        let done = std::process::Command::new("/usr/bin/textutil")
            .args(["-convert", "docx", "-output"])
            .args([&docx, &html])
            .status()
            .unwrap();
        assert!(done.success());
        let text = markdown("docx", &std::fs::read(&docx).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
        let text = text.unwrap();
        assert!(text.contains("**port 80**"), "{text}");
        assert!(text.contains("\\<nginx\\>"), "{text}");
    }
}
