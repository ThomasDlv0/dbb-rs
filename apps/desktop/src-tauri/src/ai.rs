//! Assistant IA de l'éditeur : une petite conversation avec Claude (Anthropic) ou ChatGPT
//! (OpenAI) qui rédige, modifie ou commente la fiche ouverte.
//!
//! Les clés d'API sont rangées dans le trousseau du système (Trousseau d'accès sur Mac,
//! Gestionnaire d'identification sous Windows, Secret Service sous Linux). Elles ne passent
//! jamais par l'interface et ne sont jamais écrites dans la base de fiches.

use std::time::Duration;

use dbb_types::{
    normalize_tags, readable_size, AiAttachment, AiEntry, AiModel, AiProvider, AiReply, AiRequest,
    AiRole, AiSettings, AttachmentKind, EntryInput, EntryKind, Kinds, ProviderSettings,
    MAX_ATTACHMENTS, MAX_ATTACHMENTS_BYTES,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::AppState;
use crate::{kinds, secrets};

const PROVIDER_SETTING: &str = "ai_provider";
/// Au-delà, le texte est sans doute collé par erreur (et coûterait cher).
const MAX_MESSAGE_CHARS: usize = 60_000;
/// Contexte gardé de la conversation : les derniers messages seulement, et abrégés. La
/// fiche à jour est envoyée à chaque fois, elle contient déjà l'essentiel des échanges.
const HISTORY_MESSAGES: usize = 10;
const HISTORY_MESSAGE_CHARS: usize = 1_500;

/// Début des consignes données à l'IA. Les types de fiche y sont décrits ensuite, avec les
/// noms et les modèles choisis dans les réglages (voir [`system_prompt`]).
const PROMPT_INTRO: &str = "Tu es l'assistant de DBB, une base personnelle de fiches techniques : notes de cours, solutions à des problèmes, commandes.";
/// Le même début quand des types ont été renommés : ce ne sont plus forcément des fiches
/// techniques.
const PROMPT_INTRO_RENAMED: &str = "Tu es l'assistant de DBB, une base personnelle de fiches.";
const PROMPT_ROLE: &str = r###" Dans l'éditeur d'une fiche, tu discutes en français avec la personne qui l'écrit et tu l'aides à la rédiger. Elle relit tout avant d'enregistrer.

Son message peut contenir des notes brutes à intégrer (message d'erreur, sortie de terminal, échange, notes de cours), une consigne (« ajoute la cause », « plus court », « fais-en une note de cours »), une question, ou un mélange.

Ta réponse :
- "update" : true si tu modifies la fiche ; false si tu réponds seulement (question, explication, ou demande de précision quand la consigne est ambiguë : mieux vaut une question courte qu'une modification hasardeuse).
- "reply" : une ou deux phrases, sans Markdown ni formule de politesse : ce que tu as changé, ou ta réponse.
- Si "update" vaut true : la fiche complète et à jour dans "kind", "title", "tags" et "body". Si "update" vaut false : le type actuel dans "kind", et "title", "tags", "body" vides."###;
const PROMPT_RULES: &str = r###"Règles :
- Titre court et précis (moins de 80 caractères), avec les mots qu'on taperait pour retrouver la fiche.
- 2 à 5 tags en minuscules, sans « # » (par exemple : docker, nginx, réseau).
- Recopie exactement les commandes, chemins, messages d'erreur et noms fournis. N'invente ni commande ni fait ; s'il manque une information importante, dis-le dans "reply".
- Remplace tout mot de passe, clé d'API, jeton ou autre secret par SECRET_MASQUÉ.
- Dans "body", uniquement la fiche : pas de phrase d'introduction ni de conclusion.
- Quand la fiche existe déjà, garde toutes ses informations et sa structure, et ne change que ce qui est demandé.
- La conversation passée sert de contexte. La fiche actuelle en tient déjà compte, et la personne a pu la retoucher à la main depuis : c'est elle qui fait foi."###;

/// Ce que l'IA sait d'un type tel qu'à l'origine : à quoi il sert, et comment rédiger son
/// contenu.
fn original_kind_guide(kind: EntryKind) -> (&'static str, &'static str) {
    match kind {
        EntryKind::Fix => (
            "un problème rencontré et sa solution (erreur, panne, bug, configuration).",
            r###"sections "## Problème", "## Cause" (si elle est connue) et "## Solution", avec les commandes dans des blocs de code (```bash ou le bon langage)."###,
        ),
        EntryKind::Note => (
            "une note de cours ou de lecture (notions, définitions, explications).",
            r###"sections "## Résumé" et "## Points clés" (liste), puis des exemples si c'est utile."###,
        ),
        EntryKind::Snippet => (
            "une commande ou un extrait de code à retrouver vite.",
            r###"commence par le bloc de code, puis une section "## À quoi ça sert"."###,
        ),
    }
}

/// Les consignes données à l'IA, avec les types de fiche tels que la personne les a nommés
/// et leurs modèles. Sans changement dans les réglages, ce sont les consignes d'origine.
fn system_prompt(kinds: &Kinds) -> String {
    let renamed = EntryKind::ALL
        .into_iter()
        .any(|kind| kinds.custom(kind).label.is_some());
    let mut prompt = String::from(if renamed {
        PROMPT_INTRO_RENAMED
    } else {
        PROMPT_INTRO
    });
    prompt.push_str(PROMPT_ROLE);

    prompt.push_str("\n\nChoisis le type :\n");
    for kind in EntryKind::ALL {
        let id = kind.as_str();
        match &kinds.custom(kind).label {
            Some(label) => prompt.push_str(&format!(
                "- \"{id}\" : « {label} » (le nom que la personne a donné à ce type).\n"
            )),
            None => prompt.push_str(&format!("- \"{id}\" : {}\n", original_kind_guide(kind).0)),
        }
    }

    prompt.push_str("\nLe contenu (\"body\") est en Markdown :\n");
    let mut templates = String::new();
    for kind in EntryKind::ALL {
        let id = kind.as_str();
        match kinds.custom(kind).template.as_deref().map(str::trim_end) {
            None => prompt.push_str(&format!("- \"{id}\" : {}\n", original_kind_guide(kind).1)),
            Some("") => prompt.push_str(&format!(
                "- \"{id}\" : pas de modèle ; organise le contenu au mieux, avec des sections \"## \" si c'est utile.\n"
            )),
            Some(template) => {
                prompt.push_str(&format!(
                    "- \"{id}\" : suis son modèle, entre les balises <modele type=\"{id}\"> ci-dessous : les mêmes sections, dans le même ordre, remplies avec le contenu. Laisse de côté une section qui n'aurait rien à dire.\n"
                ));
                templates.push_str(&format!(
                    "\n<modele type=\"{id}\">\n{template}\n</modele>\n"
                ));
            }
        }
    }
    prompt.push_str(&templates);
    prompt.push('\n');
    prompt.push_str(PROMPT_RULES);
    prompt
}

// ---------------------------------------------------------------------------------------
// Réglages et clés
// ---------------------------------------------------------------------------------------

/// Le nom de la clé d'un fournisseur parmi les secrets de DBB.
fn secret_name(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Claude => secrets::CLAUDE_KEY,
        AiProvider::Openai => secrets::OPENAI_KEY,
    }
}

fn model_setting(provider: AiProvider) -> String {
    format!("{}_model", provider.as_str())
}

fn key_hint_setting(provider: AiProvider) -> String {
    format!("{}_key_hint", provider.as_str())
}

/// Réglages affichés dans la fenêtre Réglages. Ne lit pas le trousseau : on retient
/// seulement les 4 derniers caractères des clés, pour éviter des demandes d'accès répétées.
pub fn settings(state: &AppState) -> AiSettings {
    let store = state.store().ok();
    let read = |key: &str| {
        store
            .as_ref()
            .and_then(|store| store.setting(key).ok().flatten())
            .filter(|value| !value.is_empty())
    };
    let provider_settings = |provider: AiProvider| {
        let key_hint = read(&key_hint_setting(provider));
        let model = read(&model_setting(provider))
            .map(|id| AiModel::find(provider, &id).id)
            .unwrap_or(provider.default_model());
        ProviderSettings {
            has_key: key_hint.is_some(),
            key_hint,
            model: model.to_string(),
        }
    };
    AiSettings {
        provider: read(PROVIDER_SETTING)
            .and_then(|value| AiProvider::parse(&value))
            .unwrap_or_default(),
        claude: provider_settings(AiProvider::Claude),
        openai: provider_settings(AiProvider::Openai),
    }
}

pub fn set_provider(state: &AppState, provider: AiProvider) -> Result<(), String> {
    state
        .store()?
        .set_setting(PROVIDER_SETTING, provider.as_str())
        .map_err(|err| err.to_string())
}

/// Vérifie la forme de la clé puis la range dans le trousseau du système.
pub fn save_key(state: &AppState, provider: AiProvider, key: &str) -> Result<(), String> {
    let key = key.trim();
    let looks_valid = key.starts_with(provider.key_prefix())
        && key.len() >= 20
        && !key.chars().any(char::is_whitespace);
    if !looks_valid {
        return Err(format!(
            "Cette clé ne ressemble pas à une clé d'API {} : elle doit commencer par « {} ».",
            provider.company(),
            provider.key_prefix()
        ));
    }
    secrets::set(secret_name(provider), key)?;
    let hint: String = key
        .chars()
        .skip(key.chars().count().saturating_sub(4))
        .collect();
    state
        .store()?
        .set_setting(&key_hint_setting(provider), &hint)
        .map_err(|err| err.to_string())
}

/// Retire la clé du trousseau.
pub fn remove_key(state: &AppState, provider: AiProvider) -> Result<(), String> {
    secrets::remove(secret_name(provider))?;
    state
        .store()?
        .set_setting(&key_hint_setting(provider), "")
        .map_err(|err| err.to_string())
}

pub fn set_model(state: &AppState, provider: AiProvider, model: &str) -> Result<(), String> {
    let model = AiModel::of(provider)
        .find(|known| known.id == model)
        .ok_or_else(|| format!("Modèle inconnu : {model}"))?;
    state
        .store()?
        .set_setting(&model_setting(provider), model.id)
        .map_err(|err| err.to_string())
}

fn api_key(provider: AiProvider) -> Result<String, String> {
    secrets::get(secret_name(provider))?.ok_or_else(|| {
        format!(
            "Ajoute d'abord ta clé d'API {} dans les Réglages.",
            provider.label()
        )
    })
}

// ---------------------------------------------------------------------------------------
// Rédaction
// ---------------------------------------------------------------------------------------

/// Envoie le nouveau message à l'IA choisie dans les réglages, avec un peu de contexte.
pub async fn chat(state: &AppState, request: AiRequest) -> Result<AiReply, String> {
    validate(&request)?;

    let settings = settings(state);
    let provider = settings.provider;
    let model = settings.current_model();
    let key = api_key(provider)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|err| err.to_string())?;
    let system = system_prompt(&kinds::load(state));
    let http = match provider {
        AiProvider::Claude => anthropic::request(&client, &key, model.id, &system, &request),
        AiProvider::Openai => openai::request(&client, &key, model.id, &system, &request),
    };

    let response = http
        .send()
        .await
        .map_err(|err| network_error(provider, err))?;
    let status = response.status().as_u16();
    let text = response
        .text()
        .await
        .map_err(|err| network_error(provider, err))?;
    if !(200..300).contains(&status) {
        return Err(match provider {
            AiProvider::Claude => anthropic::error(status, &text),
            AiProvider::Openai => openai::error(status, &text),
        });
    }
    match provider {
        AiProvider::Claude => anthropic::parse(&text),
        AiProvider::Openai => openai::parse(&text),
    }
}

/// Le dernier message doit être une demande (du texte, des fichiers joints ou les deux), ni
/// démesurée ; les fichiers joints de la conversation restent dans les limites.
fn validate(request: &AiRequest) -> Result<(), String> {
    let Some(last) = request.messages.last().filter(|message| {
        message.role == AiRole::User
            && (!message.text.trim().is_empty() || !message.attachments.is_empty())
    }) else {
        return Err("Écris d'abord ce que l'IA doit faire, ou colle tes notes.".into());
    };
    let length = last.text.chars().count();
    if length > MAX_MESSAGE_CHARS {
        return Err(format!(
            "Le message est trop long ({length} caractères) : garde l'essentiel, {MAX_MESSAGE_CHARS} caractères au plus."
        ));
    }

    let files = attachments(request);
    if files.len() > MAX_ATTACHMENTS {
        return Err(format!(
            "{MAX_ATTACHMENTS} fichiers joints au plus par conversation : commence une nouvelle conversation."
        ));
    }
    let total: u64 = files.iter().map(|(_, file)| file.size).sum();
    if total > MAX_ATTACHMENTS_BYTES {
        return Err(format!(
            "Les fichiers joints dépassent {} en tout : commence une nouvelle conversation.",
            readable_size(MAX_ATTACHMENTS_BYTES)
        ));
    }
    for (_, file) in files {
        let Some(kind) = file.kind() else {
            return Err(format!(
                "« {} » : l'IA ne sait pas lire ce fichier.",
                file.name
            ));
        };
        // Le contenu doit correspondre à la taille annoncée (base64 : 4 caractères pour 3
        // octets).
        let max_data = match kind {
            AttachmentKind::Text => kind.max_bytes(),
            AttachmentKind::Image | AttachmentKind::Pdf => kind.max_bytes() / 3 * 4 + 8,
        };
        if file.size > kind.max_bytes() || file.data.len() as u64 > max_data {
            return Err(format!(
                "« {} » est trop gros : {} au plus pour ce genre de fichier.",
                file.name,
                readable_size(kind.max_bytes())
            ));
        }
    }
    Ok(())
}

/// Les fichiers joints de la conversation, dans l'ordre, avec la place du message qui les
/// porte. Ils restent d'un message à l'autre : l'IA peut y revenir.
fn attachments(request: &AiRequest) -> Vec<(usize, &AiAttachment)> {
    request
        .messages
        .iter()
        .enumerate()
        .filter(|(_, message)| message.role == AiRole::User)
        .flat_map(|(index, message)| message.attachments.iter().map(move |file| (index, file)))
        .collect()
}

/// Présente un fichier joint à l'IA, juste avant son contenu.
fn attachment_label(request: &AiRequest, index: usize, file: &AiAttachment) -> String {
    let when = if index + 1 == request.messages.len() {
        "joint au nouveau message"
    } else {
        "joint plus tôt dans la conversation"
    };
    format!("Fichier « {} » ({when}) :", file.name)
}

/// Un fichier texte joint, tel que l'IA le lit.
fn attachment_text(label: &str, file: &AiAttachment) -> String {
    format!("{label}\n```\n{}\n```", file.data.trim_end())
}

/// Le format imposé à la réponse.
fn reply_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "update": { "type": "boolean" },
            "reply": { "type": "string" },
            "kind": { "type": "string", "enum": ["fix", "note", "snippet"] },
            "title": { "type": "string" },
            "tags": { "type": "array", "items": { "type": "string" } },
            "body": { "type": "string" }
        },
        "required": ["update", "reply", "kind", "title", "tags", "body"],
        "additionalProperties": false
    })
}

/// Tout tient dans un seul message : les échanges précédents (abrégés), la fiche telle
/// qu'elle est à l'écran, puis la nouvelle demande. Rejouer la conversation tour par tour
/// obligerait à renvoyer à Claude ses blocs de réflexion intacts, qu'on ne garde pas ; et
/// la fiche à jour porte déjà l'essentiel du contexte.
fn user_message(request: &AiRequest) -> String {
    let (last, history) = request
        .messages
        .split_last()
        .map(|(last, history)| (last.text.trim(), history))
        .unwrap_or(("", &[]));
    let mut message = String::new();

    let recent = &history[history.len().saturating_sub(HISTORY_MESSAGES)..];
    if !recent.is_empty() {
        message.push_str("Conversation jusqu'ici (messages anciens abrégés) :\n");
        for past in recent {
            let speaker = match past.role {
                AiRole::User => "Utilisateur",
                AiRole::Assistant => "Toi",
            };
            message.push_str(&format!("{speaker} : {}\n", abridged(&past.text)));
        }
        message.push('\n');
    }

    match request
        .current
        .as_ref()
        .filter(|current| !current.body.trim().is_empty() || !current.title.trim().is_empty())
    {
        Some(current) => message.push_str(&describe_current(current)),
        None => message.push_str("La fiche est encore vide.\n\n"),
    }

    message.push_str("Nouveau message :\n\"\"\"\n");
    if last.is_empty() {
        message.push_str("(Pas de texte : seulement les fichiers joints.)");
    } else {
        message.push_str(last);
    }
    message.push_str("\n\"\"\"");
    message
}

fn abridged(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= HISTORY_MESSAGE_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(HISTORY_MESSAGE_CHARS).collect();
    format!("{kept} […]")
}

fn describe_current(current: &EntryInput) -> String {
    format!(
        "Fiche actuelle :\nType : {}\nTitre : {}\nTags : {}\nContenu :\n{}\n\n",
        current.kind.as_str(),
        current.title.trim(),
        current.tags.join(", "),
        current.body.trim()
    )
}

#[derive(Deserialize)]
struct ReplyFields {
    update: bool,
    reply: String,
    kind: String,
    title: String,
    tags: Vec<String>,
    body: String,
}

/// Transforme le JSON renvoyé par l'IA en réponse pour l'éditeur.
/// `billed_input_tokens` : les jetons d'entrée au prix plein (ceux relus du cache coûtent
/// beaucoup moins cher), pour le coût affiché.
fn reply_from_json(
    json_text: &str,
    provider: AiProvider,
    model: String,
    input_tokens: u64,
    billed_input_tokens: u64,
    output_tokens: u64,
) -> Result<AiReply, String> {
    let fields: ReplyFields = serde_json::from_str(json_text)
        .map_err(|_| "La réponse de l'IA est illisible.".to_string())?;
    let cost_usd = AiModel::find(provider, &model).cost(billed_input_tokens, output_tokens);
    let entry = (fields.update && !fields.body.trim().is_empty()).then(|| AiEntry {
        kind: EntryKind::parse(&fields.kind).unwrap_or_default(),
        title: fields.title.trim().to_string(),
        tags: normalize_tags(fields.tags),
        body: fields.body.trim().to_string() + "\n",
    });
    let reply = match fields.reply.trim() {
        "" if entry.is_some() => "Fiche mise à jour.".to_string(),
        "" => "Je n'ai rien changé.".to_string(),
        reply => reply.to_string(),
    };
    Ok(AiReply {
        reply,
        entry,
        provider,
        model,
        input_tokens,
        output_tokens,
        cost_usd,
    })
}

fn network_error(provider: AiProvider, err: reqwest::Error) -> String {
    if err.is_timeout() {
        format!(
            "{} met trop de temps à répondre : réessaie, ou raccourcis le texte.",
            provider.label()
        )
    } else {
        format!(
            "Impossible de joindre l'API {} : vérifie ta connexion internet.",
            provider.label()
        )
    }
}

/// Message d'erreur renvoyé par une API (même forme chez Anthropic et OpenAI).
fn error_message(body: &str) -> (String, String) {
    let value = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    let message = value["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let code = value["error"]["code"]
        .as_str()
        .or_else(|| value["error"]["type"].as_str())
        .unwrap_or_default()
        .to_string();
    (message, code)
}

// ---------------------------------------------------------------------------------------
// Claude (Anthropic)
// ---------------------------------------------------------------------------------------

mod anthropic {
    use super::*;

    const API_URL: &str = "https://api.anthropic.com/v1/messages";
    const API_VERSION: &str = "2026-10-21";
    /// En cas de refus par les filtres de sécurité, l'API relance la demande sur un autre
    /// modèle dans le même appel (Opus 5.5 et Sonnet 5.5 seulement).
    const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

    fn supports_fallbacks(model: &str) -> bool {
        matches!(model, "claude-opus-5-5" | "claude-sonnet-5-5")
    }

    pub(super) fn body(model: &str, system: &str, request: &AiRequest) -> Value {
        let mut body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": system,
            "messages": [{ "role": "user", "content": content(request) }],
            "output_config": {
                // Mettre en forme une fiche ne demande pas de longue réflexion : plus rapide
                // et moins cher, ce qui compte dans une conversation.
                "effort": "low",
                "format": { "type": "json_schema", "schema": reply_schema() }
            }
        });
        if supports_fallbacks(model) {
            body["fallbacks"] = json!("default");
        }
        body
    }

    /// Le message : les fichiers joints d'abord (ils changent peu d'un message à l'autre,
    /// Claude les garde en cache et les relit pour bien moins cher), puis la conversation.
    fn content(request: &AiRequest) -> Value {
        let files = attachments(request);
        if files.is_empty() {
            return json!(user_message(request));
        }
        let mut blocks = Vec::new();
        for (index, file) in files {
            let label = attachment_label(request, index, file);
            match file.kind() {
                Some(AttachmentKind::Image) => {
                    blocks.push(json!({ "type": "text", "text": label }));
                    blocks.push(json!({
                        "type": "image",
                        "source": { "type": "base64", "media_type": file.media_type, "data": file.data }
                    }));
                }
                Some(AttachmentKind::Pdf) => {
                    blocks.push(json!({ "type": "text", "text": label }));
                    blocks.push(json!({
                        "type": "document",
                        "source": { "type": "base64", "media_type": "application/pdf", "data": file.data }
                    }));
                }
                _ => blocks.push(json!({ "type": "text", "text": attachment_text(&label, file) })),
            }
        }
        if let Some(last) = blocks.last_mut() {
            last["cache_control"] = json!({ "type": "ephemeral" });
        }
        blocks.push(json!({ "type": "text", "text": user_message(request) }));
        Value::Array(blocks)
    }

    pub(super) fn request(
        client: &reqwest::Client,
        key: &str,
        model: &str,
        system: &str,
        request: &AiRequest,
    ) -> reqwest::RequestBuilder {
        let builder = client
            .post(API_URL)
            .header("x-api-key", key)
            .header("anthropic-version", API_VERSION)
            .json(&body(model, system, request));
        if supports_fallbacks(model) {
            builder.header("anthropic-beta", FALLBACK_BETA)
        } else {
            builder
        }
    }

    #[derive(Deserialize)]
    struct Response {
        model: String,
        content: Vec<Value>,
        stop_reason: Option<String>,
        usage: Usage,
    }

    #[derive(Deserialize)]
    struct Usage {
        input_tokens: u64,
        output_tokens: u64,
        #[serde(default)]
        cache_creation_input_tokens: Option<u64>,
        #[serde(default)]
        cache_read_input_tokens: Option<u64>,
    }

    pub(super) fn parse(text: &str) -> Result<AiReply, String> {
        let response: Response = serde_json::from_str(text)
            .map_err(|_| "Réponse inattendue de l'API Claude.".to_string())?;
        match response.stop_reason.as_deref() {
            Some("refusal") => return Err(
                "Claude a refusé de traiter ce texte. Retire les passages sensibles ou reformule."
                    .into(),
            ),
            Some("max_tokens") => {
                return Err(
                    "La réponse de Claude a été coupée : raccourcis le texte et réessaie.".into(),
                )
            }
            _ => {}
        }
        // Avec un format imposé, la réponse est un bloc de texte contenant le JSON
        // (d'éventuels blocs de réflexion le précèdent).
        let json_text = response
            .content
            .iter()
            .find(|block| block["type"] == "text")
            .and_then(|block| block["text"].as_str())
            .ok_or_else(|| "Claude n'a pas répondu.".to_string())?;
        let usage = &response.usage;
        let written = usage.cache_creation_input_tokens.unwrap_or(0);
        let read = usage.cache_read_input_tokens.unwrap_or(0);
        let input_tokens = usage.input_tokens + written + read;
        // Mise en cache : 1,25 fois le prix ; relecture du cache : un dixième.
        let billed = usage.input_tokens + written + written / 4 + read / 10;
        reply_from_json(
            json_text,
            AiProvider::Claude,
            response.model,
            input_tokens,
            billed,
            usage.output_tokens,
        )
    }

    pub(super) fn error(status: u16, body: &str) -> String {
        let (message, _) = error_message(body);
        match status {
            401 => "Clé d'API Claude refusée : vérifie-la dans les Réglages.".into(),
            403 => "Cette clé d'API Claude n'a pas accès à ce modèle.".into(),
            429 => "Trop de demandes d'un coup, ou limite de dépenses atteinte : réessaie dans un moment.".into(),
            500 | 502 | 503 | 529 => "Claude est surchargé en ce moment : réessaie dans quelques secondes.".into(),
            400 if message.to_lowercase().contains("credit balance") => {
                "Crédit API Claude épuisé : ajoute du crédit sur platform.claude.com, ou active les crédits inclus avec un abonnement Max ou Ultra.".into()
            }
            _ if message.is_empty() => format!("Erreur de l'API Claude (code {status})."),
            _ => format!("Erreur de l'API Claude (code {status}) : {message}"),
        }
    }
}

// ---------------------------------------------------------------------------------------
// ChatGPT (OpenAI)
// ---------------------------------------------------------------------------------------

mod openai {
    use super::*;

    const API_URL: &str = "https://api.openai.com/v1/chat/completions";

    pub(super) fn body(model: &str, system: &str, request: &AiRequest) -> Value {
        json!({
            "model": model,
            "messages": [
                { "role": "developer", "content": system },
                { "role": "user", "content": content(request) }
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": { "name": "reponse", "strict": true, "schema": reply_schema() }
            },
            "reasoning_effort": "low",
            "max_completion_tokens": 16000
        })
    }

    /// Le message : les fichiers joints d'abord (OpenAI garde en cache le début des
    /// demandes qui se répètent), puis la conversation.
    fn content(request: &AiRequest) -> Value {
        let files = attachments(request);
        if files.is_empty() {
            return json!(user_message(request));
        }
        let mut parts = Vec::new();
        for (index, file) in files {
            let label = attachment_label(request, index, file);
            match file.kind() {
                Some(AttachmentKind::Image) => {
                    parts.push(json!({ "type": "text", "text": label }));
                    parts.push(json!({
                        "type": "image_url",
                        "image_url": { "url": format!("data:{};base64,{}", file.media_type, file.data) }
                    }));
                }
                Some(AttachmentKind::Pdf) => {
                    parts.push(json!({ "type": "text", "text": label }));
                    parts.push(json!({
                        "type": "file",
                        "file": {
                            "filename": file.name,
                            "file_data": format!("data:application/pdf;base64,{}", file.data)
                        }
                    }));
                }
                _ => parts.push(json!({ "type": "text", "text": attachment_text(&label, file) })),
            }
        }
        parts.push(json!({ "type": "text", "text": user_message(request) }));
        Value::Array(parts)
    }

    pub(super) fn request(
        client: &reqwest::Client,
        key: &str,
        model: &str,
        system: &str,
        request: &AiRequest,
    ) -> reqwest::RequestBuilder {
        client
            .post(API_URL)
            .bearer_auth(key)
            .json(&body(model, system, request))
    }

    #[derive(Deserialize)]
    struct Response {
        model: String,
        choices: Vec<Choice>,
        usage: Usage,
    }

    #[derive(Deserialize)]
    struct Choice {
        message: Message,
        finish_reason: Option<String>,
    }

    #[derive(Deserialize)]
    struct Message {
        content: Option<String>,
        refusal: Option<String>,
    }

    #[derive(Deserialize)]
    struct Usage {
        prompt_tokens: u64,
        completion_tokens: u64,
    }

    pub(super) fn parse(text: &str) -> Result<AiReply, String> {
        let response: Response = serde_json::from_str(text)
            .map_err(|_| "Réponse inattendue de l'API ChatGPT.".to_string())?;
        let choice = response
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| "ChatGPT n'a pas répondu.".to_string())?;
        if choice.message.refusal.is_some() {
            return Err(
                "ChatGPT a refusé de traiter ce texte. Retire les passages sensibles ou reformule."
                    .into(),
            );
        }
        if choice.finish_reason.as_deref() == Some("length") {
            return Err(
                "La réponse de ChatGPT a été coupée : raccourcis le texte et réessaie.".into(),
            );
        }
        let json_text = choice
            .message
            .content
            .ok_or_else(|| "ChatGPT n'a pas répondu.".to_string())?;
        reply_from_json(
            &json_text,
            AiProvider::Openai,
            response.model,
            response.usage.prompt_tokens,
            response.usage.prompt_tokens,
            response.usage.completion_tokens,
        )
    }

    pub(super) fn error(status: u16, body: &str) -> String {
        let (message, code) = error_message(body);
        match status {
            401 => "Clé d'API OpenAI refusée : vérifie-la dans les Réglages.".into(),
            403 => "Cette clé d'API OpenAI n'a pas accès à ce modèle.".into(),
            404 => "Ce modèle n'est pas disponible avec ta clé d'API OpenAI : choisis-en un autre dans les Réglages.".into(),
            429 if code == "insufficient_quota" => {
                "Crédit API OpenAI épuisé : ajoute du crédit sur platform.openai.com.".into()
            }
            429 => "Trop de demandes d'un coup : réessaie dans un moment.".into(),
            500 | 502 | 503 => "ChatGPT est surchargé en ce moment : réessaie dans quelques secondes.".into(),
            _ if message.is_empty() => format!("Erreur de l'API OpenAI (code {status})."),
            _ => format!("Erreur de l'API OpenAI (code {status}) : {message}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::AiMessage;

    use super::*;

    fn user(text: &str) -> AiMessage {
        AiMessage {
            role: AiRole::User,
            text: text.into(),
            attachments: Vec::new(),
        }
    }

    fn assistant(text: &str) -> AiMessage {
        AiMessage {
            role: AiRole::Assistant,
            text: text.into(),
            attachments: Vec::new(),
        }
    }

    fn file(name: &str, media_type: &str, data: &str) -> AiAttachment {
        AiAttachment {
            name: name.into(),
            media_type: media_type.into(),
            data: data.into(),
            size: data.len() as u64,
        }
    }

    /// Une capture jointe au premier message, un PDF et un fichier texte au nouveau.
    fn request_with_files() -> AiRequest {
        let mut first = user("voici l'erreur");
        first
            .attachments
            .push(file("erreur.png", "image/png", "iVBORw0KGgo="));
        let mut last = user("");
        last.attachments
            .push(file("cours.pdf", "application/pdf", "JVBERi0xLjc="));
        last.attachments
            .push(file("notes.md", "text/plain", "# Réseau\nTCP"));
        AiRequest {
            messages: vec![first, assistant("C'est noté."), last],
            current: None,
        }
    }

    #[test]
    fn claude_gets_the_files_first_and_keeps_them_in_cache() {
        let body = anthropic::body("claude-opus-5-5", &default_prompt(), &request_with_files());
        let blocks = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!(
            blocks[0]["text"],
            "Fichier « erreur.png » (joint plus tôt dans la conversation) :"
        );
        assert_eq!(blocks[1]["type"], "image");
        assert_eq!(blocks[1]["source"]["media_type"], "image/png");
        assert_eq!(blocks[1]["source"]["data"], "iVBORw0KGgo=");
        assert_eq!(blocks[3]["type"], "document");
        assert_eq!(blocks[3]["source"]["media_type"], "application/pdf");
        // Le fichier texte est lu tel quel, et le cache s'arrête après le dernier fichier.
        let text = blocks[4]["text"].as_str().unwrap();
        assert!(text.contains("« notes.md » (joint au nouveau message)") && text.contains("TCP"));
        assert_eq!(blocks[4]["cache_control"]["type"], "ephemeral");
        assert!(blocks[1].get("cache_control").is_none());
        let message = blocks[5]["text"].as_str().unwrap();
        assert!(message.contains("Pas de texte : seulement les fichiers joints"));
        assert!(blocks[5].get("cache_control").is_none());
    }

    #[test]
    fn chatgpt_gets_images_and_pdfs_as_parts() {
        let body = openai::body("gpt-5.5", &default_prompt(), &request_with_files());
        let parts = body["messages"][1]["content"].as_array().unwrap();
        assert_eq!(parts[1]["type"], "image_url");
        assert_eq!(
            parts[1]["image_url"]["url"],
            "data:image/png;base64,iVBORw0KGgo="
        );
        assert_eq!(parts[3]["type"], "file");
        assert_eq!(parts[3]["file"]["filename"], "cours.pdf");
        assert_eq!(
            parts[3]["file"]["file_data"],
            "data:application/pdf;base64,JVBERi0xLjc="
        );
        assert_eq!(parts.last().unwrap()["type"], "text");
    }

    #[test]
    fn without_files_the_message_stays_plain_text() {
        let body = anthropic::body(
            "claude-opus-5-5",
            &default_prompt(),
            &request("nginx plante"),
        );
        assert!(body["messages"][0]["content"].is_string());
        let body = openai::body("gpt-5.5", &default_prompt(), &request("nginx plante"));
        assert!(body["messages"][1]["content"].is_string());
    }

    #[test]
    fn files_are_checked_and_limited() {
        assert!(validate(&request_with_files()).is_ok());

        let mut unknown = request_with_files();
        unknown.messages[2]
            .attachments
            .push(file("setup.exe", "application/octet-stream", "TVo="));
        assert!(validate(&unknown).unwrap_err().contains("setup.exe"));

        let mut lying = request_with_files();
        lying.messages[2].attachments[1].data = "x".repeat(400 * 1024);
        assert!(validate(&lying).unwrap_err().contains("trop gros"));

        let mut many = request_with_files();
        for index in 0..MAX_ATTACHMENTS {
            many.messages[2]
                .attachments
                .push(file(&format!("{index}.md"), "text/plain", "a"));
        }
        assert!(validate(&many)
            .unwrap_err()
            .contains("au plus par conversation"));
    }

    fn request(text: &str) -> AiRequest {
        AiRequest {
            messages: vec![user(text)],
            current: None,
        }
    }

    fn default_prompt() -> String {
        system_prompt(&Kinds::default())
    }

    #[test]
    fn original_kinds_are_described_to_the_ai() {
        let prompt = default_prompt();
        assert!(prompt
            .starts_with("Tu es l'assistant de DBB, une base personnelle de fiches techniques"));
        assert!(prompt.contains("- \"fix\" : un problème rencontré et sa solution"));
        assert!(prompt.contains("- \"note\" : sections \"## Résumé\" et \"## Points clés\""));
        assert!(!prompt.contains("<modele"));
        assert!(prompt.contains("\n\nRègles :\n- Titre court"));
    }

    #[test]
    fn renamed_kinds_and_their_templates_reach_the_ai() {
        let mut kinds = Kinds::default();
        kinds.set(
            EntryKind::Note,
            "Recette",
            "",
            "## Ingrédients\n\n- \n\n## Étapes\n\n```text\n\n```\n",
        );
        kinds.set(EntryKind::Snippet, "Commande", "", "");
        let prompt = system_prompt(&kinds);
        assert!(prompt.starts_with(
            "Tu es l'assistant de DBB, une base personnelle de fiches. Dans l'éditeur"
        ));
        assert!(
            prompt.contains("- \"note\" : « Recette » (le nom que la personne a donné à ce type).")
        );
        // Le type resté d'origine garde sa description.
        assert!(prompt.contains("- \"fix\" : un problème rencontré et sa solution"));
        assert!(prompt.contains("- \"fix\" : sections \"## Problème\""));
        assert!(prompt.contains(
            "\n<modele type=\"note\">\n## Ingrédients\n\n- \n\n## Étapes\n\n```text\n\n```\n</modele>\n"
        ));
        assert!(prompt.contains("- \"snippet\" : pas de modèle"));
        assert!(prompt.contains("\n\nRègles :\n- Titre court"));
    }

    #[test]
    fn claude_body_uses_structured_output_and_fallbacks_when_available() {
        let body = anthropic::body(
            "claude-opus-5-5",
            &default_prompt(),
            &request("nginx plante"),
        );
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["output_config"]["effort"], "low");
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(
            body["output_config"]["format"]["schema"]["additionalProperties"],
            false
        );
        assert_eq!(body["fallbacks"], "default");
        assert!(body.get("thinking").is_none());
        // Un seul message : la conversation y est résumée.
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        let message = body["messages"][0]["content"].as_str().unwrap();
        assert!(message.contains("La fiche est encore vide."));
        assert!(message.ends_with("Nouveau message :\n\"\"\"\nnginx plante\n\"\"\""));
        assert!(
            anthropic::body("claude-haiku-5-5", &default_prompt(), &request("x"))
                .get("fallbacks")
                .is_none()
        );
    }

    #[test]
    fn openai_body_uses_strict_json_schema() {
        let body = openai::body("gpt-6.2-sol", &default_prompt(), &request("nginx plante"));
        assert_eq!(body["model"], "gpt-6.2-sol");
        assert_eq!(body["messages"][0]["role"], "developer");
        assert_eq!(body["response_format"]["type"], "json_schema");
        assert_eq!(body["response_format"]["json_schema"]["strict"], true);
        assert_eq!(body["reasoning_effort"], "low");
        assert!(body["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("nginx plante"));
    }

    #[test]
    fn the_conversation_and_the_current_entry_give_the_context() {
        let request = AiRequest {
            messages: vec![
                user("docker ps ne marche pas"),
                assistant("J'ai créé la fiche."),
                user("ajoute la cause"),
            ],
            current: Some(EntryInput {
                id: None,
                kind: EntryKind::Snippet,
                title: "Lister les conteneurs".into(),
                body: "docker ps".into(),
                tags: vec!["docker".into()],
            }),
        };
        let message = user_message(&request);
        assert!(message.starts_with("Conversation jusqu'ici"));
        assert!(
            message.contains("Utilisateur : docker ps ne marche pas\nToi : J'ai créé la fiche.\n")
        );
        assert!(message.contains("Fiche actuelle :\nType : snippet\nTitre : Lister les conteneurs"));
        assert!(message.ends_with("\"\"\"\najoute la cause\n\"\"\""));
        // La nouvelle demande n'apparaît qu'une fois, à la fin.
        assert_eq!(message.matches("ajoute la cause").count(), 1);
    }

    #[test]
    fn only_a_short_recent_history_is_kept() {
        let mut messages: Vec<AiMessage> = (0..30)
            .map(|index| {
                if index % 2 == 0 {
                    user(&format!("demande {index}"))
                } else {
                    assistant(&format!("réponse {index}"))
                }
            })
            .collect();
        messages[25] = assistant(&"x".repeat(5_000));
        messages.push(user("dernière"));
        let message = user_message(&AiRequest {
            messages,
            current: None,
        });
        assert!(!message.contains("demande 18 "));
        assert!(!message.contains("réponse 19\n"));
        assert!(message.contains("demande 20\n"));
        assert!(message.contains("réponse 29\n"));
        assert!(message.contains(&format!("Toi : {} […]", "x".repeat(HISTORY_MESSAGE_CHARS))));
        assert!(!message.contains(&"x".repeat(HISTORY_MESSAGE_CHARS + 1)));
    }

    #[test]
    fn a_message_is_required_and_bounded() {
        assert!(validate(&request("  ")).is_err());
        assert!(validate(&AiRequest::default()).is_err());
        let mut ends_with_reply = request("bonjour");
        ends_with_reply.messages.push(assistant("salut"));
        assert!(validate(&ends_with_reply).is_err());
        assert!(validate(&request(&"a".repeat(MAX_MESSAGE_CHARS + 1)))
            .unwrap_err()
            .contains("trop long"));
        assert!(validate(&request("ajoute la cause")).is_ok());
    }

    fn reply_json(update: bool) -> String {
        json!({
            "update": update,
            "reply": "J'ai ajouté la cause.",
            "kind": "fix",
            "title": if update { " Port 80 occupé " } else { "" },
            "tags": if update { vec!["Nginx", "#linux", "nginx"] } else { vec![] },
            "body": if update { "## Problème\n\nLe port est pris." } else { "" }
        })
        .to_string()
    }

    fn claude_response(json_text: String) -> String {
        json!({
            "model": "claude-haiku-5-5",
            "stop_reason": "end_turn",
            "content": [
                { "type": "thinking", "thinking": "" },
                { "type": "text", "text": json_text }
            ],
            "usage": { "input_tokens": 2000, "output_tokens": 1000 }
        })
        .to_string()
    }

    #[test]
    fn claude_response_is_parsed_with_its_cost() {
        let reply = anthropic::parse(&claude_response(reply_json(true))).unwrap();
        assert_eq!(reply.reply, "J'ai ajouté la cause.");
        let entry = reply.entry.unwrap();
        assert_eq!(entry.kind, EntryKind::Fix);
        assert_eq!(entry.title, "Port 80 occupé");
        assert_eq!(entry.tags, vec!["nginx", "linux"]);
        assert!(entry.body.starts_with("## Problème"));
        assert_eq!(reply.provider, AiProvider::Claude);
        assert!((reply.cost_usd - 0.0007).abs() < 1e-9);
    }

    #[test]
    fn an_answer_without_update_leaves_the_entry_alone() {
        let reply = anthropic::parse(&claude_response(reply_json(false))).unwrap();
        assert!(reply.entry.is_none());
        assert_eq!(reply.reply, "J'ai ajouté la cause.");
    }

    #[test]
    fn openai_response_is_parsed_with_its_cost() {
        let response = json!({
            "model": "gpt-6-luna-2026-05-18",
            "choices": [{
                "message": { "role": "assistant", "content": reply_json(true), "refusal": null },
                "finish_reason": "stop"
            }],
            "usage": { "prompt_tokens": 2000, "completion_tokens": 1000 }
        })
        .to_string();
        let reply = openai::parse(&response).unwrap();
        assert_eq!(reply.entry.unwrap().title, "Port 80 occupé");
        assert_eq!(reply.provider, AiProvider::Openai);
        assert!((reply.cost_usd - 0.0007).abs() < 1e-9);
    }

    #[test]
    fn refusals_and_errors_have_clear_messages() {
        let refusal = json!({
            "model": "claude-opus-5-5", "stop_reason": "refusal", "content": [],
            "usage": { "input_tokens": 10, "output_tokens": 0 }
        })
        .to_string();
        assert!(anthropic::parse(&refusal).unwrap_err().contains("refusé"));
        assert!(anthropic::error(401, "{}").contains("Clé d'API Claude refusée"));
        let credit = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API."}}"#;
        assert!(anthropic::error(400, credit).contains("Crédit API Claude épuisé"));

        let openai_refusal = json!({
            "model": "gpt-6.2-sol",
            "choices": [{ "message": { "content": null, "refusal": "no" }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": 10, "completion_tokens": 1 }
        })
        .to_string();
        assert!(openai::parse(&openai_refusal)
            .unwrap_err()
            .contains("refusé"));
        let quota = r#"{"error":{"message":"You exceeded your current quota","type":"insufficient_quota","code":"insufficient_quota"}}"#;
        assert!(openai::error(429, quota).contains("Crédit API OpenAI épuisé"));
        assert!(openai::error(404, "{}").contains("pas disponible"));
    }
}
