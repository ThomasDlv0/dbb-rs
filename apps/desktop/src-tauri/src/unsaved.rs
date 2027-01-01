//! Les textes pas encore enregistrés : aucun ne disparaît sans qu'on ait posé la question.
//!
//! La page d'une fiche dit ici quand son texte est à enregistrer. Fermer sa fenêtre, quitter DBB ou
//! installer une mise à jour la fait alors passer devant avec une question (« Enregistrer avant de
//! fermer ? »), et attend la réponse.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use dbb_types::Leaving;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::oneshot;

use crate::windows;

/// Événement envoyé à une fiche : sa page doit poser la question.
const QUESTION_EVENT: &str = "unsaved-question";

#[derive(Default)]
pub struct Unsaved(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// Les fenêtres dont le texte n'est pas enregistré. Vrai : la question leur a été envoyée, et
    /// leur page ne l'a pas encore montrée.
    windows: HashMap<String, bool>,
    /// DBB attend, pour quitter ou se mettre à jour, que plus rien ne soit à enregistrer.
    waiting: Option<oneshot::Sender<bool>>,
    /// DBB quitte, sauf si on répond qu'on préfère rester.
    leaving: bool,
}

impl Inner {
    /// Demande à poser la question dans cette fenêtre. Faux si c'était déjà fait et que sa page n'a
    /// pas réagi : elle est bloquée, et ne doit pas empêcher de fermer.
    fn ask(&mut self, label: &str) -> bool {
        match self.windows.get_mut(label) {
            None => false,
            Some(unanswered) => !std::mem::replace(unanswered, true),
        }
    }

    fn forget(&mut self, label: &str) {
        self.windows.remove(label);
        if self.windows.is_empty() {
            self.answer(true);
        }
    }

    fn answer(&mut self, leave: bool) {
        if let Some(waiting) = self.waiting.take() {
            let _ = waiting.send(leave);
        }
    }
}

fn lock(app: &AppHandle) -> MutexGuard<'_, Inner> {
    app.state::<Unsaved>()
        .inner()
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Le texte de cette fenêtre est à enregistrer, ou ne l'est plus.
pub fn set(app: &AppHandle, label: &str, unsaved: bool) {
    let mut inner = lock(app);
    if unsaved {
        inner.windows.entry(label.to_string()).or_default();
    } else {
        inner.forget(label);
    }
}

/// Le texte de cette fenêtre est-il à enregistrer ?
pub fn is_unsaved(app: &AppHandle, label: &str) -> bool {
    lock(app).windows.contains_key(label)
}

/// On a demandé à fermer cette fenêtre. Faux si elle doit d'abord poser la question.
pub fn may_close(window: &WebviewWindow) -> bool {
    let asks = lock(window.app_handle()).ask(window.label());
    if asks {
        show_question(window, Leaving::Close);
    }
    !asks
}

/// La page montre la question.
pub fn question_shown(app: &AppHandle, label: &str) {
    if let Some(unanswered) = lock(app).windows.get_mut(label) {
        *unanswered = false;
    }
}

/// On préfère rester, ou la mise à jour a échoué : DBB ne quitte plus.
pub fn stay(app: &AppHandle) {
    let mut inner = lock(app);
    inner.leaving = false;
    inner.answer(false);
}

/// DBB est en train de quitter : fermer une fenêtre n'en ouvre pas une autre.
pub fn is_leaving(app: &AppHandle) -> bool {
    lock(app).leaving
}

/// Attend que plus aucun texte ne soit à enregistrer. Faux si on a préféré rester.
///
/// Demandé une deuxième fois alors qu'aucune page n'a réagi, on n'attend plus.
pub async fn settled(app: &AppHandle, leaving: Leaving) -> bool {
    let (answer, answered) = oneshot::channel();
    let asking: Vec<String> = {
        let mut inner = lock(app);
        inner.leaving = true;
        let labels: Vec<String> = inner.windows.keys().cloned().collect();
        let asking: Vec<String> = labels
            .into_iter()
            .filter(|label| inner.ask(label))
            .collect();
        if asking.is_empty() {
            return true;
        }
        inner.answer(false);
        inner.waiting = Some(answer);
        asking
    };
    for label in asking {
        if let Some(window) = app.get_webview_window(&label) {
            show_question(&window, leaving);
        } else {
            set(app, &label, false);
        }
    }
    answered.await.unwrap_or(false)
}

fn show_question(window: &WebviewWindow, leaving: Leaving) {
    let _ = windows::bring_to_front(window);
    let _ = window.emit_to(window.label(), QUESTION_EVENT, leaving);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_asks_before_closing_unless_its_page_is_stuck() {
        let mut inner = Inner::default();
        // Rien à enregistrer.
        assert!(!inner.ask("editor-1"));
        inner.windows.insert("editor-1".into(), false);
        assert!(inner.ask("editor-1"));
        // La page n'a pas montré la question : fermer encore ferme vraiment.
        assert!(!inner.ask("editor-1"));
        // Elle l'a montrée : on peut redemander autant de fois qu'on veut.
        inner.windows.insert("editor-1".into(), false);
        assert!(inner.ask("editor-1"));
    }

    #[test]
    fn leaving_waits_for_every_window() {
        let mut inner = Inner::default();
        inner.windows.insert("editor-1".into(), false);
        inner.windows.insert("editor-2".into(), false);
        let (answer, mut answered) = oneshot::channel();
        inner.waiting = Some(answer);
        inner.forget("editor-1");
        assert!(answered.try_recv().is_err());
        inner.forget("editor-2");
        assert_eq!(answered.try_recv(), Ok(true));

        let (answer, mut answered) = oneshot::channel();
        inner.waiting = Some(answer);
        inner.answer(false);
        assert_eq!(answered.try_recv(), Ok(false));
    }
}
