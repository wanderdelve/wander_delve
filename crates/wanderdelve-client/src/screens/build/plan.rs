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
    /// What's dragged: where each point is in the plan, and which of its numbers are x and z.
    drag: Vec<(String, [usize; 2])>,
    /// Where a wall, floor or hole was begun, feet.
    start: Option<Vec2>,
    tool: usize,
}

fn xy(v: &Value, axis: usize) -> Option<Vec2> {
    pair(v, [0, axis])
}
fn pair(v: &Value, [x, z]: [usize; 2]) -> Option<Vec2> {
    Some(egui::vec2(v[x].as_f64()? as f32, v[z].as_f64()? as f32))
}
/// Whether a floor is worked out from pieces, which are what to change.
fn pieced(floor: &Value) -> bool {
    floor["pieces"].as_array().is_some_and(|p| !p.is_empty())
}
/// Adds the floor, or with `hole` the hole, between opposite corners `a` and `b`: a piece where the
/// floor's worked out from pieces.
fn add_rect(floor: &mut Value, hole: bool, a: Vec2, b: Vec2) {
    let (key, entry) = if pieced(floor) {
        let (lo, hi) = (a.min(b), a.max(b));
        let rect: Vec<Value> = [lo.x, lo.y, hi.x, hi.y]
            .into_iter()
            .map(|n| number_value(n as f64))
            .collect();
        (
            "pieces",
            json!({"op": if hole { "hole" } else { "add" }, "rect": rect}),
        )
    } else {
        let ring = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)].map(point);
        (if hole { "holes" } else { "areas" }, json!(ring))
    };
    if floor[key].is_null() {
        floor[key] = json!([]);
    }
    if let Some(list) = floor[key].as_array_mut() {
        list.push(entry);
    }
}
fn point(v: Vec2) -> Value {
    json!([number_value(v.x as f64), number_value(v.y as f64)])
}
impl Plan {
    /// Lets go of what's begun. Gives whether anything was.
    pub fn escape(&mut self) -> bool {
        self.start.take().is_some()
    }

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
                            // One worked out from pieces is changed by them.
                            if !pieced(f) {
                                handles.push((format!("{floor}/{field}/{i}/{j}"), [0, 1], p));
                            }
                            points.push(screen(p));
                        }
                    }
                    if points.len() > 2 {
                        painter.add(egui::Shape::closed_line(points, (2., Color32::LIGHT_BLUE)));
                    }
                }
            }
            for (i, p) in f["pieces"].as_array().into_iter().flatten().enumerate() {
                let at = format!("{floor}/pieces/{i}");
                let tint = if p["op"] == "add" {
                    Color32::LIGHT_GREEN
                } else {
                    Color32::LIGHT_RED
                };
                let corners: Vec<_> = [[0, 1], [2, 1], [2, 3], [0, 3]]
                    .into_iter()
                    .filter_map(|ends| Some((ends, pair(&p["rect"], ends)?)))
                    .collect();
                if corners.len() == 4 {
                    let ring = corners.iter().map(|(_, p)| screen(*p)).collect();
                    painter.add(egui::Shape::closed_line(ring, (1., tint)));
                    for (ends, p) in corners {
                        handles.push((format!("{at}/rect"), ends, p));
                    }
                }
                if let (Some(middle), Some(r)) = (xy(&p["circle"], 1), p["circle"][2].as_f64()) {
                    painter.circle_stroke(screen(middle), r as f32 * scale, (1., tint));
                    handles.push((format!("{at}/circle"), [0, 1], middle));
                }
                for (j, corner) in p["outline"].as_array().into_iter().flatten().enumerate() {
                    if let Some(p) = xy(corner, 1) {
                        handles.push((format!("{at}/outline/{j}"), [0, 1], p));
                    }
                }
            }
            for field in ["walls", "lines"] {
                for (i, w) in f[field].as_array().into_iter().flatten().enumerate() {
                    if let (Some(a), Some(b)) = (xy(&w["from"], 1), xy(&w["to"], 1)) {
                        painter.line_segment([screen(a), screen(b)], (4., Color32::LIGHT_GRAY));
                        for (k, p) in [("from", a), ("to", b)] {
                            handles.push((format!("{floor}/{field}/{i}/{k}"), [0, 1], p));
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
                    handles.push((format!("{base}/{i}/at"), [0, axis], p));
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
                for (path, [x, z]) in &self.drag {
                    if let Some(pair) = v.pointer_mut(path) {
                        pair[*x] = at[0].clone();
                        pair[*z] = at[1].clone();
                    }
                }
            }
            if kind == Kind::Structure && self.tool > 0 && response.clicked() && floors > 0 {
                if let Some(a) = self.start.take() {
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
                        add_rect(f, self.tool == 3, a, b);
                    }
                } else {
                    self.start = Some(feet(pos));
                }
            }
        }
        if let Some(a) = self.start
            && let Some(b) = response.hover_pos()
        {
            painter.line_segment([screen(a), b], (1., Color32::GOLD));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_drawn_is_a_piece_where_the_floor_is_made_of_pieces() {
        let (a, b) = (Vec2::new(10., 0.), Vec2::new(4., 8.));
        let mut plain = json!({"areas": []});
        add_rect(&mut plain, false, a, b);
        add_rect(&mut plain, true, a, b);
        assert_eq!(plain["areas"][0], json!([[10, 0], [4, 0], [4, 8], [10, 8]]));
        assert_eq!(plain["holes"].as_array().unwrap().len(), 1);
        assert!(plain.get("pieces").is_none());

        let mut pieces = json!({"areas": [], "pieces": [{"op": "add", "rect": [0, 0, 5, 5]}]});
        add_rect(&mut pieces, false, a, b);
        add_rect(&mut pieces, true, a, b);
        assert_eq!(pieces["pieces"][1], json!({"op": "add", "rect": [4, 0, 10, 8]}));
        assert_eq!(pieces["pieces"][2]["op"], "hole");
        assert_eq!(pieces["areas"], json!([]));
    }
}
