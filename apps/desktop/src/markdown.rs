//! Affichage des fiches : Markdown → HTML sûr, avec un bouton « Copier » sur chaque bloc
//! de code.
//!
//! Sécurité : le HTML écrit dans une fiche est affiché comme du texte, les liens autres que
//! web et e-mail sont neutralisés, et les images deviennent de simples liens.

use pulldown_cmark::{html, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use wasm_bindgen::JsCast;

use crate::util::escape_html;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rendered {
    pub html: String,
    /// Contenu de chaque bloc de code, dans l'ordre : le bouton n° i copie `code_blocks[i]`.
    pub code_blocks: Vec<String>,
}

pub fn render(markdown: &str) -> Rendered {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Vec::new();
    let mut code_blocks = Vec::new();
    // Bloc de code en cours de lecture : (langage, contenu).
    let mut code: Option<(String, String)> = None;

    for event in Parser::new_ext(markdown, options) {
        if code.is_some() {
            match event {
                Event::Text(text) => {
                    if let Some((_, content)) = code.as_mut() {
                        content.push_str(&text);
                    }
                }
                Event::End(TagEnd::CodeBlock) => {
                    if let Some((language, content)) = code.take() {
                        let content = content.trim_end_matches('\n').to_string();
                        let html = code_block_html(code_blocks.len(), &language, &content);
                        events.push(Event::Html(html.into()));
                        code_blocks.push(content);
                    }
                }
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((language, String::new()));
            }
            Event::Html(raw) | Event::InlineHtml(raw) => events.push(Event::Text(raw)),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            })
            | Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                events.push(Event::Start(Tag::Link {
                    link_type,
                    dest_url: safe_url(dest_url),
                    title,
                    id,
                }));
            }
            Event::End(TagEnd::Image) => events.push(Event::End(TagEnd::Link)),
            other => events.push(other),
        }
    }

    let mut html_output = String::new();
    html::push_html(&mut html_output, events.into_iter());
    Rendered {
        html: html_output,
        code_blocks,
    }
}

fn safe_url(url: CowStr<'_>) -> CowStr<'_> {
    let lower = url.trim().to_ascii_lowercase();
    if ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
    {
        url
    } else {
        CowStr::Borrowed("#")
    }
}

fn code_block_html(index: usize, language: &str, content: &str) -> String {
    let label = if language.is_empty() {
        "code".to_string()
    } else {
        escape_html(language)
    };
    format!(
        "<div class=\"code-block\"><div class=\"code-head\"><span class=\"code-lang\">{label}</span>\
         <button type=\"button\" class=\"copy-button\" data-copy=\"{index}\" \
         aria-label=\"Copier le bloc de code {number}\">Copier</button></div>\
         <pre><code>{code}</code></pre></div>",
        number = index + 1,
        code = escape_html(content),
    )
}

/// Ce que l'utilisateur a demandé en cliquant dans une fiche affichée.
pub enum ClickAction {
    /// Copier le bloc de code n° `usize`.
    Copy(usize),
    /// Ouvrir ce lien dans le navigateur.
    OpenLink(String),
}

/// Analyse un clic dans une fiche affichée. Les liens ne doivent jamais ouvrir de page
/// dans la fenêtre de l'app : on bloque la navigation et on renvoie l'adresse.
pub fn click_action(event: &web_sys::MouseEvent) -> Option<ClickAction> {
    let target = event.target()?.dyn_into::<web_sys::Element>().ok()?;
    if let Ok(Some(button)) = target.closest("[data-copy]") {
        return button
            .get_attribute("data-copy")?
            .parse()
            .ok()
            .map(ClickAction::Copy);
    }
    if let Ok(Some(link)) = target.closest("a[href]") {
        event.prevent_default();
        return link
            .get_attribute("href")
            .filter(|href| href != "#")
            .map(ClickAction::OpenLink);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_blocks_get_copy_buttons() {
        let rendered = render("Texte\n\n```bash\nls -la\n```\n\n```\necho <hi>\n```\n");
        assert_eq!(rendered.code_blocks, vec!["ls -la", "echo <hi>"]);
        assert!(rendered.html.contains("data-copy=\"0\""));
        assert!(rendered
            .html
            .contains("<span class=\"code-lang\">bash</span>"));
        assert!(rendered.html.contains("echo &lt;hi&gt;"));
    }

    #[test]
    fn raw_html_is_shown_as_text() {
        let rendered = render("<script>alert(1)</script>\n\nSalut <b>toi</b>");
        assert!(!rendered.html.contains("<script>"));
        assert!(!rendered.html.contains("<b>"));
        assert!(rendered.html.contains("&lt;b&gt;"));
    }

    #[test]
    fn unsafe_links_are_neutralized() {
        let rendered =
            render("[a](javascript:alert(1)) [b](https://ok.fr) ![img](file:///etc/passwd)");
        assert!(!rendered.html.contains("javascript:"));
        assert!(!rendered.html.contains("file:"));
        assert!(!rendered.html.contains("<img"));
        assert!(rendered.html.contains("href=\"https://ok.fr\""));
    }
}
