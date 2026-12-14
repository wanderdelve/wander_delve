//! A floor plan with draggable anchors. Coordinates in a floor are whole feet.
//! Pieces and template furniture use quarter feet.
use super::{Kind, Value, json, word};
use crate::form::number_value;
use egui::{Color32, Pos2, Vec2};

#[derive(Default)]
pub(super) struct Plan {
    pub editing: bool,
    floor: usize,
    centre: Vec2,
    drag: Vec<(String, usize)>,
    start: Option<Pos2>,
    tool: usize,
}

fn xy(v: &Value, axis: usize) -> Option<Vec2> {
    Some(egui::vec2(v[0].as_f64()? as f32, v[axis].as_f64()? as f32))
}
fn point(v: Vec2) -> Value {
    json!([number_value(v.x as f64), number_value(v.y as f64)])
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
        let floors = v["floors"].as_array().map_or(0, Vec::len);
        self.floor = self.floor.min(floors.saturating_sub(1));
        let scale = rect.width().min(rect.height()) * zoom / if kind == Kind::Object { 12. } else { 48. };
        let centre = rect.center() + self.centre;
        let screen = |p: Vec2| centre + p * scale;
        let snap = if kind == Kind::Structure { 1. } else { 0.25 };
        let feet = |p: Pos2| ((p - centre) / (scale * snap)).round() * snap;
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
        let floor = format!("/floors/{}", self.floor);
        if kind == Kind::Structure
            && let Some(f) = v.pointer(&floor)
        {
            for field in ["areas", "holes"] {
                for (i, ring) in f[field].as_array().into_iter().flatten().enumerate() {
                    let mut points = vec![];
                    for (j, corner) in ring.as_array().into_iter().flatten().enumerate() {
                        if let Some(p) = xy(corner, 1) {
                            handles.push((format!("{floor}/{field}/{i}/{j}"), 1, p));
                            points.push(screen(p));
                        }
                    }
                    if points.len() > 2 {
                        painter.add(egui::Shape::closed_line(points, (2., Color32::LIGHT_BLUE)));
                    }
                }
            }
            for field in ["walls", "lines"] {
                for (i, w) in f[field].as_array().into_iter().flatten().enumerate() {
                    if let (Some(a), Some(b)) = (xy(&w["from"], 1), xy(&w["to"], 1)) {
                        painter.line_segment([screen(a), screen(b)], (4., Color32::LIGHT_GRAY));
                        for (k, p) in [("from", a), ("to", b)] {
                            handles.push((format!("{floor}/{field}/{i}/{k}"), 1, p));
                        }
                        for door in w["openings"].as_array().into_iter().flatten() {
                            let start =
                                a + (b - a).normalized() * door["along"].as_f64().unwrap_or(0.) as f32;
                            let end =
                                start + (b - a).normalized() * door["width"].as_f64().unwrap_or(0.) as f32;
                            painter.line_segment([screen(start), screen(end)], (5., Color32::GOLD));
                        }
                    }
                }
            }
        }
        for (key, axis) in [("pieces", 2), ("objects", 1), ("structures", 2), ("slabs", 2)] {
            let base = if kind == Kind::Structure {
                format!("{floor}/{key}")
            } else {
                format!("/{key}")
            };
            for (i, item) in v
                .pointer(&base)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                if let Some(p) = xy(&item["at"], axis) {
                    let label = if key == "structures" {
                        word(item, "structure")
                    } else {
                        word(item, "type")
                    };
                    painter.text(
                        screen(p) + egui::vec2(6., -4.),
                        egui::Align2::LEFT_BOTTOM,
                        format!("{} {label}", i + 1),
                        egui::FontId::default(),
                        Color32::WHITE,
                    );
                    if let Some(size) = xy(&item["size"], 2) {
                        painter.rect_stroke(
                            egui::Rect::from_center_size(screen(p), size.abs() * scale),
                            0.,
                            (1., Color32::LIGHT_GREEN),
                            egui::StrokeKind::Inside,
                        );
                    }
                    handles.push((format!("{base}/{i}/at"), axis, p));
                }
            }
        }
        for (_, _, p) in &handles {
            painter.circle_filled(screen(*p), 4., Color32::LIGHT_BLUE);
        }
        if let Some(pos) = response.interact_pointer_pos() {
            if response.drag_started() {
                self.drag.clear();
                let at = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                if let Some((path, axis, hit)) = handles
                    .iter()
                    .filter(|(_, _, p)| screen(*p).distance(at) < 12.)
                    .min_by(|a, b| screen(a.2).distance(at).total_cmp(&screen(b.2).distance(at)))
                {
                    if kind == Kind::Structure && !path.contains("/objects/") {
                        self.drag.extend(
                            handles
                                .iter()
                                .filter(|(k, _, p)| *p == *hit && !k.contains("/objects/"))
                                .map(|(k, a, _)| (k.clone(), *a)),
                        );
                    } else {
                        self.drag.push((path.clone(), *axis));
                    }
                }
            }
            if response.dragged() {
                if self.drag.is_empty() {
                    self.centre += response.drag_delta();
                }
                let at = point(feet(pos));
                for (path, axis) in &self.drag {
                    if let Some(pair) = v.pointer_mut(path) {
                        pair[0] = at[0].clone();
                        pair[*axis] = at[1].clone();
                    }
                }
            }
            if kind == Kind::Structure && self.tool > 0 && response.clicked() && floors > 0 {
                if let Some(a) = self.start.take() {
                    let a = feet(a);
                    let b = feet(pos);
                    let f = &mut v["floors"][self.floor];
                    if self.tool == 1 && a != b {
                        let key = if f["lines"].is_array() { "lines" } else { "walls" };
                        if f[key].is_null() {
                            f[key] = json!([]);
                        }
                        if let Some(w) = f[key].as_array_mut() {
                            w.push(json!({"from":point(a),"to":point(b)}));
                        }
                    } else if self.tool > 1 && a.x != b.x && a.y != b.y {
                        let key = if self.tool == 2 { "areas" } else { "holes" };
                        if f[key].is_null() {
                            f[key] = json!([]);
                        }
                        if let Some(r) = f[key].as_array_mut() {
                            r.push(json!([
                                point(a),
                                point(Vec2::new(b.x, a.y)),
                                point(b),
                                point(Vec2::new(a.x, b.y))
                            ]));
                        }
                    }
                } else {
                    self.start = Some(pos);
                }
            }
        }
        if let Some(a) = self.start
            && let Some(b) = response.hover_pos()
        {
            painter.line_segment([a, b], (1., Color32::GOLD));
        }
        if kind == Kind::Structure {
            ui.horizontal_wrapped(|ui| {
                for i in 0..floors {
                    if ui
                        .selectable_value(&mut self.floor, i, word(&v["floors"][i], "id"))
                        .clicked()
                    {
                        self.start = None;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["Move", "Wall", "Floor rectangle", "Hole"].iter().enumerate() {
                    if ui.selectable_value(&mut self.tool, i, *name).clicked() {
                        self.start = None;
                    }
                }
            });
            if self.tool != 0 {
                ui.label("Click two ends or opposite corners.");
            }
        }
        ui.label(format!(
            "Grid {step} ft. Drag a point to move it or empty space to pan."
        ));
    }
}
