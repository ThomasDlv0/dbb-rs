//! Gemini (Google), par son API « Interactions » : celle qui lit aussi les PDF.

use super::*;

const API_URL: &str = "https://generativelanguage.googleapis.com/v1beta/interactions";
const API_REVISION: &str = "2026-05-20";

pub(super) fn body(model: &AiModel, system: &str, request: &AiRequest) -> Value {
    json!({
        "model": model.id,
        // Sans cela, Google garde la demande et la réponse plusieurs semaines.
        "store": false,
        "system_instruction": system,
        "input": input(request),
        "response_format": {
            "type": "text",
            "mime_type": "application/json",
            "schema": reply_schema(request)
        },
        // Mettre en forme une fiche ne demande pas de longue réflexion.
        "generation_config": { "thinking_level": "low", "max_output_tokens": 16000 }
    })
}

/// Le message : les fichiers joints d'abord (Gemini garde en cache le début des demandes qui
/// se répètent), puis la conversation.
fn input(request: &AiRequest) -> Value {
    let files = attachments(request);
    if files.is_empty() {
        return json!(user_message(request));
    }
    let mut parts = Vec::new();
    for (index, file) in files {
        let label = attachment_label(request, index, file);
        let kind = match file.kind() {
            Some(AttachmentKind::Image) => "image",
            Some(AttachmentKind::Pdf) => "document",
            _ => {
                parts.push(json!({ "type": "text", "text": attachment_text(&label, file) }));
                continue;
            }
        };
        parts.push(json!({ "type": "text", "text": label }));
        parts.push(json!({ "type": kind, "data": file.data, "mime_type": file.media_type }));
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
        .post(API_URL)
        .header("x-goog-api-key", key)
        .header("Api-Revision", API_REVISION)
        .json(&body(model, system, request))
}

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    status: String,
    #[serde(default)]
    steps: Vec<Step>,
    #[serde(default)]
    usage: Usage,
}

/// Une étape de la réponse : la réflexion, puis le texte (`model_output`).
#[derive(Deserialize)]
struct Step {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    content: Vec<Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Usage {
    total_input_tokens: u64,
    total_cached_tokens: u64,
    total_output_tokens: u64,
    /// La réflexion, facturée comme le texte produit.
    total_thought_tokens: u64,
}

pub(super) fn parse(text: &str, model: &AiModel) -> Result<Answer, String> {
    let response: Response = serde_json::from_str(text).map_err(|_| {
        t!(
            "Réponse inattendue de l'API Gemini.",
            "Unexpected response from the Gemini API."
        )
        .to_string()
    })?;
    if response.status == "incomplete" {
        return Err(t!(
            "La réponse de Gemini a été coupée : raccourcis le texte et réessaie.",
            "Gemini's reply was cut off: shorten the text and try again."
        )
        .into());
    }
    let json: String = response
        .steps
        .iter()
        .filter(|step| step.kind == "model_output")
        .flat_map(|step| &step.content)
        .filter(|part| part["type"] == "text")
        .filter_map(|part| part["text"].as_str())
        .collect();
    if json.trim().is_empty() {
        return Err(t!(
            "Gemini n'a pas répondu : retire les passages sensibles ou reformule, puis réessaie.",
            "Gemini didn't reply: remove the sensitive parts or rephrase, then try again."
        )
        .into());
    }
    let usage = response.usage;
    let cached = usage.total_cached_tokens.min(usage.total_input_tokens);
    Ok(Answer {
        json,
        model: model.id.to_string(),
        input_tokens: usage.total_input_tokens,
        billed_input_tokens: usage.total_input_tokens - cached + cached / CACHE_DISCOUNT,
        output_tokens: usage.total_output_tokens + usage.total_thought_tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{default_prompt, reply_json, request, request_with_files};
    use super::*;

    fn hydrogen() -> AiModel {
        AiModel::known(AiProvider::Gemini, "gemini-4-hydrogen").unwrap()
    }

    #[test]
    fn gemini_gets_a_schema_and_keeps_nothing() {
        let body = body(&hydrogen(), &default_prompt(), &request("nginx plante"));
        assert_eq!(body["model"], "gemini-4-hydrogen");
        assert_eq!(body["store"], false);
        assert_eq!(body["response_format"]["mime_type"], "application/json");
        assert_eq!(body["response_format"]["schema"]["type"], "object");
        assert_eq!(body["generation_config"]["thinking_level"], "low");
        assert!(body["input"].as_str().unwrap().contains("nginx plante"));
    }

    #[test]
    fn gemini_reads_images_and_pdfs() {
        let body = body(&hydrogen(), &default_prompt(), &request_with_files());
        let parts = body["input"].as_array().unwrap();
        assert_eq!(
            parts[1],
            json!({ "type": "image", "data": "iVBORw0KGgo=", "mime_type": "image/png" })
        );
        assert_eq!(
            parts[3],
            json!({ "type": "document", "data": "JVBERi0xLjc=", "mime_type": "application/pdf" })
        );
        assert!(parts[4]["text"].as_str().unwrap().contains("TCP"));
    }

    #[test]
    fn the_answer_is_read_with_its_cost_thinking_included() {
        let text = json!({
            "model": "gemini-4-hydrogen",
            "status": "completed",
            "steps": [
                { "type": "thought", "signature": "abc" },
                { "type": "model_output", "content": [{ "type": "text", "text": reply_json(true) }] }
            ],
            "usage": {
                "total_input_tokens": 2000, "total_cached_tokens": 0,
                "total_output_tokens": 600, "total_thought_tokens": 400
            }
        })
        .to_string();
        let reply = to_reply(
            AiProvider::Gemini,
            parse(&text, &hydrogen()).unwrap(),
            &AiRequest::default(),
        )
        .unwrap();
        assert_eq!(reply.entry.unwrap().title, "Port 80 occupé");
        assert_eq!(reply.output_tokens, 1000);
        assert!((reply.cost_usd - (2000.0 * 1.5 + 1000.0 * 7.5) / 1e6).abs() < 1e-9);

        let cut = r#"{"status":"incomplete","steps":[]}"#;
        assert!(parse(cut, &hydrogen()).err().unwrap().contains("coupée"));
        let nothing = r#"{"status":"completed","steps":[]}"#;
        assert!(parse(nothing, &hydrogen())
            .err()
            .unwrap()
            .contains("n'a pas répondu"));
    }
}
