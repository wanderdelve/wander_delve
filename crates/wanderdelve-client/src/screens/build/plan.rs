//! An object or a template from above, with what's in it dragged by its middle, on the quarter foot.
use super::{Kind, Value, word};
use crate::form::number_value;
use egui::{Color32, Pos2, Vec2};

/// How fine the places things go are, feet.
const SNAP_FT: f32 = 0.25;

#[derive(Default)]
pub(super) struct Plan {
    pub editing: bool,
    centre: Vec2,
    /// Where what's dragged is in the plan, and which of its numbers is z.
    drag: Option<(String, usize)>,
}

/// A place's x and z, its z being number `z` of it.
fn xz(v: &Value, z: usize) -> Option<Vec2> {
    Some(egui::vec2(v[0].as_f64()? as f32, v[z].as_f64()? as f32))
}

impl Plan {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
        v: &mut Value,
        kind: Kind,
        zoom: f32,
    ) {
        let scale = rect.width().min(rect.height()) * zoom / if kind == Kind::Object { 12. } else { 48. };
        let centre = rect.center() + self.centre;
        let screen = |p: Vec2| centre + p * scale;
        let feet = |p: Pos2| ((p - centre) / (scale * SNAP_FT)).round() * SNAP_FT;
        let painter = ui.painter_at(rect);
        let step = if kind == Kind::Object { 1. } else { 4. };
        for i in -40..=40 {
            let offset = step * i as f32 * scale;
            let tint = if i == 0 {
                Color32::GRAY
            } else {
                Color32::from_white_alpha(25)
            };
            painter.vline(centre.x + offset, rect.y_range(), (1., tint));
            painter.hline(rect.x_range(), centre.y + offset, (1., tint));
        }
        let mut handles = vec![];
        // An object stands on what's under it, so it's placed without a height.
        for (key, z) in [("pieces", 2), ("objects", 1), ("structures", 2), ("slabs", 2)] {
            for (i, item) in v[key].as_array().into_iter().flatten().enumerate() {
                let Some(p) = xz(&item["at"], z) else { continue };
                let name = if key == "structures" { "structure" } else { "type" };
                painter.text(
                    screen(p) + egui::vec2(6., -4.),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{} {}", i + 1, word(item, name)),
                    egui::FontId::default(),
                    Color32::WHITE,
                );
                if let Some(size) = xz(&item["size"], 2) {
                    painter.rect_stroke(
                        egui::Rect::from_center_size(screen(p), size.abs() * scale),
                        0.,
                        (1., Color32::LIGHT_GREEN),
                        egui::StrokeKind::Inside,
                    );
                }
                handles.push(((format!("/{key}/{i}/at"), z), p));
            }
        }
        for (_, p) in &handles {
            painter.circle_filled(screen(*p), 4., Color32::LIGHT_BLUE);
        }
        if let Some(pos) = response.interact_pointer_pos() {
            if response.drag_started() {
                let at = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                let gap = |p: &Vec2| screen(*p).distance(at);
                self.drag = handles
                    .iter()
                    .filter(|(_, p)| gap(p) < 12.)
                    .min_by(|a, b| gap(&a.1).total_cmp(&gap(&b.1)))
                    .map(|(held, _)| held.clone());
            }
            if response.dragged() {
                let at = feet(pos);
                match &self.drag {
                    Some((path, z)) => {
                        if let Some(held) = v.pointer_mut(path) {
                            held[0] = number_value(at.x as f64);
                            held[*z] = number_value(at.y as f64);
                        }
                    }
                    None => self.centre += response.drag_delta(),
                }
            }
        }
        ui.label(format!(
            "Grid {step} ft. Drag a point to move it or empty space to pan."
        ));
    }
}
