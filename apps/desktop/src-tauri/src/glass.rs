//! Le vrai Liquid Glass de macOS 26 sous la barre de recherche, comme dans l'app Rutile :
//! des `NSGlassEffectView` posées sous la page, à la forme de ses pièces (la capsule du champ,
//! le panneau des résultats). La page devient transparente à ces endroits ; le verre
//! réfracte et reflète ce qui est derrière la fenêtre, ce qu'aucune page web ne peut faire.
//!
//! La page mesure elle-même ses pièces et les envoie (`palette_glass`) : le verre suit donc
//! la mise en page sans chiffres à recopier ici. Sur les versions de macOS qui n'ont pas ce
//! verre et sur les autres systèmes, rien ne change.

use dbb_types::{GlassShape, GlassStyle};
use tauri::{AppHandle, Manager, Theme};

use crate::appearance;
use crate::state::AppState;
use crate::windows::PALETTE;

/// Durée du fondu du verre à l'ouverture, la même que celle de la page (`palette-in`).
const FADE_IN_SECONDS: f64 = 0.16;

/// Le système a-t-il le vrai Liquid Glass ?
pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    return mac::available();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Le vrai verre est-il posé sous la barre de recherche ?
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

/// Pose, met à jour ou retire le verre de la barre de recherche selon les réglages et les
/// pièces mesurées par sa page.
pub fn refresh_palette(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PALETTE) else {
        return;
    };
    if !available() {
        return;
    }
    let active = active(app);
    let shapes = if active {
        app.state::<AppState>()
            .palette_glass
            .lock()
            .map(|shapes| shapes.clone())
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
    // Le verre a ses propres bords : l'ombre de la fenêtre, calculée sur une page presque
    // vide, ne ferait que gêner. La barre classique garde la sienne.
    let _ = window.set_shadow(!active);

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

/// À chaque ouverture, le verre apparaît en fondu en même temps que la page.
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

    use dbb_types::{GlassShape, GlassStyle};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, NSObjectProtocol};
    use objc2::{msg_send, ClassType, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAnimationContext, NSColor, NSGlassEffectView, NSGlassEffectViewStyle, NSView, NSWindow,
        NSWindowOrderingMode,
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
