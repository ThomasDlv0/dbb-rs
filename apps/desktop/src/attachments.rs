//! Fichiers joints à la conversation avec l'IA : choisis avec le bouton +, glissés sur la
//! fenêtre ou collés (capture d'écran). La page les lit, vérifie que l'IA sait les lire et
//! qu'ils tiennent dans les limites, puis ils partent avec les messages.

use base64::Engine;
use dbb_types::{
    attachment_media_type, readable_size, t, tf, AiAttachment, AttachmentKind, MAX_ATTACHMENTS,
    MAX_ATTACHMENTS_BYTES,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// Types proposés par la fenêtre de choix de fichiers.
pub const ACCEPT: &str = "image/png,image/jpeg,image/gif,image/webp,application/pdf,text/*,.md,.markdown,.log,.json,.jsonl,.csv,.tsv,.yaml,.yml,.toml,.ini,.conf,.cfg,.xml,.sql,.sh,.bash,.zsh,.ps1,.bat,.py,.rs,.js,.ts,.tsx,.jsx,.java,.kt,.go,.rb,.php,.c,.cpp,.h";

/// Les fichiers d'une liste (champ de fichier, glisser-déposer, presse-papiers).
pub fn files(list: Option<web_sys::FileList>) -> Vec<web_sys::File> {
    let Some(list) = list else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|index| list.get(index))
        .collect()
}

/// Lit un fichier : en base64 pour une image ou un PDF, en texte pour un fichier texte.
pub async fn read(file: web_sys::File) -> Result<AiAttachment, String> {
    let name = match file.name().trim() {
        // Une capture collée n'a parfois pas de nom.
        "" => "capture.png".to_string(),
        name => name.to_string(),
    };
    let size = file.size().max(0.0) as u64;
    let media_type = attachment_media_type(&name, &file.type_(), size)?;
    let unreadable = || {
        tf!(
            "Impossible de lire « {name} ».",
            "Couldn't read “{name}”.",
            name
        )
    };
    let data = if AttachmentKind::of(media_type) == Some(AttachmentKind::Text) {
        JsFuture::from(file.text())
            .await
            .ok()
            .and_then(|text| text.as_string())
            .ok_or_else(unreadable)?
    } else {
        let buffer = JsFuture::from(file.array_buffer())
            .await
            .map_err(|_| unreadable())?;
        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
        base64::engine::general_purpose::STANDARD.encode(bytes)
    };
    Ok(AiAttachment {
        name,
        media_type: media_type.to_string(),
        data,
        size,
    })
}

/// La conversation peut-elle encore recevoir ce fichier ? `already` : les fichiers déjà
/// joints (messages envoyés et fichiers en attente).
pub fn check_room(already: &[&AiAttachment], file: &AiAttachment) -> Result<(), String> {
    if already.len() >= MAX_ATTACHMENTS {
        return Err(tf!(
            "{count} fichiers au plus par conversation : commence une nouvelle conversation pour en joindre d'autres.",
            "{count} files at most per conversation: start a new conversation to attach more.",
            count = MAX_ATTACHMENTS
        ));
    }
    let total: u64 = already.iter().map(|file| file.size).sum::<u64>() + file.size;
    if total > MAX_ATTACHMENTS_BYTES {
        return Err(tf!(
            "« {name} » ne rentre plus : les fichiers d'une conversation ne dépassent pas {limit} en tout.",
            "“{name}” doesn't fit: the files of a conversation can't exceed {limit} in total.",
            name = file.name,
            limit = readable_size(MAX_ATTACHMENTS_BYTES)
        ));
    }
    Ok(())
}

/// Adresse d'aperçu d'une image jointe.
pub fn preview_url(file: &AiAttachment) -> Option<String> {
    (file.kind() == Some(AttachmentKind::Image))
        .then(|| format!("data:{};base64,{}", file.media_type, file.data))
}

/// Le glisser-déposer apporte-t-il des fichiers (et pas du texte) ?
pub fn carries_files(event: &web_sys::DragEvent) -> bool {
    event
        .data_transfer()
        .map(|transfer| transfer.types())
        .is_some_and(|types| {
            types
                .iter()
                .any(|kind| kind.as_string().as_deref() == Some("Files"))
        })
}

/// Le champ de fichier caché derrière le bouton +, vidé après chaque choix pour pouvoir
/// rechoisir le même fichier.
pub fn take_input_files(event: &web_sys::Event) -> Vec<web_sys::File> {
    let Some(input) = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return Vec::new();
    };
    let chosen = files(input.files());
    input.set_value("");
    chosen
}

/// Un fichier joint : aperçu (image) ou genre (PDF, texte), nom, taille, et un bouton pour
/// le retirer tant que le message n'est pas parti.
pub fn chip(
    file: AiAttachment,
    index: Option<usize>,
    remove: impl Fn(usize) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let preview = preview_url(&file);
    let kind = match file.kind() {
        Some(AttachmentKind::Pdf) => "PDF",
        Some(AttachmentKind::Text) => "TXT",
        _ => "IMG",
    };
    let size = readable_size(file.size);
    let name = file.name;
    let remove_label = tf!("Retirer {name}", "Remove {name}", name);
    view! {
        <li class="ai-file">
            {match preview {
                Some(url) => view! { <img class="ai-file-thumb" src=url alt="" /> }.into_any(),
                None => view! { <span class="ai-file-kind" aria-hidden="true">{kind}</span> }.into_any(),
            }}
            <span class="ai-file-name" title=name.clone()>{name.clone()}</span>
            <span class="ai-file-size">{size}</span>
            {index.map(|index| view! {
                <button
                    type="button"
                    class="ai-file-remove"
                    aria-label=remove_label
                    title=t!("Retirer", "Remove")
                    on:click=move |_| remove(index)
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M7 7l10 10M17 7L7 17" />
                    </svg>
                </button>
            })}
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> AiAttachment {
        AiAttachment {
            name: name.into(),
            media_type: "text/plain".into(),
            data: String::new(),
            size,
        }
    }

    #[test]
    fn a_conversation_has_room_for_a_limited_number_of_files() {
        let one = file("a.md", 10);
        assert!(check_room(&[&one], &file("b.md", 10)).is_ok());
        let many: Vec<AiAttachment> = (0..MAX_ATTACHMENTS).map(|_| file("x.md", 1)).collect();
        let refs: Vec<&AiAttachment> = many.iter().collect();
        assert!(check_room(&refs, &file("b.md", 1))
            .unwrap_err()
            .contains("nouvelle conversation"));
        let big = file("gros.pdf", MAX_ATTACHMENTS_BYTES);
        assert!(check_room(&[&big], &file("b.md", 1))
            .unwrap_err()
            .contains("ne rentre plus"));
    }
}
