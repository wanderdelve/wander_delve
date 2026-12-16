//! The Measure tool: a ruler dragged over the ground, or a circle dragged out from its middle. What's
//! measured is level distance, whatever the ground does between.

use egui::{Color32, Stroke};
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen, Tool};
use crate::editor::ruler;
use crate::editor::view::View;

const COLOUR: Color32 = Color32::from_rgb(255, 233, 160);
/// How many pieces a ruler, and a circle, are drawn in, to lie over the ground.
const PIECES: usize = 64;

/// What's being measured.
#[derive(Default)]
pub(super) struct Measuring {
    circle: bool,
    /// From and to, [x, z] ft: a ruler's ends, or a circle's middle and edge.
    pub(super) laid: Option<[[f64; 2]; 2]>,
    dragging: bool,
}

impl Measuring {
    /// Takes away what's laid, if anything is.
    pub(super) fn escape(&mut self) -> bool {
        self.dragging = false;
        self.laid.take().is_some()
    }

    /// How far it is across what's laid, feet.
    fn ft(&self) -> Option<f64> {
        self.laid.map(|[a, b]| (b[0] - a[0]).hypot(b[1] - a[1]))
    }

    /// What it measures, in words.
    pub(super) fn says(&self) -> Option<String> {
        let ft = self.ft()?;
        Some(if self.circle {
            ruler::circle(ft)
        } else {
            ruler::length(ft)
        })
    }
}

impl EditScreen {
    pub(super) fn measure_tools(&mut self, ui: &mut egui::Ui) {
        let m = &mut self.measuring;
        ui.selectable_value(&mut m.circle, false, "Ruler")
            .on_hover_text("Drag from one place to another");
        ui.selectable_value(&mut m.circle, true, "Circle")
            .on_hover_text("Drag out from its middle");
        match m.says() {
            Some(says) => ui.label(says.replace('\n', "  ·  ")),
            None => ui.label("Drag over the ground to measure it."),
        };
        if ui
            .add_enabled(m.laid.is_some(), egui::Button::new("Clear"))
            .clicked()
        {
            m.escape();
        }
    }

    pub(super) fn measure_input(&mut self, pointer: &super::pick::Pointer, hovered: bool) {
        if self.brush.tool != Tool::Measure {
            return;
        }
        let m = &mut self.measuring;
        let here = pointer.ground.map(|g| [f64::from(g.x), f64::from(g.z)]);
        if pointer.pressed
            && hovered
            && let Some(at) = here
        {
            m.laid = Some([at, at]);
            m.dragging = true;
        }
        if m.dragging
            && let (Some(at), Some(laid)) = (here, &mut m.laid)
        {
            laid[1] = at;
        }
        if !pointer.down {
            m.dragging = false;
        }
    }

    pub(super) fn draw_measure(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        let (Tool::Measure, Some(editing)) = (self.brush.tool, &self.editing) else {
            return;
        };
        let (Some([from, to]), Some(ft)) = (self.measuring.laid, self.measuring.ft()) else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let shown = |at: [f64; 2]| view.screen(at, view.ground(at)).map(|s| egui::pos2(s[0], s[1]));
        let along = |t: f64| [0, 1].map(|k| from[k] + (to[k] - from[k]) * t);
        let round = |t: f64| {
            let (sin, cos) = (t * std::f64::consts::TAU).sin_cos();
            [from[0] + cos * ft, from[1] + sin * ft]
        };
        let line = |at: &dyn Fn(f64) -> [f64; 2], stroke: Stroke| {
            let places: Vec<_> = (0..=PIECES)
                .map(|n| shown(at(n as f64 / PIECES as f64)))
                .collect();
            for w in places.windows(2) {
                if let [Some(a), Some(b)] = w {
                    painter.line_segment([*a, *b], stroke);
                }
            }
        };
        let dark = Stroke::new(5.0, Color32::from_black_alpha(150));
        let bright = Stroke::new(2.5, COLOUR);
        if self.measuring.circle {
            line(&round, dark);
            line(&round, bright);
        }
        line(&along, dark);
        line(&along, bright);
        let (a, b) = (shown(from), shown(to));
        if let (false, Some(a), Some(b)) = (self.measuring.circle, a, b) {
            let across = (b - a).normalized().rot90();
            for (at, px) in ruler::marks(ft, f64::from(a.distance(b)) / ft.max(1e-6)) {
                if let Some(p) = shown(along(at / ft)) {
                    painter.line_segment([p - across * px, p + across * px], Stroke::new(2.0, COLOUR));
                }
            }
        }
        for p in [a, b].into_iter().flatten() {
            painter.circle(p, 4.0, COLOUR, Stroke::new(1.5, Color32::BLACK));
        }
        if let (Some(at), Some(says)) = (b, self.measuring.says()) {
            super::ready::tip(painter, at, &says);
        }
    }
}
