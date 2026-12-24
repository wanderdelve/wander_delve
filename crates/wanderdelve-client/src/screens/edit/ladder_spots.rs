//! A picked ladder's spots, where it puts climbers by its foot and by its top: each a handle on
//! the ground, dragged to where they're put, as one change to undo.

use wanderdelve_edit::ladders::Ends;
use wanderdelve_edit::placing::{Change, OwnOr};
use wanderdelve_render::camera::Camera;
use wanderdelve_source::placements::Placement;

use super::overlay::PICKED;
use super::pick::Pointer;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::GRAB_PX;
use crate::editor::picked;
use crate::editor::view::View as _;

/// A spot handle's colour, till it's held.
const SPOT: egui::Color32 = egui::Color32::from_rgb(140, 220, 255);

impl EditScreen {
    /// The ladder picked, alone, and where it stands and puts climbers.
    fn picked_ladder(&mut self) -> Option<(Placement, Ends)> {
        if self.brush.tool != Tool::Pick {
            return None;
        }
        let [p] = picked::objects(&self.pick.picked).try_into().ok()?;
        let ends = self.editing.as_mut()?.ladder_ends(&p).ok()?;
        Some((p, ends))
    }

    /// Where the picked ladder's spots show on the screen, by its foot then by its top, with the
    /// end each is by.
    fn spot_handles(&mut self, camera: &Camera, rect: egui::Rect) -> Vec<(bool, egui::Pos2, egui::Pos2)> {
        let (Some((_, ends)), Some(editing)) = (self.picked_ladder(), &self.editing) else {
            return Vec::new();
        };
        let view = Seen::of(camera, rect, editing);
        let shown = |[x, y, z]: [f64; 3]| view.screen([x, z], y).map(|[sx, sy]| egui::pos2(sx, sy));
        [
            (false, ends.foot_spot, ends.foot),
            (true, ends.top_spot, ends.top),
        ]
        .into_iter()
        .filter_map(|(top, spot, end)| Some((top, shown(spot)?, shown(end)?)))
        .collect()
    }

    /// A press on one of the picked ladder's spots takes it, and dragging puts it on the ground
    /// under the pointer. Says whether the spots had the pointer.
    pub(super) fn ladder_spot_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) -> bool {
        if pointer.pressed
            && let Some(at) = pointer.at
        {
            let near = |p: egui::Pos2| p.distance(at) <= GRAB_PX;
            self.spot_held = self
                .spot_handles(camera, rect)
                .into_iter()
                .find(|h| near(h.1))
                .map(|h| h.0);
            return self.spot_held.is_some();
        }
        let Some(top) = self.spot_held else {
            return false;
        };
        if pointer.down
            && let Some(g) = pointer.ground
        {
            self.put_spot(top, [g.x, g.y, g.z].map(f64::from), false);
        }
        if pointer.released {
            self.spot_held = None;
            if let Some(editing) = &mut self.editing {
                editing.end_stroke();
            }
        }
        true
    }

    /// Puts the picked ladder's spot by its top, or its foot, at `at`, a change to undo with those
    /// made since the last that was `done`.
    pub(super) fn put_spot(&mut self, top: bool, at: [f64; 3], done: bool) {
        let Some((p, _)) = self.picked_ladder() else {
            return;
        };
        let Some(editing) = &mut self.editing else {
            return;
        };
        let spots = editing.ladder_spot_for(&p, top, at).and_then(|spot| {
            let (foot, top) = if top {
                (None, Some(spot))
            } else {
                (Some(spot), None)
            };
            editing.ladder_spots(&p, foot, top)
        });
        match spots {
            Ok(spots) => {
                let change = Change {
                    spots: Some(OwnOr::Own(spots)),
                    ..Change::default()
                };
                self.change_picked(&change, done);
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The picked ladder's spots, each a ring on a line from the end it's by.
    pub(super) fn draw_ladder_spots(&mut self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        for (top, spot, end) in self.spot_handles(camera, rect) {
            let colour = if self.spot_held == Some(top) { PICKED } else { SPOT };
            painter.line_segment([end, spot], egui::Stroke::new(1.5, colour));
            painter.circle_stroke(spot, 8.0, egui::Stroke::new(2.0, colour));
            painter.circle_filled(spot, 3.0, colour);
            let name = if top { "top" } else { "foot" };
            painter.text(
                spot + egui::vec2(0.0, -12.0),
                egui::Align2::CENTER_BOTTOM,
                format!("climbers at its {name}"),
                egui::FontId::proportional(12.0),
                colour,
            );
        }
    }
}

#[cfg(test)]
mod tests;
