//! Assistant IA de l'éditeur : une petite conversation avec l'IA choisie (Claude, ChatGPT,
//! Gemini, Mistral, DeepSeek, Kimi, ou un modèle local avec Ollama) qui rédige, modifie ou
//! commente la fiche ouverte.
//!
//! Les clés d'API sont rangées dans le trousseau du système (Trousseau d'accès sur Mac,
//! Gestionnaire d'identification sous Windows, Secret Service sous Linux). Elles ne passent
//! jamais par l'interface et ne sont jamais écrites dans la base de fiches.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbb_types::{
    lang, normalize_tags, readable_size, t, tf, AiAttachment, AiEntry, AiModel, AiProvider,
    AiReply, AiRequest, AiRole, AiSettings, AttachmentKind, EntryInput, EntryKind, Kinds,
    KnownEntry, OllamaModel, ProviderSettings, MAX_ATTACHMENTS, MAX_ATTACHMENTS_BYTES, OLLAMA_URL,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tokio::task::AbortHandle;

use crate::state::AppState;
use crate::{kinds, secrets};

/// Un texte que seule l'IA lit. Ses consignes existent en français et en anglais ; dans une autre
/// langue, elle reçoit les anglaises, qui nomment cette langue, et un rappel (voir [`spoken`]).
macro_rules! prompt {
    ($fr:literal, $en:literal $(,)?) => {
        if dbb_types::lang() == dbb_types::Lang::Fr {
            $fr
        } else {
            $en
        }
    };
}

/// Comme [`prompt!`], avec des valeurs dans le texte.
macro_rules! promptf {
    ($fr:literal, $en:literal $(, $name:ident = $value:expr)* $(,)?) => {
        if dbb_types::lang() == dbb_types::Lang::Fr {
            format!($fr $(, $name = $value)*)
        } else {
            format!($en $(, $name = $value)*)
        }
    };
}

mod compatible;
mod gemini;
mod ollama;
mod spoken;

const PROVIDER_SETTING: &str = "ai_provider";
const OLLAMA_URL_SETTING: &str = "ollama_url";
/// Au-delà, le texte est sans doute collé par erreur (et coûterait cher).
const MAX_MESSAGE_CHARS: usize = 60_000;
/// Contexte gardé de la conversation : les derniers messages seulement, et abrégés. La
/// fiche à jour est envoyée à chaque fois, elle contient déjà l'essentiel des échanges.
const HISTORY_MESSAGES: usize = 10;
const HISTORY_MESSAGE_CHARS: usize = 1_500;
/// Ce qui est relu du cache d'une API coûte au moins dix fois moins cher.
const CACHE_DISCOUNT: u64 = 10;

/// Début des consignes données à l'IA, dans la langue de l'app. Les types de fiche y sont décrits
/// ensuite, avec les noms et les modèles choisis dans les réglages (voir [`system_prompt`]).
fn prompt_intro() -> &'static str {
    prompt!(
        "Tu es l'assistant de DBB, une base personnelle de fiches techniques : notes de cours, solutions à des problèmes, commandes.",
        "You are the assistant of DBB, a personal base of technical notes: course notes, fixes for problems, commands.",
    )
}
/// Le même début quand des types ont été renommés : ce ne sont plus forcément des fiches
/// techniques.
fn prompt_intro_renamed() -> &'static str {
    prompt!(
        "Tu es l'assistant de DBB, une base personnelle de fiches.",
        "You are the assistant of DBB, a personal base of notes.",
    )
}
fn prompt_role() -> &'static str {
    prompt!(
        r###" Dans l'éditeur d'une fiche, tu discutes avec la personne qui l'écrit et tu l'aides à la rédiger. Elle relit tout avant d'enregistrer.

Son message peut contenir des notes brutes à intégrer (message d'erreur, sortie de terminal, échange, notes de cours), une consigne (« ajoute la cause », « plus court », « fais-en une note de cours »), une question, ou un mélange.

Ta réponse :
- "update" : true si tu modifies la fiche ; false si tu réponds seulement (question, explication, ou demande de précision quand la consigne est ambiguë : mieux vaut une question courte qu'une modification hasardeuse).
- "reply" : une ou deux phrases, sans Markdown ni formule de politesse : ce que tu as changé, ou ta réponse.
- Si "update" vaut true : la fiche complète et à jour dans "kind", "title", "tags" et "body". Si "update" vaut false : le type actuel dans "kind", et "title", "tags", "body" vides."###,
        r###" In a note's editor, you talk with the person writing it and help them write it. They read everything over before saving.

Their message may contain raw notes to work in (error message, terminal output, conversation, course notes), an instruction (“add the cause”, “shorter”, “make it a course note”), a question, or a mix.

Your reply:
- "update": true if you change the note; false if you only answer (question, explanation, or a request for details when the instruction is ambiguous: a short question is better than a risky change).
- "reply": one or two sentences, with no Markdown and no pleasantries: what you changed, or your answer.
- If "update" is true: the complete, up-to-date note in "kind", "title", "tags" and "body". If "update" is false: the current type in "kind", and empty "title", "tags" and "body"."###,
    )
}
/// L'IA répond dans la langue où on lui écrit. Un message d'erreur collé seul n'en dit rien :
/// c'est alors celle de l'app, sinon une erreur en anglais donnerait toujours une fiche en
/// anglais. Voir aussi [`spoken`].
fn prompt_rules() -> &'static str {
    prompt!(
        r###"Règles :
- Titre court et précis (moins de 80 caractères), avec les mots qu'on taperait pour retrouver la fiche.
- 2 à 5 tags en minuscules, sans « # » (par exemple : docker, nginx, réseau).
- Recopie exactement les commandes, chemins, messages d'erreur et noms fournis. N'invente ni commande ni fait ; s'il manque une information importante, dis-le dans "reply".
- Remplace tout mot de passe, clé d'API, jeton ou autre secret par SECRET_MASQUÉ.
- Dans "body", uniquement la fiche : pas de phrase d'introduction ni de conclusion.
- Quand la fiche existe déjà, garde toutes ses informations et sa structure, et ne change que ce qui est demandé.
- La conversation passée sert de contexte. La fiche actuelle en tient déjà compte, et la personne a pu la retoucher à la main depuis : c'est elle qui fait foi.
- Écris dans la langue où la personne te parle, quelle qu'elle soit : si son message est en anglais, réponds en anglais et écris la nouvelle fiche en anglais. Un message d'erreur, une sortie de terminal ou du code ne comptent pas : sans autre texte, écris en français. Une fiche déjà écrite garde sa langue, mais "reply" ne la suit pas."###,
        r###"Rules:
- Short, precise title (under 80 characters), with the words someone would type to find the note again.
- 2 to 5 lowercase tags, without “#” (for example: docker, nginx, network).
- Copy the commands, paths, error messages and names you are given exactly. Never make up a command or a fact; if important information is missing, say so in "reply".
- Replace any password, API key, token or other secret with HIDDEN_SECRET.
- In "body", only the note: no introductory or closing sentence.
- When the note already exists, keep all its information and its structure, and change only what is asked.
- The past conversation is there for context. The current note already takes it into account, and the person may have edited it by hand since: the note is what counts.
- Write in the language the person speaks to you in, whichever it is: if their message is in Spanish, reply in Spanish and write the new note in Spanish. An error message, terminal output or code does not count: without any other text, write in {language}. A note already written keeps its language, but "reply" does not follow it."###,
    )
}

/// Le format de la réponse, montré dans les consignes aux IA dont l'API ne l'impose pas
/// (DeepSeek) ou à qui un exemple rend service (les modèles locaux).
fn prompt_json() -> &'static str {
    prompt!(
        r###"

Réponds uniquement par un objet JSON, avec toujours ces six champs, comme dans cet exemple :
{"update": true, "reply": "J'ai ajouté la cause.", "kind": "fix", "title": "Port 80 déjà utilisé par nginx", "tags": ["nginx", "linux"], "body": "## Problème\n\nnginx ne démarre pas.\n"}"###,
        r###"

Reply only with a JSON object, always with these six fields, as in this example:
{"update": true, "reply": "I added the cause.", "kind": "fix", "title": "Port 80 already used by nginx", "tags": ["nginx", "linux"], "body": "## Problem\n\nnginx won't start.\n"}"###,
    )
}

/// Ce que l'IA sait d'un type tel qu'à l'origine : à quoi il sert, et comment rédiger son
/// contenu. Les sections sont celles du modèle montré dans l'éditeur, dans la langue de l'app.
fn original_kind_guide(kind: EntryKind) -> (&'static str, String) {
    let mut titles = kind
        .template()
        .lines()
        .filter(|line| line.starts_with("## "));
    let mut title = || titles.next().unwrap_or_default();
    match kind {
        EntryKind::Fix => (
            prompt!(
                "un problème rencontré et sa solution (erreur, panne, bug, configuration).",
                "a problem that came up and its fix (error, outage, bug, configuration)."
            ),
            promptf!(
                r###"sections "{problem}", "{cause}" (si elle est connue) et "{fix}", avec les commandes dans des blocs de code (```bash ou le bon langage)."###,
                r###"sections "{problem}", "{cause}" (if it is known) and "{fix}", with the commands in code blocks (```bash or the right language)."###,
                problem = title(),
                cause = title(),
                fix = title()
            ),
        ),
        EntryKind::Note => (
            prompt!(
                "une note de cours ou de lecture (notions, définitions, explications).",
                "a course or reading note (concepts, definitions, explanations)."
            ),
            promptf!(
                r###"sections "{summary}" et "{points}" (liste), puis des exemples si c'est utile."###,
                r###"sections "{summary}" and "{points}" (list), then examples if useful."###,
                summary = title(),
                points = title()
            ),
        ),
        EntryKind::Snippet => (
            prompt!(
                "une commande ou un extrait de code à retrouver vite.",
                "a command or a piece of code to find again quickly."
            ),
            promptf!(
                r###"commence par le bloc de code, puis une section "{purpose}"."###,
                r###"start with the code block, then a "{purpose}" section."###,
                purpose = title()
            ),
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
        prompt_intro_renamed()
    } else {
        prompt_intro()
    });
    prompt.push_str(prompt_role());

    prompt.push_str(prompt!("\n\nChoisis le type :\n", "\n\nChoose the type:\n"));
    for kind in EntryKind::ALL {
        let id = kind.as_str();
        match &kinds.custom(kind).label {
            Some(label) => prompt.push_str(&promptf!(
                "- \"{id}\" : « {label} » (le nom que la personne a donné à ce type).\n",
                "- \"{id}\": “{label}” (the name the person gave this type).\n"
            )),
            None => prompt.push_str(&promptf!(
                "- \"{id}\" : {purpose}\n",
                "- \"{id}\": {purpose}\n",
                purpose = original_kind_guide(kind).0
            )),
        }
    }

    prompt.push_str(prompt!(
        "\nLe contenu (\"body\") est en Markdown :\n",
        "\nThe content (\"body\") is in Markdown:\n"
    ));
    let mut templates = String::new();
    for kind in EntryKind::ALL {
        let id = kind.as_str();
        match kinds.custom(kind).template.as_deref().map(str::trim_end) {
            None => prompt.push_str(&promptf!(
"- \"{id}\" : {guide}\n",
"- \"{id}\": {guide}\n",
guide = original_kind_guide(kind).1
)),
            Some("") => prompt.push_str(&promptf!(
"- \"{id}\" : pas de modèle ; organise le contenu au mieux, avec des sections \"## \" si c'est utile.\n",
"- \"{id}\": no template; organize the content as best you can, with \"## \" sections if useful.\n"
)),
            Some(template) => {
                prompt.push_str(&promptf!(
"- \"{id}\" : suis son modèle, entre les balises <modele type=\"{id}\"> ci-dessous : les mêmes sections, dans le même ordre, remplies avec le contenu. Laisse de côté une section qui n'aurait rien à dire.\n",
"- \"{id}\": follow its template, between the <template type=\"{id}\"> tags below: the same sections, in the same order, filled with the content. Leave out a section that would have nothing to say.\n"
));
                templates.push_str(&promptf!(
"\n<modele type=\"{id}\">\n{template}\n</modele>\n",
"\n<template type=\"{id}\">\n{template}\n</template>\n"
));
            }
        }
    }
    prompt.push_str(&templates);
    prompt.push('\n');
    prompt.push_str(&prompt_rules().replace("{language}", lang().english_name()));
    prompt
}

// ---------------------------------------------------------------------------------------
// Réglages et clés
// ---------------------------------------------------------------------------------------

/// Le nom de la clé d'un fournisseur parmi les secrets de DBB.
fn secret_name(provider: AiProvider) -> Result<&'static str, String> {
    Ok(match provider {
        AiProvider::Claude => secrets::CLAUDE_KEY,
        AiProvider::Openai => secrets::OPENAI_KEY,
        AiProvider::Gemini => secrets::GEMINI_KEY,
        AiProvider::Mistral => secrets::MISTRAL_KEY,
        AiProvider::Deepseek => secrets::DEEPSEEK_KEY,
        AiProvider::Kimi => secrets::KIMI_KEY,
        AiProvider::Ollama => {
            return Err(t!(
                "Ollama n'a pas besoin de clé d'API.",
                "Ollama doesn't need an API key."
            )
            .into())
        }
    })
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
        let saved = read(&model_setting(provider)).unwrap_or_default();
        ProviderSettings {
            has_key: key_hint.is_some(),
            key_hint,
            // Ollama : le nom tel quel, ou rien tant qu'on n'a pas choisi de modèle.
            model: AiModel::find(provider, &saved).map_or(saved, |model| model.id.to_string()),
        }
    };
    AiSettings {
        provider: read(PROVIDER_SETTING)
            .and_then(|value| AiProvider::parse(&value))
            .unwrap_or_default(),
        providers: AiProvider::ALL.map(provider_settings),
        ollama_url: read(OLLAMA_URL_SETTING).unwrap_or_else(|| OLLAMA_URL.to_string()),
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
    let name = secret_name(provider)?;
    let key = key.trim();
    let prefix = provider.key_prefix();
    let looks_valid =
        key.starts_with(prefix) && key.len() >= 20 && !key.chars().any(char::is_whitespace);
    if !looks_valid {
        let advice = if prefix.is_empty() {
            tf!(
                "copie-la en entier depuis {site}",
                "copy all of it from {site}",
                site = provider.keys_site()
            )
        } else {
            tf!(
                "elle doit commencer par « {prefix} »",
                "it must start with “{prefix}”",
                prefix
            )
        };
        return Err(tf!(
            "Cette clé ne ressemble pas à une clé d'API {provider} : {advice}.",
            "This doesn't look like a {provider} API key: {advice}.",
            provider = provider.company(),
            advice
        ));
    }
    secrets::set(name, key)?;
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
    secrets::remove(secret_name(provider)?)?;
    state
        .store()?
        .set_setting(&key_hint_setting(provider), "")
        .map_err(|err| err.to_string())
}

pub fn set_model(state: &AppState, provider: AiProvider, model: &str) -> Result<(), String> {
    if provider.uses_key() && !AiModel::of(provider).any(|known| known.id == model) {
        return Err(tf!(
            "Modèle inconnu : {model}",
            "Unknown model: {model}",
            model
        ));
    }
    state
        .store()?
        .set_setting(&model_setting(provider), model)
        .map_err(|err| err.to_string())
}

/// Change l'adresse du serveur Ollama. Vide : celle d'Ollama sur cet ordinateur.
pub fn set_ollama_url(state: &AppState, url: &str) -> Result<(), String> {
    let url = ollama::clean_url(url)?;
    state
        .store()?
        .set_setting(OLLAMA_URL_SETTING, &url)
        .map_err(|err| err.to_string())
}

/// Les modèles installés dans Ollama.
pub async fn ollama_models(state: &AppState) -> Result<Vec<OllamaModel>, String> {
    let url = settings(state).ollama_url;
    ollama::models(&url).await
}

fn api_key(provider: AiProvider) -> Result<String, String> {
    secrets::get(secret_name(provider)?)?.ok_or_else(|| {
        tf!(
            "Ajoute d'abord ta clé d'API {provider} dans les Réglages.",
            "First add your {provider} API key in Settings.",
            provider = provider.label()
        )
    })
}

// ---------------------------------------------------------------------------------------
// Rédaction
// ---------------------------------------------------------------------------------------

/// Les demandes en cours, une au plus par fenêtre : de quoi les arrêter.
#[derive(Default)]
pub struct Running(Mutex<HashMap<String, AbortHandle>>);

impl Running {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, AbortHandle>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Envoie le nouveau message d'une fenêtre à l'IA. `None` si on l'a arrêtée avant sa réponse.
pub async fn ask(
    app: &AppHandle,
    window: &str,
    request: AiRequest,
) -> Result<Option<AiReply>, String> {
    let handle = app.clone();
    let task =
        tauri::async_runtime::spawn(
            async move { chat(&handle.state::<AppState>(), request).await },
        );
    let running = app.state::<Running>();
    let abort = task.inner().abort_handle();
    running.lock().insert(window.to_string(), abort.clone());
    let reply = task.await;
    running.lock().retain(|_, other| other.id() != abort.id());
    match reply {
        Ok(reply) => reply.map(Some),
        Err(tauri::Error::JoinError(err)) if err.is_cancelled() => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

/// Arrête l'IA qui répond à cette fenêtre : la connexion se ferme, et un modèle local cesse
/// d'écrire.
pub fn stop(app: &AppHandle, window: &str) {
    if let Some(running) = app.state::<Running>().lock().remove(window) {
        running.abort();
    }
}

/// Envoie le nouveau message à l'IA choisie dans les réglages, avec un peu de contexte.
async fn chat(state: &AppState, request: AiRequest) -> Result<AiReply, String> {
    validate(&request)?;

    let settings = settings(state);
    let provider = settings.provider;
    let model = &settings.get(provider).model;
    let system = system_prompt(&kinds::load(state));
    let answer = match AiModel::find(provider, model) {
        Some(model) => ask_online(&api_key(provider)?, &model, &system, &request).await?,
        None => ollama::chat(&settings.ollama_url, model, &system, &request).await?,
    };
    let mut reply = to_reply(provider, answer, &request)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    if provider == AiProvider::Deepseek && compatible::deepseek_is_off_peak(now) {
        reply.cost_usd /= 2.0;
    }
    Ok(reply)
}

/// Envoie la demande à l'API d'un fournisseur, sur internet.
async fn ask_online(
    key: &str,
    model: &AiModel,
    system: &str,
    request: &AiRequest,
) -> Result<Answer, String> {
    let provider = model.provider;
    check_files(request, model.name, model.images, model.pdfs)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|err| err.to_string())?;
    let http = match provider {
        AiProvider::Claude => anthropic::request(&client, key, model.id, system, request),
        AiProvider::Gemini => gemini::request(&client, key, model, system, request),
        _ => compatible::request(&client, key, model, system, request),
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
            _ => api_error(provider, status, &text),
        });
    }
    match provider {
        AiProvider::Claude => anthropic::parse(&text),
        AiProvider::Gemini => gemini::parse(&text, model),
        _ => compatible::parse(&text, model),
    }
}

/// Refuse, avant l'envoi, un fichier de la conversation que le modèle ne sait pas lire :
/// mieux vaut le dire que de répondre à côté.
fn check_files(request: &AiRequest, model: &str, images: bool, pdfs: bool) -> Result<(), String> {
    for (_, file) in attachments(request) {
        let unreadable = match file.kind() {
            Some(AttachmentKind::Image) if !images => t!("les images", "images"),
            Some(AttachmentKind::Pdf) if !pdfs => t!("les PDF", "PDFs"),
            _ => continue,
        };
        return Err(tf!(
            "{model} ne lit pas {unreadable} (« {name} »). Choisis un autre modèle dans les Réglages, ou commence une nouvelle conversation sans ce fichier.",
            "{model} can't read {unreadable} (“{name}”). Choose another model in Settings, or start a new conversation without this file.",
            model,
            unreadable,
            name = file.name
        ));
    }
    Ok(())
}

/// Le dernier message doit être une demande (du texte, des fichiers joints ou les deux), ni
/// démesurée ; les fichiers joints de la conversation restent dans les limites.
fn validate(request: &AiRequest) -> Result<(), String> {
    let Some(last) = request.messages.last().filter(|message| {
        message.role == AiRole::User
            && (!message.text.trim().is_empty() || !message.attachments.is_empty())
    }) else {
        return Err(t!(
            "Écris d'abord ce que l'IA doit faire, ou colle tes notes.",
            "First write what the AI should do, or paste your notes."
        )
        .into());
    };
    let length = last.text.chars().count();
    if length > MAX_MESSAGE_CHARS {
        return Err(tf!(
            "Le message est trop long ({length} caractères) : garde l'essentiel, {limit} caractères au plus.",
            "The message is too long ({length} characters): keep the essentials, {limit} characters at most.",
            length,
            limit = MAX_MESSAGE_CHARS
        ));
    }

    let files = attachments(request);
    if files.len() > MAX_ATTACHMENTS {
        return Err(tf!(
            "{count} fichiers joints au plus par conversation : commence une nouvelle conversation.",
            "{count} attached files at most per conversation: start a new conversation.",
            count = MAX_ATTACHMENTS
        ));
    }
    let total: u64 = files.iter().map(|(_, file)| file.size).sum();
    if total > MAX_ATTACHMENTS_BYTES {
        return Err(tf!(
            "Les fichiers joints dépassent {limit} en tout : commence une nouvelle conversation.",
            "The attached files exceed {limit} in total: start a new conversation.",
            limit = readable_size(MAX_ATTACHMENTS_BYTES)
        ));
    }
    for (_, file) in files {
        let Some(kind) = file.kind() else {
            return Err(tf!(
                "« {name} » : l'IA ne sait pas lire ce fichier.",
                "“{name}”: the AI can't read this file.",
                name = file.name
            ));
        };
        // Le contenu doit correspondre à la taille annoncée (base64 : 4 caractères pour 3
        // octets).
        let max_data = match kind {
            AttachmentKind::Text => kind.max_bytes(),
            AttachmentKind::Image | AttachmentKind::Pdf => kind.max_bytes() / 3 * 4 + 8,
        };
        if file.size > kind.max_bytes() || file.data.len() as u64 > max_data {
            return Err(tf!(
                "« {name} » est trop gros : {limit} au plus pour ce genre de fichier.",
                "“{name}” is too big: {limit} at most for this kind of file.",
                name = file.name,
                limit = readable_size(kind.max_bytes())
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
        prompt!("joint au nouveau message", "attached to the new message")
    } else {
        prompt!(
            "joint plus tôt dans la conversation",
            "attached earlier in the conversation"
        )
    };
    promptf!(
        "Fichier « {name} » ({when}) :",
        "File “{name}” ({when}):",
        name = file.name
    )
}

/// Un fichier texte joint, tel que l'IA le lit.
fn attachment_text(label: &str, file: &AiAttachment) -> String {
    format!("{label}\n```\n{}\n```", file.data.trim_end())
}

/// Le format imposé à la réponse. Avec des fiches à comparer, il a un champ de plus : le numéro
/// de celle qui suffit.
fn reply_schema(request: &AiRequest) -> Value {
    let mut schema = json!({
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
    });
    if !request.known.is_empty() {
        schema["properties"]["existing"] = json!({ "type": "integer" });
        if let Some(required) = schema["required"].as_array_mut() {
            required.push(json!("existing"));
        }
    }
    schema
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
        message.push_str(prompt!(
            "Conversation jusqu'ici (messages anciens abrégés) :\n",
            "Conversation so far (older messages shortened):\n"
        ));
        for past in recent {
            let speaker = match past.role {
                AiRole::User => prompt!("Utilisateur", "User"),
                AiRole::Assistant => prompt!("Toi", "You"),
            };
            message.push_str(&promptf!(
                "{speaker} : {text}\n",
                "{speaker}: {text}\n",
                text = abridged(&past.text)
            ));
        }
        message.push('\n');
    }

    let current = request
        .current
        .as_ref()
        .filter(|current| !current.body.trim().is_empty() || !current.title.trim().is_empty());
    match current {
        Some(current) => message.push_str(&describe_current(current)),
        None => message.push_str(prompt!(
            "La fiche est encore vide.\n\n",
            "The note is still empty.\n\n"
        )),
    }

    if !request.known.is_empty() {
        message.push_str(&describe_known(&request.known));
    }

    message.push_str(prompt!(
        "Nouveau message :\n\"\"\"\n",
        "New message:\n\"\"\"\n"
    ));
    if last.is_empty() {
        message.push_str(prompt!(
            "(Pas de texte : seulement les fichiers joints.)",
            "(No text: only the attached files.)"
        ));
    } else {
        message.push_str(last);
    }
    message.push_str("\n\"\"\"");
    if let Some(reminder) = spoken::reminder(last, current) {
        message.push_str("\n\n");
        message.push_str(reminder);
    }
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
    promptf!(
        "Fiche actuelle :\nType : {kind}\nTitre : {title}\nTags : {tags}\nContenu :\n{body}\n\n",
        "Current note:\nType: {kind}\nTitle: {title}\nTags: {tags}\nContent:\n{body}\n\n",
        kind = current.kind.as_str(),
        title = current.title.trim(),
        tags = current.tags.join(", "),
        body = current.body.trim()
    )
}

/// Les fiches proches de la demande, une ligne chacune, et ce que l'IA doit en faire. La
/// consigne est ici plutôt qu'au début : les autres messages n'en paient pas les tokens.
fn describe_known(known: &[KnownEntry]) -> String {
    let mut text = prompt!(
        "Fiches déjà enregistrées, les plus proches de la demande :\n",
        "Notes already saved, the closest to the request:\n"
    )
    .to_string();
    for (index, entry) in known.iter().enumerate() {
        text.push_str(&format!("{}. {}", index + 1, entry.title));
        if !entry.tags.is_empty() {
            text.push_str(&format!(" [{}]", entry.tags.join(", ")));
        }
        if !entry.command.is_empty() {
            text.push_str(&format!(" {}", entry.command));
        }
        text.push('\n');
    }
    text.push_str(
        prompt!(
            r###"Compare d'abord la demande à ces fiches, et ajoute à ta réponse le champ "existing" :
- si l'une d'elles y répond déjà, son numéro : la personne l'ouvrira. "update" vaut alors false, et "reply", "title", "tags" et "body" sont vides ;
- sinon 0, même quand le sujet est voisin : écris alors la fiche demandée.

"###,
            r###"First compare the request with these notes, and add the field "existing" to your reply:
- if one of them already answers it, its number: the person will open it. "update" is then false, and "reply", "title", "tags" and "body" are empty;
- otherwise 0, even when the subject is close: then write the requested note.

"###
        ),
    );
    text
}

/// Ce qu'une API a répondu, avant d'en faire une réponse pour l'éditeur.
struct Answer {
    /// Le JSON demandé (voir [`reply_schema`]).
    json: String,
    model: String,
    input_tokens: u64,
    /// Les jetons d'entrée au prix plein, pour le coût affiché : ceux relus du cache coûtent
    /// beaucoup moins cher.
    billed_input_tokens: u64,
    output_tokens: u64,
}

/// Les champs demandés. Seul `update` est indispensable : sans format imposé, une IA peut en
/// oublier.
#[derive(Deserialize)]
struct ReplyFields {
    update: bool,
    #[serde(default)]
    reply: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    body: String,
    /// Un nombre, que certaines IA écrivent entre guillemets.
    #[serde(default)]
    existing: Value,
}

/// Transforme le JSON renvoyé par l'IA en réponse pour l'éditeur. Ce qu'elle a oublié garde
/// sa valeur dans la fiche actuelle.
fn to_reply(provider: AiProvider, answer: Answer, request: &AiRequest) -> Result<AiReply, String> {
    // Certaines IA entourent leur JSON d'un bloc de code.
    let json = &answer.json;
    let object = json
        .find('{')
        .zip(json.rfind('}'))
        .and_then(|(start, end)| json.get(start..=end))
        .unwrap_or(json);
    let fields: ReplyFields = serde_json::from_str(object).map_err(|_| {
        t!(
            "La réponse de l'IA est illisible : réessaie.",
            "The AI's reply can't be read: try again."
        )
        .to_string()
    })?;
    let cost_usd = AiModel::find(provider, &answer.model).map_or(0.0, |model| {
        model.cost(answer.billed_input_tokens, answer.output_tokens)
    });
    // Un numéro hors de la liste ne désigne rien : la réponse compte comme d'habitude.
    let number = fields.existing.as_u64().or_else(|| {
        let text = fields.existing.as_str()?;
        text.trim().parse().ok()
    });
    let existing = number
        .and_then(|number| usize::try_from(number).ok()?.checked_sub(1))
        .and_then(|index| request.known.get(index).cloned());
    let written = existing.is_none() && fields.update && !fields.body.trim().is_empty();
    let entry = written.then(|| {
        let current = request.current.clone().unwrap_or_default();
        let title = fields.title.trim();
        let tags = normalize_tags(fields.tags);
        AiEntry {
            kind: EntryKind::parse(&fields.kind).unwrap_or(current.kind),
            title: if title.is_empty() {
                current.title
            } else {
                title.to_string()
            },
            tags: if tags.is_empty() { current.tags } else { tags },
            body: fields.body.trim().to_string() + "\n",
        }
    });
    let reply = match (&existing, fields.reply.trim()) {
        // Relu par l'IA si la conversation continue.
        (Some(known), _) => tf!(
            "Tu as déjà cette fiche : « {title} ».",
            "You already have this note: “{title}”.",
            title = known.title
        ),
        (None, "") if entry.is_some() => t!("Fiche mise à jour.", "Note updated.").to_string(),
        (None, "") => t!("Je n'ai rien changé.", "I didn't change anything.").to_string(),
        (None, reply) => reply.to_string(),
    };
    Ok(AiReply {
        reply,
        entry,
        existing,
        provider,
        model: answer.model,
        input_tokens: answer.input_tokens,
        output_tokens: answer.output_tokens,
        cost_usd,
    })
}

fn network_error(provider: AiProvider, err: reqwest::Error) -> String {
    if err.is_timeout() {
        tf!(
            "{provider} met trop de temps à répondre : réessaie, ou raccourcis le texte.",
            "{provider} is taking too long to reply: try again, or shorten the text.",
            provider = provider.label()
        )
    } else {
        tf!(
            "Impossible de joindre l'API {provider} : vérifie ta connexion internet.",
            "Couldn't reach the {provider} API: check your internet connection.",
            provider = provider.label()
        )
    }
}

/// Le message et le code d'une erreur renvoyée par une API. Chacune les range à sa façon :
/// Gemini dans une liste, Mistral à la racine, Ollama dans un simple texte.
fn error_message(body: &str) -> (String, String) {
    let root = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    let root = root.get(0).unwrap_or(&root);
    let error = if root["error"].is_object() {
        &root["error"]
    } else {
        root
    };
    let first = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| error[*name].as_str())
            .unwrap_or_default()
            .to_string()
    };
    (
        first(&["message", "detail", "error"]),
        first(&["code", "type"]),
    )
}

/// Une erreur renvoyée par une API, expliquée. Celles de Claude ont leurs propres messages.
fn api_error(provider: AiProvider, status: u16, body: &str) -> String {
    let name = provider.label();
    let api = match provider {
        AiProvider::Openai => provider.company(),
        _ => name,
    };
    let (message, code) = error_message(body);
    let no_credit = status == 402
        || matches!(
            code.as_str(),
            "insufficient_quota" | "exceeded_current_quota_error"
        );
    // Gemini répond 400, et non 401, à une mauvaise clé.
    let bad_key = status == 401 || message.contains("API key not valid");
    match status {
        _ if no_credit => tf!(
            "Crédit API {api} épuisé, ou pas encore activé : ajoute du crédit sur {site}.",
            "{api} API credit used up, or not turned on yet: add credit on {site}.",
            api,
            site = provider.keys_site()
        ),
        _ if bad_key => tf!(
            "Clé d'API {api} refusée : vérifie-la dans les Réglages.",
            "{api} API key rejected: check it in Settings.",
            api
        ),
        403 => tf!(
            "Cette clé d'API {api} n'a pas accès à ce modèle.",
            "This {api} API key doesn't have access to this model.",
            api
        ),
        404 => tf!(
            "Ce modèle n'est pas disponible avec ta clé d'API {api} : choisis-en un autre dans les Réglages.",
            "This model isn't available with your {api} API key: choose another one in Settings.",
            api
        ),
        429 => t!(
            "Trop de demandes d'un coup, ou limite de ton compte atteinte : réessaie dans un moment.",
            "Too many requests at once, or your account's limit reached: try again in a moment."
        ).into(),
        500 | 502 | 503 | 504 => {
            tf!(
                "{name} est surchargé en ce moment : réessaie dans quelques secondes.",
                "{name} is overloaded right now: try again in a few seconds.",
                name
            )
        }
        _ if message.is_empty() => tf!(
            "Erreur de l'API {api} (code {status}).",
            "{api} API error (code {status}).",
            api,
            status
        ),
        _ => tf!(
            "Erreur de l'API {api} (code {status}) : {message}",
            "{api} API error (code {status}): {message}",
            api,
            status,
            message
        ),
    }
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
                "format": { "type": "json_schema", "schema": reply_schema(request) }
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

    pub(super) fn parse(text: &str) -> Result<Answer, String> {
        let response: Response = serde_json::from_str(text).map_err(|_| {
            t!(
                "Réponse inattendue de l'API Claude.",
                "Unexpected response from the Claude API."
            )
            .to_string()
        })?;
        match response.stop_reason.as_deref() {
            Some("refusal") => {
                return Err(t!(
                "Claude a refusé de traiter ce texte. Retire les passages sensibles ou reformule.",
                "Claude declined to process this text. Remove the sensitive parts or rephrase it."
            )
                .into())
            }
            Some("max_tokens") => {
                return Err(t!(
                    "La réponse de Claude a été coupée : raccourcis le texte et réessaie.",
                    "Claude's reply was cut off: shorten the text and try again."
                )
                .into())
            }
            _ => {}
        }
        // Avec un format imposé, la réponse est un bloc de texte contenant le JSON
        // (d'éventuels blocs de réflexion le précèdent).
        let json = response
            .content
            .iter()
            .find(|block| block["type"] == "text")
            .and_then(|block| block["text"].as_str())
            .ok_or_else(|| t!("Claude n'a pas répondu.", "Claude didn't reply.").to_string())?;
        let usage = &response.usage;
        let written = usage.cache_creation_input_tokens.unwrap_or(0);
        let read = usage.cache_read_input_tokens.unwrap_or(0);
        let input_tokens = usage.input_tokens + written + read;
        // Mise en cache : 1,25 fois le prix ; relecture du cache : un dixième.
        let billed = usage.input_tokens + written + written / 4 + read / 10;
        Ok(Answer {
            json: json.to_string(),
            input_tokens,
            billed_input_tokens: billed,
            output_tokens: usage.output_tokens,
            model: response.model,
        })
    }

    pub(super) fn error(status: u16, body: &str) -> String {
        let (message, _) = error_message(body);
        match status {
            401 => t!(
                "Clé d'API Claude refusée : vérifie-la dans les Réglages.",
                "Claude API key rejected: check it in Settings."
            ).into(),
            403 => t!(
                "Cette clé d'API Claude n'a pas accès à ce modèle.",
                "This Claude API key doesn't have access to this model."
            ).into(),
            429 => t!(
                "Trop de demandes d'un coup, ou limite de dépenses atteinte : réessaie dans un moment.",
                "Too many requests at once, or spending limit reached: try again in a moment."
            ).into(),
            500 | 502 | 503 | 529 => t!(
                "Claude est surchargé en ce moment : réessaie dans quelques secondes.",
                "Claude is overloaded right now: try again in a few seconds."
            ).into(),
            400 if message.to_lowercase().contains("credit balance") => {
                t!(
                    "Crédit API Claude épuisé : ajoute du crédit sur platform.claude.com, ou active les crédits inclus avec un abonnement Max ou Ultra.",
                    "Claude API credit used up: add credit on platform.claude.com, or turn on the credits included with a Max or Ultra subscription."
                ).into()
            }
            _ if message.is_empty() => tf!(
                "Erreur de l'API Claude (code {status}).",
                "Claude API error (code {status}).",
                status
            ),
            _ => tf!(
                "Erreur de l'API Claude (code {status}) : {message}",
                "Claude API error (code {status}): {message}",
                status,
                message
            ),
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
    pub(super) fn request_with_files() -> AiRequest {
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
            ..AiRequest::default()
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
    fn without_files_the_message_stays_plain_text() {
        let body = anthropic::body(
            "claude-opus-5-5",
            &default_prompt(),
            &request("nginx plante"),
        );
        assert!(body["messages"][0]["content"].is_string());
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

    pub(super) fn request(text: &str) -> AiRequest {
        AiRequest {
            messages: vec![user(text)],
            ..AiRequest::default()
        }
    }

    pub(super) fn default_prompt() -> String {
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

    /// Tout ce que l'IA reçoit suit la langue de l'app, jusqu'aux titres des sections.
    #[test]
    fn the_ai_gets_everything_in_english_when_the_app_is_in_english() {
        let french = |text: &str| text.contains(['é', 'è', 'ê', 'à', 'ç', 'û', '«', '»']);
        let mut kinds = Kinds::default();
        kinds.set(EntryKind::Note, "Recipe", "", "## Ingredients\n");
        kinds.set(EntryKind::Snippet, "Extract", "", "");
        dbb_types::with_lang(dbb_types::Lang::En, || {
            let prompt = default_prompt();
            assert!(
                prompt.starts_with("You are the assistant of DBB, a personal base of technical")
            );
            assert!(prompt.contains("- \"note\": sections \"## Summary\" and \"## Key points\""));
            assert!(prompt.contains("without any other text, write in English."));
            let renamed = system_prompt(&kinds);
            assert!(renamed.contains("- \"note\": “Recipe” (the name the person gave this type)."));
            assert!(renamed.contains("\n<template type=\"note\">\n## Ingredients\n</template>\n"));
            assert!(renamed.contains("- \"snippet\": no template"));

            let mut request = request_with_files();
            request.messages[0].text = "here is the error".into();
            request.messages[1].text = "Noted.".into();
            let message = user_message(&request);
            assert!(
                message.starts_with("Conversation so far (older messages shortened):\nUser: here")
            );
            assert!(message.contains("The note is still empty."));
            assert!(message.contains("(No text: only the attached files.)"));
            let label = attachment_label(&request, 2, &request.messages[2].attachments[0]);
            assert_eq!(label, "File “cours.pdf” (attached to the new message):");
            let mut known = request_with_known();
            known.known[0].tags.clear();
            known.known[0].title = "Flush the DNS cache".into();
            known.known[1].title = "DNS course".into();
            let known = user_message(&known);
            assert!(known.contains("Notes already saved, the closest to the request:\n1. Flush"));

            for text in [&prompt, &renamed, &message, &known, prompt_json()] {
                assert!(!french(text), "du français reste : {text}");
            }
            // Les sections demandées à l'IA sont celles du modèle montré dans l'éditeur.
            for kind in EntryKind::ALL {
                for title in kind
                    .template()
                    .lines()
                    .filter(|line| line.starts_with("## "))
                {
                    assert!(original_kind_guide(kind).1.contains(title), "{title}");
                }
            }
        });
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
            known: Vec::new(),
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
            ..AiRequest::default()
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

    pub(super) fn reply_json(update: bool) -> String {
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

    fn read_claude(text: &str) -> Result<AiReply, String> {
        to_reply(
            AiProvider::Claude,
            anthropic::parse(text)?,
            &AiRequest::default(),
        )
    }

    #[test]
    fn claude_response_is_parsed_with_its_cost() {
        let reply = read_claude(&claude_response(reply_json(true))).unwrap();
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
        let reply = read_claude(&claude_response(reply_json(false))).unwrap();
        assert!(reply.entry.is_none());
        assert_eq!(reply.reply, "J'ai ajouté la cause.");
    }

    #[test]
    fn what_a_loose_answer_forgets_is_kept_from_the_entry() {
        let current = EntryInput {
            id: None,
            kind: EntryKind::Snippet,
            title: "Lister les conteneurs".into(),
            body: "docker ps".into(),
            tags: vec!["docker".into()],
        };
        // Un bloc de code autour, et seulement deux champs.
        let answer = |json: &str| Answer {
            json: json.into(),
            model: "gemma4:latest".into(),
            input_tokens: 10,
            billed_input_tokens: 0,
            output_tokens: 5,
        };
        let request = AiRequest {
            current: Some(current),
            ..AiRequest::default()
        };
        let loose = answer("```json\n{\"update\": true, \"body\": \"docker ps -a\"}\n```");
        let reply = to_reply(AiProvider::Ollama, loose, &request).unwrap();
        assert_eq!(reply.reply, "Fiche mise à jour.");
        let entry = reply.entry.unwrap();
        assert_eq!(entry.kind, EntryKind::Snippet);
        assert_eq!(entry.title, "Lister les conteneurs");
        assert_eq!(entry.tags, vec!["docker"]);
        assert_eq!(entry.body, "docker ps -a\n");

        let unreadable = answer("Bien sûr, voici ta fiche.");
        assert!(to_reply(AiProvider::Ollama, unreadable, &request)
            .unwrap_err()
            .contains("illisible"));
    }

    /// Une demande accompagnée de deux fiches existantes.
    fn request_with_known() -> AiRequest {
        let known = |id: &str, title: &str, tags: &[&str], command: &str| KnownEntry {
            id: id.into(),
            kind: EntryKind::Snippet,
            title: title.into(),
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            command: command.into(),
        };
        AiRequest {
            known: vec![
                known(
                    "a",
                    "Vider le cache DNS",
                    &["dns", "réseau"],
                    "ipconfig /flushdns",
                ),
                known("b", "Cours sur le DNS", &[], ""),
            ],
            ..request("purger le dns")
        }
    }

    #[test]
    fn close_entries_are_compared_to_the_request_when_there_are_some() {
        let alone = request("purger le dns");
        assert!(!user_message(&alone).contains("existing"));
        assert!(reply_schema(&alone)["properties"]["existing"].is_null());

        let request = request_with_known();
        let message = user_message(&request);
        assert!(message.contains("1. Vider le cache DNS [dns, réseau] ipconfig /flushdns\n"));
        assert!(message.contains("2. Cours sur le DNS\n"));
        // La demande reste à la fin, à part.
        assert!(message.ends_with("Nouveau message :\n\"\"\"\npurger le dns\n\"\"\""));
        let schema = reply_schema(&request);
        assert_eq!(schema["properties"]["existing"]["type"], "integer");
        assert_eq!(
            schema["required"].as_array().unwrap().last().unwrap(),
            "existing"
        );
    }

    #[test]
    fn an_existing_entry_is_shown_instead_of_written_again() {
        let request = request_with_known();
        let read = |json: Value| {
            let answer = Answer {
                json: json.to_string(),
                model: "qwen".into(),
                input_tokens: 10,
                billed_input_tokens: 0,
                output_tokens: 5,
            };
            to_reply(AiProvider::Ollama, answer, &request).unwrap()
        };
        let found = read(json!({ "update": false, "existing": 1 }));
        assert_eq!(
            found.reply,
            "Tu as déjà cette fiche : « Vider le cache DNS »."
        );
        assert_eq!(found.existing.unwrap().id, "a");
        assert!(found.entry.is_none());
        // Entre guillemets, ou avec une fiche écrite malgré tout : c'est le numéro qui compte.
        let found = read(json!({ "update": true, "body": "```\nx\n```", "existing": "2" }));
        assert_eq!(found.existing.unwrap().id, "b");
        assert!(found.entry.is_none());
        // Aucune ne suffit, un numéro qui n'existe pas, ou rien : la fiche est écrite.
        for existing in [json!(0), json!(3), json!(-1), json!(null), json!("aucune")] {
            let written = read(json!({ "update": true, "body": "x", "existing": existing }));
            assert!(written.existing.is_none(), "{existing}");
            assert_eq!(written.entry.unwrap().body, "x\n");
        }
    }

    #[test]
    fn refusals_and_errors_have_clear_messages() {
        let refusal = json!({
            "model": "claude-opus-5-5", "stop_reason": "refusal", "content": [],
            "usage": { "input_tokens": 10, "output_tokens": 0 }
        })
        .to_string();
        assert!(read_claude(&refusal).unwrap_err().contains("refusé"));
        assert!(anthropic::error(401, "{}").contains("Clé d'API Claude refusée"));
        let credit = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API."}}"#;
        assert!(anthropic::error(400, credit).contains("Crédit API Claude épuisé"));

        // Les réponses des vraies API à une mauvaise clé.
        let gemini = r#"[{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT"}}]"#;
        for (provider, status, body, name) in [
            (AiProvider::Gemini, 400, gemini, "Gemini"),
            (
                AiProvider::Mistral,
                401,
                r#"{"detail":"Invalid API Key"}"#,
                "Mistral",
            ),
            (AiProvider::Openai, 401, "{}", "OpenAI"),
        ] {
            let error = api_error(provider, status, body);
            assert!(
                error.starts_with(&format!("Clé d'API {name} refusée")),
                "{error}"
            );
        }

        let openai = r#"{"error":{"message":"You exceeded your current quota","type":"insufficient_quota","code":"insufficient_quota"}}"#;
        assert!(api_error(AiProvider::Openai, 429, openai).contains("Crédit API OpenAI épuisé"));
        let kimi = r#"{"error":{"message":"Account balance is insufficient","type":"exceeded_current_quota_error"}}"#;
        assert!(api_error(AiProvider::Kimi, 429, kimi).contains("platform.kimi.ai"));
        assert!(api_error(AiProvider::Deepseek, 402, "{}").contains("Crédit API DeepSeek épuisé"));
        let mistral = r#"{"object":"error","message":"Invalid model: x","type":"invalid_model","code":"1500"}"#;
        assert!(api_error(AiProvider::Mistral, 400, mistral).contains("Invalid model: x"));
        assert!(api_error(AiProvider::Openai, 404, "{}").contains("pas disponible"));
        assert_eq!(
            error_message(r#"{"error":"model failed"}"#).0,
            "model failed"
        );
    }
}
