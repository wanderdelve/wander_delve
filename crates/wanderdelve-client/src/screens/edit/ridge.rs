//! The Ridge tool: crests laid by clicks and shaped by their points, raised live till it's done.

use wanderdelve_render::camera::Camera;

use super::pick::Pointer;
use super::{EditScreen, Seen};
use crate::editor::ridge_tool::{self, Outcome, RidgeTool};

impl EditScreen {
    /// Raises the ridge again after it changed, or takes it away when it has no peak.
    fn raise_ridge(&mut self, outcome: Outcome) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match outcome {
            Outcome::Nothing => {}
            Outcome::NewRidge => editing.end_stroke(),
            Outcome::Changed => {
                self.problem = editing.replace_stroke(self.ridge.ridge.op().as_ref()).err();
            }
        }
    }

    /// The tool's settings: how rough the crests are, and Done.
    pub(super) fn ridge_tools(&mut self, ui: &mut egui::Ui) {
        let mut roughness = self.ridge.ridge.roughness;
        let rough = ui.add(egui::Slider::new(&mut roughness, 0.0..=10.0).text("Roughness (%)"));
        let reroll = ui
            .button("New pattern")
            .on_hover_text("Jag the crests another way");
        if rough.changed() || reroll.clicked() {
            self.ridge.ridge.roughness = roughness;
            if reroll.clicked() {
                self.ridge.ridge.seed += 1;
            }
            self.raise_ridge(Outcome::Changed);
        }
        if ui
            .add_enabled(self.ridge.active(), egui::Button::new("Done"))
            .on_hover_text("Leave the ridge as plain ground")
            .clicked()
        {
            self.harden();
        }
        self.ground_checks(ui);
    }

    /// The tool's presses and drags over the view.
    pub(super) fn ridge_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        let outcome = {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen::of(camera, rect, editing);
            let hit = pointer.spot();
            let at = pointer.at.map(|p| [p.x, p.y]);
            match at {
                Some(at) if pointer.pressed => self.ridge.press(&view, at, hit),
                Some(at) if pointer.released => self.ridge.release(&view, at),
                Some(at) if pointer.down => {
                    self.ridge.drag_to(&view, at, hit);
                    Outcome::Nothing
                }
                _ if pointer.back => self.ridge.stop().1,
                _ => Outcome::Nothing,
            }
        };
        self.raise_ridge(outcome);
    }

    /// Escape stops laying the ridge, or lets go of its point. False when there was neither.
    pub(super) fn ridge_escape(&mut self) -> bool {
        let (stopped, outcome) = self.ridge.stop();
        self.raise_ridge(outcome);
        stopped
    }
}

/// The ridge over the view: its crests, its points, the one selected with its ring and handles,
/// and while points are laid, a line from the last to the pointer.
pub(super) fn draw_ridge(
    painter: &egui::Painter,
    tool: &RidgeTool,
    view: &Seen,
    pointer: Option<egui::Pos2>,
) {
    use ridge_tool::View as _;
    let pos = |p: [f32; 2]| egui::pos2(p[0], p[1]);
    let ridge = &tool.ridge;
    let crest = egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 230, 160));
    for c in &ridge.crests {
        if let (Some(a), Some(b)) = (tool.point_on_screen(view, c.a), tool.point_on_screen(view, c.b)) {
            painter.line_segment([pos(a), pos(b)], crest);
        }
    }
    if let (Some(Some(last)), Some(to)) = (tool.drawing, pointer)
        && let Some(from) = tool.point_on_screen(view, last)
    {
        painter.line_segment(
            [pos(from), to],
            egui::Stroke::new(1.5, egui::Color32::from_white_alpha(160)),
        );
    }
    let dark = egui::Stroke::new(1.5, egui::Color32::from_black_alpha(200));
    for i in 0..ridge.nodes.len() {
        let Some(p) = tool.point_on_screen(view, i) else {
            continue;
        };
        let fill = if tool.selected == Some(i) {
            egui::Color32::from_rgb(255, 200, 60)
        } else if ridge.is_end(i) {
            egui::Color32::from_rgb(170, 200, 255)
        } else {
            egui::Color32::WHITE
        };
        painter.circle(pos(p), 6.0, fill, dark);
    }
    if let Some((_, p)) = tool.ring(view) {
        painter.circle_stroke(
            pos(p),
            ridge_tool::RING_PX,
            egui::Stroke::new(3.0, egui::Color32::WHITE),
        );
    }
    if let Some((i, h)) = tool.height_handle(view)
        && let Some(p) = tool.point_on_screen(view, i)
    {
        painter.line_segment([pos(p), pos(h)], egui::Stroke::new(1.5, egui::Color32::WHITE));
        painter.rect(
            egui::Rect::from_center_size(pos(h), egui::vec2(10.0, 10.0)),
            1.0,
            egui::Color32::WHITE,
            dark,
            egui::StrokeKind::Middle,
        );
        painter.text(
            pos(h) + egui::vec2(9.0, 0.0),
            egui::Align2::LEFT_CENTER,
            format!("{:.0} ft", ridge.height(i)),
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
        );
    }
    for (c, i, side, p) in tool.side_handles(view) {
        let (spot, h) = ridge.handle_spot(c, i);
        if let Some(top) = view.screen(spot, h) {
            painter.line_segment(
                [pos(top), pos(p)],
                egui::Stroke::new(1.0, egui::Color32::from_white_alpha(140)),
            );
        }
        let angle = ridge.sides_at(c, i)[side as usize];
        painter.circle(pos(p), 5.0, egui::Color32::from_rgb(255, 210, 40), dark);
        painter.text(
            pos(p) + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{angle:.0}°"),
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
        );
    }
}
