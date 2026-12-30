//! Beside the floor plan: which floor it shows, the tools, and what's picked.
use super::{Drawing, Part, Tool, Value, canvas::size_of, json, number_at};
use crate::theme;
use wanderdelve_edit::{
    naming::Named,
    plan_moves::{floor_name, is_ship},
    plan_shapes::{WallKind, curve, line_along, reshape, restyle},
    plan_tools::{OPENINGS, Slide, WallAt, slid_opening},
    plan_walls::{number, wall_length},
};
use wanderdelve_ground::StructureLooks;

/// An image an object can wear, and whether it's this package's own to paint.
pub(in super::super) struct Picture {
    pub id: String,
    pub name: String,
    pub own: bool,
    pub image: std::sync::Arc<wanderdelve_render::objects::images::Image>,
}

/// What a plan's parts can wear.
#[derive(Default)]
pub(in super::super) struct Lists {
    pub looks: Option<&'static StructureLooks>,
    pub themes: Vec<Named>,
    /// Opening styles for doorways and archways, and those for windows and slits.
    pub doors: Vec<Named>,
    pub windows: Vec<Named>,
    /// The hulls ships can be built in.
    pub hulls: Vec<Named>,
    /// The images a mark can show.
    pub images: Vec<Named>,
    /// The images an object can wear, as they look.
    pub pictures: Vec<Picture>,
    /// What can be built in, or placed in a template.
    pub objects: Vec<Named>,
    /// The structures a template can place, each at its latest.
    pub structures: Vec<Named>,
}

const TOOLS: [(Tool, &str, &str); 14] = [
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
    (Tool::Stairs, "Stairs and ramps", ""),
    (
        Tool::Passage,
        "Passage",
        "Click a doorway, arch or gap on one floor, then one on another floor beside it. Escape starts over.",
    ),
    (Tool::Move, "Move floor", "Drag the whole floor."),
    (Tool::Object, "Object", "Choose one, then click where it goes."),
    (
        Tool::Light,
        "Light",
        "Click where it goes. A sconce goes on the nearest wall.",
    ),
    (Tool::Mark, "Mark", "Click beside a wall, on the side it goes on."),
];

/// The choice of floor that shows the roofs.
const ROOF_LEVEL: &str = "the roofs";

/// A drop-down of `choices` by id, with its words beside it. Gives what's newly picked.
pub(super) fn pick(
    ui: &mut egui::Ui,
    label: &str,
    held: &str,
    choices: &[(String, String)],
) -> Option<String> {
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
pub(super) fn pick_named(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut Value,
    key: &str,
    none: &str,
    named: &[Named],
) {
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

/// A drop-down setting `v[key]` to one of `words`, or leaving it out for `none`.
pub(super) fn pick_word(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut Value,
    key: &str,
    none: &str,
    words: &[(&str, &str)],
) {
    let named: Vec<Named> = words
        .iter()
        .map(|(id, name)| Named {
            id: (*id).into(),
            name: (*name).into(),
        })
        .collect();
    pick_named(ui, label, v, key, none, &named);
}

/// The most things listed to pick from at once.
const LISTED: usize = 60;

/// A list of `all`, narrowed down by what's typed in `find`. Gives what's picked.
pub(in super::super) fn find_in(
    ui: &mut egui::Ui,
    label: &str,
    find: &mut String,
    held: &str,
    all: &[Named],
) -> Option<String> {
    let words = ui.label(label);
    ui.text_edit_singleline(find).labelled_by(words.id);
    let needle = find.trim().to_lowercase();
    let mut found = all
        .iter()
        .filter(|o| format!("{} {}", o.name, o.id).to_lowercase().contains(&needle));
    let mut picked = None;
    egui::ScrollArea::vertical()
        .id_salt(label)
        .max_height(180.)
        .show(ui, |ui| {
            for o in found.by_ref().take(LISTED) {
                let row = ui.push_id(&o.id, |ui| ui.selectable_label(held == o.id, &o.name));
                if row.inner.on_hover_text(&o.id).clicked() {
                    picked = Some(o.id.clone());
                }
            }
        });
    let more = found.count();
    if more > 0 {
        ui.label(theme::muted(format!(
            "And {more} more. Type to narrow them down."
        )));
    }
    picked
}

/// A number with `unit` after it. Gives what it's changed to.
pub(in super::super) fn amount(
    ui: &mut egui::Ui,
    label: &str,
    held: f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) -> Option<f64> {
    let mut n = held;
    let fine = (range.end() - range.start()) / 200.;
    ui.horizontal(|ui| {
        let words = ui.label(label);
        let drag = egui::DragValue::new(&mut n)
            .range(range)
            .speed(fine.min(0.5))
            .suffix(unit);
        ui.add(drag.max_decimals(2)).labelled_by(words.id);
    });
    (n != held).then_some((n * 100.).round() / 100.)
}

/// A number of feet, on the half foot. Gives what it's changed to.
pub(super) fn feet(
    ui: &mut egui::Ui,
    label: &str,
    held: f64,
    range: std::ops::RangeInclusive<f64>,
) -> Option<f64> {
    let n = amount(ui, label, held, range, " ft")?;
    let n = (n * 2.).round() / 2.;
    (n != held).then_some(n)
}

/// A building's own settings: how far its walls lean out as they rise, and where they stop.
fn structure_panel(ui: &mut egui::Ui, plan: &mut Value) {
    egui::CollapsingHeader::new("This structure").show(ui, |ui| {
        if let Some(to) = amount(ui, "Walls lean out", number_at(plan, "lean"), 0.0..=0.3, " ft per ft") {
            plan["lean"] = number(to);
        }
        if number_at(plan, "lean") <= 0. {
            return;
        }
        let ground = plan["floors"]
            .as_array()
            .and_then(|fs| fs.iter().find(|f| f["id"] == plan["ground"]))
            .map_or(0., |f| number_at(f, "height"));
        let held = plan["leanTop"].as_f64().unwrap_or(ground);
        if let Some(to) = feet(ui, "Lean stops at", held, 0.0..=100.) {
            plan["leanTop"] = number(to);
        }
        ui.label(theme::muted(
            "Feet over the ground floor, where the walls stop leaning and rise straight. Only drawn: walking keeps the plan.",
        ));
    });
    ui.separator();
}

impl Drawing {
    pub(super) fn panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, lists: &Lists) {
        if self.index(plan).is_none() {
            ui.label("This plan has no floors.");
            return;
        }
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
        self.problems_panel(ui, plan);
        let Some(n) = self.index(plan) else { return };
        let here = plan["floors"][n]["id"].as_str().unwrap_or_default().to_owned();
        let mut shown = floors.clone();
        // No floor's id has a space in it.
        shown.push((ROOF_LEVEL.to_owned(), "Roofs".to_owned()));
        let held = if self.roofs { ROOF_LEVEL } else { &here };
        if let Some(id) = pick(ui, "Floor", held, &shown) {
            if id == ROOF_LEVEL {
                self.let_go();
                self.roofs = true;
                self.tool = Tool::Select;
            } else {
                self.show_floor(&id);
            }
            return;
        }
        if self.roofs {
            self.roof_tools(ui, plan);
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
                ui.selectable_value(&mut self.op, "add", "Add floor");
                ui.selectable_value(&mut self.op, "cut", "Cut away");
                ui.selectable_value(&mut self.op, "hole", "Hole");
            });
        }
        if self.tool == Tool::Opening {
            ui.horizontal_wrapped(|ui| {
                for (kind, name, _) in OPENINGS {
                    ui.selectable_value(&mut self.opening, kind, name);
                }
            });
        }
        if self.tool == Tool::Stairs {
            self.slope_choices(ui);
        }
        if matches!(self.tool, Tool::Object | Tool::Light) {
            self.arming_panel(ui, lists);
        }
        if self.tool == Tool::Mark {
            self.mark_choices(ui);
        }
        if let Some((_, _, hint)) = TOOLS.iter().find(|t| t.0 == self.tool) {
            ui.label(theme::muted(*hint));
        }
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
            Some(Part::Connection(k)) => self.connection_panel(ui, plan, k),
            Some(Part::Object(k)) => self.object_panel(ui, plan, n, k, lists),
            Some(Part::Light(k)) => self.light_panel(ui, plan, n, k),
            Some(Part::Mark(at, k)) => self.mark_panel(ui, plan, (at, k), lists),
            Some(Part::Roof(_)) | None => {
                ui.label(theme::muted("Nothing picked."));
            }
        }
        if self.picked.is_some() && ui.button("Take away (Delete)").clicked() {
            self.remove_picked(plan);
        }
        ui.separator();
        if is_ship(plan) {
            self.hull_panel(ui, plan, lists);
        } else {
            structure_panel(ui, plan);
        }
        self.floor_panel(ui, plan, n, lists);
        let Some(n) = self.index(plan) else { return };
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
        self.joins_panel(ui, plan);
    }

    /// The tools that draw roofs, and the one picked.
    fn roof_tools(&mut self, ui: &mut egui::Ui, plan: &mut Value) {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (tool, name) in [
                (Tool::Select, "Select"),
                (Tool::Rectangle, "Rectangle"),
                (Tool::Outline, "Outline"),
            ] {
                if ui.selectable_label(self.tool == tool, name).clicked() {
                    self.take_up(tool);
                }
            }
        });
        ui.label(theme::muted(match self.tool {
            Tool::Select => "Click a roof to pick it, and drag it to move it.",
            Tool::Rectangle => "Drag from corner to corner of what it covers.",
            _ => "Click each corner of what it covers, then the first again.",
        }));
        if let Some(note) = &self.note {
            ui.colored_label(egui::Color32::LIGHT_RED, note);
        }
        ui.separator();
        self.roofs_panel(ui, plan);
        if self.picked.is_some() && ui.button("Take away (Delete)").clicked() {
            self.remove_picked(plan);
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
        if was == "hole" {
            let flags = [
                ("rail", "Rail round it", "A rail stops walkers at its edge"),
                (
                    "walkable",
                    "Walkable",
                    "Drawn open but walked on as floor, so a ladder pokes up through it and no one falls",
                ),
            ];
            let had = flags.map(|(key, _, _)| piece[key] == true);
            for ((key, name, hover), had) in flags.into_iter().zip(had) {
                let mut on = had;
                if ui.checkbox(&mut on, name).on_hover_text(hover).changed() {
                    self.shape(plan, |f| {
                        let piece = &mut f["pieces"][k];
                        if on {
                            piece[key] = json!(true);
                        } else if let Some(o) = piece.as_object_mut() {
                            o.remove(key);
                        }
                    });
                }
            }
        }
        if op != was {
            self.shape(plan, |f| {
                let piece = &mut f["pieces"][k];
                piece["op"] = json!(op);
                if op != "hole"
                    && let Some(o) = piece.as_object_mut()
                {
                    o.remove("rail");
                    o.remove("walkable");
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
            for glass in ["glass", "translucent", "shines"] {
                fields.remove(glass);
            }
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
                if !glass {
                    unset(&mut o, &["translucent", "shines"]);
                }
            }
            if glass {
                glass_fields(ui, &mut o);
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

/// The color a window shines as it's first made to: candlelight.
const SHINES: &str = "#ffd9a0";

/// Takes `fields` off opening `o`.
fn unset(o: &mut Value, fields: &[&str]) {
    if let Some(o) = o.as_object_mut() {
        for field in fields {
            o.remove(*field);
        }
    }
}

/// What a glazed opening's glass lets through, and the light it shines by itself.
fn glass_fields(ui: &mut egui::Ui, o: &mut Value) {
    let mut translucent = o["translucent"] == true;
    let hint = "It lets light through, but nobody sees through it";
    if ui
        .checkbox(&mut translucent, "Translucent")
        .on_hover_text(hint)
        .changed()
    {
        match translucent {
            true => o["translucent"] = json!(true),
            false => unset(o, &["translucent", "shines"]),
        }
    }
    if !translucent {
        return;
    }
    let mut shines = o.get("shines").is_some();
    let hint = "It gives off light of its own, day and night";
    if ui.checkbox(&mut shines, "Shines").on_hover_text(hint).changed() {
        match shines {
            true => o["shines"] = json!(SHINES),
            false => unset(o, &["shines"]),
        }
    }
    if let Some(mut color) = o["shines"].as_str().map(crate::look::color_of) {
        ui.horizontal(|ui| {
            let label = ui.label("Its light");
            if ui
                .color_edit_button_srgba(&mut color)
                .labelled_by(label.id)
                .changed()
            {
                o["shines"] = json!(crate::look::hex_of(color));
            }
        });
    }
}
