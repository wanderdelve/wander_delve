//! Beside a template being arranged: what's in it, the tools, and what's picked.
use super::super::drawing::{Lists, amount, find_in};
use super::{Arranging, Catalog, Part, Stand, TURN_SNAP_DEG, Tool, Value};
use crate::{editor::object_tool::SIZES, theme};
use wanderdelve_edit::{naming::Named, plan_walls::number};

const TOOLS: [(Tool, &str, &str); 3] = [
    (
        Tool::Select,
        "Select",
        "Click a part to pick it and drag it to move it. Its arrows and ring move, raise and turn it.",
    ),
    (
        Tool::Object,
        "Object",
        "Choose one, then click the lawn or a slab to put it there. C and V turn it.",
    ),
    (
        Tool::Structure,
        "Structure",
        "Choose one, then click the lawn to put it there. C and V turn it.",
    ),
];

fn count(v: &Value, key: &str, word: &str) -> String {
    let n = v[key].as_array().map_or(0, Vec::len);
    crate::screens::widgets::count(n, word)
}

fn named<'a>(all: &'a [Named], id: &'a str) -> &'a str {
    all.iter().find(|n| n.id == id).map_or(id, |n| &n.name)
}

/// A turn in degrees, the way an object's goes, with buttons for a step each way. Gives what it's
/// changed to. It's shown clockwise from above, as everything placed is.
fn turn_panel(ui: &mut egui::Ui, held: f64) -> Option<f64> {
    let other_way = |deg: f64| (360. - deg).rem_euclid(360.);
    let mut turn = amount(ui, "Turned", other_way(held), 0.0..=359.99, "°").map(other_way);
    ui.horizontal(|ui| {
        for (name, by) in [("Turn left", TURN_SNAP_DEG), ("Turn right", -TURN_SNAP_DEG)] {
            if ui.button(name).clicked() {
                turn = Some((held + by).rem_euclid(360.));
            }
        }
    });
    turn
}

impl Arranging {
    pub(super) fn panel(
        &mut self,
        ui: &mut egui::Ui,
        c: &mut Catalog,
        stand: Option<&Stand>,
        v: &mut Value,
        lists: &Lists,
    ) {
        ui.label(format!(
            "{}, {}, {}",
            count(v, "slabs", "slab"),
            count(v, "objects", "object"),
            count(v, "structures", "structure")
        ));
        for problem in stand.into_iter().flat_map(|s| &s.missing) {
            ui.colored_label(egui::Color32::LIGHT_RED, problem);
        }
        let older = stand.map_or(&[][..], |s| &s.older);
        if !older.is_empty() {
            ui.label(match older.len() {
                1 => "1 structure is an older version.".to_owned(),
                n => format!("{n} structures are older versions."),
            });
            let all = ui.button("Upgrade all");
            if all
                .on_hover_text("Puts each on its structure's latest version, standing where it did.")
                .clicked()
            {
                let which: Vec<usize> = older.iter().map(|o| o.index).collect();
                c.upgrade_in(v, &which);
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (tool, name, _) in TOOLS {
                if ui.selectable_label(self.tool == tool, name).clicked() {
                    self.take_up(tool);
                }
            }
        });
        if let Some((.., how)) = TOOLS.iter().find(|t| t.0 == self.tool) {
            ui.label(theme::muted(*how));
        }
        if let Some(note) = &self.note {
            ui.colored_label(egui::Color32::LIGHT_RED, note);
        }
        ui.separator();
        match self.tool {
            Tool::Select => self.picked_panel(ui, c, stand, v, lists),
            Tool::Object => self.object_panel(ui, c.slug(), lists),
            Tool::Structure => {
                if let Some(id) = find_in(
                    ui,
                    "Find a structure",
                    &mut self.find,
                    &self.structure,
                    &lists.structures,
                ) {
                    self.structure = id;
                    self.note = None;
                }
                if let Some(turn) = turn_panel(ui, self.turn) {
                    self.turn = turn;
                }
            }
        }
    }

    fn object_panel(&mut self, ui: &mut egui::Ui, slug: &str, lists: &Lists) {
        let kind = self.object.kind.clone().unwrap_or_default();
        let held = match kind.split_once(':') {
            Some((from, id)) if from == slug => id,
            _ => &kind,
        };
        if let Some(id) = find_in(ui, "Find an object", &mut self.find, held, &lists.objects) {
            self.object.arm(&id);
            self.note = None;
        }
        if let Some(scale) = amount(ui, "Scale", self.object.scale, SIZES.0..=SIZES.1, "×") {
            self.object.scale = scale;
            self.object.resized();
        }
        if let Some(turn) = turn_panel(ui, self.object.turn) {
            self.object.turn = turn;
        }
        ui.checkbox(&mut self.object.random_turn, "Turn the next one at random");
    }

    fn picked_panel(
        &mut self,
        ui: &mut egui::Ui,
        c: &mut Catalog,
        stand: Option<&Stand>,
        v: &mut Value,
        lists: &Lists,
    ) {
        let found = self.picked.and_then(|part| Some((part, part.place(v)?)));
        let (Some((part, at)), Some(held)) = (found, self.picked.and_then(|p| p.of(v))) else {
            ui.label(theme::muted("Nothing picked."));
            return;
        };
        ui.strong(match part {
            Part::Object(_) => named(&lists.objects, held["type"].as_str().unwrap_or_default()).to_owned(),
            Part::Structure(k) => {
                let older = stand.and_then(|s| s.older.iter().find(|o| o.index == k));
                let id = held["structure"].as_str().unwrap_or_default();
                older.map_or_else(|| named(&lists.structures, id).to_owned(), |o| o.name.clone())
            }
            Part::Slab(k) => format!("Slab {}", k + 1),
        });
        if let Part::Structure(k) = part
            && let Some(older) = stand.and_then(|s| s.older.iter().find(|o| o.index == k))
        {
            ui.label(format!("Version {}, as it was then.", older.revision));
            if ui.button("Upgrade").clicked() {
                c.upgrade_in(v, &[k]);
                return;
            }
        }
        if let Some(turn) = turn_panel(ui, part.turned(v)) {
            part.turn_to(v, turn);
        }
        if let Some(up) = amount(ui, "Up", at[1], -100.0..=500., " ft") {
            part.shift(v, [0., up - at[1], 0.]);
        }
        if let (Part::Object(_), Some(o)) = (part, part.of_mut(v)) {
            let scale = o["scale"].as_f64().unwrap_or(1.);
            if let Some(scale) = amount(ui, "Scale", scale, SIZES.0..=SIZES.1, "×") {
                o["scale"] = number(scale);
            }
            if o.get("y").is_some() && ui.button("Stand on the ground").clicked() {
                o.as_object_mut().map(|o| o.remove("y"));
            }
        }
        if let Part::Slab(_) = part {
            ui.label(theme::muted(
                "Its shape and surface are in the form beside the 3D view.",
            ));
        }
        if ui.button("Take out").clicked() {
            self.take_out(v);
        }
    }
}
