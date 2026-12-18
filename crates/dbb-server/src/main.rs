//! `dbb-server` : le serveur DBB et l'administration de ses comptes.
//!
//! ```text
//! dbb-server serve                 lance l'API (derrière nginx, qui fait le HTTPS)
//! dbb-server user add thomas       crée un compte (mot de passe demandé deux fois)
//! dbb-server user passwd thomas    change le mot de passe et déconnecte ses ordinateurs
//! dbb-server user list             liste les comptes
//! dbb-server user delete thomas --yes
//! ```
//!
//! L'adresse de PostgreSQL est lue dans `DATABASE_URL`, et le dossier des fichiers joints aux
//! fiches dans `DBB_FILES_DIR`.

use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use dbb_server::files::FileStore;
use dbb_server::{api, auth, db};
use dbb_types::readable_size;
use sqlx::PgPool;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "dbb-server",
    version,
    about = "Serveur DBB : comptes et synchronisation des fiches entre ordinateurs"
)]
struct Cli {
    /// Adresse de la base PostgreSQL.
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: String,

    /// Dossier des sources : les fichiers joints aux fiches.
    #[arg(long, env = "DBB_FILES_DIR", default_value = "files")]
    files_dir: PathBuf,

    /// Place accordée aux fichiers de chaque compte, en mégaoctets.
    #[arg(long, env = "DBB_QUOTA_MB", default_value_t = api::DEFAULT_QUOTA_BYTES / 1024 / 1024)]
    quota_mb: u64,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Lance le serveur HTTP.
    Serve {
        /// Adresse d'écoute.
        #[arg(long, env = "DBB_LISTEN", default_value = "0.0.0.0:8080")]
        listen: SocketAddr,
    },
    /// Gère les comptes : personne ne peut s'inscrire seul.
    #[command(subcommand)]
    User(UserCommand),
}

#[derive(Subcommand)]
enum UserCommand {
    /// Crée un compte ; le mot de passe est demandé deux fois.
    Add { username: String },
    /// Change le mot de passe d'un compte et déconnecte tous ses ordinateurs.
    Passwd { username: String },
    /// Liste les comptes.
    List,
    /// Supprime un compte et toutes ses fiches.
    Delete {
        username: String,
        /// Confirme la suppression, définitive.
        #[arg(long)]
        yes: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("dbb_server=info,dbb_server::api=info")),
        )
        .with_target(false)
        .init();
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Erreur : {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    let pool = db::connect(&cli.database_url).await?;
    db::migrate(&pool).await?;
    let files = FileStore::new(&cli.files_dir);
    match cli.command {
        Command::Serve { listen } => {
            // Sans ce dossier, les fiches se synchronisent quand même ; pas les fichiers.
            if let Err(err) = files.check().await {
                tracing::warn!(
                    "impossible d'écrire dans {} : les sources ne seront pas gardées ({err})",
                    cli.files_dir.display()
                );
            }
            let state = api::AppState::new(pool, files).with_quota(cli.quota_mb * 1024 * 1024);
            serve(state, listen).await
        }
        Command::User(command) => manage_users(&pool, &files, command).await,
    }
}

async fn serve(state: api::AppState, listen: SocketAddr) -> Result<(), Box<dyn Error>> {
    let app = api::router(state);
    let listener = tokio::net::TcpListener::bind(listen).await?;
    tracing::info!("DBB {} écoute sur {listen}", env!("CARGO_PKG_VERSION"));
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    tracing::info!("arrêt du serveur");
    Ok(())
}

/// `docker stop` envoie SIGTERM : on termine proprement les requêtes en cours.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

async fn manage_users(
    pool: &PgPool,
    files: &FileStore,
    command: UserCommand,
) -> Result<(), Box<dyn Error>> {
    match command {
        UserCommand::Add { username } => {
            let username = valid_username(&username)?;
            let hash = ask_password()?;
            if db::create_user(pool, &username, &hash).await? {
                println!(
                    "Compte « {username} » créé. Connecte-toi depuis DBB : Réglages → Synchro."
                );
            } else {
                return Err(format!("Le compte « {username} » existe déjà.").into());
            }
        }
        UserCommand::Passwd { username } => {
            let username = valid_username(&username)?;
            let hash = ask_password()?;
            if db::set_password(pool, &username, &hash).await? {
                println!(
                    "Mot de passe de « {username} » changé. Ses ordinateurs devront se reconnecter."
                );
            } else {
                return Err(format!("Aucun compte « {username} ».").into());
            }
        }
        UserCommand::List => {
            let users = db::list_users(pool).await?;
            if users.is_empty() {
                println!("Aucun compte. Crée le premier avec : dbb-server user add <identifiant>");
            }
            for user in users {
                let seen = user
                    .last_seen_at
                    .map(|at| format!(", vu il y a {}", elapsed(db::now_ms() - at)))
                    .unwrap_or_default();
                println!(
                    "{} : {} fiche(s), {} fichier(s) ({}), {} ordinateur(s) connecté(s){seen}, créé il y a {}",
                    user.username,
                    user.entries,
                    user.files,
                    readable_size(user.file_bytes.max(0) as u64),
                    user.devices,
                    elapsed(db::now_ms() - user.created_at)
                );
            }
        }
        UserCommand::Delete { username, yes } => {
            let username = valid_username(&username)?;
            if !yes {
                return Err(format!(
                    "La suppression de « {username} » efface ses fiches du serveur, définitivement. \
                     Relance avec --yes pour confirmer."
                )
                .into());
            }
            let user = db::find_user(pool, &username).await?;
            if db::delete_user(pool, &username).await? {
                if let Some((user_id, _)) = user {
                    files.remove_user(user_id).await?;
                }
                println!("Compte « {username} » supprimé, avec ses fiches et leurs fichiers.");
            } else {
                return Err(format!("Aucun compte « {username} ».").into());
            }
        }
    }
    Ok(())
}

fn valid_username(username: &str) -> Result<String, Box<dyn Error>> {
    auth::normalize_username(username).ok_or_else(|| {
        "Identifiant invalide : 2 à 32 caractères parmi a-z, 0-9, « . », « _ » et « - ».".into()
    })
}

/// Demande le mot de passe deux fois, sans l'afficher, et renvoie son empreinte.
fn ask_password() -> Result<String, Box<dyn Error>> {
    let password = rpassword::prompt_password("Mot de passe : ")?;
    if password.chars().count() < auth::MIN_PASSWORD_CHARS {
        return Err(format!(
            "Mot de passe trop court : {} caractères au moins.",
            auth::MIN_PASSWORD_CHARS
        )
        .into());
    }
    if rpassword::prompt_password("Encore une fois : ")? != password {
        return Err("Les deux mots de passe sont différents.".into());
    }
    Ok(auth::hash_password(&password))
}

fn elapsed(milliseconds: i64) -> String {
    let minutes = milliseconds / 60_000;
    match minutes {
        ..=0 => "moins d'une minute".into(),
        1..=59 => format!("{minutes} min"),
        60..=1439 => format!("{} h", minutes / 60),
        _ => format!("{} j", minutes / 1440),
    }
}
