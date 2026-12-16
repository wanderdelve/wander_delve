//! What the Land's tools draw over the view: lines on the ground, outlines and their corners, and
//! what's being drawn.

use egui::{Color32, InputState, Key, Modifiers, Painter, Pos2, Stroke};
use wanderdelve_edit::Editing;
use wanderdelve_render::camera::Camera;

use crate::editor::{
    outline_tool::{Outlines, snap_at},
    view::{Shown, View},
};

/// What's picked.
pub(super) const PICKED: Color32 = Color32::from_rgb(255, 224, 102);
/// What's wrong, or can't be kept as it is.
pub(super) const RED: Color32 = Color32::from_rgb(230, 80, 70);
/// An NPC, placed or planned.
pub(super) const NPC: Color32 = Color32::from_rgb(110, 180, 255);

/// Shows what's picked in a window called `title`, by the right edge of the view at `view`.
pub(super) fn details(ctx: &egui::Context, title: &str, view: egui::Rect, show: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .title_bar(false)
        .resizable(false)
        .constrain_to(view)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(view.right_top() + egui::vec2(-12.0, 12.0))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(view.height() - 60.0)
                .show(ui, show);
        });
}

/// Shows the things used last in a strip called `name`, along the top of the view at `view`.
pub(super) fn strip(
    ctx: &egui::Context,
    name: &str,
    view: egui::Rect,
    none: bool,
    show: impl FnOnce(&mut egui::Ui),
) {
    egui::Area::new(egui::Id::unique(name))
        .fixed_pos(view.left_top() + egui::vec2(8.0, 8.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if none {
                    ui.label(egui::RichText::new("None used yet").weak());
                }
                show(ui);
            });
        });
}

/// Which way the keys turn things: 1 with C, -1 with V, 0 with neither or both.
pub(super) fn turn_keys(i: &mut InputState) -> f64 {
    let mut key = |k| f64::from(u8::from(i.consume_key(Modifiers::NONE, k)));
    key(Key::C) - key(Key::V)
}

/// Whether a key that takes away what's picked is pressed: Delete, Backspace or X.
pub(super) fn take_away(i: &mut InputState) -> bool {
    let mut key = |k| i.consume_key(Modifiers::NONE, k);
    key(Key::Delete) | key(Key::Backspace) | key(Key::X)
}

/// The view as the tools see it, over the Land's ground.
pub(super) struct Seen<'a> {
    pub shown: Shown<'a>,
    pub editing: &'a Editing,
}

impl<'a> Seen<'a> {
    pub fn of(camera: &'a Camera, rect: egui::Rect, editing: &'a Editing) -> Self {
        Self {
            shown: Shown { camera, rect },
            editing,
        }
    }

    /// Where the ground at `p` shows on the screen; None behind the camera.
    pub fn spot(&self, p: [f64; 2]) -> Option<Pos2> {
        self.spot_at(p, self.ground(p))
    }

    /// Where `p` at height `y` shows on the screen; None behind the camera.
    pub fn spot_at(&self, p: [f64; 2], y: f64) -> Option<Pos2> {
        self.screen(p, y).map(Pos2::from)
    }

    /// Draws a line along the ground through `points`, and back to the first where it's `closed`.
    pub fn line(&self, painter: &Painter, points: &[[f64; 2]], closed: bool, stroke: Stroke) {
        let spots: Vec<_> = points.iter().map(|&p| self.spot(p)).collect();
        let back = spots.first().filter(|_| closed && spots.len() >= 3);
        for (a, b) in spots.iter().zip(spots.iter().skip(1).chain(back)) {
            if let (Some(a), Some(b)) = (a, b) {
                painter.line_segment([*a, *b], stroke);
            }
        }
    }

    /// Draws the corners of an outline or a line picked, the one `held` white.
    pub fn corners(&self, painter: &Painter, points: &[[f64; 2]], held: Option<usize>, colour: Color32) {
        let dark = Stroke::new(1.5, Color32::from_black_alpha(200));
        for (i, &p) in points.iter().enumerate() {
            if let Some(at) = self.spot(p) {
                let fill = if held == Some(i) { Color32::WHITE } else { colour };
                painter.circle(at, 5.0, fill, dark);
            }
        }
    }

    /// Draws a faint line from the last of `points` laid to the pointer.
    pub fn to_pointer(&self, painter: &Painter, points: &[[f64; 2]], pointer: Option<Pos2>) {
        if let (Some(last), Some(to)) = (points.last().and_then(|&p| self.spot(p)), pointer) {
            painter.line_segment([last, to], Stroke::new(1.5, Color32::from_white_alpha(160)));
        }
    }

    /// Draws an outline as it's being drawn, on to the pointer.
    pub fn draft(&self, painter: &Painter, points: &[[f64; 2]], pointer: Option<Pos2>, colour: Color32) {
        self.line(painter, points, false, Stroke::new(2.0, colour));
        self.to_pointer(painter, points, pointer);
        for &p in points {
            if let Some(at) = self.spot(p) {
                painter.circle_filled(at, 4.0, colour);
            }
        }
    }

    /// Rings the point or edge of `outlines` the next corner would go on.
    pub fn snap_ring(&self, painter: &Painter, outlines: &Outlines, pointer: Option<Pos2>, colour: Color32) {
        if let Some(to) = pointer
            && let Some(snap) = snap_at(outlines, [to.x, to.y], self)
            && let Some(at) = self.spot(snap.at)
        {
            painter.circle_stroke(at, 7.0, Stroke::new(2.0, colour));
        }
    }
}

impl View for Seen<'_> {
    fn screen(&self, at: [f64; 2], y: f64) -> Option<[f32; 2]> {
        self.shown.screen(at, y)
    }

    fn ground(&self, at: [f64; 2]) -> f64 {
        self.editing.height_before_stroke(at[0], at[1]).unwrap_or(0.0)
    }

    fn feet_per_point(&self, at: [f64; 2], y: f64) -> f64 {
        self.shown.feet_per_point(at, y)
    }

    fn on_level(&self, at: [f32; 2], y: f64) -> Option<[f64; 2]> {
        self.shown.on_level(at, y)
    }
}
