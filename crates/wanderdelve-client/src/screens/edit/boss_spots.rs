//! A picked boss's spots, where its creature's phases send it to fight from: each a ring on the
//! ground with its name, joined to the boss. Its window lists the spots its phases name, each
//! placed by a click on the ground after Place, and cleared; dragging a ring moves it, as one
//! change to undo.

use serde_json::{Map, Value, json};
use wanderdelve_render::camera::Camera;

use super::overlay::PICKED;
use super::pick::Pointer;
use super::units::Adding;
use super::{EditScreen, Seen};
use crate::editor::markers::GRAB_PX;
use crate::editor::view::View as _;

/// A spot's colour, till it's held.
const SPOT: egui::Color32 = egui::Color32::from_rgb(140, 220, 255);

/// A height kept to the quarter foot.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

impl EditScreen {
    /// The picked mob's spots, by name, where each shows on the screen.
    fn boss_spot_handles(&self, camera: &Camera, rect: egui::Rect) -> Vec<(String, egui::Pos2)> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        self.boss_spots_seen(&Seen::of(camera, rect, editing))
    }

    /// Whether one of the picked boss's spots is under `px` on the screen.
    pub(super) fn boss_spot_under(&self, px: [f32; 2], view: &Seen) -> bool {
        let at = egui::pos2(px[0], px[1]);
        self.boss_spots_seen(view)
            .iter()
            .any(|(_, p)| p.distance(at) <= GRAB_PX)
    }

    /// The picked mob's spots, by name, where each shows in `view`.
    fn boss_spots_seen(&self, view: &Seen) -> Vec<(String, egui::Pos2)> {
        let Some(u) = self.unit_picked() else {
            return Vec::new();
        };
        if u.is_npc() {
            return Vec::new();
        }
        u.spots()
            .into_iter()
            .filter_map(|(name, [x, y, z])| {
                let [sx, sy] = view.screen([x, z], y)?;
                Some((name, egui::pos2(sx, sy)))
            })
            .collect()
    }

    /// A click on the ground puts the spot being placed there; a press on one of the picked
    /// boss's spots takes it, and dragging puts it on the ground under the pointer. Says whether
    /// the spots had the pointer.
    pub(super) fn boss_spot_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) -> bool {
        if let Some(Adding::Spot(name)) = &self.uniting.adding {
            let name = name.clone();
            if pointer.pressed
                && let Some(g) = pointer.ground
            {
                self.uniting.adding = None;
                self.put_boss_spot(&name, Some([g.x, g.y, g.z].map(f64::from)));
                if let Some(editing) = &mut self.editing {
                    editing.end_stroke();
                }
            }
            return true;
        }
        if pointer.pressed
            && let Some(at) = pointer.at
        {
            self.uniting.spot_held = self
                .boss_spot_handles(camera, rect)
                .into_iter()
                .find(|(_, p)| p.distance(at) <= GRAB_PX)
                .map(|h| h.0);
            return self.uniting.spot_held.is_some();
        }
        let Some(name) = self.uniting.spot_held.clone() else {
            return false;
        };
        if pointer.down
            && let Some(g) = pointer.ground
        {
            self.put_boss_spot(&name, Some([g.x, g.y, g.z].map(f64::from)));
        }
        if pointer.released {
            self.uniting.spot_held = None;
            if let Some(editing) = &mut self.editing {
                editing.end_stroke();
            }
        }
        true
    }

    /// Puts the picked boss's spot `name` at `at`, or with None takes it away.
    pub(super) fn put_boss_spot(&mut self, name: &str, at: Option<[f64; 3]>) {
        let Some(u) = self.unit_picked() else {
            return;
        };
        let mut spots = u.settings.get("spots").cloned().unwrap_or_else(|| json!({}));
        let Some(all) = spots.as_object_mut() else {
            return;
        };
        match at {
            Some(at) => {
                all.insert(name.into(), json!(at.map(quarter)));
            }
            None => {
                all.remove(name);
            }
        }
        if all.is_empty() {
            spots = Value::Null;
        }
        self.change_unit(&u.id, &Map::from_iter([("spots".into(), spots)]));
    }

    /// The picked boss's window: the spots its phases send it to, each placed or not, to place
    /// and clear. Nothing for a mob whose phases name none.
    pub(super) fn boss_spots(&mut self, ui: &mut egui::Ui, u: &wanderdelve_edit::units::Unit) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let spots = editing.unit_spots(u);
        if spots.is_empty() {
            return;
        }
        ui.separator();
        ui.label("Spots its phases send it to");
        for (name, at) in spots {
            ui.horizontal(|ui| {
                ui.label(match at {
                    Some([x, y, z]) => format!("{name}: {x:.0}, {y:.0}, {z:.0}"),
                    None => format!("{name}: not placed"),
                });
                let placing = matches!(&self.uniting.adding, Some(Adding::Spot(n)) if *n == name);
                if ui
                    .selectable_label(placing, "Place")
                    .on_hover_text("Click the ground where it goes. Drag its ring to move it.")
                    .clicked()
                {
                    self.uniting.adding = (!placing).then(|| Adding::Spot(name.clone()));
                }
                if at.is_some() && ui.button("Clear").clicked() {
                    self.put_boss_spot(&name, None);
                }
            });
        }
    }
}

/// The picked boss's spots, each a ring joined to where it stands at `from`, with its name.
pub(super) fn draw_boss_spots(
    painter: &egui::Painter,
    view: &Seen,
    u: &wanderdelve_edit::units::Unit,
    from: egui::Pos2,
    held: Option<&str>,
) {
    for (name, [x, y, z]) in u.spots() {
        let Some([sx, sy]) = view.screen([x, z], y) else {
            continue;
        };
        let at = egui::pos2(sx, sy);
        let colour = if held == Some(name.as_str()) { PICKED } else { SPOT };
        painter.line_segment([from, at], egui::Stroke::new(1.5, colour));
        painter.circle_stroke(at, 8.0, egui::Stroke::new(2.0, colour));
        painter.circle_filled(at, 3.0, colour);
        painter.text(
            at + egui::vec2(0.0, -12.0),
            egui::Align2::CENTER_BOTTOM,
            name,
            egui::FontId::proportional(12.0),
            colour,
        );
    }
}
