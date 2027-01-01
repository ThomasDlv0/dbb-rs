//! Les sources d'une fiche : la rangée épinglée en bas, toujours visible, et l'aperçu d'un
//! fichier quand on clique dessus (image, PDF, Word, PowerPoint, texte).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use dbb_types::{
    extension, launches_code, readable_size, t, tf, Source, SourceKind, SOURCE_MAX_BYTES,
};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{closure::Closure, JsCast};

use crate::{api, highlight, markdown, util};

/// Ajouter et retirer des sources, dans l'éditeur.
#[derive(Clone, Copy)]
pub struct Editing {
    /// Joint les fichiers choisis à la fiche.
    pub add: Callback<Vec<SendFile>>,
    /// Retire une source, d'après son identifiant.
    pub remove: Callback<String>,
    /// Nombre de fichiers en cours d'ajout.
    pub adding: RwSignal<usize>,
}

/// Un fichier choisi par l'utilisateur. La page n'a qu'un seul fil : il ne change jamais de
/// mains, même si les signaux de Leptos demandent de le promettre.
#[derive(Clone)]
pub struct SendFile(pub send_wrapper::SendWrapper<web_sys::File>);

impl SendFile {
    pub fn all(files: Vec<web_sys::File>) -> Vec<Self> {
        files
            .into_iter()
            .map(|file| Self(send_wrapper::SendWrapper::new(file)))
            .collect()
    }
}

thread_local! {
    /// Fichiers que la page garde elle-même : ceux d'une fiche pas encore enregistrée, et
    /// tous ceux du mode démo.
    static HELD: RefCell<HashMap<String, web_sys::File>> = RefCell::default();
    static NEXT: Cell<u32> = const { Cell::new(0) };
}

/// Garde un fichier en attendant que la fiche soit enregistrée.
pub fn hold(file: &web_sys::File) -> Result<Source, String> {
    let size = file.size().max(0.0) as u64;
    if size == 0 {
        return Err(tf!(
            "« {name} » est vide.",
            "“{name}” is empty.",
            name = file.name()
        ));
    }
    if size > SOURCE_MAX_BYTES {
        return Err(tf!(
            "« {name} » est trop gros : {limit} au plus par fichier.",
            "“{name}” is too big: {limit} at most per file.",
            name = file.name(),
            limit = readable_size(SOURCE_MAX_BYTES)
        ));
    }
    let id = format!("attente-{}", NEXT.replace(NEXT.get() + 1));
    HELD.with(|held| held.borrow_mut().insert(id.clone(), file.clone()));
    Ok(Source {
        id,
        name: file.name(),
        size,
        here: true,
    })
}

/// Le fichier gardé par la page pour cette source, s'il y en a un.
pub fn held(id: &str) -> Option<web_sys::File> {
    HELD.with(|held| held.borrow().get(id).cloned())
}

pub fn release(id: &str) {
    HELD.with(|held| held.borrow_mut().remove(id));
}

/// L'étiquette d'un fichier : son extension, en quatre lettres au plus.
fn badge(name: &str) -> String {
    let extension = extension(name).to_uppercase();
    match extension.as_str() {
        "" => t!("FICHIER", "FILE").into(),
        "JPEG" => "JPG".into(),
        "MARKDOWN" => "MD".into(),
        _ => extension.chars().take(4).collect(),
    }
}

fn badge_class(name: &str) -> &'static str {
    match SourceKind::of(name) {
        SourceKind::Image => "source-badge image",
        SourceKind::Pdf => "source-badge pdf",
        SourceKind::Document => "source-badge document",
        SourceKind::Text => "source-badge text",
        SourceKind::Other => "source-badge",
    }
}

/// La rangée des sources. Un clic ouvre l'aperçu ; dans l'éditeur, on peut aussi en ajouter et
/// en retirer.
#[component]
pub fn SourceStrip(
    list: RwSignal<Vec<Source>>,
    /// Identifiant de la source affichée en aperçu.
    viewed: RwSignal<Option<String>>,
    #[prop(optional)] editing: Option<Editing>,
) -> impl IntoView {
    // Retirer demande deux clics : le premier pose la question.
    let confirming = RwSignal::new(None::<String>);
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let chip = move |source: Source| {
        let id = StoredValue::new(source.id.clone());
        let current = move || viewed.with(|viewed| viewed.as_deref() == Some(&*id.read_value()));
        let asked = move || confirming.with(|asked| asked.as_deref() == Some(&*id.read_value()));
        let name = source.name.clone();
        let size = readable_size(source.size);
        let title = if source.here {
            format!("{name} · {size}")
        } else {
            tf!(
                "{name} · {size} · pas sur cet ordinateur",
                "{name} · {size} · not on this computer",
                name,
                size
            )
        };
        let remove_label = tf!("Retirer {name}", "Remove {name}", name);
        view! {
            <li class="source-chip" class:current=current class:away=!source.here>
                <button
                    type="button"
                    class="source-open"
                    title=title
                    aria-pressed=move || current().to_string()
                    on:click=move |_| {
                        let id = id.get_value();
                        viewed.update(|viewed| {
                            *viewed = (viewed.as_ref() != Some(&id)).then_some(id);
                        });
                    }
                >
                    <span class=badge_class(&name) aria-hidden="true">{badge(&name)}</span>
                    <span class="source-name">{name.clone()}</span>
                </button>
                {editing.map(|editing| view! {
                    <button
                        type="button"
                        class="source-remove"
                        class:asked=asked
                        title=remove_label.clone()
                        aria-label=move || if asked() { t!(
                            "Confirmer le retrait",
                            "Confirm removal"
                        ).to_string() } else { remove_label.clone() }
                        on:click=move |_| {
                            if asked() {
                                confirming.set(None);
                                editing.remove.run(id.get_value());
                            } else {
                                confirming.set(Some(id.get_value()));
                                set_timeout(move || confirming.set(None), std::time::Duration::from_secs(3));
                            }
                        }
                    >
                        {move || if asked() { t!("Retirer ?", "Remove?") } else { "×" }}
                    </button>
                })}
            </li>
        }
    };
    view! {
        <div class="source-strip" role="group" aria-label=t!("Sources de la fiche", "Sources of the note")>
            <svg class="source-clip" viewBox="0 0 24 24" aria-hidden="true">
                <path d="m21 11.5-8.6 8.6a5.6 5.6 0 0 1-7.9-7.9l8.6-8.6a3.7 3.7 0 0 1 5.3 5.3l-8.6 8.5a1.9 1.9 0 0 1-2.7-2.6l8-7.9" />
            </svg>
            <ul class="source-list" on:wheel=scroll_sideways>
                <For each=move || list.get() key=|source| (source.id.clone(), source.here, source.size) children=chip />
            </ul>
            {editing.map(|editing| view! {
                {move || list.with(Vec::is_empty).then(|| view! {
                    <span class="source-hint">{t!(
                        "Glisse ici un PDF, une image, un Word…",
                        "Drop a PDF, an image, a Word file here…"
                    )}</span>
                })}
                <input
                    type="file"
                    multiple
                    class="sr-only"
                    tabindex="-1"
                    aria-hidden="true"
                    node_ref=input_ref
                    on:change=move |event| {
                        let files = crate::attachments::take_input_files(&event);
                        editing.add.run(SendFile::all(files));
                    }
                />
                <button
                    type="button"
                    class="button small source-add"
                    disabled=move || editing.adding.get() != 0
                    on:click=move |_| {
                        if let Some(input) = input_ref.get_untracked() {
                            input.click();
                        }
                    }
                >
                    {move || if editing.adding.get() == 0 { t!(
                        "Joindre",
                        "Attach"
                    ) } else { t!("Ajout…", "Adding…") }}
                </button>
            })}
        </div>
    }
}

/// Ce que montre l'aperçu.
#[derive(Clone, PartialEq)]
enum Shown {
    Loading,
    /// Adresse d'une image gardée en mémoire par la page.
    Image(String),
    Pdf(String),
    Markdown(String),
    /// Texte déjà échappé et coloré.
    Text(String),
    /// Pas d'aperçu : on explique pourquoi, et on propose de l'ouvrir.
    Nothing(String),
}

/// L'aperçu d'une source. Échap le ferme, ← et → passent d'une source à l'autre.
#[component]
pub fn SourceViewer(
    list: RwSignal<Vec<Source>>,
    viewed: RwSignal<Option<String>>,
    /// Répète la rangée des sources sous l'aperçu (quand elle n'est plus visible ailleurs).
    #[prop(optional)]
    with_strip: bool,
) -> impl IntoView {
    let shown = RwSignal::new(Shown::Loading);
    let zoomed = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let close_ref = NodeRef::<leptos::html::Button>::new();
    let version = StoredValue::new(0u64);
    // Adresse mémoire à libérer quand on passe à autre chose.
    let address = StoredValue::new(None::<String>);
    let release = move || {
        if let Some(url) = address.try_update_value(Option::take).flatten() {
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    };
    let source = Memo::new(move |_| {
        let id = viewed.get()?;
        list.with(|list| list.iter().find(|source| source.id == id).cloned())
    });

    Effect::new(move |_| {
        version.update_value(|version| *version += 1);
        let current = version.get_value();
        release();
        error.set(None);
        zoomed.set(false);
        shown.set(Shown::Loading);
        let Some(source) = source.get() else { return };
        spawn_local(async move {
            let next = load(&source).await;
            let url = match &next {
                Shown::Image(url) | Shown::Pdf(url) => Some(url.clone()),
                _ => None,
            };
            if version.try_get_value() != Some(current) {
                // Fermé ou remplacé entre-temps.
                if let Some(url) = url {
                    let _ = web_sys::Url::revoke_object_url(&url);
                }
                return;
            }
            address.set_value(url);
            shown.set(next);
        });
    });
    on_cleanup(release);
    Effect::new(move |_| {
        if let Some(button) = close_ref.get() {
            let _ = button.focus();
        }
    });

    let act = move |open: bool| {
        let Some(source) = source.get_untracked() else {
            return;
        };
        spawn_local(async move {
            let done = if open {
                api::open_source(&source.id).await
            } else {
                api::reveal_source(&source.id).await
            };
            if let Err(err) = done {
                error.set(Some(err));
            }
        });
    };
    let several = move || list.with(|list| list.len() > 1);
    let folder_label = match util::platform() {
        "mac" => t!("Afficher dans le Finder", "Show in Finder"),
        "windows" => t!("Afficher dans l'Explorateur", "Show in File Explorer"),
        _ => t!("Afficher dans le dossier", "Show in its folder"),
    };

    view! {
        <section
            class="source-viewer"
            role="dialog"
            aria-label=move || source.with(|source| {
                source.as_ref().map(|source| tf!(
                    "Aperçu de {name}",
                    "Preview of {name}",
                    name = source.name
                )).unwrap_or_default()
            })
        >
            <header class="source-viewer-head">
                {move || several().then(|| view! {
                    <button type="button" class="icon-button small" aria-label=t!(
                        "Source précédente",
                        "Previous source"
                    ) title=t!(
                        "Source précédente (←)",
                        "Previous source (←)"
                    ) on:click=move |_| step(list, viewed, -1)>
                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 5-7 7 7 7" /></svg>
                    </button>
                    <button type="button" class="icon-button small" aria-label=t!(
                        "Source suivante",
                        "Next source"
                    ) title=t!(
                        "Source suivante (→)",
                        "Next source (→)"
                    ) on:click=move |_| step(list, viewed, 1)>
                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 5 7 7-7 7" /></svg>
                    </button>
                })}
                {move || source.get().map(|source| view! {
                    <span class=badge_class(&source.name) aria-hidden="true">{badge(&source.name)}</span>
                    <strong class="source-viewer-name" title=source.name.clone()>{source.name.clone()}</strong>
                    <span class="source-size">{readable_size(source.size)}</span>
                    <span class="source-viewer-actions">
                        <button type="button" class="button small" on:click=move |_| act(false)>{folder_label}</button>
                        // Un programme n'est jamais lancé depuis une fiche : on le montre seulement.
                        {(!launches_code(&source.name)).then(|| view! {
                            <button type="button" class="button small primary" on:click=move |_| act(true)>{t!(
                                "Ouvrir",
                                "Open"
                            )}</button>
                        })}
                    </span>
                })}
                <button
                    type="button"
                    node_ref=close_ref
                    class="icon-button small"
                    aria-label=t!("Fermer l'aperçu", "Close the preview")
                    title=t!("Fermer l'aperçu (Échap)", "Close the preview (Esc)")
                    on:click=move |_| viewed.set(None)
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
                </button>
            </header>
            {move || error.get().map(|message| view! { <p class="error-banner" role="alert">{message}</p> })}
            <div class="source-viewer-body" aria-live="polite">
                {move || match shown.get() {
                    Shown::Loading => view! { <p class="source-message">{t!(
                        "Ouverture…",
                        "Opening…"
                    )}</p> }.into_any(),
                    Shown::Image(url) => view! {
                        <button
                            type="button"
                            class="source-image"
                            class:zoomed=move || zoomed.get()
                            title=move || if zoomed.get() { t!(
                                "Voir l'image entière",
                                "See the whole image"
                            ) } else { t!("Voir en taille réelle", "See at actual size") }
                            on:click=move |_| zoomed.update(|zoomed| *zoomed = !*zoomed)
                        >
                            <img
                                src=url
                                alt=move || source.with(|source| source.as_ref().map(|source| source.name.clone()))
                                on:error=move |_| shown.set(Shown::Nothing(
                                    t!(
                                        "Cet ordinateur ne sait pas afficher ce format d'image ici.",
                                        "This computer can't show this image format here."
                                    ).into(),
                                ))
                            />
                        </button>
                    }
                        .into_any(),
                    Shown::Pdf(url) => view! { <iframe class="source-pdf" title=t!(
                        "Document PDF",
                        "PDF document"
                    ) src=url on:load=relay_keys></iframe> }.into_any(),
                    Shown::Markdown(html) => view! { <div class="markdown source-document" inner_html=html on:click=open_links></div> }.into_any(),
                    Shown::Text(html) => view! { <pre class="source-text" inner_html=html></pre> }.into_any(),
                    Shown::Nothing(message) => view! { <p class="source-message">{message}</p> }.into_any(),
                }}
            </div>
            {with_strip.then(|| view! {
                <Show when=several>
                    <SourceStrip list=list viewed=viewed />
                </Show>
            })}
        </section>
    }
}

/// Une fois qu'on a cliqué dans un PDF, son cadre garde le clavier : Échap ne fermerait plus l'aperçu,
/// et ⌘S n'enregistrerait plus la fiche. Ses touches sont donc redites à la page. Sous Windows, le
/// lecteur de PDF les garde pour lui.
fn relay_keys(event: ev::Event) {
    let inside = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlIFrameElement>().ok())
        .and_then(|frame| frame.content_window());
    let Some(inside) = inside else { return };
    let relay = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(|event: web_sys::KeyboardEvent| {
        let same = web_sys::KeyboardEventInit::new();
        same.set_key(&event.key());
        same.set_code(&event.code());
        same.set_meta_key(event.meta_key());
        same.set_ctrl_key(event.ctrl_key());
        same.set_alt_key(event.alt_key());
        same.set_shift_key(event.shift_key());
        same.set_repeat(event.repeat());
        same.set_bubbles(true);
        same.set_cancelable(true);
        let same = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &same);
        // La page s'en est servie : pas le PDF.
        if same.is_ok_and(|same| util::window().dispatch_event(&same) == Ok(false)) {
            event.prevent_default();
        }
    });
    let _ = inside.add_event_listener_with_callback("keydown", relay.as_ref().unchecked_ref());
    // Il vit aussi longtemps que le cadre.
    relay.forget();
}

/// La molette d'une souris fait défiler la rangée des fichiers, qui est à l'horizontale.
fn scroll_sideways(event: ev::WheelEvent) {
    let list = event
        .current_target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok());
    let Some(list) = list else { return };
    let (x, y) = (event.delta_x(), event.delta_y());
    if y.abs() > x.abs() && list.scroll_width() > list.client_width() {
        event.prevent_default();
        list.set_scroll_left(list.scroll_left() + y as i32);
    }
}

/// Les liens d'un document s'ouvrent dans le navigateur, jamais dans la fenêtre de DBB.
fn open_links(event: ev::MouseEvent) {
    match markdown::click_action(&event) {
        Some(markdown::ClickAction::OpenLink(url)) => spawn_local(async move {
            let _ = api::open_url(&url).await;
        }),
        Some(markdown::ClickAction::Copy(_)) => {
            // Le texte du bloc est à côté du bouton : pas besoin de relire le document.
            let code = event
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                .and_then(|target| target.closest(".code-block").ok().flatten())
                .and_then(|block| block.query_selector("code").ok().flatten())
                .and_then(|code| code.text_content());
            if let Some(code) = code {
                spawn_local(async move {
                    let _ = api::copy_text(&code).await;
                });
            }
        }
        _ => {}
    }
}

/// Prépare l'aperçu d'un fichier.
async fn load(source: &Source) -> Shown {
    let kind = SourceKind::of(&source.name);
    // La vue web de Linux n'a pas de lecteur de PDF.
    if kind == SourceKind::Other || (kind == SourceKind::Pdf && util::platform() == "linux") {
        return Shown::Nothing(
            t!(
                "Pas d'aperçu pour ce genre de fichier : ouvre-le avec son app.",
                "No preview for this kind of file: open it with its app."
            )
            .into(),
        );
    }
    let result = match kind {
        SourceKind::Image => api::source_url(source, image_type(&source.name))
            .await
            .map(Shown::Image),
        SourceKind::Pdf => api::source_url(source, "application/pdf")
            .await
            // Sans les barres d'outils du lecteur, la page en largeur.
            .map(|url| Shown::Pdf(format!("{url}#toolbar=0&view=FitH"))),
        _ => api::source_text(source).await.map(|content| {
            if content.markdown {
                Shown::Markdown(markdown::render(&content.text).html)
            } else {
                Shown::Text(highlight::html(&extension(&source.name), &content.text))
            }
        }),
    };
    result.unwrap_or_else(Shown::Nothing)
}

fn image_type(name: &str) -> &'static str {
    match extension(name).as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "heic" | "heif" => "image/heic",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "tif" | "tiff" => "image/tiff",
        _ => "image/png",
    }
}

/// Passe à la source précédente ou suivante, en boucle.
fn step(list: RwSignal<Vec<Source>>, viewed: RwSignal<Option<String>>, by: i64) {
    let next = list.with_untracked(|list| {
        let current = viewed.get_untracked()?;
        let index = list.iter().position(|source| source.id == current)? as i64;
        let next = (index + by).rem_euclid(list.len() as i64);
        list.get(next as usize).map(|source| source.id.clone())
    });
    if next.is_some() {
        viewed.set(next);
    }
}

/// Une touche pendant l'aperçu : Échap le ferme, ← et → changent de source. Renvoie vrai si
/// la touche a servi à ça.
pub fn viewer_key(
    event: &ev::KeyboardEvent,
    list: RwSignal<Vec<Source>>,
    viewed: RwSignal<Option<String>>,
) -> bool {
    if viewed.with_untracked(Option::is_none) {
        return false;
    }
    let typing = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|element| matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA"));
    match event.key().as_str() {
        "Escape" => viewed.set(None),
        "ArrowLeft" if !typing => step(list, viewed, -1),
        "ArrowRight" if !typing => step(list, viewed, 1),
        _ => return false,
    }
    event.prevent_default();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_stay_short() {
        assert_eq!(badge("cours.pdf"), "PDF");
        assert_eq!(badge("photo.jpeg"), "JPG");
        assert_eq!(badge("page.webarchive"), "WEBA");
        assert_eq!(badge("LISEZMOI"), "FICHIER");
    }
}
