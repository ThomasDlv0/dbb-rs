//! Assistant IA : rédige ou complète une fiche avec Claude (Anthropic) ou ChatGPT (OpenAI).
//!
//! Les clés d'API sont rangées dans le trousseau du système (Trousseau d'accès sur Mac,
//! Gestionnaire d'identification sous Windows, Secret Service sous Linux). Elles ne passent
//! jamais par l'interface et ne sont jamais écrites dans la base de fiches.

use std::time::Duration;

use dbb_types::{
    normalize_tags, AiDraft, AiModel, AiProvider, AiRequest, AiSettings, EntryInput, EntryKind,
    ProviderSettings,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::AppState;

const KEYRING_SERVICE: &str = "io.github.thomasdlv0.dbb";
const PROVIDER_SETTING: &str = "ai_provider";
/// Au-delà, le texte est sans doute collé par erreur (et coûterait cher).
const MAX_SOURCE_CHARS: usize = 60_000;

const SYSTEM_PROMPT: &str = r###"Tu aides à remplir DBB, une base personnelle de fiches techniques : notes de cours, solutions à des problèmes, commandes. Tu rédiges UNE fiche claire, en français, que la personne relira avant de l'enregistrer.

Le texte fourni peut contenir des notes brutes à intégrer (message d'erreur, sortie de terminal, échange, notes de cours), une consigne (« ajoute la cause », « plus court », « fais-en une note de cours »), ou les deux : applique la consigne et intègre les notes.

Choisis le type :
- "fix" : un problème rencontré et sa solution (erreur, panne, bug, configuration).
- "note" : une note de cours ou de lecture (notions, définitions, explications).
- "snippet" : une commande ou un extrait de code à retrouver vite.

Le contenu ("body") est en Markdown :
- "fix" : sections "## Problème", "## Cause" (si elle est connue) et "## Solution", avec les commandes dans des blocs de code (```bash ou le bon langage).
- "note" : sections "## Résumé" et "## Points clés" (liste), puis des exemples si c'est utile.
- "snippet" : commence par le bloc de code, puis une section "## À quoi ça sert".

Règles :
- Titre court et précis (moins de 80 caractères), avec les mots qu'on taperait pour retrouver la fiche.
- 2 à 5 tags en minuscules, sans « # » (par exemple : docker, nginx, réseau).
- Recopie exactement les commandes, chemins, messages d'erreur et noms présents dans le texte. N'invente ni commande ni fait absent du texte ; s'il manque une information importante, signale-le en une phrase dans la fiche.
- Remplace tout mot de passe, clé d'API, jeton ou autre secret par SECRET_MASQUÉ.
- Pas de phrase d'introduction ni de conclusion : uniquement la fiche.
- Si une fiche existante est fournie, garde toutes ses informations et sa structure, et ne modifie que ce qui est nécessaire."###;

// ---------------------------------------------------------------------------------------
// Réglages et clés
// ---------------------------------------------------------------------------------------

fn keyring_account(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Claude => "anthropic-api-key",
        AiProvider::Openai => "openai-api-key",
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
    entry(provider)?.set_password(key).map_err(keyring_error)?;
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
    match entry(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(err) => return Err(keyring_error(err)),
    }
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

fn entry(provider: AiProvider) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, keyring_account(provider)).map_err(keyring_error)
}

fn api_key(provider: AiProvider) -> Result<String, String> {
    match entry(provider)?.get_password() {
        Ok(key) => Ok(key),
        Err(keyring::Error::NoEntry) => Err(format!(
            "Ajoute d'abord ta clé d'API {} dans les Réglages.",
            provider.label()
        )),
        Err(err) => Err(keyring_error(err)),
    }
}

fn keyring_error(err: keyring::Error) -> String {
    format!("Trousseau du système inaccessible : {err}")
}

// ---------------------------------------------------------------------------------------
// Rédaction
// ---------------------------------------------------------------------------------------

/// Demande à l'IA choisie dans les réglages une fiche à partir du texte fourni.
pub async fn draft(state: &AppState, request: AiRequest) -> Result<AiDraft, String> {
    let has_current = request
        .current
        .as_ref()
        .is_some_and(|current| !current.body.trim().is_empty() || !current.title.trim().is_empty());
    if request.source.trim().is_empty() && !has_current {
        return Err("Colle d'abord un texte, ou dis ce qu'il faut faire.".into());
    }
    if request.source.chars().count() > MAX_SOURCE_CHARS {
        return Err(format!(
            "Le texte est trop long ({} caractères) : garde l'essentiel, {} caractères au plus.",
            request.source.chars().count(),
            MAX_SOURCE_CHARS
        ));
    }

    let settings = settings(state);
    let provider = settings.provider;
    let model = settings.current_model();
    let key = api_key(provider)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|err| err.to_string())?;
    let http = match provider {
        AiProvider::Claude => anthropic::request(&client, &key, model.id, &request),
        AiProvider::Openai => openai::request(&client, &key, model.id, &request),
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

/// Le format imposé à la réponse : une fiche en JSON.
fn draft_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": ["fix", "note", "snippet"] },
            "title": { "type": "string" },
            "tags": { "type": "array", "items": { "type": "string" } },
            "body": { "type": "string" }
        },
        "required": ["kind", "title", "tags", "body"],
        "additionalProperties": false
    })
}

fn user_message(request: &AiRequest) -> String {
    let mut message = String::new();
    let instruction = request.instruction.trim();
    if !instruction.is_empty() {
        message.push_str(&format!("Consigne : {instruction}\n\n"));
    }
    if let Some(current) = request
        .current
        .as_ref()
        .filter(|current| !current.body.trim().is_empty() || !current.title.trim().is_empty())
    {
        message.push_str(&describe_current(current));
    }
    let source = request.source.trim();
    if source.is_empty() {
        message.push_str("Améliore cette fiche.");
    } else {
        message.push_str("Texte fourni :\n\"\"\"\n");
        message.push_str(source);
        message.push_str("\n\"\"\"");
    }
    message
}

fn describe_current(current: &EntryInput) -> String {
    format!(
        "Fiche existante :\nType : {}\nTitre : {}\nTags : {}\nContenu :\n{}\n\n",
        current.kind.as_str(),
        current.title.trim(),
        current.tags.join(", "),
        current.body.trim()
    )
}

#[derive(Deserialize)]
struct DraftFields {
    kind: String,
    title: String,
    tags: Vec<String>,
    body: String,
}

/// Transforme le JSON renvoyé par l'IA en brouillon de fiche.
fn draft_from_json(
    json_text: &str,
    provider: AiProvider,
    model: String,
    input_tokens: u64,
    output_tokens: u64,
) -> Result<AiDraft, String> {
    let fields: DraftFields = serde_json::from_str(json_text)
        .map_err(|_| "La fiche renvoyée par l'IA est illisible.".to_string())?;
    let cost_usd = AiModel::find(provider, &model).cost(input_tokens, output_tokens);
    Ok(AiDraft {
        kind: EntryKind::parse(&fields.kind).unwrap_or_default(),
        title: fields.title.trim().to_string(),
        tags: normalize_tags(fields.tags),
        body: fields.body.trim().to_string() + "\n",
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

    pub(super) fn body(model: &str, request: &AiRequest) -> Value {
        let mut body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": SYSTEM_PROMPT,
            "messages": [{ "role": "user", "content": user_message(request) }],
            "output_config": {
                // Mettre en forme une fiche ne demande pas de longue réflexion : plus rapide
                // et moins cher.
                "effort": "low",
                "format": { "type": "json_schema", "schema": draft_schema() }
            }
        });
        if supports_fallbacks(model) {
            body["fallbacks"] = json!("default");
        }
        body
    }

    pub(super) fn request(
        client: &reqwest::Client,
        key: &str,
        model: &str,
        request: &AiRequest,
    ) -> reqwest::RequestBuilder {
        let builder = client
            .post(API_URL)
            .header("x-api-key", key)
            .header("anthropic-version", API_VERSION)
            .json(&body(model, request));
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

    pub(super) fn parse(text: &str) -> Result<AiDraft, String> {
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
        // Avec un format imposé, la réponse est un bloc de texte contenant le JSON de la
        // fiche (d'éventuels blocs de réflexion le précèdent).
        let json_text = response
            .content
            .iter()
            .find(|block| block["type"] == "text")
            .and_then(|block| block["text"].as_str())
            .ok_or_else(|| "Claude n'a pas renvoyé de fiche.".to_string())?;
        let usage = &response.usage;
        let input_tokens = usage.input_tokens
            + usage.cache_creation_input_tokens.unwrap_or(0)
            + usage.cache_read_input_tokens.unwrap_or(0);
        draft_from_json(
            json_text,
            AiProvider::Claude,
            response.model,
            input_tokens,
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

    pub(super) fn body(model: &str, request: &AiRequest) -> Value {
        json!({
            "model": model,
            "messages": [
                { "role": "developer", "content": SYSTEM_PROMPT },
                { "role": "user", "content": user_message(request) }
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": { "name": "fiche", "strict": true, "schema": draft_schema() }
            },
            "reasoning_effort": "low",
            "max_completion_tokens": 16000
        })
    }

    pub(super) fn request(
        client: &reqwest::Client,
        key: &str,
        model: &str,
        request: &AiRequest,
    ) -> reqwest::RequestBuilder {
        client
            .post(API_URL)
            .bearer_auth(key)
            .json(&body(model, request))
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

    pub(super) fn parse(text: &str) -> Result<AiDraft, String> {
        let response: Response = serde_json::from_str(text)
            .map_err(|_| "Réponse inattendue de l'API ChatGPT.".to_string())?;
        let choice = response
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| "ChatGPT n'a pas renvoyé de fiche.".to_string())?;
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
            .ok_or_else(|| "ChatGPT n'a pas renvoyé de fiche.".to_string())?;
        draft_from_json(
            &json_text,
            AiProvider::Openai,
            response.model,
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
    use super::*;

    fn request(source: &str) -> AiRequest {
        AiRequest {
            source: source.into(),
            instruction: "fais court".into(),
            current: None,
        }
    }

    #[test]
    fn claude_body_uses_structured_output_and_fallbacks_when_available() {
        let body = anthropic::body("claude-opus-5-5", &request("nginx plante"));
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["output_config"]["effort"], "low");
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(
            body["output_config"]["format"]["schema"]["additionalProperties"],
            false
        );
        assert_eq!(body["fallbacks"], "default");
        assert!(body.get("thinking").is_none());
        let message = body["messages"][0]["content"].as_str().unwrap();
        assert!(message.contains("Consigne : fais court"));
        assert!(message.contains("nginx plante"));
        assert!(anthropic::body("claude-haiku-5-5", &request("x"))
            .get("fallbacks")
            .is_none());
    }

    #[test]
    fn openai_body_uses_strict_json_schema() {
        let body = openai::body("gpt-6.2-sol", &request("nginx plante"));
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
    fn current_entry_is_sent_for_completion() {
        let mut req = request("");
        req.current = Some(EntryInput {
            id: None,
            kind: EntryKind::Snippet,
            title: "Lister les conteneurs".into(),
            body: "docker ps".into(),
            tags: vec!["docker".into()],
        });
        let message = user_message(&req);
        assert!(message.contains("Fiche existante"));
        assert!(message.contains("docker ps"));
        assert!(message.ends_with("Améliore cette fiche."));
    }

    fn fiche_json() -> String {
        json!({
            "kind": "fix",
            "title": " Port 80 occupé ",
            "tags": ["Nginx", "#linux", "nginx"],
            "body": "## Problème\n\nLe port est pris."
        })
        .to_string()
    }

    #[test]
    fn claude_response_is_parsed_with_its_cost() {
        let response = json!({
            "model": "claude-haiku-5-5",
            "stop_reason": "end_turn",
            "content": [
                { "type": "thinking", "thinking": "" },
                { "type": "text", "text": fiche_json() }
            ],
            "usage": { "input_tokens": 2000, "output_tokens": 1000 }
        })
        .to_string();
        let draft = anthropic::parse(&response).unwrap();
        assert_eq!(draft.kind, EntryKind::Fix);
        assert_eq!(draft.title, "Port 80 occupé");
        assert_eq!(draft.tags, vec!["nginx", "linux"]);
        assert!(draft.body.starts_with("## Problème"));
        assert_eq!(draft.provider, AiProvider::Claude);
        assert!((draft.cost_usd - 0.0007).abs() < 1e-9);
    }

    #[test]
    fn openai_response_is_parsed_with_its_cost() {
        let response = json!({
            "model": "gpt-6-luna-2026-05-18",
            "choices": [{
                "message": { "role": "assistant", "content": fiche_json(), "refusal": null },
                "finish_reason": "stop"
            }],
            "usage": { "prompt_tokens": 2000, "completion_tokens": 1000 }
        })
        .to_string();
        let draft = openai::parse(&response).unwrap();
        assert_eq!(draft.title, "Port 80 occupé");
        assert_eq!(draft.provider, AiProvider::Openai);
        assert!((draft.cost_usd - 0.0007).abs() < 1e-9);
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
