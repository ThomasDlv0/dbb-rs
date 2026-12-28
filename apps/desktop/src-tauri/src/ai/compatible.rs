//! Les API qui parlent comme celle d'OpenAI (« chat completions ») : ChatGPT, Mistral,
//! DeepSeek et Kimi. Chacune a ses écarts, réunis ici.

use super::*;

fn url(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Openai => "https://api.openai.com/v1/chat/completions",
        AiProvider::Mistral => "https://api.mistral.ai/v1/chat/completions",
        AiProvider::Deepseek => "https://api.deepseek.com/chat/completions",
        AiProvider::Kimi => "https://api.moonshot.ai/v1/chat/completions",
        AiProvider::Claude | AiProvider::Gemini | AiProvider::Ollama => {
            unreachable!("{provider:?} a sa propre API")
        }
    }
}

/// Mettre en forme une fiche ne demande pas de longue réflexion : la plus courte que le
/// modèle accepte. `None` : celle qu'il choisit lui-même.
fn effort(model: &AiModel) -> Option<&'static str> {
    match model.id {
        "mistral-5-flash" => None,
        "mistral-small-2603" => Some("none"),
        _ => Some("low"),
    }
}

pub(super) fn body(model: &AiModel, system: &str, request: &AiRequest) -> Value {
    let provider = model.provider;
    let deepseek = provider == AiProvider::Deepseek;
    let role = match provider {
        AiProvider::Openai => "developer",
        _ => "system",
    };
    // DeepSeek garantit du JSON, mais pas sa forme : les consignes la décrivent.
    let system = if deepseek {
        format!("{system}{}", prompt_json())
    } else {
        system.to_string()
    };
    let mut body = json!({
        "model": model.id,
        "messages": [
            { "role": role, "content": system },
            { "role": "user", "content": content(provider, request) }
        ],
        "response_format": if deepseek {
            json!({ "type": "json_object" })
        } else {
            json!({
                "type": "json_schema",
                "json_schema": { "name": "reponse", "strict": true, "schema": reply_schema(request) }
            })
        }
    });
    if let Some(effort) = effort(model) {
        body["reasoning_effort"] = json!(effort);
    }
    let limit = match provider {
        AiProvider::Openai | AiProvider::Kimi => "max_completion_tokens",
        _ => "max_tokens",
    };
    body[limit] = json!(16000);
    body
}

/// Le message : les fichiers joints d'abord (ces API gardent en cache le début des demandes
/// qui se répètent), puis la conversation.
fn content(provider: AiProvider, request: &AiRequest) -> Value {
    let files = attachments(request);
    if files.is_empty() {
        return json!(user_message(request));
    }
    let mut parts = Vec::new();
    for (index, file) in files {
        let label = attachment_label(request, index, file);
        let data_url = || format!("data:{};base64,{}", file.media_type, file.data);
        match file.kind() {
            Some(AttachmentKind::Image) => {
                parts.push(json!({ "type": "text", "text": label }));
                parts.push(json!({ "type": "image_url", "image_url": { "url": data_url() } }));
            }
            Some(AttachmentKind::Pdf) => {
                parts.push(json!({ "type": "text", "text": label }));
                parts.push(if provider == AiProvider::Mistral {
                    json!({ "type": "document_url", "document_url": data_url() })
                } else {
                    json!({
                        "type": "file",
                        "file": { "filename": file.name, "file_data": data_url() }
                    })
                });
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
    model: &AiModel,
    system: &str,
    request: &AiRequest,
) -> reqwest::RequestBuilder {
    client
        .post(url(model.provider))
        .bearer_auth(key)
        .json(&body(model, system, request))
}

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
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
    /// Le texte, ou chez Mistral des morceaux : la réflexion, puis le texte.
    #[serde(default)]
    content: Value,
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    prompt_tokens: u64,
    completion_tokens: u64,
    #[serde(default)]
    prompt_tokens_details: Option<PromptDetails>,
}

#[derive(Deserialize)]
struct PromptDetails {
    #[serde(default)]
    cached_tokens: Option<u64>,
}

/// La réponse elle-même, sans la réflexion.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part["type"] == "text")
            .filter_map(|part| part["text"].as_str())
            .collect(),
        _ => String::new(),
    }
}

pub(super) fn parse(text: &str, model: &AiModel) -> Result<Answer, String> {
    let name = model.provider.label();
    let response: Response = serde_json::from_str(text).map_err(|_| {
        tf!(
            "Réponse inattendue de l'API {name}.",
            "Unexpected response from the {name} API.",
            name
        )
    })?;
    let no_answer = || {
        tf!(
            "{name} n'a pas répondu : réessaie.",
            "{name} didn't reply: try again.",
            name
        )
    };
    let choice = response.choices.into_iter().next().ok_or_else(no_answer)?;
    let reason = choice.finish_reason.as_deref().unwrap_or_default();
    if choice.message.refusal.is_some() || reason == "content_filter" {
        return Err(tf!(
            "{name} a refusé de traiter ce texte. Retire les passages sensibles ou reformule.",
            "{name} declined to process this text. Remove the sensitive parts or rephrase it.",
            name
        ));
    }
    if matches!(reason, "length" | "model_length") {
        return Err(tf!(
            "La réponse de {name} a été coupée : raccourcis le texte et réessaie.",
            "{name}'s reply was cut off: shorten the text and try again.",
            name
        ));
    }
    // DeepSeek remplace par des espaces ce qui n'est pas du JSON.
    let json = text_of(&choice.message.content);
    if json.trim().is_empty() {
        return Err(no_answer());
    }

    let sent = response.usage.prompt_tokens;
    let cached = match model.provider {
        AiProvider::Openai => 0,
        _ => response
            .usage
            .prompt_tokens_details
            .and_then(|details| details.cached_tokens)
            .unwrap_or(0)
            .min(sent),
    };
    Ok(Answer {
        json,
        // Un nom que DBB ne connaît pas : c'est le modèle demandé qui compte.
        model: AiModel::known(model.provider, &response.model)
            .unwrap_or(*model)
            .id
            .to_string(),
        input_tokens: sent,
        billed_input_tokens: sent - cached + cached / CACHE_DISCOUNT,
        output_tokens: response.usage.completion_tokens,
    })
}

/// DeepSeek est à moitié prix hors des heures pleines : de 1 h à 4 h et de 6 h à 10 h UTC,
/// du lundi au vendredi. Les jours fériés chinois, à moitié prix eux aussi, sont comptés
/// au prix fort.
pub(super) fn deepseek_is_off_peak(unix_seconds: u64) -> bool {
    let (day, hour) = (unix_seconds / 86_400, unix_seconds % 86_400 / 3_600);
    // Le 1er janvier 1970 était un jeudi : 0 pour lundi, 5 et 6 pour le week-end.
    let weekend = (day + 3) % 7 >= 5;
    weekend || !matches!(hour, 1..=3 | 6..=9)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{default_prompt, reply_json, request, request_with_files};
    use super::*;

    fn model(provider: AiProvider, id: &str) -> AiModel {
        AiModel::known(provider, id).expect("modèle proposé")
    }

    #[test]
    fn each_api_gets_the_request_it_understands() {
        let gpt = body(
            &model(AiProvider::Openai, "gpt-6.2-sol"),
            &default_prompt(),
            &request("nginx plante"),
        );
        assert_eq!(gpt["model"], "gpt-6.2-sol");
        assert_eq!(gpt["messages"][0]["role"], "developer");
        assert_eq!(gpt["response_format"]["type"], "json_schema");
        assert_eq!(gpt["response_format"]["json_schema"]["strict"], true);
        assert_eq!(gpt["reasoning_effort"], "low");
        assert_eq!(gpt["max_completion_tokens"], 16000);
        assert!(gpt["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("nginx plante"));

        let kimi = body(
            &model(AiProvider::Kimi, "kimi-k3.1-pro"),
            &default_prompt(),
            &request("x"),
        );
        assert_eq!(kimi["messages"][0]["role"], "system");
        assert_eq!(kimi["response_format"]["type"], "json_schema");
        assert_eq!(kimi["reasoning_effort"], "low");

        // DeepSeek n'a pas de schéma imposé : les consignes montrent le JSON attendu.
        let deepseek = body(
            &model(AiProvider::Deepseek, "deepseek-flash"),
            &default_prompt(),
            &request("x"),
        );
        assert_eq!(
            deepseek["response_format"],
            json!({ "type": "json_object" })
        );
        assert_eq!(deepseek["max_tokens"], 16000);
        let system = deepseek["messages"][0]["content"].as_str().unwrap();
        assert!(system.contains("objet JSON") && system.contains("\"update\": true"));

        // Chaque modèle de Mistral a ses niveaux de réflexion.
        let effort_of = |id| {
            body(&model(AiProvider::Mistral, id), "", &request("x"))["reasoning_effort"].clone()
        };
        assert_eq!(effort_of("mistral-large-4-0"), "low");
        assert_eq!(effort_of("mistral-small-2603"), "none");
        assert_eq!(effort_of("mistral-5-flash"), Value::Null);
    }

    #[test]
    fn images_and_pdfs_are_sent_as_parts() {
        let gpt = body(
            &model(AiProvider::Openai, "gpt-6.2-sol"),
            &default_prompt(),
            &request_with_files(),
        );
        let parts = gpt["messages"][1]["content"].as_array().unwrap();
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

        let mistral = body(
            &model(AiProvider::Mistral, "mistral-large-4-0"),
            &default_prompt(),
            &request_with_files(),
        );
        let parts = mistral["messages"][1]["content"].as_array().unwrap();
        assert_eq!(parts[3]["type"], "document_url");
        assert_eq!(
            parts[3]["document_url"],
            "data:application/pdf;base64,JVBERi0xLjc="
        );
    }

    fn response(model: &str, content: Value, reason: &str) -> String {
        json!({
            "model": model,
            "choices": [{
                "message": { "role": "assistant", "content": content },
                "finish_reason": reason
            }],
            "usage": {
                "prompt_tokens": 2000,
                "completion_tokens": 1000,
                "prompt_tokens_details": { "cached_tokens": 1000 }
            }
        })
        .to_string()
    }

    #[test]
    fn answers_are_read_with_their_cost() {
        let luna = model(AiProvider::Openai, "gpt-6-luna");
        let text = response("gpt-6-luna-2026-05-18", json!(reply_json(true)), "stop");
        let reply = to_reply(
            AiProvider::Openai,
            parse(&text, &luna).unwrap(),
            &AiRequest::default(),
        )
        .unwrap();
        assert_eq!(reply.entry.unwrap().title, "Port 80 occupé");
        assert_eq!(reply.provider, AiProvider::Openai);
        assert!((reply.cost_usd - 0.0007).abs() < 1e-9);

        // Mistral : la réflexion, puis la réponse. Ce qui vient du cache coûte dix fois moins.
        let large = model(AiProvider::Mistral, "mistral-large-4-0");
        let chunks = json!([
            { "type": "thinking", "thinking": [{ "type": "text", "text": "Voyons {" }] },
            { "type": "text", "text": reply_json(true) }
        ]);
        let answer = parse(&response("mistral-large-latest", chunks, "stop"), &large).unwrap();
        assert_eq!(answer.model, "mistral-large-4-0");
        assert_eq!(answer.billed_input_tokens, 1100);
        let reply = to_reply(AiProvider::Mistral, answer, &AiRequest::default()).unwrap();
        assert_eq!(reply.entry.unwrap().title, "Port 80 occupé");
        assert!((reply.cost_usd - (1100.0 * 0.7 + 1000.0 * 2.1) / 1e6).abs() < 1e-9);
    }

    #[test]
    fn refused_cut_and_blank_answers_are_explained() {
        let flash = model(AiProvider::Deepseek, "deepseek-flash");
        let error = |content: Value, reason| {
            parse(&response("deepseek-flash", content, reason), &flash)
                .err()
                .unwrap()
        };
        assert!(error(json!("{}"), "content_filter").contains("refusé"));
        assert!(error(json!("{\"up"), "length").contains("coupée"));
        assert!(error(json!("    "), "stop").contains("n'a pas répondu"));

        let refusal = json!({
            "model": "gpt-6.2-sol",
            "choices": [{ "message": { "content": null, "refusal": "no" }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": 10, "completion_tokens": 1 }
        })
        .to_string();
        let sol = model(AiProvider::Openai, "gpt-6.2-sol");
        assert!(parse(&refusal, &sol)
            .err()
            .unwrap()
            .contains("ChatGPT a refusé"));
    }

    #[test]
    fn deepseek_is_cheaper_outside_peak_hours() {
        // Vendredi 18 décembre 2026, 7 h 30 UTC, puis 12 h UTC.
        assert!(!deepseek_is_off_peak(1_797_579_000));
        assert!(deepseek_is_off_peak(1_797_595_200));
        // Samedi 19 décembre, 7 h 30 UTC.
        assert!(deepseek_is_off_peak(1_797_579_000 + 86_400));
        // Lundi 21 décembre, 1 h UTC, puis 4 h UTC.
        assert!(!deepseek_is_off_peak(1_797_814_800));
        assert!(deepseek_is_off_peak(1_797_825_600));
    }
}
