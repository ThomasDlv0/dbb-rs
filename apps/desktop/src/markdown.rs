//! Affichage des fiches : Markdown → HTML sûr. Chaque bloc de code a un bouton « Copier » ;
//! les commandes sont colorées et ont aussi un bouton « Terminal », qui les écrit dans le
//! terminal sans les lancer.
//!
//! Sécurité : le HTML écrit dans une fiche est affiché comme du texte, les liens autres que
//! web et e-mail sont neutralisés, et les images deviennent de simples liens.

use dbb_types::{t, tf};
use pulldown_cmark::{html, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use wasm_bindgen::JsCast;

use crate::highlight;
use crate::util::escape_html;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rendered {
    pub html: String,
    /// Contenu de chaque bloc de code, dans l'ordre : le bouton n° i copie `code_blocks[i]`.
    pub code_blocks: Vec<String>,
    /// Commandes de chaque bloc, pour le bouton « Terminal » ; `None` si le bloc n'en
    /// contient pas (message d'erreur, JSON…).
    pub commands: Vec<Option<String>>,
}

pub fn render(markdown: &str) -> Rendered {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Vec::new();
    let mut code_blocks = Vec::new();
    let mut commands = Vec::new();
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
                        let command = highlight::commands(&language, &content);
                        let html = code_block_html(
                            code_blocks.len(),
                            &language,
                            &content,
                            command.is_some(),
                        );
                        events.push(Event::Html(html.into()));
                        code_blocks.push(content);
                        commands.push(command);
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
        commands,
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

fn code_block_html(index: usize, language: &str, content: &str, runnable: bool) -> String {
    let label = if language.is_empty() {
        "code".to_string()
    } else {
        escape_html(language)
    };
    let number = index + 1;
    // PowerShell et cmd : pas de bouton « Terminal » hors de Windows (voir le CSS).
    let class = if highlight::windows_only(language) {
        "code-block windows-only"
    } else {
        "code-block"
    };
    let run = if runnable {
        let title = t!(
            "Écrit la commande dans le terminal, sans la lancer",
            "Types the command in the terminal, without running it"
        );
        let label = tf!(
            "Ouvrir le bloc de code {number} dans le terminal",
            "Open code block {number} in the terminal",
            number
        );
        format!(
            "<button type=\"button\" class=\"run-button\" data-run=\"{index}\" \
             title=\"{title}\" aria-label=\"{label}\">\
             <svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"m5 7 5 5-5 5M13 18h6\"/></svg>\
             {button}</button>",
            button = t!("Terminal", "Terminal")
        )
    } else {
        String::new()
    };
    let copy = t!("Copier", "Copy");
    let copy_label = tf!(
        "Copier le bloc de code {number}",
        "Copy code block {number}",
        number
    );
    format!(
        "<div class=\"{class}\"><div class=\"code-head\"><span class=\"code-lang\">{label}</span>\
         <span class=\"code-actions\">{run}\
         <button type=\"button\" class=\"copy-button\" data-copy=\"{index}\" \
         aria-label=\"{copy_label}\">{copy}</button></span></div>\
         <pre><code>{code}</code></pre></div>",
        code = highlight::html(language, content),
    )
}

/// Ce que l'utilisateur a demandé en cliquant dans une fiche affichée.
pub enum ClickAction {
    /// Copier le bloc de code n° `usize`.
    Copy(usize),
    /// Écrire les commandes du bloc n° `usize` dans le terminal.
    OpenTerminal(usize),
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
    if let Ok(Some(button)) = target.closest("[data-run]") {
        return button
            .get_attribute("data-run")?
            .parse()
            .ok()
            .map(ClickAction::OpenTerminal);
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
        assert!(rendered.html.contains("&lt;"));
        assert!(!rendered.html.contains("<hi>"));
        assert_eq!(
            rendered.commands,
            vec![Some("ls -la".to_string()), Some("echo <hi>".to_string())]
        );
        assert!(rendered.html.contains("data-run=\"1\""));
    }

    #[test]
    fn code_buttons_follow_the_language() {
        let note = "```bash\nls\n```\n";
        let french = render(note).html;
        assert!(french.contains(">Copier</button>"));
        assert!(french.contains("title=\"Écrit la commande dans le terminal, sans la lancer\""));
        let english = dbb_types::with_lang(dbb_types::Lang::En, || render(note)).html;
        assert!(english.contains("aria-label=\"Copy code block 1\">Copy</button>"));
        assert!(english.contains("aria-label=\"Open code block 1 in the terminal\""));
    }

    #[test]
    fn messages_have_no_terminal_button() {
        let rendered = render("```\nerror: failed to push some refs\n```\n");
        assert_eq!(rendered.commands, vec![None]);
        assert!(!rendered.html.contains("data-run"));
        assert!(rendered
            .html
            .contains("<span class=\"tok-err\">error:</span>"));
        assert!(render("```powershell\nGet-Date\n```")
            .html
            .contains("windows-only"));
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
