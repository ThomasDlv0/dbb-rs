//! La dictée : le réglage, le modèle à télécharger, et la fenêtre qui écoute.
//!
//! Tout est éteint au départ. L'activer télécharge le modèle, une seule fois ; le micro apparaît
//! ensuite dans la zone de message de l'IA. Rien ne tourne tant qu'on ne dicte pas, et le son ne
//! quitte pas l'ordinateur.

mod download;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use dbb_types::{
    lang, t, tf, Lang, MicrophonePage, VoiceEnded, VoiceModel, VoiceProblem, VoiceStatus,
    VoiceUpdate, VOICE_MODEL_SIZE as MODEL_SIZE,
};
use dbb_voice::microphone::Microphone;
use dbb_voice::{model, Program, Voice};
use tauri::async_runtime::{self, JoinHandle};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex as AsyncMutex;

use crate::state::AppState;
use download::{Remote, Stopped};

const ON_SETTING: &str = "voice";
const LANGUAGE_SETTING: &str = "voice_language";
/// Événement envoyé aux fenêtres quand la dictée change dans les Réglages, ou que le
/// téléchargement avance.
const STATUS_EVENT: &str = "voice-status";
/// L'avancement affiché bouge quatre fois par seconde, pas à chaque morceau reçu.
const SHOWN_EVERY: Duration = Duration::from_millis(250);

/// Où la fenêtre qui dicte reçoit ce qui se passe.
pub type Listener = Channel<VoiceUpdate>;

/// La dictée, partagée par les Réglages et les fenêtres des fiches.
#[derive(Default)]
pub struct Dictation {
    inner: Mutex<Inner>,
    /// Activer, couper et supprimer passent l'un après l'autre : deux clics rapides sur
    /// l'interrupteur ne doivent pas se croiser au milieu d'un téléchargement.
    changing: AsyncMutex<()>,
}

#[derive(Default)]
struct Inner {
    on: bool,
    language: Option<Lang>,
    model: VoiceModel,
    error: Option<String>,
    download: Option<JoinHandle<()>>,
    /// Le micro et son moteur. Créés à la première dictée.
    voice: Option<Voice>,
    turns: Turns,
}

impl Dictation {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Au démarrage : relit le réglage, et reprend un téléchargement laissé en plan.
pub fn start(app: &AppHandle) {
    let state = app.state::<AppState>();
    let setting = |key| {
        let store = state.store().ok()?;
        store.setting(key).ok().flatten()
    };
    let on = setting(ON_SETTING).as_deref() == Some("1");
    let language = setting(LANGUAGE_SETTING).and_then(|code| Lang::parse(&code));
    let there = model_path(app).is_some_and(|path| is_whole(&path));
    app.manage(Dictation {
        inner: Mutex::new(Inner {
            on,
            language,
            model: if there {
                VoiceModel::Ready
            } else {
                VoiceModel::Missing
            },
            ..Inner::default()
        }),
        ..Dictation::default()
    });
    if on && !there {
        begin_download(app);
    }
}

/// L'état actuel, pour les Réglages et les fiches.
pub fn status(app: &AppHandle) -> VoiceStatus {
    let dictation = app.state::<Dictation>();
    let inner = dictation.lock();
    VoiceStatus {
        supported: model::supported(),
        on: inner.on,
        model: inner.model,
        language: inner.language,
        error: inner.error.clone(),
    }
}

fn changed(app: &AppHandle) -> VoiceStatus {
    let status = status(app);
    let _ = app.emit(STATUS_EVENT, &status);
    status
}

fn save(app: &AppHandle, key: &str, value: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    let store = state.store()?;
    store.set_setting(key, value).map_err(|err| err.to_string())
}

// --- Le réglage

/// Active la dictée, en téléchargeant le modèle s'il manque, ou la coupe. La couper pendant le
/// téléchargement l'abandonne ; le modèle déjà arrivé, lui, reste.
pub async fn set_on(app: &AppHandle, on: bool) -> Result<VoiceStatus, String> {
    let dictation = app.state::<Dictation>();
    let _turn = dictation.changing.lock().await;
    switch(app, on).await
}

async fn switch(app: &AppHandle, on: bool) -> Result<VoiceStatus, String> {
    // Sans moteur, le modèle ne servirait à rien : autant le dire avant de le télécharger.
    if on && !Program::beside_app().exists() {
        return Err(t!(
            "Le moteur de dictée ne se lance pas. Un antivirus l'a peut-être bloqué : réinstalle DBB.",
            "The dictation engine won't start. An antivirus may have blocked it: reinstall DBB."
        )
        .to_string());
    }
    save(app, ON_SETTING, if on { "1" } else { "0" })?;
    {
        let dictation = app.state::<Dictation>();
        let mut inner = dictation.lock();
        inner.on = on;
        inner.error = None;
    }
    if on {
        begin_download(app);
    } else {
        shut_down(app);
        abandon_download(app).await;
    }
    Ok(changed(app))
}

/// Coupe la dictée et rend la place que prenait le modèle.
pub async fn delete_model(app: &AppHandle) -> Result<VoiceStatus, String> {
    let dictation = app.state::<Dictation>();
    let _turn = dictation.changing.lock().await;
    switch(app, false).await?;
    if let Some(path) = model_path(app).filter(|path| path.exists()) {
        std::fs::remove_file(path).map_err(|err| {
            tf!(
                "Le modèle n'a pas pu être supprimé : {err}",
                "The model couldn't be deleted: {err}",
                err
            )
        })?;
    }
    app.state::<Dictation>().lock().model = VoiceModel::Missing;
    Ok(changed(app))
}

/// Choisit la langue parlée. `None` : celle de DBB.
pub fn set_language(app: &AppHandle, language: Option<Lang>) -> Result<VoiceStatus, String> {
    save(app, LANGUAGE_SETTING, language.map_or("", Lang::as_str))?;
    app.state::<Dictation>().lock().language = language;
    Ok(changed(app))
}

// --- Le modèle

/// Le modèle est propre à cet ordinateur : il ne va pas dans un dossier que Windows recopierait
/// d'un poste à l'autre.
fn model_path(app: &AppHandle) -> Option<PathBuf> {
    let folder = app.path().app_local_data_dir().ok()?;
    Some(folder.join("models").join(model::FILE))
}

fn is_whole(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() == MODEL_SIZE)
}

/// Lance le téléchargement, sauf s'il est déjà en cours ou terminé.
fn begin_download(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    let mut inner = dictation.lock();
    if inner.download.is_some() || inner.model == VoiceModel::Ready {
        return;
    }
    inner.model = VoiceModel::Downloading(0);
    let task = {
        let app = app.clone();
        async move {
            let result = get_model(&app).await;
            let ready = result.is_ok();
            {
                let dictation = app.state::<Dictation>();
                let mut inner = dictation.lock();
                inner.download = None;
                inner.model = if ready {
                    VoiceModel::Ready
                } else {
                    VoiceModel::Missing
                };
                inner.error = result.err().map(explain);
            }
            changed(&app);
            if ready {
                // Le tout premier lancement du moteur peut prendre quelques secondes : autant le
                // faire maintenant.
                app.state::<Dictation>().lock().voice(&app).prepare();
            }
        }
    };
    inner.download = Some(async_runtime::spawn(task));
}

async fn get_model(app: &AppHandle) -> Result<(), Stopped> {
    let unknown = || Stopped::Disk("?".into());
    let to = model_path(app).ok_or_else(unknown)?;
    let folder = to.parent().ok_or_else(unknown)?;
    std::fs::create_dir_all(folder).map_err(|err| Stopped::Disk(err.to_string()))?;
    let remote = Remote {
        address: model::ADDRESS.into(),
        bytes: model::BYTES,
        sha256: model::SHA256.into(),
        pause: Duration::from_secs(2),
    };

    let shown = Mutex::new(None::<Instant>);
    let show = |model| {
        app.state::<Dictation>().lock().model = model;
        changed(app);
    };
    let progress = |have| {
        let mut shown = shown.lock().unwrap_or_else(|err| err.into_inner());
        if shown.is_none_or(|at| at.elapsed() >= SHOWN_EVERY) {
            *shown = Some(Instant::now());
            show(VoiceModel::Downloading(have));
        }
    };
    download::fetch(&remote, &to, progress).await?;
    show(VoiceModel::Checking);
    download::accept(&remote, &to).await
}

/// Arrête le téléchargement en cours et efface ce qui en était arrivé.
async fn abandon_download(app: &AppHandle) {
    let task = app.state::<Dictation>().lock().download.take();
    let Some(task) = task else { return };
    task.abort();
    // Le fichier doit être refermé avant de pouvoir être effacé.
    let _ = task.await;
    let there = model_path(app).is_some_and(|path| {
        let _ = std::fs::remove_file(download::part_of(&path));
        is_whole(&path)
    });
    app.state::<Dictation>().lock().model = if there {
        VoiceModel::Ready
    } else {
        VoiceModel::Missing
    };
}

fn explain(stopped: Stopped) -> String {
    match stopped {
        Stopped::Network(why) => {
            eprintln!("DBB : modèle de dictée : {why}");
            t!(
                "Le téléchargement s'est interrompu : pas de connexion, ou le site ne répond pas. Il reprendra où il en était.",
                "The download was interrupted: no connection, or the site isn't responding. It will pick up where it left off."
            )
            .to_string()
        }
        Stopped::Full => tf!(
            "Il n'y a plus assez de place sur le disque : il faut {size} Mo.",
            "There isn't enough space on the disk: {size} MB are needed.",
            size = MODEL_SIZE / 1_000_000
        ),
        Stopped::Disk(err) => tf!(
            "Le modèle n'a pas pu être enregistré : {err}",
            "The model couldn't be saved: {err}",
            err
        ),
        Stopped::Damaged => t!(
            "Le fichier est arrivé abîmé, et il a été effacé. Réessaie.",
            "The file arrived damaged, and was deleted. Try again."
        )
        .to_string(),
    }
}

// --- À qui est le micro

/// Une seule fenêtre dicte à la fois. Une autre peut attendre qu'elle ait fini son texte.
///
/// Une fenêtre qui a demandé le micro reçoit toujours une fin, même si elle ne l'a jamais eu :
/// sans cela, sa zone de message resterait bloquée.
#[derive(Default)]
struct Turns {
    speaker: Option<(String, Listener)>,
    next: Option<(String, Listener)>,
    /// La fenêtre dont le moteur n'a pas pu finir la dictée : l'enregistrement attend d'être relu.
    kept: Option<String>,
}

impl Turns {
    fn is_speaker(&self, window: &str) -> bool {
        self.speaker.as_ref().is_some_and(|(who, _)| who == window)
    }

    /// Demande le micro. Vrai si cette fenêtre l'a ; sinon, celle qui parle doit d'abord finir.
    fn ask(&mut self, window: &str, to: Listener) -> bool {
        let asking = (window.to_string(), to);
        if self.speaker.is_none() {
            self.speaker = Some(asking);
            self.kept = None;
            return true;
        }
        if let Some((_, to)) = self.next.replace(asking) {
            let _ = to.send(VoiceUpdate::Cancelled);
        }
        false
    }

    /// Cette fenêtre n'attend plus le micro.
    fn give_up(&mut self, window: &str) {
        if let Some((_, to)) = self.next.take_if(|(who, _)| who == window) {
            let _ = to.send(VoiceUpdate::Done {
                text: String::new(),
                ended: VoiceEnded::Early,
            });
        }
    }

    /// Reprend la dictée que le moteur n'a pas pu finir. Faux si son enregistrement n'est plus là.
    fn ask_again(&mut self, window: &str, to: Listener) -> bool {
        if self.kept.as_deref() != Some(window) {
            let _ = to.send(VoiceUpdate::Failed {
                problem: VoiceProblem::Gone,
                text: String::new(),
            });
            return false;
        }
        self.ask(window, to)
    }

    /// Transmet à la fenêtre qui dicte. Vrai si elle a fini et qu'une autre attendait : le micro
    /// est à elle.
    fn tell(&mut self, update: VoiceUpdate) -> bool {
        let over = matches!(
            update,
            VoiceUpdate::Done { .. } | VoiceUpdate::Failed { .. } | VoiceUpdate::Cancelled
        );
        let unfinished = matches!(
            update,
            VoiceUpdate::Failed {
                problem: VoiceProblem::Engine,
                ..
            }
        );
        if let Some((_, to)) = &self.speaker {
            let _ = to.send(update);
        }
        if !over {
            return false;
        }
        let speaker = self.speaker.take().map(|(window, _)| window);
        self.kept = speaker.filter(|_| unfinished);
        match self.next.take() {
            Some((window, to)) => self.ask(&window, to),
            None => false,
        }
    }

    /// La dictée est coupée : plus personne n'attend rien. Celle qui parle l'apprend du micro.
    fn dismiss(&mut self) {
        self.kept = None;
        if let Some((_, to)) = self.next.take() {
            let _ = to.send(VoiceUpdate::Cancelled);
        }
    }
}

// --- Une dictée

impl Inner {
    /// Le micro et son moteur, prêts à servir.
    fn voice(&mut self, app: &AppHandle) -> &Voice {
        self.voice.get_or_insert_with(|| {
            let program = Program::beside_app();
            let model = model_path(app).unwrap_or_default();
            let app = app.clone();
            Voice::new(program, model, Arc::new(Microphone), move |update| {
                heard(&app, update);
            })
        })
    }

    fn spoken(&self) -> &'static str {
        self.language.unwrap_or_else(lang).as_str()
    }

    fn listen(&mut self, app: &AppHandle) {
        let language = self.spoken();
        self.voice(app).start(language);
    }
}

/// Ouvre le micro pour cette fenêtre. Si une autre dicte encore, elle termine d'abord son texte.
pub fn open(app: &AppHandle, window: &str, to: Listener) -> Result<(), String> {
    if !status(app).ready() {
        return Err(t!(
            "Active d'abord la dictée dans Réglages → Assistant IA.",
            "Turn dictation on first in Settings → AI assistant."
        )
        .to_string());
    }
    let dictation = app.state::<Dictation>();
    let mut inner = dictation.lock();
    if inner.turns.ask(window, to) {
        inner.listen(app);
    } else {
        inner.voice(app).stop();
    }
    Ok(())
}

/// Termine le texte de cette fenêtre.
pub fn stop(app: &AppHandle, window: &str) {
    let dictation = app.state::<Dictation>();
    let mut inner = dictation.lock();
    if inner.turns.is_speaker(window) {
        inner.voice(app).stop();
    } else {
        inner.turns.give_up(window);
    }
}

/// Relit la dictée que le moteur n'a pas pu finir, si son enregistrement est encore là.
pub fn retry(app: &AppHandle, window: &str, to: Listener) {
    let dictation = app.state::<Dictation>();
    let mut inner = dictation.lock();
    if inner.turns.ask_again(window, to) {
        let language = inner.spoken();
        inner.voice(app).retry(language);
    }
}

/// Cette fenêtre se ferme, ou sa page se recharge : on oublie ce qu'elle disait.
pub fn cancel(app: &AppHandle, window: &str) {
    let dictation = app.state::<Dictation>();
    let mut inner = dictation.lock();
    inner.turns.give_up(window);
    if inner.turns.is_speaker(window) || inner.turns.kept.as_deref() == Some(window) {
        inner.turns.kept = None;
        inner.voice(app).cancel();
    }
}

/// Ferme le micro et le moteur : la dictée est coupée, ou DBB va se mettre à jour.
pub fn shut_down(app: &AppHandle) {
    let voice = {
        let dictation = app.state::<Dictation>();
        let mut inner = dictation.lock();
        inner.turns.dismiss();
        inner.voice.take()
    };
    drop(voice);
}

/// L'adresse d'une page des réglages du système. Linux n'en a pas de commune à tous ses bureaux.
pub fn system_page(page: MicrophonePage) -> Option<&'static str> {
    let (mac, windows) = match page {
        MicrophonePage::Access => (
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
            "ms-settings:privacy-microphone",
        ),
        MicrophonePage::Choice => (
            "x-apple.systempreferences:com.apple.preference.sound?input",
            "ms-settings:sound",
        ),
    };
    if cfg!(target_os = "macos") {
        Some(mac)
    } else if cfg!(windows) {
        Some(windows)
    } else {
        None
    }
}

/// Ce que raconte le micro. À la fin d'une dictée, il passe à la fenêtre suivante.
fn heard(app: &AppHandle, update: VoiceUpdate) {
    let dictation = app.state::<Dictation>();
    let mut inner = dictation.lock();
    if inner.turns.tell(update) {
        inner.listen(app);
    }
}

#[cfg(test)]
mod tests {
    use tauri::ipc::InvokeResponseBody;

    use super::*;

    /// Ce qu'une fenêtre a reçu.
    #[derive(Default, Clone)]
    struct Page(Arc<Mutex<Vec<VoiceUpdate>>>);

    impl Page {
        fn listener(&self) -> Listener {
            let got = self.clone();
            Channel::new(move |body| {
                let InvokeResponseBody::Json(update) = body else {
                    panic!("du JSON était attendu")
                };
                got.0.lock().unwrap().push(serde_json::from_str(&update)?);
                Ok(())
            })
        }

        fn got(&self) -> Vec<VoiceUpdate> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    fn text(text: &str) -> VoiceUpdate {
        VoiceUpdate::Text(text.into())
    }

    fn done(text: &str, ended: VoiceEnded) -> VoiceUpdate {
        VoiceUpdate::Done {
            text: text.into(),
            ended,
        }
    }

    fn failed(problem: VoiceProblem) -> VoiceUpdate {
        VoiceUpdate::Failed {
            problem,
            text: String::new(),
        }
    }

    #[test]
    fn the_microphone_goes_from_one_window_to_the_next() {
        let (a, b, mut turns) = (Page::default(), Page::default(), Turns::default());
        assert!(turns.ask("a", a.listener()));
        assert!(!turns.ask("b", b.listener()));
        assert!(!turns.tell(text("de a")));
        assert!(turns.is_speaker("a") && !turns.is_speaker("b"));

        // La première finit son texte : la suivante a le micro, et elle seule entend la suite.
        assert!(turns.tell(done("de a", VoiceEnded::Stopped)));
        assert!(turns.is_speaker("b"));
        assert!(!turns.tell(text("de b")));
        assert_eq!(a.got(), [text("de a"), done("de a", VoiceEnded::Stopped)]);
        assert_eq!(b.got(), [text("de b")]);
    }

    /// Une fenêtre qui a demandé le micro apprend toujours qu'elle ne l'aura pas.
    #[test]
    fn whoever_waits_is_always_answered() {
        let (a, b, c, mut turns) = (
            Page::default(),
            Page::default(),
            Page::default(),
            Turns::default(),
        );
        turns.ask("a", a.listener());
        turns.ask("b", b.listener());
        turns.give_up("b");
        assert_eq!(b.got(), [done("", VoiceEnded::Early)]);
        assert!(!turns.tell(done("", VoiceEnded::Stopped)));
        assert!(turns.speaker.is_none());

        turns.ask("a", a.listener());
        turns.ask("b", b.listener());
        turns.ask("c", c.listener());
        assert_eq!(b.got(), [VoiceUpdate::Cancelled]);
        turns.dismiss();
        assert_eq!(c.got(), [VoiceUpdate::Cancelled]);
        assert!(!turns.tell(VoiceUpdate::Cancelled));
    }

    /// « Réessayer » ne relit que ce qu'on a dit dans cette fenêtre.
    #[test]
    fn a_window_only_reads_its_own_recording_again() {
        let (a, b, mut turns) = (Page::default(), Page::default(), Turns::default());
        turns.ask("a", a.listener());
        turns.tell(failed(VoiceProblem::Engine));
        assert_eq!(a.got(), [failed(VoiceProblem::Engine)]);
        assert!(!turns.ask_again("b", b.listener()));
        assert_eq!(b.got(), [failed(VoiceProblem::Gone)]);

        // Elle peut réessayer tant que le moteur n'y arrive pas.
        assert!(turns.ask_again("a", a.listener()));
        turns.tell(failed(VoiceProblem::Engine));
        assert!(turns.ask_again("a", a.listener()));
        turns.tell(failed(VoiceProblem::Engine));
        a.got();

        // Une autre dictée a pris la place de l'enregistrement, même si elle est encore en cours.
        turns.ask("b", b.listener());
        assert!(!turns.ask_again("a", a.listener()));
        assert_eq!(a.got(), [failed(VoiceProblem::Gone)]);
        assert!(turns.is_speaker("b"));
        turns.tell(done("de b", VoiceEnded::Stopped));
        assert!(!turns.ask_again("a", a.listener()));
        assert!(!turns.ask_again("b", b.listener()));
    }
}
