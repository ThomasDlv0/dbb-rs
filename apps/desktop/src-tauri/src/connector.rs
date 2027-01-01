//! Le connecteur : Claude, ChatGPT et les autres apps d'IA de cet ordinateur cherchent, lisent et
//! écrivent les fiches.
//!
//! L'app de l'IA lance elle-même `dbb --mcp`, qui lui répond sans rien afficher (voir la bibliothèque
//! `dbb-mcp`). Ici, on lui dit où est DBB, avec le moyen que chaque app prévoit pour ça : c'est
//! toujours elle qui demande l'accord de la personne.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use dbb_types::{t, tf, AiApp};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use toml_edit::{Array, DocumentMut, Item, Table};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::state::AppState;
use crate::{kinds, language};

/// `dbb --mcp` : DBB répond à l'IA qui l'a lancé, au lieu de s'ouvrir.
pub const ARG: &str = "--mcp";

const SITE: &str = "https://thomasdlv0.github.io/dbb-rs/";
const AUTHOR: &str = "https://github.com/ThomasDlv0";
const ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");

/// Répond à l'IA jusqu'à ce qu'elle ferme la conversation. Rien d'autre ne doit s'écrire sur la
/// sortie standard.
pub fn run(identifier: &str) -> Result<(), String> {
    // Le même dossier que celui de l'app (voir `main`).
    let folder = dirs::data_dir()
        .ok_or("dossier des données introuvable")?
        .join(identifier);
    let database = folder.join("dbb.sqlite3");
    if !database.is_file() {
        return Err(format!(
            "{}\n{}",
            t!("Ouvre DBB une première fois.", "Open DBB once first."),
            database.display()
        ));
    }
    let store = dbb_store::Store::open(&database).map_err(|err| err.to_string())?;
    let state = AppState::new(store, folder);
    language::start(&state);
    let kinds = kinds::load(&state);
    let store = state.store()?;
    dbb_mcp::Connector::new(&store, kinds, env!("CARGO_PKG_VERSION"))
        .serve(io::stdin().lock(), io::stdout().lock())
        .map_err(|err| err.to_string())
}

/// Les apps qu'on peut brancher : celles qui sont installées.
pub fn apps() -> Vec<AiApp> {
    AiApp::ALL
        .into_iter()
        .filter(|app| scheme(*app).is_none_or(opens))
        .collect()
}

/// Les liens que l'app ouvre : c'est à ça qu'on la reconnaît.
fn scheme(app: AiApp) -> Option<&'static str> {
    match app {
        AiApp::Claude => Some("claude"),
        AiApp::ChatGpt => Some("codex"),
        AiApp::LmStudio => Some("lmstudio"),
        AiApp::VsCode => Some("vscode"),
        AiApp::Other => None,
    }
}

/// Branche DBB sur cette app. Renvoie ce qu'il reste à faire.
pub fn connect(app: &AppHandle, which: AiApp) -> Result<String, String> {
    let program = program()?;
    let confirm = || {
        tf!(
            "Il ne reste qu'à confirmer dans {app}.",
            "All that's left is to confirm in {app}.",
            app = which.label()
        )
    };
    match which {
        AiApp::Claude => {
            let path = extension_path(app)?;
            File::create(&path)
                .and_then(|file| write_extension(file, &program))
                .map_err(|err| err.to_string())?;
            app.opener()
                .open_path(path.to_string_lossy(), None::<&str>)
                .map_err(|err| err.to_string())?;
            Ok(confirm())
        }
        AiApp::ChatGpt => {
            add_to_codex(&codex_config(app)?, &program)?;
            Ok(tf!(
                "C'est ajouté. Ferme {app} et rouvre-le pour qu'il voie tes fiches.",
                "Added. Quit {app} and open it again so it can see your notes.",
                app = which.label()
            ))
        }
        AiApp::LmStudio | AiApp::VsCode => {
            let link = match which {
                AiApp::LmStudio => lm_studio_link(&program),
                _ => vs_code_link(&program),
            };
            app.opener()
                .open_url(link, None::<&str>)
                .map_err(|err| err.to_string())?;
            Ok(confirm())
        }
        AiApp::Other => {
            let config = json!({"mcpServers": {dbb_mcp::NAME: server(&program)}});
            let config = serde_json::to_string_pretty(&config).map_err(|err| err.to_string())?;
            app.clipboard()
                .write_text(config)
                .map_err(|err| err.to_string())?;
            Ok(t!(
                "Copié. Colle-le dans les réglages MCP de ton app.",
                "Copied. Paste it into your app's MCP settings."
            )
            .into())
        }
    }
}

/// Où est DBB, pour que l'app puisse le lancer.
fn program() -> Result<String, String> {
    // Une AppImage se déplie dans un dossier qui change à chaque lancement.
    let path = match std::env::var_os("APPIMAGE") {
        Some(image) if cfg!(target_os = "linux") => PathBuf::from(image),
        _ => std::env::current_exe().map_err(|err| err.to_string())?,
    };
    // Lancée depuis les téléchargements, macOS la fait tourner d'un endroit provisoire.
    if path
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
    {
        return Err(t!(
            "Mets d'abord DBB dans le dossier Applications, puis rouvre-le.",
            "First move DBB to the Applications folder, then open it again."
        )
        .into());
    }
    path.into_os_string()
        .into_string()
        .map_err(|path| path.to_string_lossy().into_owned())
}

/// Comment lancer le connecteur, tel que l'écrivent toutes les apps.
fn server(program: &str) -> Value {
    json!({"command": program, "args": [ARG]})
}

fn lm_studio_link(program: &str) -> String {
    use base64::prelude::{Engine, BASE64_STANDARD};
    let config = BASE64_STANDARD.encode(server(program).to_string());
    format!(
        "lmstudio://add_mcp?name={}&config={}",
        dbb_mcp::NAME,
        utf8_percent_encode(&config, NON_ALPHANUMERIC)
    )
}

fn vs_code_link(program: &str) -> String {
    let mut config = server(program);
    config["name"] = json!(dbb_mcp::NAME);
    format!(
        "vscode:mcp/install?{}",
        utf8_percent_encode(&config.to_string(), NON_ALPHANUMERIC)
    )
}

fn extension_path(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_cache_dir().map_err(|err| err.to_string())?;
    fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
    Ok(folder.join("DBB.mcpb"))
}

/// L'extension que Claude installe : une archive qui dit ce que fait DBB, et où il est.
fn write_extension(file: impl Write + io::Seek, program: &str) -> io::Result<()> {
    let tools: Vec<Value> = dbb_mcp::summary()
        .into_iter()
        .map(|(name, description)| json!({"name": name, "description": description}))
        .collect();
    let manifest = json!({
        "manifest_version": "0.3",
        "name": dbb_mcp::NAME,
        "display_name": "DBB",
        "version": env!("CARGO_PKG_VERSION"),
        "description": t!(
            "Cherche, lit et écrit tes fiches DBB.",
            "Searches, reads and writes your DBB notes."
        ),
        "author": {"name": "ThomasDlv0", "url": AUTHOR},
        "homepage": SITE,
        "license": "MIT",
        "icon": "icon.png",
        "server": {
            "type": "binary",
            // Demandé par le format. Le vrai programme est DBB, déjà installé : `command`.
            "entry_point": "dbb.txt",
            "mcp_config": server(program),
        },
        "tools": tools,
    });
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    archive.start_file("manifest.json", options)?;
    archive.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    archive.start_file("icon.png", options)?;
    archive.write_all(ICON)?;
    archive.start_file("dbb.txt", options)?;
    archive.write_all(SITE.as_bytes())?;
    archive.finish()?.flush()
}

/// Les réglages que l'app ChatGPT partage avec Codex.
fn codex_config(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = match std::env::var_os("CODEX_HOME") {
        Some(folder) => PathBuf::from(folder),
        None => app
            .path()
            .home_dir()
            .map_err(|err| err.to_string())?
            .join(".codex"),
    };
    Ok(folder.join("config.toml"))
}

/// Ajoute DBB à ces réglages, sans rien changer d'autre : ni les commentaires, ni l'ordre.
fn add_to_codex(path: &Path, program: &str) -> Result<(), String> {
    let unreadable = |err: String| {
        tf!(
            "Les réglages de ChatGPT sont illisibles ({path}) : {err}",
            "ChatGPT's settings can't be read ({path}): {err}",
            path = path.display(),
            err
        )
    };
    let before = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(unreadable(err.to_string())),
    };
    let after = with_connector(&before, program).map_err(unreadable)?;
    replace(path, &after).map_err(|err| err.to_string())
}

fn with_connector(config: &str, program: &str) -> Result<String, String> {
    let mut config: DocumentMut = config
        .parse()
        .map_err(|err: toml_edit::TomlError| err.to_string())?;
    let servers = config.entry("mcp_servers").or_insert_with(|| {
        let mut servers = Table::new();
        servers.set_implicit(true);
        Item::Table(servers)
    });
    let server = servers
        .as_table_like_mut()
        .ok_or("mcp_servers")?
        .entry(dbb_mcp::NAME)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or("mcp_servers.dbb")?;
    server.insert("command", toml_edit::value(program));
    server.insert("args", toml_edit::value(Array::from_iter([ARG])));
    // Coupé dans l'app : on vient de demander le contraire.
    server.remove("enabled");
    Ok(config.to_string())
}

/// Remplace le contenu d'un fichier d'un coup, sans changer qui peut le lire. Un lien vers un fichier
/// rangé ailleurs reste un lien.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut unfinished = path.clone().into_os_string();
    unfinished.push(".dbb-en-cours");
    let unfinished = PathBuf::from(unfinished);
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&unfinished)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| match fs::metadata(&path) {
            Ok(before) => file.set_permissions(before.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| fs::rename(&unfinished, &path));
    if written.is_err() {
        let _ = fs::remove_file(&unfinished);
    }
    written
}

/// Une app de cet ordinateur ouvre-t-elle les liens `scheme://` ?
#[cfg(target_os = "macos")]
fn opens(scheme: &str) -> bool {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};

    let link = NSURL::URLWithString(&NSString::from_str(&format!("{scheme}://")));
    link.is_some_and(|link| {
        NSWorkspace::sharedWorkspace()
            .URLForApplicationToOpenURL(&link)
            .is_some()
    })
}

#[cfg(target_os = "windows")]
fn opens(scheme: &str) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::{
        AssocQueryStringW, ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME,
    };

    let mut length = 0;
    let _ = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_FRIENDLYAPPNAME,
            &HSTRING::from(scheme),
            PCWSTR::null(),
            None,
            &mut length,
        )
    };
    length > 1
}

#[cfg(target_os = "linux")]
fn opens(scheme: &str) -> bool {
    std::process::Command::new("xdg-mime")
        .args(["query", "default", &format!("x-scheme-handler/{scheme}")])
        .output()
        .is_ok_and(|answer| !answer.stdout.trim_ascii().is_empty())
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use percent_encoding::percent_decode_str;
    use zip::ZipArchive;

    use super::*;

    const MAC: &str = "/Applications/DBB.app/Contents/MacOS/dbb";
    const WINDOWS: &str = r"C:\Users\Zoé\AppData\Local\DBB\dbb.exe";

    #[test]
    fn links_carry_the_way_to_start_dbb() {
        use base64::prelude::{Engine, BASE64_STANDARD};
        for program in [MAC, WINDOWS] {
            let link = vs_code_link(program);
            let config = link.strip_prefix("vscode:mcp/install?").unwrap();
            let config = percent_decode_str(config).decode_utf8().unwrap();
            let config: Value = serde_json::from_str(&config).unwrap();
            assert_eq!(
                config,
                json!({"name": "dbb", "command": program, "args": ["--mcp"]})
            );

            let link = lm_studio_link(program);
            let config = link
                .strip_prefix("lmstudio://add_mcp?name=dbb&config=")
                .unwrap();
            assert!(!config.contains(['+', '/', '=', '&']));
            let config = percent_decode_str(config).decode_utf8().unwrap();
            let config = BASE64_STANDARD.decode(config.as_bytes()).unwrap();
            let config: Value = serde_json::from_slice(&config).unwrap();
            assert_eq!(config, json!({"command": program, "args": ["--mcp"]}));
        }
    }

    #[test]
    fn claude_gets_a_complete_extension() {
        let mut file = Cursor::new(Vec::new());
        write_extension(&mut file, MAC).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        let mut manifest = String::new();
        archive
            .by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
        let manifest: Value = serde_json::from_str(&manifest).unwrap();
        for field in ["manifest_version", "name", "version", "description"] {
            assert!(!manifest[field].as_str().unwrap().is_empty(), "{field}");
        }
        assert!(manifest["author"]["name"].is_string());
        assert_eq!(manifest["server"]["type"], "binary");
        assert_eq!(
            manifest["server"]["mcp_config"],
            json!({"command": MAC, "args": ["--mcp"]})
        );
        assert_eq!(manifest["tools"].as_array().unwrap().len(), 4);
        // Ce que le manifeste annonce est bien dans l'archive.
        for path in [&manifest["icon"], &manifest["server"]["entry_point"]] {
            assert!(archive.by_name(path.as_str().unwrap()).is_ok(), "{path}");
        }
    }

    #[test]
    fn chatgpt_keeps_its_other_settings() {
        let before = "# à moi\nmodel = \"gpt\"   # ici\n\n[mcp_servers.autre]\ncommand = \"x\"\n\n[tools]\nweb = true\n";
        let after = with_connector(before, WINDOWS).unwrap();
        let read: DocumentMut = after.parse().unwrap();
        let server = &read["mcp_servers"]["dbb"];
        assert_eq!(server["command"].as_str(), Some(WINDOWS));
        assert_eq!(server["args"][0].as_str(), Some("--mcp"));
        // Tout le reste est mot pour mot celui d'avant.
        let rest: Vec<&str> = after
            .lines()
            .filter(|line| !line.is_empty() && before.contains(line))
            .collect();
        let expected: Vec<&str> = before.lines().filter(|line| !line.is_empty()).collect();
        assert_eq!(rest, expected, "{after}");

        // Une deuxième fois, après un déménagement : l'adresse change, pas les réglages ajoutés.
        let tuned = "[mcp_servers.dbb]\ncommand = \"/ancien\"\nargs = []\nenabled = false\ntool_timeout_sec = 30\n";
        let after = with_connector(tuned, MAC).unwrap();
        assert_eq!(
            after,
            format!("[mcp_servers.dbb]\ncommand = \"{MAC}\"\nargs = [\"--mcp\"]\ntool_timeout_sec = 30\n")
        );
        assert_eq!(with_connector(&after, MAC).unwrap(), after);

        // Un fichier vide, des connecteurs écrits sur une ligne, et un fichier abîmé.
        let new = with_connector("", MAC).unwrap();
        assert_eq!(
            new,
            format!("[mcp_servers.dbb]\ncommand = \"{MAC}\"\nargs = [\"--mcp\"]\n")
        );
        let inline = with_connector("mcp_servers = { a = { command = \"x\" } }\n", MAC).unwrap();
        let read: DocumentMut = inline.parse().unwrap();
        assert_eq!(read["mcp_servers"]["a"]["command"].as_str(), Some("x"));
        assert_eq!(read["mcp_servers"]["dbb"]["command"].as_str(), Some(MAC));
        assert!(with_connector("model = ", MAC).is_err());
        assert!(with_connector("mcp_servers = 3", MAC).is_err());
    }

    #[test]
    fn settings_are_replaced_in_one_go() {
        let folder = std::env::temp_dir().join(format!("dbb-connecteur-{}", dbb_store::new_id()));
        let path = folder.join("nouveau").join("config.toml");
        replace(&path, "a = 1\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "a = 1\n");

        #[cfg(unix)]
        {
            use std::os::unix::fs::{symlink, PermissionsExt};
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
            // Ce fichier peut contenir des clés : personne d'autre ne le lit.
            assert_eq!(mode(&path), 0o600);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
            let link = folder.join("config.toml");
            symlink(&path, &link).unwrap();
            replace(&link, "a = 2\n").unwrap();
            assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
            assert_eq!(fs::read_to_string(&path).unwrap(), "a = 2\n");
            assert_eq!(mode(&path), 0o640);
        }
        // Rien ne traîne à côté.
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
    }
}
