//! What's built in on a floor, its objects and lights: placed, dragged and changed.
use super::panel::{amount, feet, pick};
use super::{DRAWN, Drag, Drawing, Lists, PICKED, Part, Point, Tool, Value, json, number_at};
use crate::theme;
use egui::{FontId, Painter};
use wanderdelve_edit::{
    plan_decor::{LIGHTS, hung, new_light, outline_of, relit, stood, yaw},
    plan_walls::number,
};

/// The most objects listed to pick from at once.
const LISTED: usize = 60;

/// What the Object and Light tools place.
pub(in super::super) struct Arming {
    /// The object placed next, with its turn and scale, and its size once it's been read. Null for
    /// none.
    pub object: Value,
    light: &'static str,
    find: String,
    /// Whether an object by a wall backs onto it.
    against: bool,
}

impl Default for Arming {
    fn default() -> Self {
        Self {
            object: Value::Null,
            light: "sconce",
            find: String::new(),
            against: true,
        }
    }
}

/// An object's turn as it's seen from above, degrees clockwise from facing down the plan.
fn turned(o: &Value) -> f64 {
    (-number_at(o, "yaw").to_degrees()).rem_euclid(360.).round() % 360.
}

/// Turn and scale, for an object placed or to be.
fn fit_panel(ui: &mut egui::Ui, o: &mut Value) {
    let was = turned(o);
    let mut turn = amount(ui, "Turned", was, 0.0..=359., "°");
    if ui.button("Turn a quarter").clicked() {
        turn = Some((was + 90.) % 360.);
    }
    if let Some(turn) = turn {
        o["yaw"] = yaw((-turn).to_radians());
    }
    let scale = o["scale"].as_f64().unwrap_or(1.);
    if let Some(scale) = amount(ui, "Scale", scale, 0.25..=5., "×") {
        o["scale"] = number(scale);
    }
}

impl Drawing {
    /// Reads the size of the object to be placed, once it's been chosen.
    pub fn sized(&mut self, read: impl FnOnce(&str) -> Result<Value, String>) {
        let o = &mut self.arming.object;
        let Some(kind) = o["type"].as_str().filter(|_| o["footprint"].is_null()) else {
            return;
        };
        match read(kind) {
            Ok(made) => {
                o["footprint"] = made["footprint"].clone();
                o["height"] = made["height"].clone();
            }
            Err(why) => {
                *o = Value::Null;
                self.note = Some(why);
            }
        }
    }

    /// What the Object or Light tool would put at `p`.
    fn ghost(&self, plan: &Value, n: usize, p: Point) -> Option<Value> {
        let looks = self.looks;
        match self.tool {
            Tool::Light => new_light(plan, n, self.arming.light, p, looks),
            Tool::Object => {
                let o = &self.arming.object;
                let ready = !o["footprint"].is_null();
                ready.then(|| stood(plan, n, o, p, self.arming.against, looks))
            }
            _ => None,
        }
    }

    /// Puts what the tool holds at `p`.
    pub(super) fn furnish(&mut self, plan: &mut Value, n: usize, p: Point) {
        let Some(new) = self.ghost(plan, n, p) else {
            self.note = Some(match self.tool {
                Tool::Light => "A sconce goes on a wall.".into(),
                _ => "Choose an object first.".into(),
            });
            return;
        };
        let key = if self.tool == Tool::Light {
            "lights"
        } else {
            "objects"
        };
        let mut k = 0;
        let added = self.change(plan, |plan, n| {
            let f = &mut plan["floors"][n];
            if !f[key].is_array() {
                f[key] = json!([]);
            }
            let all = f[key].as_array_mut().ok_or("no list")?;
            k = all.len();
            all.push(new);
            Ok(())
        });
        if added {
            let lit = self.tool == Tool::Light;
            self.picked = Some(if lit { Part::Light(k) } else { Part::Object(k) });
        }
    }

    /// An object or light as it's being dragged from where it was held to `p`.
    fn carried(&self, plan: &Value, n: usize, drag: &Drag, p: Point) -> Option<(&'static str, usize, Value)> {
        let f = &plan["floors"][n];
        let to = |v: &Value, from: Point| {
            let at = [v["at"][0].as_f64()?, v["at"][1].as_f64()?];
            Some([0, 1].map(|i| at[i] + p[i] - from[i]))
        };
        match *drag {
            Drag::Object(k, from) => {
                let o = f["objects"].get(k)?;
                let moved = stood(plan, n, o, to(o, from)?, self.arming.against, self.looks);
                Some(("objects", k, moved))
            }
            Drag::Light(k, from) => {
                let l = f["lights"].get(k)?;
                Some(("lights", k, hung(plan, n, l, to(l, from)?, self.looks)?))
            }
            _ => None,
        }
    }

    /// Puts down what's been dragged to `p`.
    pub(super) fn put_down(&mut self, plan: &mut Value, n: usize, drag: &Drag, p: Point) {
        match self.carried(plan, n, drag, p) {
            Some((key, k, moved)) => {
                self.change(plan, |plan, n| {
                    plan["floors"][n][key][k] = moved;
                    Ok(())
                });
            }
            None => self.note = Some("A sconce goes on a wall.".into()),
        }
    }

    /// The object to place, or the kind of light.
    pub(super) fn arming_panel(&mut self, ui: &mut egui::Ui, lists: &Lists) {
        if self.tool == Tool::Light {
            ui.horizontal_wrapped(|ui| {
                for (kind, name, _) in LIGHTS {
                    ui.selectable_value(&mut self.arming.light, kind, name);
                }
            });
            return;
        }
        let label = ui.label("Find an object");
        ui.text_edit_singleline(&mut self.arming.find)
            .labelled_by(label.id);
        let needle = self.arming.find.trim().to_lowercase();
        let held = self.arming.object["type"].as_str().unwrap_or_default().to_owned();
        let mut found = lists
            .objects
            .iter()
            .filter(|o| format!("{} {}", o.name, o.id).to_lowercase().contains(&needle));
        egui::ScrollArea::vertical()
            .id_salt("objects")
            .max_height(180.)
            .show(ui, |ui| {
                for o in found.by_ref().take(LISTED) {
                    let picked = ui.push_id(&o.id, |ui| ui.selectable_label(held == o.id, &o.name));
                    if picked.inner.on_hover_text(&o.id).clicked() {
                        self.note = None;
                        let mut next = json!({"type": o.id, "yaw": 0, "scale": 1});
                        for key in ["yaw", "scale"] {
                            if let Some(v) = self.arming.object.get(key) {
                                next[key] = v.clone();
                            }
                        }
                        self.arming.object = next;
                    }
                }
            });
        let more = found.count();
        if more > 0 {
            ui.label(theme::muted(format!(
                "And {more} more. Type to narrow them down."
            )));
        }
        ui.checkbox(&mut self.arming.against, "Back onto walls");
        if !self.arming.object.is_null() {
            fit_panel(ui, &mut self.arming.object);
        }
    }

    pub(super) fn object_panel(
        &mut self,
        ui: &mut egui::Ui,
        plan: &mut Value,
        n: usize,
        k: usize,
        lists: &Lists,
    ) {
        let Some(o) = plan["floors"][n]["objects"].get_mut(k) else {
            return;
        };
        let kind = o["type"].as_str().unwrap_or_default();
        let name = lists.objects.iter().find(|x| x.id == kind);
        ui.strong(format!("Picked {}", name.map_or(kind, |x| &x.name)));
        let was = number_at(o, "up");
        if let Some(up) = amount(ui, "Up off the floor", was, -100.0..=100., " ft") {
            o["up"] = number(up);
        }
        fit_panel(ui, o);
        ui.checkbox(&mut self.arming.against, "Back onto walls");
    }

    pub(super) fn light_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, n: usize, k: usize) {
        let Some(was) = plan["floors"][n]["lights"].get(k).cloned() else {
            return;
        };
        ui.strong("Picked light");
        let kinds = LIGHTS.map(|(id, name, _)| (id.to_owned(), name.to_owned()));
        let held = was["kind"].as_str().unwrap_or_default();
        if let Some(kind) = pick(ui, "Kind of light", held, &kinds) {
            match relit(plan, n, &was, &kind, self.looks) {
                Some(l) => plan["floors"][n]["lights"][k] = l,
                None => self.note = Some("A sconce goes on a wall.".into()),
            }
            return;
        }
        if let Some(up) = feet(ui, "Up off the floor", number_at(&was, "up"), 0.0..=100.) {
            plan["floors"][n]["lights"][k]["up"] = number(up);
        }
    }

    fn paint_object(&self, painter: &Painter, o: &Value, tint: egui::Color32, wide: f32) {
        if let Some((ring, front)) = outline_of(o) {
            self.ring(painter, &ring, (wide, tint));
            // Which way it faces.
            painter.circle_filled(self.screen(front), wide + 1., tint);
        }
    }

    fn paint_light(&self, painter: &Painter, l: &Value, tint: egui::Color32) {
        let (Some(x), Some(z)) = (l["at"][0].as_f64(), l["at"][1].as_f64()) else {
            return;
        };
        let at = self.screen([x, z]);
        painter.circle_filled(at, 4., tint);
        painter.circle_stroke(at, 7., (1.5, tint));
        if l["kind"] == "sconce" {
            let (s, c) = number_at(l, "yaw").to_radians().sin_cos();
            let out = egui::vec2(s as f32, c as f32);
            painter.line_segment([at + out * 7., at + out * 14.], (1.5, tint));
        }
    }

    /// Draws a floor's objects and lights, and what's being placed or dragged.
    pub(super) fn paint_decor(&self, painter: &Painter, plan: &Value, n: usize, lists: &Lists) {
        let f = &plan["floors"][n];
        let at = self.pointer.map(|(exact, _)| exact);
        let carried = self
            .drag
            .as_ref()
            .zip(at)
            .and_then(|(drag, p)| self.carried(plan, n, drag, p));
        let is_carried = |key: &str, k: usize| carried.as_ref().is_some_and(|c| c.0 == key && c.1 == k);
        for (k, o) in f["objects"].as_array().into_iter().flatten().enumerate() {
            if !is_carried("objects", k) {
                let here = self.picked == Some(Part::Object(k));
                let (tint, wide) = if here { (PICKED, 2.) } else { (theme::MUTED, 1.5) };
                self.paint_object(painter, o, tint, wide);
            }
        }
        for (k, l) in f["lights"].as_array().into_iter().flatten().enumerate() {
            if !is_carried("lights", k) {
                let here = self.picked == Some(Part::Light(k));
                self.paint_light(painter, l, if here { PICKED } else { DRAWN });
            }
        }
        let ghost = || Some((self.tool == Tool::Light, self.ghost(plan, n, at?)?));
        let shown = carried.map(|(key, _, v)| (key == "lights", v));
        match shown.or_else(ghost) {
            Some((true, l)) => self.paint_light(painter, &l, PICKED),
            Some((false, o)) => self.paint_object(painter, &o, DRAWN, 2.),
            None => {}
        }
        // What the pointer's over is named.
        if self.drag.is_none()
            && self.tool == Tool::Select
            && let Some(p) = at
            && let Some(k) = wanderdelve_edit::plan_decor::object_at(f, p, 0.)
        {
            let kind = f["objects"][k]["type"].as_str().unwrap_or_default();
            let name = lists.objects.iter().find(|x| x.id == kind);
            let name = name.map_or(kind, |x| &x.name).to_owned();
            let spot = self.screen(p) + egui::vec2(14., 14.);
            painter.text(
                spot,
                egui::Align2::LEFT_TOP,
                name,
                FontId::proportional(14.),
                theme::TEXT,
            );
        }
    }
}
