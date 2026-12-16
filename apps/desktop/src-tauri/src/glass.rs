//! Le vrai Liquid Glass de macOS 26, comme dans l'app Rutile : des `NSGlassEffectView`
//! posées sous la page, à la forme de ses pièces de verre (la capsule et le panneau de la
//! barre de recherche ; une plaque sous toute la fenêtre de l'éditeur et des Réglages). La
//! page est transparente à ces endroits ; le verre réfracte et reflète ce qui est derrière
//! la fenêtre, ce qu'aucune page web ne peut faire.
//!
//! Chaque page mesure ses pièces et les envoie (`window_glass`) : le verre suit la mise en
//! page sans chiffres à recopier ici. Sur les versions de macOS qui n'ont pas ce verre et
//! sur les autres systèmes, rien ne change.

use dbb_types::{GlassAnchor, GlassShape, GlassStyle};
use tauri::{AppHandle, Manager, Theme, WebviewWindow};

use crate::appearance;
use crate::state::AppState;
use crate::windows::PALETTE;

/// Durée du fondu du verre à l'ouverture de la barre, la même que celle de sa page.
const FADE_IN_SECONDS: f64 = 0.16;

/// Le système a-t-il le vrai Liquid Glass ?
pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    return mac::available();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Le vrai verre est-il posé sous les pages ?
pub fn active(app: &AppHandle) -> bool {
    available() && appearance::glass_enabled(app)
}

/// Apparence du verre : son style et sa teinte, adaptée au thème clair ou sombre.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub style: GlassStyle,
    /// Opacité de la teinte, de 0 à 1.
    pub tint: f64,
    pub dark: bool,
}

/// Retient les pièces mesurées par la page d'une fenêtre, puis pose le verre.
pub fn set_shapes(window: &WebviewWindow, shapes: Vec<GlassShape>) {
    if let Ok(mut all) = window.state::<AppState>().glass_shapes.lock() {
        all.insert(window.label().to_string(), valid_shapes(shapes));
    }
    refresh(window);
}

/// Une plaque de verre sous toute la fenêtre (éditeur, Réglages), posée dès sa création
/// pour qu'elle n'apparaisse jamais sans verre ; sa page la confirme ensuite.
pub fn fill(window: &WebviewWindow) {
    if !active(window.app_handle()) {
        return;
    }
    let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else {
        return;
    };
    let size = size.to_logical::<f64>(scale);
    set_shapes(
        window,
        vec![GlassShape {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
            radius: 0.0,
            anchor: GlassAnchor::Fill,
        }],
    );
}

/// Oublie les pièces d'une fenêtre fermée.
pub fn forget(app: &AppHandle, label: &str) {
    if let Ok(mut all) = app.state::<AppState>().glass_shapes.lock() {
        all.remove(label);
    }
}

/// Pose, met à jour ou retire le verre de chaque fenêtre ouverte (réglages changés).
pub fn refresh_all(app: &AppHandle) {
    for window in app.webview_windows().values() {
        refresh(window);
    }
}

/// Pose, met à jour ou retire le verre d'une fenêtre selon les réglages et les pièces
/// mesurées par sa page.
pub fn refresh(window: &WebviewWindow) {
    if !available() {
        return;
    }
    let app = window.app_handle();
    let active = active(app);
    let shapes = if active {
        app.state::<AppState>()
            .glass_shapes
            .lock()
            .ok()
            .and_then(|all| all.get(window.label()).cloned())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let look = Look {
        style: appearance::glass_style(app),
        tint: f64::from(appearance::glass_tint(app)) / 100.0,
        dark: window
            .theme()
            .map(|theme| theme == Theme::Dark)
            .unwrap_or(true),
    };
    // La barre de recherche n'est faite que de verre : l'ombre de la fenêtre, calculée sur
    // une page presque vide, ne ferait que gêner. La barre classique garde la sienne.
    if window.label() == PALETTE {
        let _ = window.set_shadow(!active);
    }

    #[cfg(target_os = "macos")]
    {
        let handle = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(ns_window) = handle.ns_window() {
                // SAFETY : fenêtre valide, sur le thread principal
                unsafe { mac::sync(ns_window, &shapes, look) };
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (shapes, look);
}

/// À chaque ouverture, le verre de la barre apparaît en fondu en même temps que sa page.
pub fn fade_in_palette(app: &AppHandle) {
    if !active(app) {
        return;
    }
    let Some(window) = app.get_webview_window(PALETTE) else {
        return;
    };
    #[cfg(target_os = "macos")]
    {
        let handle = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(ns_window) = handle.ns_window() {
                // SAFETY : fenêtre valide, sur le thread principal
                unsafe { mac::fade_in(ns_window, FADE_IN_SECONDS) };
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Des pièces de verre raisonnables : dans la fenêtre, de taille et de rayon positifs.
pub fn valid_shapes(shapes: Vec<GlassShape>) -> Vec<GlassShape> {
    const MAX_SHAPES: usize = 8;
    shapes
        .into_iter()
        .filter(|shape| {
            [shape.x, shape.y, shape.width, shape.height, shape.radius]
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0 && *value < 10_000.0)
                && shape.width > 0.0
                && shape.height > 0.0
        })
        .take(MAX_SHAPES)
        .collect()
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    use dbb_types::{GlassAnchor, GlassShape, GlassStyle};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, NSObjectProtocol};
    use objc2::{msg_send, ClassType, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAnimationContext, NSAutoresizingMaskOptions, NSColor, NSGlassEffectView,
        NSGlassEffectViewStyle, NSView, NSWindow, NSWindowOrderingMode,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use super::Look;

    pub fn available() -> bool {
        AnyClass::get(c"NSGlassEffectView").is_some()
    }

    /// Le verre déjà posé dans la fenêtre, dans l'ordre où il a été posé. Seulement si
    /// [`available`] : sans la classe, le système n'a pas de quoi comparer.
    fn glass_views(content: &NSView) -> Vec<Retained<NSGlassEffectView>> {
        content
            .subviews()
            .to_vec()
            .into_iter()
            .filter_map(|view| view.downcast::<NSGlassEffectView>().ok())
            .collect()
    }

    /// La page : la dernière vue qui n'est pas du verre. Le verre passe dessous, elle reste
    /// la seule à recevoir la souris et le clavier.
    fn page(content: &NSView) -> Option<Retained<NSView>> {
        content
            .subviews()
            .to_vec()
            .into_iter()
            .rev()
            .find(|view| !view.isKindOfClass(NSGlassEffectView::class()))
    }

    /// Pendant qu'on redimensionne la fenêtre, AppKit étire lui-même la plaque qui la remplit ;
    /// la page envoie ensuite la forme exacte.
    fn autoresizing(anchor: GlassAnchor, flipped: bool) -> NSAutoresizingMaskOptions {
        match anchor {
            GlassAnchor::Fill => {
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewHeightSizable
            }
            // Rester en haut à gauche : les marges de droite et du bas varient (celle du
            // haut si la vue est retournée).
            GlassAnchor::TopLeft => {
                NSAutoresizingMaskOptions::ViewMaxXMargin
                    | if flipped {
                        NSAutoresizingMaskOptions::ViewMaxYMargin
                    } else {
                        NSAutoresizingMaskOptions::ViewMinYMargin
                    }
            }
        }
    }

    fn tint_color(look: Look) -> Option<Retained<NSColor>> {
        if look.tint <= 0.0 {
            return None;
        }
        // Le fond de la page : gris très sombre en thème sombre, blanc en thème clair.
        let (red, green, blue) = if look.dark {
            (27.0 / 255.0, 28.0 / 255.0, 32.0 / 255.0)
        } else {
            (1.0, 1.0, 1.0)
        };
        Some(NSColor::colorWithSRGBRed_green_blue_alpha(
            red,
            green,
            blue,
            look.tint.clamp(0.0, 1.0),
        ))
    }

    /// Met le verre de la fenêtre en accord avec `shapes` : réutilise les pièces déjà
    /// posées (pas de clignotement quand on règle la teinte), ajoute ou retire le reste.
    ///
    /// # Safety
    /// `window` doit être un `NSWindow` valide.
    pub unsafe fn sync(window: *mut c_void, shapes: &[GlassShape], look: Look) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if !available() {
            return;
        }
        // SAFETY : garanti par l'appelant
        let Some(window) = (unsafe { window.cast::<NSWindow>().as_ref() }) else {
            return;
        };
        let Some(content) = window.contentView() else {
            return;
        };
        let existing = glass_views(&content);
        for view in existing.iter().skip(shapes.len()) {
            view.removeFromSuperview();
        }
        if shapes.is_empty() {
            return;
        }

        let height = content.bounds().size.height;
        let flipped = content.isFlipped();
        let style = match look.style {
            GlassStyle::Regular => NSGlassEffectViewStyle::Regular,
            GlassStyle::Clear => NSGlassEffectViewStyle::Clear,
        };
        let tint = tint_color(look);
        let page = page(&content);
        for (index, shape) in shapes.iter().enumerate() {
            // La page compte depuis le haut ; AppKit, sauf vue retournée, depuis le bas.
            let y = if flipped {
                shape.y
            } else {
                height - shape.y - shape.height
            };
            let frame = NSRect::new(
                NSPoint::new(shape.x, y),
                NSSize::new(shape.width, shape.height),
            );
            let view = match existing.get(index) {
                Some(view) => view.clone(),
                None => {
                    let view =
                        NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), frame);
                    content.addSubview_positioned_relativeTo(
                        &view,
                        NSWindowOrderingMode::Below,
                        page.as_deref(),
                    );
                    view
                }
            };
            view.setFrame(frame);
            view.setAutoresizingMask(autoresizing(shape.anchor, flipped));
            view.setCornerRadius(shape.radius);
            view.setStyle(style);
            view.setTintColor(tint.as_deref());
        }
    }

    /// Fondu du verre de 0 à 1.
    ///
    /// # Safety
    /// `window` doit être un `NSWindow` valide.
    pub unsafe fn fade_in(window: *mut c_void, seconds: f64) {
        if MainThreadMarker::new().is_none() || !available() {
            return;
        }
        // SAFETY : garanti par l'appelant
        let Some(window) = (unsafe { window.cast::<NSWindow>().as_ref() }) else {
            return;
        };
        let Some(content) = window.contentView() else {
            return;
        };
        let views = glass_views(&content);
        for view in &views {
            view.setAlphaValue(0.0);
        }
        NSAnimationContext::beginGrouping();
        NSAnimationContext::currentContext().setDuration(seconds);
        for view in &views {
            // SAFETY : `animator` existe sur toute NSView
            let animator: Retained<NSView> = unsafe { msg_send![&**view, animator] };
            animator.setAlphaValue(1.0);
        }
        NSAnimationContext::endGrouping();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(x: f64, width: f64) -> GlassShape {
        GlassShape {
            x,
            y: 0.0,
            width,
            height: 60.0,
            radius: 30.0,
            anchor: Default::default(),
        }
    }

    #[test]
    fn only_sensible_glass_shapes_are_kept() {
        let shapes = valid_shapes(vec![
            shape(0.0, 780.0),
            shape(f64::NAN, 780.0),
            shape(-4.0, 780.0),
            shape(0.0, 0.0),
            shape(0.0, f64::INFINITY),
        ]);
        assert_eq!(shapes, vec![shape(0.0, 780.0)]);
        assert_eq!(valid_shapes(vec![shape(0.0, 10.0); 20]).len(), 8);
    }
}
