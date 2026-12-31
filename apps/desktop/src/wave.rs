//! L'onde de la voix, pendant une dictée. Chaque barre est un instant, le plus récent à droite ;
//! un silence est un point.

use std::collections::VecDeque;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::util;

/// Une barre dure un dixième de seconde. Sans animations, elles avancent par à-coups, plus
/// lentement.
const EACH_MS: f64 = 110.0;
const EACH_MS_CALM: f64 = 260.0;
/// La place d'une barre et son épaisseur, en pixels.
const STEP: f64 = 6.5;
const THICK: f64 = 2.5;
/// En dessous, c'est un silence.
const TALKS: f64 = 0.05;

#[derive(Debug, Default)]
struct Bars {
    /// Les barres finies, de la plus ancienne à la plus récente.
    done: VecDeque<f64>,
    /// Les volumes de celle qui se forme.
    now: Vec<f32>,
    /// Quand elle a commencé.
    began: f64,
}

impl Bars {
    /// Avance jusqu'à cet instant, en gardant `room` barres. Rend le chemin fait par la barre qui
    /// se forme, de 0 à 1.
    fn move_to(&mut self, time: f64, each: f64, room: usize) -> f64 {
        // Au début, ou après être resté caché derrière une autre fenêtre.
        if time - self.began > each * room as f64 {
            self.done.clear();
            self.began = time;
        }
        while time - self.began >= each {
            self.done.push_back(height(&self.now));
            self.now.clear();
            self.began += each;
        }
        while self.done.len() > room {
            self.done.pop_front();
        }
        (time - self.began) / each
    }

    /// Les hauteurs, de la plus récente à la plus ancienne.
    fn heights(&self) -> impl Iterator<Item = f64> + '_ {
        std::iter::once(height(&self.now))
            .chain(self.done.iter().rev().copied())
            .chain(std::iter::repeat(0.0))
    }
}

/// La hauteur d'une barre, de 0 à 1 : entre le plus fort et la moyenne, pour que chaque syllabe
/// se voie.
fn height(levels: &[f32]) -> f64 {
    let Some(loudest) = levels.iter().copied().reduce(f32::max) else {
        return 0.0;
    };
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    f64::from((loudest + mean) / 2.0).powf(1.4)
}

/// `active` : le micro est ouvert. `levels` : les volumes arrivés depuis la dernière image.
pub fn wave(active: Signal<bool>, levels: StoredValue<Vec<f32>>) -> impl IntoView {
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let bars = StoredValue::new(Bars::default());
    Effect::new(move |was: Option<bool>| {
        let is = active.get();
        if is && was != Some(true) {
            bars.set_value(Bars::default());
            request_animation_frame(move || next_frame(active, canvas, bars, levels));
        }
        is
    });
    view! { <canvas class="ai-wave" node_ref=canvas aria-hidden="true"></canvas> }
}

fn next_frame(
    active: Signal<bool>,
    canvas: NodeRef<leptos::html::Canvas>,
    bars: StoredValue<Bars>,
    levels: StoredValue<Vec<f32>>,
) {
    // Le micro s'est fermé, ou la page n'est plus là.
    if active.try_get_untracked() != Some(true) {
        return;
    }
    if let Some(canvas) = canvas.get_untracked() {
        let arrived = levels.try_update_value(std::mem::take).unwrap_or_default();
        bars.update_value(|bars| {
            bars.now.extend(arrived);
            draw(&canvas, bars);
        });
    }
    request_animation_frame(move || next_frame(active, canvas, bars, levels));
}

fn draw(canvas: &HtmlCanvasElement, bars: &mut Bars) -> Option<()> {
    let ink = canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    let style = util::window().get_computed_style(canvas).ok()??;
    let color = |name| style.get_property_value(name).unwrap_or_default();
    let (width, tall) = (
        f64::from(canvas.client_width()),
        f64::from(canvas.client_height()),
    );
    // Net sur les écrans à haute densité.
    let scale = util::window().device_pixel_ratio();
    let (across, down) = (
        (width * scale).round() as u32,
        (tall * scale).round() as u32,
    );
    if (canvas.width(), canvas.height()) != (across, down) {
        canvas.set_width(across);
        canvas.set_height(down);
    }
    ink.set_transform(scale, 0.0, 0.0, scale, 0.0, 0.0).ok()?;
    ink.clear_rect(0.0, 0.0, width, tall);
    ink.set_line_width(THICK);
    ink.set_line_cap("round");

    let calm = util::reduced_motion();
    let each = if calm { EACH_MS_CALM } else { EACH_MS };
    let room = (width / STEP).ceil() as usize + 2;
    let slide = bars.move_to(js_sys::Date::now(), each, room);
    let slide = if calm { 0.0 } else { slide };
    let (voice, silence) = (color("--primary"), color("--text-muted"));
    for (place, height) in bars.heights().take(room).enumerate() {
        let talks = height > TALKS;
        let x = width - THICK - (place as f64 + slide) * STEP;
        // Un trait de longueur nulle ne se dessine pas partout.
        let half = if talks {
            0.8 + height * (tall * 0.76 - THICK) / 2.0
        } else {
            0.05
        };
        ink.set_stroke_style_str(if talks { &voice } else { &silence });
        ink.set_global_alpha(if talks { 1.0 } else { 0.5 });
        ink.begin_path();
        ink.move_to(x, tall / 2.0 - half);
        ink.line_to(x, tall / 2.0 + half);
        ink.stroke();
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_move_with_time() {
        let mut bars = Bars::default();
        bars.move_to(1_000_000.0, 100.0, 5);
        assert!(bars.done.is_empty());
        bars.now = vec![1.0, 1.0];
        assert_eq!(bars.move_to(1_000_050.0, 100.0, 5), 0.5);
        assert!(bars.done.is_empty());
        bars.move_to(1_000_320.0, 100.0, 5);
        assert_eq!(bars.done, [1.0, 0.0, 0.0]);
        let shown: Vec<f64> = bars.heights().take(5).collect();
        assert_eq!(shown, [0.0, 0.0, 0.0, 1.0, 0.0]);
        // Jamais plus que la place, même après une longue absence.
        bars.move_to(1_000_700.0, 100.0, 5);
        assert!(bars.done.len() <= 5);
        bars.move_to(9_000_000.0, 100.0, 5);
        assert!(bars.done.is_empty());
    }

    #[test]
    fn a_syllable_shows_and_a_silence_does_not() {
        assert_eq!(height(&[]), 0.0);
        assert_eq!(height(&[0.0, 0.0]), 0.0);
        assert!(height(&[0.1, 0.9, 0.2]) > height(&[0.4, 0.4, 0.4]));
        assert!(height(&[1.0]) <= 1.0);
    }
}
