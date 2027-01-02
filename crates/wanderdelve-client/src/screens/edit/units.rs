//! The Units tool: the Land's mobs and NPCs as markers over the view, red where something's wrong
//! with one, each facing the way its handle points. A click on the ground places the kind chosen,
//! a click on one picks it, dragging one moves it, and its handle turns it. The one picked's window
//! sets what the old editor's mob and NPC panels did, and trainers; a mob's patrol is laid by
//! clicks, an innkeeper's rest area and a mob's leash region drawn as polygons, and a boss's spots placed by
//! clicks (`boss_spots.rs`). A list that filters jumps to each.

use super::tool_panel::next_row;
use serde_json::{Map, Value, json};
use wanderdelve_edit::Walked;
use wanderdelve_edit::units::{Unit, UnitFilter, UnitKind, Who};
use wanderdelve_render::camera::Camera;

use super::overlay::{NPC, PICKED, RED, details, take_away};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::{Act, Marker, Markers, facing_end};
use crate::editor::polygon::Polygon;
use crate::editor::view::View;

const MOB: egui::Color32 = egui::Color32::from_rgb(240, 150, 90);
const PATROL: egui::Color32 = egui::Color32::from_rgb(200, 200, 255);
const LEASH: egui::Color32 = egui::Color32::from_rgb(255, 210, 80);
/// A warning's colour: something to look at, which doesn't stop a zone being ready.
const WARN: egui::Color32 = egui::Color32::from_rgb(230, 200, 60);

/// Whether a unit's problem is only a warning: its levels against its zone's, which the zone's
/// review judges.
fn warns(code: &str) -> bool {
    code.starts_with("zone-")
}
/// The most kinds suggested under what's typed.
const MOST_KINDS: usize = 8;

/// What clicks on the ground add to the unit picked, in place of placing one.
pub(super) enum Adding {
    Patrol,
    Rest(Polygon),
    Leash(Polygon),
    /// A boss's spot, by name, put where the ground's clicked.
    Spot(String),
}

impl Adding {
    /// The outline being drawn, for a rest area or a leash.
    fn polygon_mut(&mut self) -> Option<&mut Polygon> {
        match self {
            Adding::Rest(p) | Adding::Leash(p) => Some(p),
            Adding::Patrol | Adding::Spot(_) => None,
        }
    }

    fn polygon(&self) -> Option<&Polygon> {
        match self {
            Adding::Rest(p) | Adding::Leash(p) => Some(p),
            Adding::Patrol | Adding::Spot(_) => None,
        }
    }
}

/// The Units tool's state.
#[derive(Default)]
pub(super) struct Uniting {
    /// Every kind that can be placed, read when the tool's first chosen.
    kinds: Option<Vec<UnitKind>>,
    /// The kind a click places, and what's typed to find one.
    pub(super) kind: Option<UnitKind>,
    looking: String,
    pub(super) markers: Markers,
    pub(super) adding: Option<Adding>,
    /// The planned NPC the next one placed is, by its id and name.
    planned: Option<(String, String)>,
    /// The list's window, open, and what it's filtered by.
    pub(super) listing: bool,
    filter: String,
    npcs: Option<bool>,
    /// The picked mob's patrol as it's walked in a dungeon, for the unit and the edits it was
    /// worked out for.
    pub(super) walked: Option<((Unit, [u64; 2]), Walked)>,
    /// The picked boss's spot being dragged, by name.
    pub(super) spot_held: Option<String>,
    /// The flow worked in's group new units go in, by id.
    pub(super) into: Option<String>,
    /// The list's group to show, by id.
    in_group: Option<String>,
    /// The dungeon's size shown.
    pub(super) sizing: super::sizes::Sizing,
}

/// A unit's settings key as words, or "".
fn words(u: &Unit, key: &str) -> String {
    u.settings
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A unit's settings key as a number, or "".
fn number(u: &Unit, key: &str) -> String {
    u.settings
        .get(key)
        .and_then(Value::as_f64)
        .map(|n| n.to_string())
        .unwrap_or_default()
}

/// What's typed for a number: null for nothing, or the number, or None where it isn't one.
fn typed_number(typed: &str) -> Option<Value> {
    let t = typed.trim();
    if t.is_empty() {
        return Some(Value::Null);
    }
    crate::form::number_in(t).map(whole)
}

/// A number as JSON, whole ones without a point.
fn whole(n: f64) -> Value {
    if n.fract() == 0.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

impl Uniting {
    /// Has the next NPC placed be the one planned as `id`.
    #[cfg(test)]
    pub(super) fn lay_rest(&mut self) {
        self.adding = Some(Adding::Rest(Polygon::default()));
    }

    /// Picks unit `id`, letting go of what was being laid for another.
    pub(super) fn go_to(&mut self, id: &str) {
        self.markers.picked = Some(id.to_string());
        self.adding = None;
    }

    pub(super) fn place_planned(&mut self, id: &str, name: &str) {
        self.planned = Some((id.to_string(), name.to_string()));
        self.markers.picked = None;
        self.adding = None;
        if self.kind.as_ref().is_some_and(|k| !k.npc) {
            self.kind = None;
        }
    }
}

impl EditScreen {
    /// Every mob and NPC as a marker, facing its way.
    pub(super) fn unit_markers(&self) -> Vec<Marker> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        let shown = self.shown_size();
        editing
            .units()
            .into_iter()
            .filter(|u| super::sizes::shows(editing, shown, u))
            .map(|u| Marker {
                name: words(&u, "name"),
                at: [u.at.0, u.at.2],
                y: u.at.1,
                yaw: Some(u.yaw.to_radians()),
                id: u.id,
            })
            .collect()
    }

    pub(super) fn unit_picked(&self) -> Option<Unit> {
        let id = self.uniting.markers.picked.as_ref()?;
        self.editing.as_ref()?.unit(id)
    }

    /// The tool's row: the kind a click places, found by what's typed, and the list.
    pub(super) fn unit_tools(&mut self, ui: &mut egui::Ui) {
        if self.uniting.kinds.is_none()
            && let Some(editing) = &mut self.editing
        {
            self.uniting.kinds = Some(editing.unit_kinds());
        }
        if let Some((_, name)) = &self.uniting.planned {
            ui.label(format!("Placing {name}, as planned"));
            if ui.button("Cancel").clicked() {
                self.uniting.planned = None;
            }
            next_row(ui);
        }
        let npcs_only = self.uniting.planned.is_some();
        let label = ui.label("Kind");
        ui.add(
            egui::TextEdit::singleline(&mut self.uniting.looking)
                .hint_text("type to find one")
                .desired_width(140.0),
        )
        .labelled_by(label.id);
        match &self.uniting.kind {
            Some(k) => ui.label(format!("Places {}", k.name)),
            None => ui.label(crate::theme::muted("Pick a kind to place")),
        };
        let looking = self.uniting.looking.trim().to_lowercase();
        if !looking.is_empty() {
            let found: Vec<UnitKind> = self
                .uniting
                .kinds
                .iter()
                .flatten()
                .filter(|k| k.npc || !npcs_only)
                .filter(|k| {
                    k.name.to_lowercase().contains(&looking) || k.id.to_lowercase().contains(&looking)
                })
                .take(MOST_KINDS)
                .cloned()
                .collect();
            for k in found {
                let levels = k.levels.map(|[a, b]| format!(", {a}-{b}")).unwrap_or_default();
                let what = if k.npc { "NPC" } else { "creature" };
                if ui.small_button(format!("{} ({what}{levels})", k.name)).clicked() {
                    self.uniting.kind = Some(k);
                    self.uniting.looking.clear();
                }
            }
        }
        if ui.selectable_label(self.uniting.listing, "List…").clicked() {
            self.uniting.listing = !self.uniting.listing;
        }
        if self.has_switches() && ui.selectable_label(self.switching.open, "Switches…").clicked() {
            self.switching.open = !self.switching.open;
        }
        self.group_new_units_go_in(ui);
        self.size_row(ui);
    }

    /// Picks the flow worked in's group new units go in, where a flow's worked in and has any.
    fn group_new_units_go_in(&mut self, ui: &mut egui::Ui) {
        let groups = self.flow_groups();
        if groups.is_empty() {
            self.uniting.into = None;
            return;
        }
        next_row(ui);
        if self
            .uniting
            .into
            .as_ref()
            .is_some_and(|id| !groups.iter().any(|g| &g.id == id))
        {
            self.uniting.into = None;
        }
        let shown = groups
            .iter()
            .find(|g| Some(&g.id) == self.uniting.into.as_ref())
            .map_or("none".to_string(), |g| g.name.clone());
        let into = &mut self.uniting.into;
        egui::ComboBox::from_label("Into group")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(into, None, "none");
                for g in &groups {
                    ui.selectable_value(into, Some(g.id.clone()), &g.name);
                }
            });
    }

    /// The group unit `u` is in, picked among the flow worked in's, where one's worked in.
    fn unit_group(&mut self, ui: &mut egui::Ui, u: &Unit) {
        let now = u
            .settings
            .get("group")
            .and_then(Value::as_str)
            .map(str::to_string);
        let groups = self.flow_groups();
        if groups.is_empty() {
            if let Some(g) = &now {
                ui.label(format!("In group {g}"));
            }
            return;
        }
        let shown = match groups.iter().find(|g| Some(&g.id) == now.as_ref()) {
            Some(g) => g.name.clone(),
            None => now.clone().unwrap_or_else(|| "none".into()),
        };
        let mut picked = now.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_label("Group")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut picked, None, "none");
                    for g in &groups {
                        ui.selectable_value(&mut picked, Some(g.id.clone()), &g.name);
                    }
                });
        });
        if picked != now
            && let Some(editing) = &mut self.editing
        {
            let done = editing
                .group_units(std::slice::from_ref(&u.id), picked.as_deref().unwrap_or(""))
                .map(drop);
            editing.end_stroke();
            self.keep(done);
        }
    }

    /// The flow worked in's groups and patrols, none where no flow's worked in.
    fn flow_groups(&self) -> Vec<wanderdelve_edit::groups::Group> {
        match &self.editing {
            Some(e) if e.flow().is_some() => e.groups().unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Where a unit placed at (x, z) into group `id` stands: on the group's floor, within its ring.
    fn in_ring(&self, id: &str, at: [f64; 2]) -> Result<[f64; 3], String> {
        let g = self
            .flow_groups()
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| format!("there's no group {id} in the flow"))?;
        if (at[0] - g.at[0]).hypot(at[1] - g.at[2]) > g.radius {
            return Err(format!("a unit placed in {} stands in its ring", g.name));
        }
        Ok([at[0], g.at[1], at[1]])
    }

    /// The list of mobs and NPCs, filtered, each a click away from being picked and looked at.
    pub(super) fn unit_list_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Unit || !self.uniting.listing {
            return;
        }
        let Some(view) = self.view_rect else {
            return;
        };
        let mut open = true;
        let mut jump = None;
        let groups = self.flow_groups();
        egui::Window::new("Mobs and NPCs")
            .open(&mut open)
            .resizable(false)
            .constrain_to(view)
            .pivot(egui::Align2::LEFT_TOP)
            .default_pos(view.left_top() + egui::vec2(12.0, 12.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label("Filter");
                    ui.add(egui::TextEdit::singleline(&mut self.uniting.filter).desired_width(140.0))
                        .labelled_by(label.id);
                });
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.uniting.npcs, None, "All");
                    ui.selectable_value(&mut self.uniting.npcs, Some(false), "Mobs");
                    ui.selectable_value(&mut self.uniting.npcs, Some(true), "NPCs");
                });
                if !groups.is_empty() {
                    let shown = groups
                        .iter()
                        .find(|g| Some(&g.id) == self.uniting.in_group.as_ref())
                        .map_or("any".to_string(), |g| g.name.clone());
                    let in_group = &mut self.uniting.in_group;
                    egui::ComboBox::from_label("In group")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(in_group, None, "any");
                            for g in &groups {
                                ui.selectable_value(in_group, Some(g.id.clone()), &g.name);
                            }
                        });
                }
                let filter = UnitFilter {
                    text: Some(self.uniting.filter.trim().to_string()).filter(|t| !t.is_empty()),
                    npc: self.uniting.npcs,
                    role: None,
                    group: self.uniting.in_group.clone().filter(|_| !groups.is_empty()),
                    size: self.shown_size(),
                };
                let Some(editing) = &mut self.editing else {
                    return;
                };
                let list = editing.unit_list(&filter);
                ui.label(format!("{} shown", list.len()));
                egui::ScrollArea::vertical()
                    .max_height(view.height() - 140.0)
                    .show(ui, |ui| {
                        for e in list {
                            let roles = if e.roles.is_empty() {
                                String::new()
                            } else {
                                format!(" · {}", e.roles.join(", "))
                            };
                            let levels = super::zones::span(e.levels);
                            if ui.button(format!("{} · {levels}{roles}", e.label)).clicked() {
                                jump = Some((e.id, e.at));
                            }
                        }
                    });
            });
        self.uniting.listing = open;
        if let Some((id, at)) = jump {
            self.uniting.go_to(&id);
            self.look_near([at[0], at[1]], 300.0);
        }
    }

    /// The window the unit picked shows in, by the view's right edge.
    pub(super) fn unit_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Unit {
            self.uniting.planned = None;
            return;
        }
        let (Some(u), Some(view)) = (self.unit_picked(), self.view_rect) else {
            self.uniting.adding = None;
            return;
        };
        details(ctx, "Unit", view, |ui| self.unit_details(ui, &u));
    }

    fn unit_details(&mut self, ui: &mut egui::Ui, u: &Unit) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let kind = editing.unit_kind(u.is_npc(), u.kind());
        let problems = editing.unit_problems(u);
        let notes = editing.unit_notes(u);
        ui.strong(format!(
            "{} {}",
            if u.is_npc() { "NPC" } else { "Mob" },
            kind.as_ref().map_or(u.kind(), |k| k.name.as_str())
        ));
        for p in &problems {
            ui.label(egui::RichText::new(&p.say).color(if warns(p.code) { WARN } else { RED }));
        }
        for n in &notes {
            ui.label(egui::RichText::new(&n.say).color(WARN));
        }
        self.unit_group(ui, u);
        let mut changes = Map::new();
        let id = |key: &str| egui::Id::unique(("unit", key.to_string()));
        egui::Grid::new("unit fields").num_columns(2).show(ui, |ui| {
            let now = super::zones::span(u.levels_with(kind.as_ref()));
            if let Some(t) = self.zone_field(ui, id("levels"), "Levels", &now, "") {
                match super::zones::parse_levels(&t) {
                    Ok(Some(l)) => {
                        changes.insert("levels".into(), json!(l));
                    }
                    // Left empty, it takes those its creature suggests.
                    Ok(None) => {
                        changes.insert("levels".into(), Value::Null);
                    }
                    _ => self.problem = Some("levels are a number or two, such as 3-7".into()),
                }
            }
            ui.end_row();
            let numbers: &[(&str, &str, &str)] = if u.is_npc() {
                &[("respawn", "Respawn", "s")]
            } else {
                &[
                    ("respawn", "Respawn", "s"),
                    ("wander", "Wander", "ft"),
                    ("groupSize", "Group size", ""),
                ]
            };
            for (key, label, hint) in numbers {
                if let Some(t) = self.zone_field(ui, id(key), label, &number(u, key), hint) {
                    match typed_number(&t) {
                        Some(v) => {
                            changes.insert((*key).into(), v);
                        }
                        None => self.problem = Some(format!("{} is a number", label.to_lowercase())),
                    }
                }
                ui.end_row();
            }
            if !u.is_npc() {
                let own = kind.as_ref().map_or("", |k| k.classification.as_str());
                if let Some(c) = classification_field(ui, u, own) {
                    changes.insert("classification".into(), c);
                }
                ui.end_row();
            }
            let texts: &[(&str, &str)] = if u.is_npc() {
                &[("name", "Name"), ("title", "Title"), ("faction", "Faction")]
            } else {
                &[("name", "Name"), ("faction", "Faction"), ("pack", "Pack")]
            };
            for (key, label) in texts {
                if let Some(t) = self.zone_field(ui, id(key), label, &words(u, key), "") {
                    let t = t.trim();
                    changes.insert((*key).into(), if t.is_empty() { Value::Null } else { json!(t) });
                }
                ui.end_row();
            }
            if u.is_npc() {
                let sells: Vec<String> = u
                    .settings
                    .get("vendor")
                    .and_then(|v| v.get("sells"))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                    .unwrap_or_default();
                let now = sells.join(", ");
                if let Some(t) = self.zone_field(ui, id("sells"), "Sells", &now, "item ids, by commas") {
                    let items: Vec<&str> = t.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
                    let mut vendor = u.settings.get("vendor").cloned().unwrap_or_else(|| json!({}));
                    vendor["sells"] = json!(items);
                    // A markup goes with the item it's on.
                    if let Some(o) = vendor.as_object_mut() {
                        if let Some(m) = o.get_mut("markups").and_then(Value::as_object_mut) {
                            m.retain(|k, _| items.contains(&k.as_str()));
                        }
                        if o.get("markups")
                            .and_then(Value::as_object)
                            .is_some_and(|m| m.is_empty())
                        {
                            o.remove("markups");
                        }
                    }
                    let none = items.is_empty() && vendor.get("repairs").is_none();
                    changes.insert("vendor".into(), if none { Value::Null } else { vendor });
                }
                ui.end_row();
                // What it asks for each, as a multiple of the item's price.
                let markups = u.settings.get("vendor").and_then(|v| v.get("markups"));
                for item in &sells {
                    let now = markups
                        .and_then(|m| m.get(item))
                        .and_then(Value::as_f64)
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    let label = format!("Markup on {item}");
                    let Some(t) = self.zone_field(ui, id(&label), &label, &now, "× its price") else {
                        ui.end_row();
                        continue;
                    };
                    ui.end_row();
                    match typed_number(&t) {
                        Some(v) if v.as_f64().is_none_or(|n| n > 0.0) => {
                            let mut vendor = u.settings["vendor"].clone();
                            let mut m = vendor.get("markups").cloned().unwrap_or_else(|| json!({}));
                            match v {
                                Value::Null => {
                                    m.as_object_mut().map(|m| m.remove(item));
                                }
                                v => m[item] = v,
                            }
                            let empty = m.as_object().is_none_or(|m| m.is_empty());
                            match vendor.as_object_mut() {
                                Some(o) if empty => {
                                    o.remove("markups");
                                }
                                Some(o) => {
                                    o.insert("markups".into(), m);
                                }
                                None => {}
                            }
                            changes.insert("vendor".into(), vendor);
                        }
                        _ => self.problem = Some("a markup is a number over 0, such as 2.5".into()),
                    }
                }
                let trains = u.settings.get("trains");
                let field = |k: &str| {
                    trains
                        .and_then(|t| t.get(k))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string()
                };
                let (profession, up_to) = (field("profession"), field("upTo"));
                let mut set_trains = None;
                if let Some(t) = self.zone_field(ui, id("trains"), "Trains", &profession, "a profession") {
                    set_trains = Some((t.trim().to_string(), up_to.clone()));
                }
                ui.end_row();
                if let Some(t) = self.zone_field(ui, id("upTo"), "Up to", &up_to, "its rank") {
                    set_trains = Some((profession.clone(), t.trim().to_string()));
                }
                ui.end_row();
                if let Some((p, r)) = set_trains {
                    let value = match (p.is_empty(), r.is_empty()) {
                        (true, _) => Value::Null,
                        (false, true) => json!({"profession": p}),
                        (false, false) => json!({"profession": p, "upTo": r}),
                    };
                    changes.insert("trains".into(), value);
                }
            }
        });
        let flag = |u: &Unit, key: &str| match key {
            "hirelings" => wanderdelve_edit::units::is_tavern(&u.settings),
            _ => u.settings.get(key).and_then(Value::as_bool).unwrap_or(false),
        };
        let flags: &[(&str, &str)] = if u.is_npc() {
            &[
                ("innkeeper", "Innkeeper"),
                ("mail", "Handles mail"),
                ("hirelings", "Tavern, with hirelings"),
            ]
        } else {
            &[
                ("scalesToGroup", "Scales to its group"),
                ("soloPull", "Solo pull"),
                ("seesStealth", "Sees through stealth"),
            ]
        };
        let boss = kind.as_ref().is_some_and(|k| u.classification(k) == "boss");
        for (key, label) in flags {
            // A boss can't be a solo pull.
            if *key == "soloPull" && boss && !flag(u, key) {
                continue;
            }
            let mut on = flag(u, key);
            if ui.checkbox(&mut on, *label).changed() {
                changes.insert((*key).into(), if on { json!(true) } else { Value::Null });
            }
        }
        if u.is_npc() && u.settings.get("vendor").is_some() {
            let mut repairs = u
                .settings
                .get("vendor")
                .and_then(|v| v.get("repairs"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if ui.checkbox(&mut repairs, "Repairs gear").changed() {
                let mut vendor = u.settings["vendor"].clone();
                vendor["repairs"] = json!(repairs);
                changes.insert("vendor".into(), vendor);
            }
        }
        if u.is_npc() {
            self.npc_lists(ui, u, &mut changes);
        } else {
            self.unit_spawn_area(ui, u, &mut changes);
        }
        if !changes.is_empty() {
            self.change_unit(&u.id, &changes);
        }
        ui.separator();
        if u.is_npc() {
            self.rest_area(ui, u);
        } else {
            self.patrol(ui, u);
            ui.separator();
            self.leash(ui, u);
            self.boss_spots(ui, u);
            self.unit_appears(ui, u);
        }
        ui.separator();
        if ui.button("Remove").clicked() {
            self.remove_unit(&u.id);
        }
    }

    /// An NPC's dialogue, picked from the package's, and which way its looks lean.
    fn npc_lists(&mut self, ui: &mut egui::Ui, u: &Unit, changes: &mut Map<String, Value>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let dialogues = editing.dialogue_choices();
        let now = words(u, "dialogue");
        let mut picked = now.clone();
        let shown = match dialogues.iter().find(|(id, _)| *id == now) {
            Some((id, says)) => format!("{id}: {says}"),
            None if now.is_empty() => "its kind's lines".to_string(),
            None => format!("{now}, which isn't there"),
        };
        ui.horizontal(|ui| {
            let label = ui.label("Dialogue");
            egui::ComboBox::from_id_salt("npc dialogue")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut picked, String::new(), "its kind's lines");
                    for (id, says) in &dialogues {
                        ui.selectable_value(&mut picked, id.clone(), format!("{id}: {says}"));
                    }
                })
                .response
                .labelled_by(label.id);
        });
        if picked != now {
            changes.insert(
                "dialogue".into(),
                if picked.is_empty() {
                    Value::Null
                } else {
                    json!(picked)
                },
            );
        }
        let now = words(u, "lean");
        let mut lean = now.clone();
        ui.horizontal(|ui| {
            let label = ui.label("Looks");
            egui::ComboBox::from_id_salt("npc lean")
                .selected_text(if now.is_empty() {
                    "its kind's"
                } else {
                    now.as_str()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut lean, String::new(), "its kind's");
                    for l in ["feminine", "masculine"] {
                        ui.selectable_value(&mut lean, l.to_string(), l);
                    }
                })
                .response
                .labelled_by(label.id);
        });
        if lean != now {
            changes.insert(
                "lean".into(),
                if lean.is_empty() { Value::Null } else { json!(lean) },
            );
        }
    }

    /// The spawn area a mob belongs to, picked from a list: none, or one of the Land's.
    fn unit_spawn_area(&mut self, ui: &mut egui::Ui, u: &Unit, changes: &mut Map<String, Value>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let areas: Vec<(String, String)> = editing
            .spawn_areas()
            .into_iter()
            .map(|a| {
                let name = if a.name.is_empty() { a.id.clone() } else { a.name };
                (a.id, name)
            })
            .collect();
        let now = words(u, "spawnArea");
        let mut picked = now.clone();
        let shown = areas
            .iter()
            .find(|(id, _)| *id == now)
            .map_or("none", |(_, n)| n.as_str());
        ui.horizontal(|ui| {
            let label = ui.label("Spawn area");
            egui::ComboBox::from_id_salt("unit spawn area")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut picked, String::new(), "none");
                    for (id, name) in &areas {
                        ui.selectable_value(&mut picked, id.clone(), name);
                    }
                })
                .response
                .labelled_by(label.id);
        });
        if picked != now {
            let value = if picked.is_empty() {
                Value::Null
            } else {
                json!(picked)
            };
            changes.insert("spawnArea".into(), value);
        }
    }

    /// A mob's patrol: how many points, laying more by clicks, looping, its pause, and clearing it.
    fn patrol(&mut self, ui: &mut egui::Ui, u: &Unit) {
        let points = u.patrol_points();
        let patrol = u.settings.get("patrol").cloned().unwrap_or_else(|| json!({}));
        ui.label(match points.len() {
            0 => "No patrol".to_string(),
            n => format!("A patrol of {n} points"),
        });
        let adding = matches!(self.uniting.adding, Some(Adding::Patrol));
        let text = if adding {
            "Done laying points"
        } else {
            "Lay patrol points"
        };
        if ui
            .selectable_label(adding, text)
            .on_hover_text("Clicks on the ground add points to its patrol")
            .clicked()
        {
            self.uniting.adding = (!adding).then_some(Adding::Patrol);
        }
        if points.is_empty() {
            return;
        }
        let mut looped = patrol.get("loop").and_then(Value::as_bool).unwrap_or(false);
        if ui
            .checkbox(&mut looped, "Loops back to its first point")
            .changed()
        {
            let mut p = patrol.clone();
            p["loop"] = json!(looped);
            self.change_unit(&u.id, &Map::from_iter([("patrol".into(), p)]));
        }
        let pause = patrol
            .get("pause")
            .and_then(Value::as_f64)
            .map(|p| p.to_string())
            .unwrap_or_default();
        let typed = ui
            .horizontal(|ui| self.zone_field(ui, egui::Id::unique(("unit", "pause")), "Pause", &pause, "s"))
            .inner;
        if let Some(t) = typed {
            let mut p = patrol.clone();
            match typed_number(&t) {
                Some(Value::Null) => {
                    if let Some(m) = p.as_object_mut() {
                        m.remove("pause");
                    }
                }
                Some(v) => p["pause"] = v,
                None => self.problem = Some("pause is a number of seconds".into()),
            }
            self.change_unit(&u.id, &Map::from_iter([("patrol".into(), p)]));
        }
        if ui.button("Clear patrol").clicked() {
            self.uniting.adding = None;
            self.change_unit(&u.id, &Map::from_iter([("patrol".into(), Value::Null)]));
        }
    }

    /// An NPC's rest area: drawing it as a polygon, keeping it, and clearing it.
    fn rest_area(&mut self, ui: &mut egui::Ui, u: &Unit) {
        let rest = u.rest();
        ui.label(match rest.len() {
            0 => "No rest area".to_string(),
            n => format!("A rest area of {n} corners"),
        });
        match &self.uniting.adding {
            Some(Adding::Rest(polygon)) => {
                let ring = polygon.ring();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(ring.is_some(), egui::Button::new("Keep rest area"))
                        .clicked()
                        && let Some(ring) = ring
                    {
                        self.uniting.adding = None;
                        self.change_unit(&u.id, &Map::from_iter([("rest".into(), json!(ring))]));
                    }
                    if ui.button("Cancel").clicked() {
                        self.uniting.adding = None;
                    }
                });
            }
            _ => {
                if ui
                    .button("Draw rest area")
                    .on_hover_text("Click its corners on the ground, then keep it")
                    .clicked()
                {
                    self.uniting.adding = Some(Adding::Rest(Polygon::default()));
                }
                if !rest.is_empty() && ui.button("Clear rest area").clicked() {
                    self.change_unit(&u.id, &Map::from_iter([("rest".into(), Value::Null)]));
                }
            }
        }
    }

    /// A mob's leash region: drawing its outline, keeping it with the heights it had, and
    /// clearing it.
    fn leash(&mut self, ui: &mut egui::Ui, u: &Unit) {
        let leash = u.leash();
        ui.label(match &leash {
            None if self.has_switches() => {
                "No leash region: it chases till those it fights leave or die".to_string()
            }
            None => "No leash region: it gives up 150 ft from home".to_string(),
            Some(l) => format!("A leash region of {} corners", l.corners.len()),
        });
        match &self.uniting.adding {
            Some(Adding::Leash(polygon)) => {
                let ring = polygon.ring();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(ring.is_some(), egui::Button::new("Keep leash region"))
                        .clicked()
                        && let Some(ring) = ring
                    {
                        self.uniting.adding = None;
                        let mut kept = u.settings.get("leash").cloned().unwrap_or_else(|| json!({}));
                        kept["corners"] = json!(ring);
                        self.change_unit(&u.id, &Map::from_iter([("leash".into(), kept)]));
                    }
                    if ui.button("Cancel").clicked() {
                        self.uniting.adding = None;
                    }
                });
            }
            _ => {
                if ui
                    .button("Draw leash region")
                    .on_hover_text(
                        "Click its corners on the ground, then keep it. It gives up once it stands outside.",
                    )
                    .clicked()
                {
                    self.uniting.adding = Some(Adding::Leash(Polygon::default()));
                }
                if leash.is_some() && ui.button("Clear leash region").clicked() {
                    self.change_unit(&u.id, &Map::from_iter([("leash".into(), Value::Null)]));
                }
            }
        }
        if let Some(leash) = leash {
            self.leash_heights(ui, u, leash.heights);
        }
    }

    /// The lowest and highest its feet may be in its leash region. Blank is any height, and the
    /// first one typed has the other start at the height it stands at.
    fn leash_heights(&mut self, ui: &mut egui::Ui, u: &Unit, heights: Option<[f64; 2]>) {
        let shown = |k: usize| heights.map(|h| h[k].to_string()).unwrap_or_default();
        let sides = [("Lowest", "low"), ("Highest", "high")];
        let typed = ui
            .horizontal(|ui| {
                let mut typed = None;
                for (k, (label, key)) in sides.iter().enumerate() {
                    let field = egui::Id::unique(("unit", "leash", *key));
                    if let Some(t) = self.zone_field(ui, field, label, &shown(k), "ft") {
                        typed = Some((k, t));
                    }
                }
                typed
            })
            .inner;
        let Some((k, t)) = typed else {
            return;
        };
        let Some(v) = typed_number(&t) else {
            self.problem = Some(format!("{} is a height in feet", sides[k].0.to_lowercase()));
            return;
        };
        let kept = match v.as_f64() {
            None => Value::Null,
            Some(h) => {
                let (x, y, z) = u.at;
                let stands = y
                    .or_else(|| self.editing.as_ref().and_then(|e| e.terrain().height_at(x, z)))
                    .unwrap_or(h);
                let mut pair = heights.unwrap_or([stands; 2]);
                pair[k] = h;
                json!(pair.map(whole))
            }
        };
        let mut leash = u.settings["leash"].clone();
        leash["heights"] = kept;
        if leash["heights"].is_null()
            && let Some(m) = leash.as_object_mut()
        {
            m.remove("heights");
        }
        self.change_unit(&u.id, &Map::from_iter([("leash".into(), leash)]));
    }

    pub(super) fn change_unit(&mut self, id: &str, changes: &Map<String, Value>) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.change_units(&[id.to_string()], changes).map(drop);
        self.keep(done);
    }

    fn remove_unit(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.remove_units(&[id.to_string()]);
        if done.is_ok() {
            self.uniting.markers.picked = None;
            self.uniting.adding = None;
        }
        self.keep(done);
    }

    /// The tool's keys: Delete, Backspace or X takes the unit picked away.
    pub(super) fn unit_keys(&mut self, ui: &egui::Ui) {
        let gone = ui.input_mut(take_away);
        if gone && let Some(u) = self.unit_picked() {
            self.remove_unit(&u.id);
        }
    }

    /// Escape stops laying a patrol or drawing a rest area or leash, then lets the unit picked
    /// go.
    pub(super) fn unit_escape(&mut self) -> bool {
        if self.switching.setting.take().is_some() {
            return true;
        }
        if let Some(p) = self.uniting.adding.as_mut().and_then(Adding::polygon_mut)
            && p.take_last()
        {
            return true;
        }
        if self.uniting.adding.take().is_some() || self.uniting.planned.take().is_some() {
            return true;
        }
        self.uniting.markers.picked.take().is_some()
    }

    /// The tool's presses and drags over the view.
    pub(super) fn unit_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        if self.brush.tool != Tool::Unit || self.busy() {
            return;
        }
        if self.switch_input(camera, rect, pointer) || self.boss_spot_input(camera, rect, pointer) {
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let ground = pointer.spot();
        let view = Seen::of(camera, rect, editing);
        // Laying a patrol or drawing a rest area or leash takes the clicks first.
        if let Some(adding) = &mut self.uniting.adding {
            match adding {
                Adding::Rest(polygon) | Adding::Leash(polygon) => {
                    pointer.lay(polygon, &view);
                }
                Adding::Spot(_) => {} // boss_spot_input has it
                Adding::Patrol => {
                    if pointer.pressed
                        && let (Some(hit), Some(u)) = (ground, self.unit_picked())
                    {
                        let mut patrol = u.settings.get("patrol").cloned().unwrap_or_else(|| json!({}));
                        let mut points = u.patrol_points();
                        if points.is_empty() {
                            points.push([u.at.0, u.at.2]);
                        }
                        points.push(hit);
                        patrol["points"] = json!(points);
                        self.change_unit(&u.id, &Map::from_iter([("patrol".into(), patrol)]));
                    }
                }
            }
            return;
        }
        let markers = self.unit_markers();
        let Some(act) = pointer.mark(&mut self.uniting.markers, &markers, &view) else {
            return;
        };
        let editing = self.editing.as_mut().expect("open");
        let done = match act {
            Act::Add(at) => match &self.uniting.kind {
                None => Err("pick a kind to place first: type to find one".into()),
                Some(k) => {
                    let who = if k.npc {
                        Who::Npc(k.id.clone())
                    } else {
                        Who::Creature(k.id.clone())
                    };
                    let into = self.uniting.into.clone();
                    let ring = into.as_deref().map(|id| self.in_ring(id, at)).transpose();
                    let size = self.shown_size();
                    let editing = self.editing.as_mut().expect("open");
                    let placed = match (&self.uniting.planned, ring) {
                        (_, Err(e)) => Err(e),
                        (Some((id, _)), _) => editing.place_npc_plan(id, &k.id, &at, 0.0),
                        (None, Ok(Some(spot))) => editing.place_unit(&who, &spot, 0.0),
                        (None, Ok(None)) => editing.place_unit(&who, &at, 0.0),
                    };
                    // A unit its group refuses is taken away again.
                    let grouped = placed.and_then(|u| match &into {
                        Some(g) => match editing.group_units(std::slice::from_ref(&u.id), g) {
                            Ok(mut us) => Ok(us.remove(0)),
                            Err(e) => {
                                let _ = editing.remove_units(&[u.id]);
                                Err(e)
                            }
                        },
                        None => Ok(u),
                    });
                    // One placed while a size other than the smallest is shown goes in it.
                    let smallest = editing.sizes().first().copied();
                    let grouped = grouped.and_then(|u| match size.filter(|&n| Some(n) != smallest) {
                        Some(n) => match editing.size_units(std::slice::from_ref(&u.id), n) {
                            Ok(mut us) => Ok(us.remove(0)),
                            Err(e) => {
                                let _ = editing.remove_units(&[u.id]);
                                Err(e)
                            }
                        },
                        None => Ok(u),
                    });
                    grouped.map(|u| {
                        self.uniting.planned = None;
                        self.uniting.markers.picked = Some(u.id);
                        editing.end_stroke();
                    })
                }
            },
            Act::Move(id, to) => match editing.unit(&id) {
                Some(u) => editing
                    .move_units(&[id], [to[0] - u.at.0, 0.0, to[1] - u.at.2], 0.0)
                    .map(drop),
                None => Ok(()),
            },
            Act::Face(id, yaw) => editing
                .change_units(
                    &[id],
                    &Map::from_iter([("yaw".into(), json!(yaw.to_degrees().round()))]),
                )
                .map(drop),
            Act::Done => {
                editing.end_stroke();
                Ok(())
            }
        };
        match done {
            Ok(()) => self.problem = None,
            Err(e) => self.problem = Some(e),
        }
    }

    /// The mobs and NPCs over the view, the one picked's patrol, rest area and leash region, and
    /// red where something's wrong, as a mob standing outside its own leash.
    pub(super) fn draw_units(
        &mut self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        if !matches!(self.brush.tool, Tool::Unit | Tool::Quest) {
            return;
        }
        let picked = self.uniting.markers.picked.clone();
        let shown = self.shown_size();
        let Some(editing) = &mut self.editing else {
            return;
        };
        let mut units = editing.units();
        units.retain(|u| super::sizes::shows(editing, shown, u));
        let troubled: Vec<bool> = units
            .iter()
            .map(|u| editing.unit_problems(u).iter().any(|p| !warns(p.code)))
            .collect();
        let blocked = picked
            .as_ref()
            .and_then(|id| units.iter().find(|u| &u.id == id))
            .map(|u| editing.blocked_legs(u))
            .unwrap_or_default();
        let picked_unit = picked.as_ref().and_then(|id| units.iter().find(|u| &u.id == id));
        let key = picked_unit.map(|u| (u.clone(), editing.edits()));
        let stale = self.uniting.walked.as_ref().map(|(k, _)| k) != key.as_ref();
        if let (true, Some(key)) = (stale, key) {
            // Worked out again once a change settles, as it builds the dungeon's ground.
            if !self.stroking
                && let Ok(Some(walked)) = editing.patrol_walked(&key.0)
            {
                self.uniting.walked = Some((key, walked));
            } else if self
                .uniting
                .walked
                .as_ref()
                .is_some_and(|((u, _), _)| u.id != key.0.id)
            {
                self.uniting.walked = None;
            }
        }
        let walked = self.uniting.walked.as_ref().map(|(_, w)| w);
        let blocked = walked.map_or(blocked, |w| w.blocked.clone());
        let editing = &*editing;
        let view = Seen::of(camera, rect, editing);
        for (u, bad) in units.iter().zip(troubled) {
            let mine = picked.as_deref() == Some(u.id.as_str());
            let m = Marker {
                id: u.id.clone(),
                name: String::new(),
                at: [u.at.0, u.at.2],
                y: u.at.1,
                yaw: Some(u.yaw.to_radians()),
            };
            let y = m.height(&view);
            let Some(at) = view.screen(m.at, y).map(|s| egui::pos2(s[0], s[1])) else {
                continue;
            };
            let colour = match (mine, u.is_npc()) {
                (true, _) => PICKED,
                (false, true) => NPC,
                (false, false) => MOB,
            };
            if let Some(end) = facing_end(&m, y, &view).and_then(|e| view.screen(e, y)) {
                let end = egui::pos2(end[0], end[1]);
                painter.line_segment([at, end], egui::Stroke::new(2.0, colour));
                painter.circle_filled(end, 4.0, colour);
            }
            painter.circle_filled(at, 5.0, colour);
            if bad {
                painter.circle_stroke(at, 9.0, egui::Stroke::new(2.5, RED));
            }
            let label = u
                .settings
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(u.kind())
                .to_string();
            painter.text(
                at + egui::vec2(0.0, -12.0),
                egui::Align2::CENTER_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                colour,
            );
            if !mine {
                continue;
            }
            let points = u.patrol_points();
            // In a dungeon each is on the floor the mob walks there; on a Land, on the ground.
            let heights = walked.map(|w| &w.points).filter(|w| w.len() == points.len());
            let spot = |k: usize| match heights {
                Some(h) => view.spot_at(points[k], h[k][1]),
                None => view.spot(points[k]),
            };
            for k in 0..u.patrol_legs() {
                if let (Some(a), Some(b)) = (spot(k), spot((k + 1) % points.len())) {
                    let c = if blocked.contains(&k) { RED } else { PATROL };
                    painter.line_segment([a, b], egui::Stroke::new(2.0, c));
                }
            }
            for k in 0..points.len() {
                if let Some(s) = spot(k) {
                    painter.circle_filled(s, 3.5, PATROL);
                }
            }
            let rest = u.rest();
            for k in 0..rest.len() {
                if let (Some(a), Some(b)) = (view.spot(rest[k]), view.spot(rest[(k + 1) % rest.len()])) {
                    painter.line_segment([a, b], egui::Stroke::new(2.0, NPC));
                }
            }
            let leash = u.leash().map(|l| l.corners).unwrap_or_default();
            for k in 0..leash.len() {
                if let (Some(a), Some(b)) = (view.spot(leash[k]), view.spot(leash[(k + 1) % leash.len()])) {
                    painter.line_segment([a, b], egui::Stroke::new(2.0, LEASH));
                }
            }
            super::boss_spots::draw_boss_spots(painter, &view, u, at, self.uniting.spot_held.as_deref());
        }
        if let Some(polygon) = self.uniting.adding.as_ref().and_then(Adding::polygon) {
            polygon.draw(painter, &view, pointer, PICKED);
        }
        if self.switching.open {
            super::switches::draw_switch_areas(&self.switching, &editing.switches(), painter, &view, pointer);
        }
    }
}

/// The classifications a placement can give its creature.
const CLASSIFICATIONS: [&str; 4] = ["trivial", "normal", "elite", "boss"];

/// A mob's classification, its creature's own (`own`, "" for normal) unless it sets one: the
/// value to set when one's picked, null for its creature's.
fn classification_field(ui: &mut egui::Ui, u: &Unit, own: &str) -> Option<Value> {
    let label = ui.label("Classification");
    let set = u
        .settings
        .get("classification")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let own = if own.is_empty() { "normal" } else { own };
    let theirs = format!("Its creature's ({own})");
    let mut picked = set.to_string();
    egui::ComboBox::from_id_salt(("unit", "classification"))
        .selected_text(if set.is_empty() { theirs.as_str() } else { set })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut picked, String::new(), theirs.as_str());
            for c in CLASSIFICATIONS {
                ui.selectable_value(&mut picked, c.to_string(), c);
            }
        })
        .response
        .labelled_by(label.id);
    (picked != set).then(|| {
        if picked.is_empty() {
            Value::Null
        } else {
            json!(picked)
        }
    })
}
