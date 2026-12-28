//! Les modèles installés sur l'ordinateur avec Ollama (<https://ollama.com>) : gratuits, et
//! rien ne part sur internet. Ollama peut aussi tourner sur un autre ordinateur du réseau.

use dbb_types::{OllamaModel, OLLAMA_URL};

use super::*;

/// Le modèle se charge d'abord en mémoire, puis écrit à la vitesse de l'ordinateur.
const CHAT_TIMEOUT: Duration = Duration::from_secs(600);
const INFO_TIMEOUT: Duration = Duration::from_secs(5);

/// Place gardée pour la réponse, en plus de la fiche réécrite.
const REPLY_TOKENS: u64 = 2_048;
/// Ce qu'une image occupe, à la louche.
const IMAGE_TOKENS: u64 = 1_500;

/// L'adresse du serveur, telle que DBB l'utilise. Vide : celle d'Ollama sur cet ordinateur.
pub(super) fn clean_url(text: &str) -> Result<String, String> {
    let typed = text.trim();
    let address = typed.trim_end_matches('/');
    if address.is_empty() {
        return Ok(OLLAMA_URL.to_string());
    }
    let url = if typed.contains("://") {
        address.to_string()
    } else if address.contains(':') {
        format!("http://{address}")
    } else {
        // Juste un nom ou une adresse IP : le port habituel d'Ollama.
        format!("http://{address}:11434")
    };
    let valid = reqwest::Url::parse(&url).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    });
    if valid {
        Ok(url)
    } else {
        Err(tf!(
            "« {typed} » n'est pas une adresse : écris par exemple {example}.",
            "“{typed}” isn't an address: write for example {example}.",
            typed,
            example = OLLAMA_URL
        ))
    }
}

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(INFO_TIMEOUT)
        .timeout(timeout)
        .build()
        .map_err(|err| err.to_string())
}

/// Envoie une demande à Ollama et renvoie sa réponse, ou une erreur lisible.
async fn ask(request: reqwest::RequestBuilder, url: &str) -> Result<String, String> {
    send(request, url).await.map_err(|(_, message)| message)
}

/// Comme [`ask`], avec le code HTTP de l'erreur s'il y en a un.
async fn send(
    request: reqwest::RequestBuilder,
    url: &str,
) -> Result<String, (Option<u16>, String)> {
    let failed = |err: reqwest::Error| {
        let message = if err.is_timeout() && !err.is_connect() {
            t!(
                "Le modèle met trop de temps à répondre : essaie un modèle plus petit, ou raccourcis le texte.",
                "The model is taking too long to reply: try a smaller model, or shorten the text."
            ).to_string()
        } else {
            tf!(
                "Ollama ne répond pas sur {url} : vérifie qu'il est installé et lancé.",
                "Ollama isn't responding at {url}: check that it's installed and running.",
                url
            )
        };
        (None, message)
    };
    let response = request.send().await.map_err(failed)?;
    let status = response.status();
    let text = response.text().await.map_err(failed)?;
    if status.is_success() {
        return Ok(text);
    }
    let (message, _) = error_message(&text);
    let message = match status.as_u16() {
        404 => t!(
            "Ce modèle n'est plus installé dans Ollama : choisis-en un autre dans les Réglages.",
            "This model is no longer installed in Ollama: choose another one in Settings."
        )
        .into(),
        _ if message.is_empty() => tf!(
            "Erreur d'Ollama (code {code}).",
            "Ollama error (code {code}).",
            code = status.as_u16()
        ),
        _ => tf!(
            "Erreur d'Ollama : {message}",
            "Ollama error: {message}",
            message
        ),
    };
    Err((Some(status.as_u16()), message))
}

#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    /// Présent pour un modèle « cloud » : il ne tourne pas ici.
    remote_host: Option<String>,
    #[serde(default)]
    details: TagDetails,
}

#[derive(Deserialize, Default)]
struct TagDetails {
    #[serde(default)]
    parameter_size: String,
}

/// Les modèles installés qui savent discuter. Ceux du cloud d'Ollama sont laissés de côté :
/// la fiche partirait sur internet, et ils n'acceptent pas de format imposé.
pub(super) async fn models(url: &str) -> Result<Vec<OllamaModel>, String> {
    let client = client(INFO_TIMEOUT)?;
    let text = ask(client.get(format!("{url}/api/tags")), url).await?;
    let tags: Tags = serde_json::from_str(&text).map_err(|_| {
        tf!(
            "Ce n'est pas Ollama qui répond sur {url}.",
            "It isn't Ollama that's responding at {url}.",
            url
        )
    })?;
    let mut models = Vec::new();
    for tag in tags.models {
        if tag.remote_host.is_some() {
            continue;
        }
        let about = about(&client, url, &tag.name).await?;
        if about.chats {
            models.push(OllamaModel {
                name: tag.name,
                parameters: tag.details.parameter_size,
                images: about.images,
            });
        }
    }
    Ok(models)
}

/// Ce qu'un modèle sait faire.
#[derive(Debug, PartialEq)]
struct About {
    chats: bool,
    images: bool,
    /// La plus grande conversation qu'il accepte, en tokens.
    max_context: Option<u64>,
}

async fn about(client: &reqwest::Client, url: &str, model: &str) -> Result<About, String> {
    let request = client
        .post(format!("{url}/api/show"))
        .json(&json!({ "model": model }));
    Ok(read_about(&ask(request, url).await?))
}

fn read_about(text: &str) -> About {
    let value: Value = serde_json::from_str(text).unwrap_or_default();
    let can = |name: &str| {
        value["capabilities"]
            .as_array()
            .map(|all| all.iter().any(|capability| capability == name))
    };
    About {
        // Un Ollama trop ancien pour le dire : on suppose que le modèle sait discuter.
        chats: can("completion").unwrap_or(true),
        images: can("vision").unwrap_or(false),
        max_context: value["model_info"].as_object().and_then(|info| {
            info.iter()
                .find(|(key, _)| key.ends_with(".context_length"))
                .and_then(|(_, length)| length.as_u64())
        }),
    }
}

pub(super) async fn chat(
    url: &str,
    model: &str,
    system: &str,
    request: &AiRequest,
) -> Result<Answer, String> {
    if model.is_empty() {
        return Err(t!(
            "Choisis d'abord un modèle Ollama dans les Réglages.",
            "First choose an Ollama model in Settings."
        )
        .into());
    }
    let about = about(&client(INFO_TIMEOUT)?, url, model).await?;
    let name = AiProvider::Ollama.model_name(model);
    check_files(request, &name, about.images, false)?;
    let mut body = body(model, system, request, about.max_context)?;
    let client = client(CHAT_TIMEOUT)?;
    let post = |body: &Value| client.post(format!("{url}/api/chat")).json(body);
    let mut answer = send(post(&body), url).await;
    // Cet Ollama ne sait pas imposer un format : c'est le cas de celui de Homebrew avec un
    // modèle MLX. Les consignes le décrivent aussi, le modèle les suit très bien.
    if let (Err((Some(501), _)), Some(fields)) = (&answer, body.as_object_mut()) {
        fields.remove("format");
        answer = send(post(&body), url).await;
    }
    parse(&answer.map_err(|(_, message)| message)?, model)
}

fn body(
    model: &str,
    system: &str,
    request: &AiRequest,
    max_context: Option<u64>,
) -> Result<Value, String> {
    let system = format!("{system}{}", prompt_json());
    let (content, images) = content(request);
    let (context, reply) = context(
        &system,
        &content,
        images.len() as u64,
        max_context.unwrap_or(u64::MAX),
    )?;
    Ok(json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": content, "images": images }
        ],
        "stream": false,
        // Mettre en forme une fiche ne demande pas de longue réflexion.
        "think": false,
        "format": reply_schema(request),
        "options": { "num_ctx": context, "num_predict": reply, "temperature": 0 }
    }))
}

/// Le texte du message, et les images à part : c'est ainsi qu'Ollama les attend.
fn content(request: &AiRequest) -> (String, Vec<&str>) {
    let mut text = String::new();
    let mut images = Vec::new();
    for (index, file) in attachments(request) {
        let label = attachment_label(request, index, file);
        if file.kind() == Some(AttachmentKind::Image) {
            images.push(file.data.as_str());
            text.push_str(&promptf!(
                "{label} image n° {number}\n\n",
                "{label} image no. {number}\n\n",
                number = images.len()
            ));
        } else {
            text.push_str(&attachment_text(&label, file));
            text.push_str("\n\n");
        }
    }
    text.push_str(&user_message(request));
    (text, images)
}

/// La taille de la conversation à demander, et celle de la réponse, en tokens. Sans cela,
/// Ollama s'arrête à 4 096 tokens sur la plupart des ordinateurs : il couperait la fiche
/// sans prévenir. Quelques tailles fixes, car en changer recharge le modèle.
fn context(system: &str, message: &str, images: u64, max: u64) -> Result<(u64, u64), String> {
    // Environ trois caractères par token en français.
    let tokens = |text: &str| text.chars().count() as u64 / 3;
    let sent = tokens(system) + tokens(message) + images * IMAGE_TOKENS;
    // La réponse reprend toute la fiche, qui est dans le message.
    let needed = sent + tokens(message) + REPLY_TOKENS;
    if needed > max {
        return Err(
            t!(
                "Ce texte est trop long pour ce modèle : raccourcis-le, ou choisis un modèle qui accepte plus de texte.",
                "This text is too long for this model: shorten it, or choose a model that accepts more text."
            )
                .into(),
        );
    }
    let size = [8_192, 16_384, 32_768, 65_536, 131_072]
        .into_iter()
        .find(|size| *size >= needed)
        .unwrap_or(needed)
        .min(max);
    Ok((size, size - sent))
}

#[derive(Deserialize)]
struct Response {
    message: Message,
    done_reason: Option<String>,
    #[serde(default)]
    prompt_eval_count: u64,
    #[serde(default)]
    eval_count: u64,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: String,
}

fn parse(text: &str, model: &str) -> Result<Answer, String> {
    let response: Response = serde_json::from_str(text).map_err(|_| {
        t!(
            "Réponse inattendue d'Ollama.",
            "Unexpected response from Ollama."
        )
        .to_string()
    })?;
    if response.done_reason.as_deref() == Some("length") {
        return Err(t!(
            "La réponse du modèle a été coupée : raccourcis le texte, ou essaie un autre modèle.",
            "The model's reply was cut off: shorten the text, or try another model."
        )
        .into());
    }
    if response.message.content.trim().is_empty() {
        return Err(t!(
            "Le modèle n'a pas répondu : réessaie, ou essaie un autre modèle.",
            "The model didn't reply: try again, or try another model."
        )
        .into());
    }
    Ok(Answer {
        json: response.message.content,
        model: model.to_string(),
        input_tokens: response.prompt_eval_count,
        billed_input_tokens: 0,
        output_tokens: response.eval_count,
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::super::tests::{default_prompt, reply_json, request, request_with_files};
    use super::*;

    #[test]
    fn the_address_is_completed_and_checked() {
        assert_eq!(clean_url("  ").as_deref(), Ok(OLLAMA_URL));
        assert_eq!(
            clean_url("http://127.0.0.1:11434/").as_deref(),
            Ok(OLLAMA_URL)
        );
        assert_eq!(
            clean_url("192.168.1.20/").as_deref(),
            Ok("http://192.168.1.20:11434")
        );
        assert_eq!(clean_url("tour:8080").as_deref(), Ok("http://tour:8080"));
        assert_eq!(
            clean_url("https://ia.exemple.fr").as_deref(),
            Ok("https://ia.exemple.fr")
        );
        for wrong in [
            "file:///etc/passwd",
            "http://",
            "http://moi:secret@tour",
            "deux mots",
        ] {
            assert!(clean_url(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_context_grows_with_the_text_within_the_model_limit() {
        let (size, reply) = context("", "court", 0, 131_072).unwrap();
        assert_eq!(size, 8_192);
        assert!(reply > 8_000);
        let long = "mot ".repeat(6_000); // environ 8 000 tokens, deux fois
        assert_eq!(context("", &long, 0, 131_072).unwrap().0, 32_768);
        // Jamais plus que ce que le modèle accepte, et un refus clair si ça ne tient pas.
        assert_eq!(context("", "court", 0, 4_096).unwrap().0, 4_096);
        assert!(context("", &long, 0, 8_192)
            .unwrap_err()
            .contains("trop long"));
    }

    #[test]
    fn a_local_model_gets_the_schema_and_enough_room() {
        let body = body(
            "gemma4:latest",
            &default_prompt(),
            &request("nginx plante"),
            Some(131_072),
        )
        .unwrap();
        assert_eq!(body["stream"], false);
        assert_eq!(body["think"], false);
        assert_eq!(body["format"]["type"], "object");
        assert_eq!(body["options"]["num_ctx"], 8_192);
        let system = body["messages"][0]["content"].as_str().unwrap();
        assert!(system.contains("objet JSON"));
        assert!(body["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("nginx plante"));
    }

    #[test]
    fn images_are_sent_apart_and_text_files_in_the_message() {
        let request = request_with_files();
        let (text, images) = content(&request);
        assert_eq!(images, vec!["iVBORw0KGgo="]);
        assert!(text.contains("« erreur.png » (joint plus tôt dans la conversation) : image n° 1"));
        assert!(text.contains("« notes.md »") && text.contains("TCP"));
        // Un PDF, ou une image pour un modèle qui ne voit pas, est refusé avant l'envoi.
        let error = check_files(&request, "gemma4", true, false).unwrap_err();
        assert!(error.contains("gemma4 ne lit pas les PDF") && error.contains("cours.pdf"));
        let error = check_files(&request, "mistral", false, false).unwrap_err();
        assert!(error.contains("ne lit pas les images"));
    }

    #[test]
    fn capabilities_come_from_the_model_details() {
        let details = r#"{"capabilities":["completion","thinking","vision"],
            "model_info":{"gemma4.block_count":42,"gemma4.context_length":131072}}"#;
        assert_eq!(
            read_about(details),
            About {
                chats: true,
                images: true,
                max_context: Some(131_072)
            }
        );
        assert!(!read_about(r#"{"capabilities":["embedding"]}"#).chats);
        assert_eq!(
            read_about("{}"),
            About {
                chats: true,
                images: false,
                max_context: None
            }
        );
    }

    /// Un faux serveur Ollama, qui répond comme dans sa documentation.
    fn fake_ollama() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut received = Vec::new();
                let mut buffer = [0; 4096];
                let (head, body) = loop {
                    let read = stream.read(&mut buffer).unwrap();
                    received.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&received).into_owned();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .lines()
                            .find_map(|line| {
                                let line = line.to_ascii_lowercase();
                                line.strip_prefix("content-length: ")?.parse().ok()
                            })
                            .unwrap_or(0);
                        if body.len() >= length {
                            break (head.to_string(), body.to_string());
                        }
                    }
                    if read == 0 {
                        break (text, String::new());
                    }
                };
                let path = head.split_whitespace().nth(1).unwrap_or_default();
                let sent: Value = serde_json::from_str(&body).unwrap_or_default();
                let (status, answer) = match (path, sent["model"].as_str().unwrap_or_default()) {
                    ("/api/tags", _) => (
                        "200 OK",
                        json!({ "models": [
                            { "name": "gemma4:latest", "details": { "parameter_size": "8.0B" } },
                            { "name": "nomic-embed-text:latest", "details": {} },
                            { "name": "gpt-oss:120b-cloud", "remote_host": "https://ollama.com" }
                        ] }),
                    ),
                    ("/api/show", "nomic-embed-text:latest") => {
                        ("200 OK", json!({ "capabilities": ["embedding"] }))
                    }
                    ("/api/show", "gemma4:latest") => (
                        "200 OK",
                        json!({
                            "capabilities": ["completion", "vision"],
                            "model_info": { "gemma4.context_length": 131072 }
                        }),
                    ),
                    ("/api/chat", "gemma4:latest") => (
                        "200 OK",
                        json!({
                            "model": "gemma4:latest",
                            "message": { "role": "assistant", "content": reply_json(true) },
                            "done": true, "done_reason": "stop",
                            "prompt_eval_count": 900, "eval_count": 300
                        }),
                    ),
                    ("/api/show", "qwen3.8:27b") => {
                        ("200 OK", json!({ "capabilities": ["completion"] }))
                    }
                    ("/api/chat", "qwen3.8:27b") if !sent["format"].is_null() => (
                        "501 Not Implemented",
                        json!({ "error": "structured output is unavailable" }),
                    ),
                    ("/api/chat", "qwen3.8:27b") => (
                        "200 OK",
                        json!({
                            "message": { "content": format!("```json\n{}\n```", reply_json(true)) },
                            "done_reason": "stop"
                        }),
                    ),
                    _ => ("404 Not Found", json!({ "error": "model not found" })),
                };
                let answer = answer.to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                );
            }
        });
        url
    }

    #[tokio::test]
    async fn local_models_are_listed_and_answer_for_free() {
        let url = fake_ollama();
        // Ni le modèle d'« embeddings », ni celui du cloud.
        assert_eq!(
            models(&url).await.unwrap(),
            vec![OllamaModel {
                name: "gemma4:latest".into(),
                parameters: "8.0B".into(),
                images: true
            }]
        );

        let answer = chat(&url, "gemma4:latest", "consignes", &request("bonjour"))
            .await
            .unwrap();
        let reply = to_reply(AiProvider::Ollama, answer, &AiRequest::default()).unwrap();
        assert_eq!(reply.entry.unwrap().title, "Port 80 occupé");
        assert_eq!(reply.cost_usd, 0.0);

        let missing = chat(&url, "parti", "", &request("x")).await;
        assert!(missing.err().unwrap().contains("plus installé"));
        let none = chat(&url, "", "", &request("x")).await;
        assert!(none.err().unwrap().contains("Choisis d'abord un modèle"));
    }

    #[tokio::test]
    async fn an_ollama_that_cannot_impose_a_format_still_answers() {
        let url = fake_ollama();
        let answer = chat(&url, "qwen3.8:27b", "consignes", &request("bonjour"))
            .await
            .unwrap();
        let reply = to_reply(AiProvider::Ollama, answer, &AiRequest::default()).unwrap();
        assert_eq!(reply.entry.unwrap().title, "Port 80 occupé");
    }

    #[tokio::test]
    async fn a_stopped_ollama_is_explained() {
        // Un port libre, où personne n'écoute.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let error = models(&format!("http://127.0.0.1:{port}"))
            .await
            .unwrap_err();
        assert!(error.contains("ne répond pas"), "{error}");
    }
}
