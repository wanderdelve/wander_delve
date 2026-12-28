//! What isn't ready on the Land: a button over the view saying how many things, the list of them it
//! opens, and their marks in red over the view, whatever tool's chosen. It's worked out on another
//! thread, again whenever a change to the Land settles.

use egui::{Color32, Stroke};
use glam::Vec3;
use wanderdelve_edit::ready::Found;
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen, Tool};
use crate::editor::checked::Checked;
use crate::editor::view::{View, distance, to_segment};
use crate::loading::Loading;
use crate::screen::Nav;
use crate::screens::records::RecordsScreen;

/// The colour of what's wrong.
pub(super) const RED: Color32 = Color32::from_rgb(255, 77, 77);
/// The longest piece a line is drawn in, feet.
const PIECE_FT: f64 = 100.0;
/// How wide its lines are, and how big the rings round its units and spots in caves, points.
const LINE_PX: f32 = 4.0;
const RING_PX: f32 = 9.0;
/// The most spots of one cave ringed.
const MOST_RINGS: usize = 40;
/// How near a mark the pointer is for it to say what's wrong, points.
const NEAR_PX: f32 = 8.0;
/// Marks this far off show, feet, or this many times the camera's height when that's more.
const FAR_FT: f32 = 3000.0;
const FAR_PER_HEIGHT: f32 = 4.0;
/// How much of them shows under another check's drawing.
const FAINT: f32 = 0.2;
/// How far off to look at something from, feet, and how high over a cave's floor.
const LOOK_FROM_FT: f32 = 200.0;
const EYES_FT: f32 = 5.5;

/// The list: what it found, for the Land's edits it says, and whether it's open.
#[derive(Default)]
pub(super) struct Readiness {
    pub(super) found: Checked<[u64; 2], Vec<Found>>,
    pub(super) open: bool,
}

/// Text over the view by `at`, on a dark ground so it reads over anything.
pub(super) fn tip(painter: &egui::Painter, at: egui::Pos2, text: &str) {
    let galley = painter.layout(
        text.into(),
        egui::FontId::proportional(14.0),
        Color32::WHITE,
        320.0,
    );
    let pad = egui::vec2(8.0, 5.0);
    let size = galley.size() + pad * 2.0;
    let room = painter.clip_rect();
    let at = at + egui::vec2(14.0, -size.y - 6.0);
    let at = egui::pos2(
        at.x.min(room.right() - size.x).max(room.left()),
        at.y.max(room.top()),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(at, size),
        5.0,
        Color32::from_black_alpha(215),
    );
    painter.galley(at + pad, galley, Color32::WHITE);
}

/// One thing wrong, as it's listed: "a trail: it's too steep".
pub(super) fn said(f: &Found) -> String {
    if f.name.is_empty() {
        return f.say.clone();
    }
    format!("{}: {}", f.name, f.say)
}

impl EditScreen {
    /// Checks the Land again, on another thread, once it's changed and settled.
    pub(super) fn keep_ready(&mut self, ctx: &egui::Context) {
        let Some(editing) = &self.editing else { return };
        if self.stroking || self.busy() {
            return;
        }
        self.ready.found.keep_up(ctx, editing.edits(), || {
            let mut copy = editing.checking();
            Loading::start(ctx, move || copy.not_ready())
        });
    }

    /// The button, saying how many things aren't ready.
    pub(super) fn ready_button(&mut self, ui: &mut egui::Ui) {
        let text = match self.ready.found.have() {
            None => "Checking…".into(),
            Some(Err(_)) => egui::RichText::new("Couldn't check").color(RED),
            Some(Ok(found)) if found.is_empty() => "All ready".into(),
            Some(Ok(found)) => egui::RichText::new(format!("{} not ready", found.len())).color(RED),
        };
        if ui
            .add(egui::Button::selectable(self.ready.open, text))
            .on_hover_text("What's here or in its package but can't work as it is")
            .clicked()
        {
            self.ready.open = !self.ready.open;
        }
    }

    /// Looks at what's wrong, if it says where: a cave's from inside it.
    pub(super) fn go_to(&mut self, f: &Found) {
        let Some(fly) = &mut self.fly else { return };
        if let Some([x, y, z]) = f.spots.first().map(|s| s.map(|v| v as f32)) {
            fly.at = Vec3::new(x, y + EYES_FT, z);
        } else if let Some([x, z]) = f.at {
            self.look_near([x, z], LOOK_FROM_FT);
        }
    }

    /// The list, while it's open. A row's a click to go to.
    pub(super) fn ready_window(&mut self, ctx: &egui::Context) -> Nav {
        let mut nav = Nav::Stay;
        let (true, Some(view)) = (self.ready.open, self.view_rect) else {
            return nav;
        };
        let (mut open, mut to, mut origins) = (true, None, false);
        egui::Window::new("Not ready")
            .open(&mut open)
            .constrain_to(view)
            .default_pos(view.right_top() + egui::vec2(-400.0, 12.0))
            .default_width(380.0)
            .show(ctx, |ui| match self.ready.found.have() {
                None => {
                    ui.spinner();
                    ui.label("Checking…");
                }
                Some(Err(e)) => {
                    ui.colored_label(RED, e);
                }
                Some(Ok(found)) if found.is_empty() => {
                    ui.label("Everything here is ready.");
                }
                Some(Ok(found)) => {
                    egui::ScrollArea::vertical()
                        .max_height(view.height() * 0.6)
                        .show(ui, |ui| {
                            for (n, f) in found.iter().enumerate() {
                                // Each flow's design stages come together, under its id.
                                let before = n.checked_sub(1).map(|b| found[b].flow.as_str());
                                if !f.flow.is_empty() && before != Some(f.flow.as_str()) {
                                    ui.strong(format!("Flow {}", f.flow));
                                }
                                let goes = f.at.is_some() || f.kind == "origin";
                                let row = egui::Button::selectable(false, said(f)).wrap();
                                let row = ui.push_id(n, |ui| ui.add_enabled(goes, row)).inner;
                                let row = match f.fixes.join("\n") {
                                    fixes if fixes.is_empty() => row,
                                    fixes => row.on_hover_text(&fixes).on_disabled_hover_text(&fixes),
                                };
                                if row.clicked() {
                                    match f.kind {
                                        "origin" => origins = true,
                                        _ => to = Some(f.clone()),
                                    }
                                }
                            }
                        });
                }
            });
        self.ready.open = open;
        if let Some(f) = to {
            self.go_to(&f);
        }
        if origins {
            nav = self.open_records(RecordsScreen::at_origins);
        }
        nav
    }

    /// The marks over the view, and what's wrong by the pointer.
    pub(super) fn draw_not_ready(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        let (Some(Ok(found)), Some(editing)) = (self.ready.found.have(), &self.editing) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let faint = self.brush.tool == Tool::Review && self.reviewing.hides_marks();
        draw_found(painter, &view, found, faint, pointer);
    }
}

/// `line`'s points, with more between those far apart, so it follows the ground and the part before
/// you still shows where the rest is behind you.
fn in_pieces(line: &[[f64; 2]]) -> impl Iterator<Item = [f64; 2]> {
    let between = line.windows(2).flat_map(|ends| {
        let [a, b] = [ends[0], ends[1]];
        let count = ((b[0] - a[0]).hypot(b[1] - a[1]) / PIECE_FT).ceil().max(1.0) as usize;
        (1..=count).map(move |n| {
            let t = n as f64 / count as f64;
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        })
    });
    line.first().copied().into_iter().chain(between)
}

/// Marks `found` over the view, `faint` under something else's drawing, and says what's wrong by the
/// pointer.
pub(super) fn draw_found(
    painter: &egui::Painter,
    view: &Seen,
    found: &[Found],
    faint: bool,
    pointer: Option<egui::Pos2>,
) {
    let eye = view.shown.camera.at;
    let height = eye.y - view.ground([f64::from(eye.x), f64::from(eye.z)]) as f32;
    let far = FAR_FT.max(height.abs() * FAR_PER_HEIGHT);
    let colour = if faint { RED.gamma_multiply(FAINT) } else { RED };
    let close = |at: [f64; 2]| (at[0] as f32 - eye.x).hypot(at[1] as f32 - eye.z) <= far;
    let mut best = (NEAR_PX, None);
    let mut near = |off: f32, f: &Found| {
        if off < best.0 {
            best = (off, Some(said(f)));
        }
    };
    let pointed = pointer.filter(|_| !faint).map(|p| [p.x, p.y]);
    for f in found {
        for line in &f.lines {
            let mut last = None;
            for at in in_pieces(line) {
                let here = close(at).then(|| view.screen(at, view.ground(at))).flatten();
                if let (Some(a), Some(b)) = (last, here) {
                    painter.line_segment([pos(a), pos(b)], Stroke::new(LINE_PX, colour));
                    if let Some(p) = pointed {
                        near(to_segment(p, a, b), f);
                    }
                }
                last = here;
            }
        }
        let spots = f.spots.iter().take(MOST_RINGS).map(|&[x, y, z]| ([x, z], y));
        let alone = f.at.filter(|_| f.lines.is_empty() && f.spots.is_empty());
        for (at, y) in spots.chain(alone.map(|at| (at, view.ground(at)))) {
            let Some(s) = close(at).then(|| view.screen(at, y)).flatten() else {
                continue;
            };
            painter.circle_stroke(pos(s), RING_PX, Stroke::new(3.0, colour));
            if let Some(p) = pointed {
                near((distance(p, s) - RING_PX).max(0.0), f);
            }
        }
    }
    if let (Some(at), Some(said)) = (pointer, best.1) {
        tip(painter, at, &said);
    }
}

fn pos(p: [f32; 2]) -> egui::Pos2 {
    egui::pos2(p[0], p[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_drawn_in_pieces_and_short_ones_as_they_are() {
        let long: Vec<_> = in_pieces(&[[0.0, 0.0], [250.0, 0.0], [250.0, 50.0]]).collect();
        assert_eq!(long.len(), 5);
        assert_eq!(
            (long[0], long[3], long[4]),
            ([0.0, 0.0], [250.0, 0.0], [250.0, 50.0])
        );
        assert!(
            long.windows(2)
                .all(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]) <= 100.0)
        );
        assert_eq!(in_pieces(&[]).count(), 0);
    }
}
