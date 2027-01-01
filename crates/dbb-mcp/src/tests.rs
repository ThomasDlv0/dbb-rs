use std::collections::HashSet;

use dbb_types::{EntryInput, EntryKind};

use super::*;

fn store() -> Store {
    let store = Store::open_in_memory().unwrap();
    for (kind, title, body, tag) in [
        (
            EntryKind::Snippet,
            "Vider le cache DNS",
            "```\nipconfig /flushdns\n```\n\nRepartir d'un cache vide.",
            "windows",
        ),
        (
            EntryKind::Fix,
            "Nginx : port 80 déjà utilisé",
            "## Solution\n\n```bash\nsudo lsof -i :80\n```",
            "nginx",
        ),
    ] {
        store
            .save(EntryInput {
                kind,
                title: title.into(),
                body: body.into(),
                tags: vec![tag.into()],
                ..EntryInput::default()
            })
            .unwrap();
    }
    store
}

/// Ce que DBB répond à ces lignes, envoyées l'une après l'autre.
fn talk(store: &Store, lines: &[String]) -> Vec<Value> {
    let mut output = Vec::new();
    Connector::new(store, Kinds::default(), "1.2.3")
        .serve(lines.join("\n").as_bytes(), &mut output)
        .unwrap();
    let output = String::from_utf8(output).unwrap();
    output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn modern(id: i64, method: &str, mut params: Value) -> String {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn legacy(id: i64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// Une conversation qui dure : ce qu'un outil répond, et s'il refuse.
struct Ai<'a>(Connector<'a>);

impl<'a> Ai<'a> {
    fn new(store: &'a Store) -> Self {
        Self(Connector::new(store, Kinds::default(), "1.2.3"))
    }

    fn call(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        self.0.use_tool(name, arguments).expect("outil inconnu")
    }

    /// La valeur d'une ligne `nom: valeur` de la réponse.
    fn field(answer: &str, name: &str) -> String {
        let start = format!("{name}: ");
        let line = answer.lines().find_map(|line| line.strip_prefix(&start));
        line.unwrap_or_else(|| panic!("{name} absent de {answer}"))
            .to_string()
    }

    fn find(&mut self, query: &str) -> String {
        let found = self
            .call("search_notes", json!({"query": query, "limit": 1}))
            .unwrap();
        Self::field(&found, "id")
    }

    fn read(&mut self, id: &str) -> String {
        self.call("read_note", json!({"id": id})).unwrap()
    }
}

#[test]
fn a_current_app_finds_everything_in_each_answer() {
    let answers = talk(
        &store(),
        &[
            modern(1, "server/discover", json!({})),
            modern(2, "tools/list", json!({})),
            modern(
                3,
                "tools/call",
                json!({"name": "search_notes", "arguments": {"query": "dns"}}),
            ),
            modern(4, "resources/list", json!({})),
        ],
    );
    assert_eq!(answers.len(), 4);
    for (answer, id) in answers.iter().zip(1..) {
        assert_eq!(answer["jsonrpc"], "2.0");
        assert_eq!(answer["id"], id);
    }
    for answer in &answers[..3] {
        assert_eq!(answer["result"]["resultType"], "complete");
        let server = &answer["result"]["_meta"]["io.modelcontextprotocol/serverInfo"];
        assert_eq!(server["name"], "dbb");
        assert_eq!(server["version"], "1.2.3");
    }
    let discovered = &answers[0]["result"];
    assert_eq!(discovered["supportedVersions"], json!(["2026-07-28"]));
    assert!(discovered["capabilities"]["tools"].is_object());
    assert!(discovered["ttlMs"].is_u64());
    assert!(discovered["instructions"].is_string());
    assert_eq!(answers[1]["result"]["tools"].as_array().unwrap().len(), 4);
    assert_eq!(answers[2]["result"]["isError"], false);
    let text = answers[2]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Vider le cache DNS"), "{text}");
    assert_eq!(answers[3]["error"]["code"], -32601);
}

#[test]
fn an_older_app_introduces_itself_first() {
    let hello = |version: &str| {
        legacy(
            0,
            "initialize",
            json!({
                "protocolVersion": version,
                "capabilities": {},
                "clientInfo": {"name": "app", "version": "1"},
            }),
        )
    };
    let answers = talk(
        &store(),
        &[
            hello("2025-06-18"),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
            legacy(1, "ping", Value::Null),
            legacy(2, "tools/list", json!({"_meta": {"progressToken": 1}})),
            legacy(
                3,
                "tools/call",
                json!({"name": "search_notes", "arguments": {}}),
            ),
            legacy(4, "prompts/list", json!({})),
        ],
    );
    // L'annonce n'a pas de réponse.
    assert_eq!(answers.len(), 5);
    let welcome = &answers[0]["result"];
    assert_eq!(welcome["protocolVersion"], "2025-06-18");
    assert_eq!(welcome["serverInfo"]["title"], "DBB");
    assert!(welcome["instructions"].is_string());
    assert_eq!(answers[1]["result"], json!({}));
    assert_eq!(answers[2]["result"]["tools"].as_array().unwrap().len(), 4);
    assert!(answers[2]["result"].get("resultType").is_none());
    let text = answers[3]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("2 of 2 notes:"), "{text}");
    assert_eq!(answers[4]["error"]["code"], -32601);

    // Une version inconnue : la plus récente de celles qui se présentent.
    let answers = talk(&store(), &[hello("2031-01-01")]);
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-11-25");
}

#[test]
fn what_cannot_be_answered_gets_the_right_error() {
    let mut unknown_version: Value =
        serde_json::from_str(&modern(1, "tools/list", json!({}))).unwrap();
    unknown_version["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] =
        json!("2030-01-01");
    let mut no_capabilities: Value =
        serde_json::from_str(&modern(2, "tools/list", json!({}))).unwrap();
    no_capabilities["params"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("io.modelcontextprotocol/clientCapabilities");
    let answers = talk(
        &store(),
        &[
            unknown_version.to_string(),
            no_capabilities.to_string(),
            modern(3, "tools/call", json!({"name": "delete_note"})),
            "{pas du json".into(),
            String::new(),
            json!({"jsonrpc": "2.0", "id": 5}).to_string(),
            json!({"jsonrpc": "2.0", "id": null, "method": "ping"}).to_string(),
            // Une réponse à une demande qu'on n'a pas faite, et une annonce.
            json!({"jsonrpc": "2.0", "id": 9, "result": {}}).to_string(),
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled"}).to_string(),
        ],
    );
    let codes: Vec<i64> = answers
        .iter()
        .map(|answer| answer["error"]["code"].as_i64().unwrap())
        .collect();
    assert_eq!(codes, [-32022, -32602, -32602, -32700, -32600, -32600]);
    assert_eq!(
        answers[0]["error"]["data"],
        json!({"supported": ["2026-07-28"], "requested": "2030-01-01"})
    );
    assert_eq!(answers[3]["id"], Value::Null);
}

#[test]
fn several_messages_can_come_at_once() {
    let batch = format!(
        "[{},{},{}]",
        legacy(1, "ping", json!({})),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        legacy(2, "ping", json!({}))
    );
    let silent = format!(
        "[{}]",
        json!({"jsonrpc": "2.0", "method": "notifications/x"})
    );
    let answers = talk(&store(), &[batch, silent]);
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].as_array().unwrap().len(), 2);
}

#[test]
fn tools_are_described_as_the_protocol_wants() {
    let tools = tools::list(&Kinds::default());
    let mut names = HashSet::new();
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        assert!(names.insert(name.to_string()));
        assert!(name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_'));
        assert!(!tool["title"].as_str().unwrap().is_empty());
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        let properties = schema["properties"].as_object().unwrap();
        for required in schema["required"].as_array().unwrap() {
            assert!(
                properties.contains_key(required.as_str().unwrap()),
                "{name}"
            );
        }
    }
    let read_only = |name: &str| {
        let tool = tools.iter().find(|tool| tool["name"] == name).unwrap();
        tool["annotations"]["readOnlyHint"].as_bool().unwrap()
    };
    assert!(read_only("search_notes") && read_only("read_note"));
    assert!(!read_only("create_note") && !read_only("edit_note"));
    // Rien ne supprime une fiche.
    assert!(!names.iter().any(|name| name.contains("delete")));
}

#[test]
fn the_ai_knows_the_types_as_the_user_named_them() {
    let mut kinds = Kinds::default();
    kinds.set(
        EntryKind::Note,
        "Recette",
        "",
        "## Ingrédients\n\n## Étapes\n",
    );
    let tools = tools::list(&kinds);
    let create = tools[2]["description"].as_str().unwrap();
    assert!(create.contains("<type name=\"note\" label=\"Recette\">\n## Ingrédients"));
    assert!(create.contains("## Solution"));

    let store = store();
    let mut connector = Connector::new(&store, kinds, "1");
    let created = connector
        .use_tool(
            "create_note",
            json!({"title": "Crêpes", "type": "note", "body": "Farine"}),
        )
        .unwrap()
        .unwrap();
    let id = Ai::field(&created, "id");
    let read = connector.use_tool("read_note", json!({"id": id})).unwrap();
    assert!(read.unwrap().contains("type: note (Recette)"));
}

#[test]
fn notes_are_found_then_read() {
    let store = store();
    let mut ai = Ai::new(&store);
    // Avec une faute de frappe.
    let found = ai.call("search_notes", json!({"query": "ngnix"})).unwrap();
    assert!(found.contains("Nginx : port 80 déjà utilisé"), "{found}");
    assert!(found.contains("close match"), "{found}");
    // Sans les marques qui servent à surligner.
    let found = ai.call("search_notes", json!({"query": "cache"})).unwrap();
    assert!(!found.contains(['\u{2}', '\u{3}']));
    assert!(found.contains("type: snippet (Commande) | tags: windows | updated: 20"));

    let id = Ai::field(&found, "id");
    let note = ai.read(&id);
    assert!(note.ends_with("\n\n```\nipconfig /flushdns\n```\n\nRepartir d'un cache vide."));
    assert!(!note.contains("attached files"));
    store
        .add_source("s", &id, "cours.pdf", 2048, &"ab".repeat(32))
        .unwrap();
    assert!(ai.read(&id).contains("cours.pdf (2 Ko)"));

    let none = ai
        .call("search_notes", json!({"query": "kubernetes"}))
        .unwrap();
    assert!(none.starts_with("No note found, among 2."), "{none}");
    assert!(ai.call("read_note", json!({"id": "inconnue"})).is_err());
    // Le nom d'un argument est vérifié : sinon, l'IA croirait avoir été comprise.
    let wrong = ai.call("search_notes", json!({"text": "dns"})).unwrap_err();
    assert!(wrong.contains("unknown field `text`"), "{wrong}");
}

#[test]
fn a_note_is_created_as_dbb_would() {
    let store = store();
    let mut ai = Ai::new(&store);
    let created = ai
        .call(
            "create_note",
            json!({
                "title": " Redémarrer\n nginx ",
                "type": "snippet",
                "body": "```bash\r\nsudo systemctl restart nginx\r\n```",
                "tags": ["#Nginx", "linux"],
            }),
        )
        .unwrap();
    let entry = store.get(&Ai::field(&created, "id")).unwrap().unwrap();
    assert_eq!(entry.title, "Redémarrer nginx");
    assert_eq!(entry.body, "```bash\nsudo systemctl restart nginx\n```");
    assert_eq!(entry.tags, ["nginx", "linux"]);
    assert_eq!(Ai::field(&created, "version"), entry.updated_at.to_string());

    let refused = |ai: &mut Ai, title: &str, kind: &str, body: &str| {
        let note = json!({"title": title, "type": kind, "body": body});
        ai.call("create_note", note).unwrap_err()
    };
    assert_eq!(
        refused(&mut ai, " ", "fix", ""),
        "Donne un titre à la fiche."
    );
    assert!(refused(&mut ai, "A", "recipe", "").contains("`fix`, `note`, `snippet`"));
    assert!(refused(&mut ai, &"a".repeat(501), "fix", "").contains("title is too long"));
    assert!(refused(&mut ai, "A", "fix", &"a".repeat(1_000_001)).contains("body is too long"));
    assert_eq!(store.count().unwrap(), 3);
}

#[test]
fn an_edit_changes_only_what_it_says() {
    let store = store();
    let mut ai = Ai::new(&store);
    let id = ai.find("nginx");
    let mut version = Ai::field(&ai.read(&id), "version");
    let mut edit = |ai: &mut Ai, mut change: Value| {
        change["id"] = json!(id);
        change["version"] = json!(version);
        let done = ai.call("edit_note", change);
        if let Ok(done) = &done {
            version = Ai::field(done, "version");
        }
        done
    };
    let body = || store.get(&id).unwrap().unwrap().body;

    edit(&mut ai, json!({"old_text": ":80", "new_text": ":8080"})).unwrap();
    assert_eq!(body(), "## Solution\n\n```bash\nsudo lsof -i :8080\n```");
    edit(&mut ai, json!({"append": "## Cause\n\nApache."})).unwrap();
    assert_eq!(
        body(),
        "## Solution\n\n```bash\nsudo lsof -i :8080\n```\n\n## Cause\n\nApache."
    );
    edit(
        &mut ai,
        json!({"title": "Nginx : port pris", "tags": ["web"]}),
    )
    .unwrap();
    let entry = store.get(&id).unwrap().unwrap();
    assert_eq!(
        (entry.title.as_str(), entry.kind),
        ("Nginx : port pris", EntryKind::Fix)
    );
    assert_eq!(entry.tags, ["web"]);
    assert!(entry.body.ends_with("Apache."));
    edit(&mut ai, json!({"body": "Tout neuf", "type": "note"})).unwrap();
    assert_eq!(body(), "Tout neuf");

    for (change, why) in [
        (json!({}), "changes nothing"),
        (json!({"tags": ["#Web"]}), "changes nothing"),
        (
            json!({"old_text": "absent", "new_text": ""}),
            "isn't in the note",
        ),
        (json!({"old_text": "u", "new_text": ""}), "2 times"),
        (json!({"old_text": "Tout"}), "one way only"),
        (json!({"old_text": "", "new_text": "a"}), "one way only"),
        (json!({"body": "a", "append": "b"}), "one way only"),
    ] {
        let refusal = edit(&mut ai, change).unwrap_err();
        assert!(refusal.contains(why), "{refusal}");
    }
    assert_eq!(body(), "Tout neuf");
}

/// L'IA ne remplace que ce qu'elle a lu, et ce que la personne avait écrit se retrouve.
#[test]
fn what_the_user_wrote_is_never_lost() {
    let store = store();
    let mut ai = Ai::new(&store);
    let id = ai.find("dns");
    let read = ai.read(&id);
    let trash = || -> Vec<String> {
        let trash = store.trash().unwrap();
        trash.into_iter().map(|entry| entry.title).collect()
    };
    let save = |body: &str| {
        let entry = store.get(&id).unwrap().unwrap();
        store
            .save(EntryInput {
                id: Some(entry.id),
                kind: entry.kind,
                title: entry.title,
                body: body.into(),
                tags: entry.tags,
            })
            .unwrap()
            .updated_at
    };
    let change = |version: &str, body: &str| json!({"id": id, "version": version, "body": body});

    // Modifiée dans DBB entre la lecture et l'écriture.
    let mine = save("À moi");
    let refusal = ai
        .call("edit_note", change(&Ai::field(&read, "version"), "À l'IA"))
        .unwrap_err();
    assert!(refusal.contains(&mine.to_string()), "{refusal}");
    assert_eq!(store.get(&id).unwrap().unwrap().body, "À moi");
    assert!(trash().is_empty());

    // Relue, puis modifiée deux fois : une seule copie, celle de la personne.
    let done = ai
        .call("edit_note", change(&mine.to_string(), "À l'IA"))
        .unwrap();
    assert!(done.contains("trash for 30 days"), "{done}");
    let again = change(&Ai::field(&done, "version"), "Encore à l'IA");
    let done = ai.call("edit_note", again).unwrap();
    assert!(!done.contains("trash"), "{done}");
    assert_eq!(trash(), ["Vider le cache DNS (version d'avant)"]);

    // Retouchée par la personne ensuite : cette version-là est gardée aussi.
    let mine = save("Encore à moi");
    ai.call(
        "edit_note",
        json!({"id": id, "version": mine, "append": "Fin"}),
    )
    .unwrap();
    assert_eq!(trash().len(), 2);
    let kept = store.restore(&store.trash().unwrap()[0].id).unwrap();
    assert_eq!(kept.body, "Encore à moi");
    assert_eq!(store.get(&id).unwrap().unwrap().body, "Encore à moi\n\nFin");

    // Une fiche que l'IA a créée elle-même n'a pas de version d'avant.
    let created = ai
        .call(
            "create_note",
            json!({"title": "Neuve", "type": "note", "body": "a"}),
        )
        .unwrap();
    let (id, version) = (Ai::field(&created, "id"), Ai::field(&created, "version"));
    let change = json!({"id": id, "version": version, "body": "b"});
    ai.call("edit_note", change).unwrap();
    assert_eq!(trash().len(), 1);

    // Supprimée : elle ne revient pas en douce.
    store.delete(&id).unwrap();
    assert!(ai
        .call("edit_note", json!({"id": id, "version": "1", "body": "c"}))
        .is_err());
    assert!(store.get(&id).unwrap().is_none());
}
