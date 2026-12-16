//! Beside the floor plan: which floor it shows, the tools, and what's picked.
use super::{Drawing, Part, Tool, Value, canvas::size_of, json, number_at};
use crate::theme;
use wanderdelve_edit::{
    catalog::Named,
    plan_moves::{floor_name, is_ship},
    plan_shapes::{WallKind, curve, line_along, reshape, restyle},
    plan_tools::{OPENINGS, Slide, WallAt, slid_opening},
    plan_walls::{number, wall_length},
};

/// What a plan's parts can wear.
#[derive(Default)]
pub(in super::super) struct Lists {
    pub themes: Vec<Named>,
    /// Opening styles for doorways and archways, and those for windows and slits.
    pub doors: Vec<Named>,
    pub windows: Vec<Named>,
}

const TOOLS: [(Tool, &str, &str); 8] = [
    (
        Tool::Select,
        "Select",
        "Click a part to pick it, and again for the piece under it. Drag a piece, its handles or an opening to change it. Drag empty ground to look around.",
    ),
    (Tool::Rectangle, "Rectangle", "Drag from corner to corner."),
    (Tool::Circle, "Circle", "Drag out from the middle."),
    (
        Tool::Outline,
        "Outline",
        "Click each corner, then the first again. Click the last again to start over.",
    ),
    (Tool::Wall, "Wall", "Drag from one end to the other."),
    (
        Tool::Opening,
        "Opening",
        "Click a wall for one of the usual width, or drag along it.",
    ),
    (
        Tool::Room,
        "Room",
        "Click each corner, then the first again. Click inside a room to pick it.",
    ),
    (
        Tool::Entrance,
        "Entrance",
        "Click the ground floor's edge where the main way in is.",
    ),
];

/// A drop-down of `choices` by id, with its words beside it. Gives what's newly picked.
fn pick(ui: &mut egui::Ui, label: &str, held: &str, choices: &[(String, String)]) -> Option<String> {
    let shown = choices.iter().find(|(id, _)| id == held);
    let mut picked = None;
    egui::ComboBox::from_label(label)
        .selected_text(shown.map_or(held, |(_, name)| name))
        .show_ui(ui, |ui| {
            for (id, name) in choices {
                if ui.selectable_label(id == held, name).clicked() && id != held {
                    picked = Some(id.clone());
                }
            }
        });
    picked
}

/// A drop-down setting `v[key]` to one of `named`, or leaving it out for `none`.
fn pick_named(ui: &mut egui::Ui, label: &str, v: &mut Value, key: &str, none: &str, named: &[Named]) {
    let mut choices = vec![(String::new(), none.to_owned())];
    choices.extend(named.iter().map(|n| (n.id.clone(), n.name.clone())));
    let held = v[key].as_str().unwrap_or_default().to_owned();
    if let Some(id) = pick(ui, label, &held, &choices) {
        if !id.is_empty() {
            v[key] = json!(id);
        } else if let Some(o) = v.as_object_mut() {
            o.remove(key);
        }
    }
}

/// A number of feet, on the half foot. Gives what it's changed to.
fn feet(ui: &mut egui::Ui, label: &str, held: f64, range: std::ops::RangeInclusive<f64>) -> Option<f64> {
    let mut n = held;
    ui.horizontal(|ui| {
        let words = ui.label(label);
        let drag = egui::DragValue::new(&mut n).range(range).speed(0.1).suffix(" ft");
        ui.add(drag).labelled_by(words.id);
    });
    let n = (n * 2.).round() / 2.;
    (n != held).then_some(n)
}

impl Drawing {
    pub(super) fn panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, lists: &Lists) {
        let Some(n) = self.index(plan) else {
            ui.label("This plan has no floors.");
            return;
        };
        let floors: Vec<(String, String)> = plan["floors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| f.get("passage").is_none())
            .map(|f| {
                let id = f["id"].as_str().unwrap_or_default();
                (
                    id.to_owned(),
                    format!("{} at {} ft", floor_name(f), number_at(f, "y")),
                )
            })
            .collect();
        let here = plan["floors"][n]["id"].as_str().unwrap_or_default().to_owned();
        if let Some(id) = pick(ui, "Floor", &here, &floors) {
            self.show_floor(&id);
            return;
        }
        if floors.len() > 1 {
            let mut others = vec![(String::new(), "Nothing".to_owned())];
            others.extend(floors.into_iter().filter(|(id, _)| *id != here));
            let held = if self.behind == here { "" } else { &self.behind };
            if let Some(id) = pick(ui, "Shown behind", held, &others) {
                self.behind = id;
            }
        }
        if ui.button("Fit in view").clicked() {
            self.scale = None;
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (tool, name, _) in TOOLS {
                if tool == Tool::Entrance && is_ship(plan) {
                    continue;
                }
                if ui.selectable_label(self.tool == tool, name).clicked() {
                    self.take_up(tool);
                }
            }
        });
        if matches!(self.tool, Tool::Rectangle | Tool::Circle | Tool::Outline) {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.cut, false, "Add floor");
                ui.selectable_value(&mut self.cut, true, "Cut away");
            });
        }
        if self.tool == Tool::Opening {
            ui.horizontal_wrapped(|ui| {
                for (kind, name, _) in OPENINGS {
                    ui.selectable_value(&mut self.opening, kind, name);
                }
            });
        }
        if let Some((_, _, hint)) = TOOLS.iter().find(|t| t.0 == self.tool) {
            ui.label(theme::muted(*hint));
        }
        ui.label(theme::muted(
            "Scroll to zoom. Drag with the right button to look around.",
        ));
        if let Some(note) = &self.note {
            ui.colored_label(egui::Color32::LIGHT_RED, note);
        }
        ui.separator();
        match self.picked {
            Some(Part::Piece(k)) => self.piece_panel(ui, plan, n, k),
            Some(Part::Wall(at)) => self.wall_panel(ui, plan, n, at),
            Some(Part::Opening(at, k)) => self.opening_panel(ui, plan, (at, k), lists),
            Some(Part::Room(k)) => {
                let room = &mut plan["floors"][n]["rooms"][k];
                ui.strong("Picked room");
                let mut name = room["name"].as_str().unwrap_or_default().to_owned();
                let label = ui.label("Room name");
                if ui.text_edit_singleline(&mut name).labelled_by(label.id).changed() {
                    if !name.is_empty() {
                        room["name"] = json!(name);
                    } else if let Some(o) = room.as_object_mut() {
                        o.remove("name");
                    }
                }
                pick_named(ui, "Room theme", room, "theme", "The floor's", &lists.themes);
            }
            None => {
                ui.label(theme::muted("Nothing picked."));
            }
        }
        if self.picked.is_some() && ui.button("Take away (Delete)").clicked() {
            self.remove_picked(plan);
        }
        let rooms = plan["floors"][n]["rooms"].as_array().map_or(0, Vec::len);
        if rooms > 0 {
            ui.separator();
            ui.strong("Rooms");
            for k in 0..rooms {
                let name = &plan["floors"][n]["rooms"][k]["name"];
                let name = name.as_str().map_or(format!("Room {}", k + 1), Into::into);
                let here = self.picked == Some(Part::Room(k));
                if ui.selectable_label(here, name).clicked() {
                    self.picked = Some(Part::Room(k));
                }
            }
        }
    }

    fn piece_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, n: usize, k: usize) {
        let piece = &plan["floors"][n]["pieces"][k];
        ui.strong("Picked piece");
        if let Some(size) = size_of(piece) {
            ui.label(size);
        }
        let mut op = piece["op"].as_str().unwrap_or_default().to_owned();
        let was = op.clone();
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in [("add", "Adds floor"), ("cut", "Cuts it away"), ("hole", "Hole")] {
                ui.selectable_value(&mut op, kind.to_owned(), name);
            }
        });
        if op != was {
            self.shape(plan, |f| {
                let piece = &mut f["pieces"][k];
                piece["op"] = json!(op);
                if op != "hole"
                    && let Some(o) = piece.as_object_mut()
                {
                    o.remove("rail");
                }
            });
        }
    }

    fn wall_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, n: usize, at: WallAt) {
        let Some(w) = at.of(plan).cloned() else { return };
        ui.strong("Picked wall");
        ui.label(format!("{} ft long", (wall_length(&w) * 10.).round() / 10.));
        if at.floor != n {
            let keeper = floor_name(&plan["floors"][at.floor]);
            ui.label(format!(
                "{keeper} keeps this wall for both floors. Change it there."
            ));
            return;
        }
        let was = WallKind::of(&w);
        let mut kind = was;
        ui.horizontal(|ui| {
            for (k, name) in [
                (WallKind::Full, "Full wall"),
                (WallKind::Low, "Low wall"),
                (WallKind::Rail, "Rail"),
            ] {
                ui.selectable_value(&mut kind, k, name);
            }
        });
        // A floor drawn before it had lines gets them from its walls.
        let mut lined = plan["floors"][n].clone();
        let lined = reshape(&mut lined, |_| {}).map(|()| lined);
        let bent = |v: &Value| v["curved"] == true || number_at(v, "arc") != 0.;
        let was_curved = lined
            .ok()
            .and_then(|f| line_along(&f, &w).map(bent))
            .unwrap_or_else(|| bent(&w));
        let mut curved = was_curved;
        ui.checkbox(&mut curved, "Curved");
        if curved {
            ui.label(theme::muted("Drag its middle to bend it."));
        }
        let changed = if kind != was {
            self.shape(plan, |f| restyle(f, &w, kind))
        } else {
            curved != was_curved && self.shape(plan, |f| curve(f, &w, curved))
        };
        if changed {
            self.pick_wall(plan, n, &w);
        }
    }

    fn opening_panel(
        &mut self,
        ui: &mut egui::Ui,
        plan: &mut Value,
        (at, k): (WallAt, usize),
        lists: &Lists,
    ) {
        let Some(w) = at.of(plan).cloned() else { return };
        let Some(was) = w["openings"].get(k) else { return };
        let mut o = was.clone();
        let mut kind = o["kind"].as_str().unwrap_or_default().to_owned();
        ui.strong("Picked opening");
        let kinds = OPENINGS.map(|(id, name, _)| (id.to_owned(), name.to_owned()));
        if let Some(id) = pick(ui, "Kind", &kind, &kinds) {
            kind = id;
        }
        let glazed = |kind: &str| matches!(kind, "window" | "slit");
        if kind != o["kind"] {
            let sill = OPENINGS.iter().find(|x| x.0 == kind).map_or(0., |x| x.2[1]);
            let fields = o.as_object_mut().expect("an opening's an object");
            // Styles are for doors or for windows, and a door is only a doorway's.
            fields.remove("style");
            fields.remove("door");
            fields.remove("glass");
            if sill > 0. {
                fields.insert("sill".into(), number(sill));
            } else {
                fields.remove("sill");
            }
            if kind == "window" {
                fields.insert("glass".into(), json!(true));
            }
            fields.insert("kind".into(), json!(kind));
        }
        let (along, width) = (number_at(&o, "along"), number_at(&o, "width"));
        if let Some(wide) = feet(ui, "Width", width, 0.5..=200.)
            && let Some(slid) = slid_opening(&w, k, Slide::Far, along + wide)
        {
            o["width"] = slid["width"].clone();
        }
        if let Some(high) = feet(ui, "Opening height", number_at(&o, "height"), 0.5..=100.) {
            o["height"] = number(high);
        }
        if glazed(&kind) {
            if let Some(sill) = feet(ui, "Sill", number_at(&o, "sill"), 0.0..=100.) {
                o["sill"] = number(sill);
            }
            let mut glass = o["glass"] == true;
            if ui.checkbox(&mut glass, "Glass").changed() {
                o["glass"] = json!(glass);
            }
        }
        if kind != "gap" {
            let styles = if glazed(&kind) {
                &lists.windows
            } else {
                &lists.doors
            };
            pick_named(ui, "Style", &mut o, "style", "Its theme's", styles);
        }
        if o != *was
            && let Some(wall) = at.of_mut(plan)
        {
            wall["openings"][k] = o;
        }
    }
}
