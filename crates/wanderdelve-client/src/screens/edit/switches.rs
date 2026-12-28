//! The Units tool's Switches window, on an instanced Land: its switches, each with its name, the
//! fight it lasts for or the run, and what turns it on, built from real controls. A condition is a
//! fact, picked from the Land's units, groups, objects, phases and switches, or a sum of others: all
//! of, any of, an odd number of, or not. An object is picked by clicking it in the view, and an area
//! is drawn on the ground as a polygon.

use serde_json::Value;
use wanderdelve_edit::switches::SwitchChange;
use wanderdelve_world::switches::{Condition, Switch};

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::polygon::Polygon;

/// Where in a switch's condition something's being set: the switch, and the steps down through
/// its sums to the part.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Part {
    pub switch: String,
    pub path: Vec<usize>,
}

/// What a click in the view sets of a condition.
pub(super) enum Setting {
    /// The area of an `entered`, drawn as a polygon.
    Area(Part, Polygon),
    /// The object of a `used`, the nearest clicked.
    Object(Part),
}

/// The Switches window's state.
#[derive(Default)]
pub(super) struct Switching {
    pub open: bool,
    pub setting: Option<Setting>,
}

/// The kinds of condition, by what the window calls them.
const KINDS: [&str; 10] = [
    "A unit died",
    "A group all died",
    "An object was used",
    "An area was entered",
    "A boss's phase started",
    "Another switch is on",
    "All of",
    "Any of",
    "An odd number of",
    "Not",
];

fn kind_of(c: &Condition) -> usize {
    match c {
        Condition::Died(_) => 0,
        Condition::GroupDead(_) => 1,
        Condition::Used(_) => 2,
        Condition::Entered(_) => 3,
        Condition::Phase { .. } => 4,
        Condition::Switch(_) => 5,
        Condition::And(_) => 6,
        Condition::Or(_) => 7,
        Condition::Xor(_) => 8,
        Condition::Not(_) => 9,
    }
}

/// What the Land has that a condition can name.
pub(super) struct Names {
    /// Its mobs, by id and as they're shown, with their creatures' phase names.
    pub units: Vec<(String, String, Vec<String>)>,
    pub groups: Vec<String>,
    pub switches: Vec<(String, String)>,
}

impl Names {
    fn first_unit(&self) -> String {
        self.units.first().map(|u| u.0.clone()).unwrap_or_default()
    }
}

/// Condition `c` turned into the kind at `k`, keeping what it can: a sum or not wraps it.
pub(super) fn turned(c: &Condition, k: usize, names: &Names) -> Condition {
    let unit = names.first_unit();
    match k {
        0 => Condition::Died(unit),
        1 => Condition::GroupDead(names.groups.first().cloned().unwrap_or_default()),
        2 => Condition::Used(String::new()),
        3 => Condition::Entered(Vec::new()),
        4 => {
            let phase = names
                .units
                .first()
                .and_then(|u| u.2.first().cloned())
                .unwrap_or_default();
            Condition::Phase { unit, phase }
        }
        5 => Condition::Switch(names.switches.first().map(|s| s.0.clone()).unwrap_or_default()),
        6 => Condition::And(vec![c.clone()]),
        7 => Condition::Or(vec![c.clone()]),
        8 => Condition::Xor(vec![c.clone()]),
        _ => Condition::Not(Box::new(c.clone())),
    }
}

/// The part of `c` at `path`.
pub(super) fn part_mut<'a>(c: &'a mut Condition, path: &[usize]) -> Option<&'a mut Condition> {
    let Some((first, rest)) = path.split_first() else {
        return Some(c);
    };
    match c {
        Condition::And(all) | Condition::Or(all) | Condition::Xor(all) => {
            part_mut(all.get_mut(*first)?, rest)
        }
        Condition::Not(inner) if *first == 0 => part_mut(inner, rest),
        _ => None,
    }
}

/// A list of choices by value and what each shows as, picking into `now`. Says whether it changed.
fn choose(ui: &mut egui::Ui, id: egui::Id, label: &str, now: &mut String, all: &[(String, String)]) -> bool {
    let shown = all.iter().find(|(v, _)| v == now).map_or_else(
        || {
            if now.is_empty() {
                "Choose".to_string()
            } else {
                now.clone()
            }
        },
        |c| c.1.clone(),
    );
    let mut changed = false;
    ui.horizontal(|ui| {
        let l = ui.label(label);
        let combo = egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (v, l) in all {
                    changed |= ui.selectable_value(now, v.clone(), l).changed();
                }
            });
        combo.response.labelled_by(l.id);
    });
    changed
}

/// What the window asks the screen to do from a condition's controls.
enum Ask {
    Set(Setting),
}

/// Draws condition `c` of switch `of` at `path`, saying whether it changed, and what it asks of the
/// view.
fn condition_ui(
    ui: &mut egui::Ui,
    c: &mut Condition,
    of: &str,
    path: &[usize],
    names: &Names,
    setting: Option<&Part>,
    asks: &mut Vec<Ask>,
) -> bool {
    let id = ui.make_persistent_id((of, path));
    let mut changed = false;
    let mut k = kind_of(c);
    let before = k;
    ui.horizontal(|ui| {
        let l = ui.weak("Condition");
        let combo = egui::ComboBox::from_id_salt(id.with("kind"))
            .selected_text(KINDS[k])
            .show_ui(ui, |ui| {
                for (i, name) in KINDS.iter().enumerate() {
                    ui.selectable_value(&mut k, i, *name);
                }
            });
        combo.response.labelled_by(l.id);
    });
    if k != before {
        *c = turned(c, k, names);
        changed = true;
    }
    let part = Part {
        switch: of.to_string(),
        path: path.to_vec(),
    };
    let here = setting == Some(&part);
    let units: Vec<(String, String)> = names.units.iter().map(|u| (u.0.clone(), u.1.clone())).collect();
    match c {
        Condition::Died(u) => changed |= choose(ui, id.with("unit"), "Unit", u, &units),
        Condition::GroupDead(g) => {
            let groups: Vec<(String, String)> = names.groups.iter().map(|g| (g.clone(), g.clone())).collect();
            changed |= choose(ui, id.with("group"), "Group", g, &groups);
        }
        Condition::Used(o) => {
            ui.horizontal(|ui| {
                ui.label(if o.is_empty() {
                    "No object picked".to_string()
                } else {
                    format!("Object {o}")
                });
                let text = if here {
                    "Click it in the view…"
                } else {
                    "Pick in the view"
                };
                if ui.selectable_label(here, text).clicked() {
                    asks.push(Ask::Set(Setting::Object(part.clone())));
                }
            });
        }
        Condition::Entered(area) => {
            ui.horizontal(|ui| {
                ui.label(match area.len() {
                    0 => "No area drawn".to_string(),
                    n => format!("An area of {n} corners"),
                });
                let text = if here { "Drawing…" } else { "Draw area" };
                if ui
                    .selectable_label(here, text)
                    .on_hover_text("Click its corners on the ground, then keep it.")
                    .clicked()
                {
                    asks.push(Ask::Set(Setting::Area(part.clone(), Polygon::default())));
                }
            });
        }
        Condition::Phase { unit, phase } => {
            changed |= choose(ui, id.with("unit"), "Boss", unit, &units);
            let phases: Vec<(String, String)> = names
                .units
                .iter()
                .find(|u| u.0 == *unit)
                .map(|u| u.2.iter().map(|p| (p.clone(), p.clone())).collect())
                .unwrap_or_default();
            if phases.is_empty() {
                ui.weak("Its creature has no named phases.");
            }
            changed |= choose(ui, id.with("phase"), "Phase", phase, &phases);
        }
        Condition::Switch(s) => {
            let others: Vec<(String, String)> =
                names.switches.iter().filter(|o| o.0 != of).cloned().collect();
            changed |= choose(ui, id.with("switch"), "Switch", s, &others);
        }
        Condition::And(all) | Condition::Or(all) | Condition::Xor(all) => {
            let mut gone = None;
            for (i, child) in all.iter_mut().enumerate() {
                ui.group(|ui| {
                    let mut down = path.to_vec();
                    down.push(i);
                    changed |= condition_ui(ui, child, of, &down, names, setting, asks);
                    if ui.small_button("Take out").clicked() {
                        gone = Some(i);
                    }
                });
            }
            if let Some(i) = gone {
                all.remove(i);
                changed = true;
            }
            if ui.small_button("Add a condition").clicked() {
                all.push(Condition::Died(names.first_unit()));
                changed = true;
            }
        }
        Condition::Not(inner) => {
            ui.group(|ui| {
                let mut down = path.to_vec();
                down.push(0);
                changed |= condition_ui(ui, inner, of, &down, names, setting, asks);
            });
        }
    }
    changed
}

impl EditScreen {
    /// Whether the open Land is instanced, so it has switches.
    pub(super) fn has_switches(&self) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|e| e.dungeon().is_none() && e.in_copies())
    }

    /// What the open Land has that a condition can name.
    fn switch_names(&mut self) -> Names {
        let Some(editing) = &mut self.editing else {
            return Names {
                units: Vec::new(),
                groups: Vec::new(),
                switches: Vec::new(),
            };
        };
        let mobs: Vec<_> = editing.units().into_iter().filter(|u| !u.is_npc()).collect();
        let units = mobs
            .iter()
            .map(|u| {
                let shown = format!("{} ({})", editing.unit_name(u), u.id);
                (u.id.clone(), shown, editing.unit_phase_names(u))
            })
            .collect();
        let mut groups: Vec<String> = mobs
            .iter()
            .filter_map(|u| {
                u.settings
                    .get("group")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .collect();
        groups.sort();
        groups.dedup();
        let switches = editing
            .switches()
            .iter()
            .map(|s| (s.id.clone(), s.shown().to_string()))
            .collect();
        Names {
            units,
            groups,
            switches,
        }
    }

    /// Sets what `change` gives of switch `id`, showing why where it can't be.
    fn change_switch(&mut self, id: &str, change: &SwitchChange) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.change_switch(id, change).map(drop);
        self.keep(done);
    }

    /// The Switches window, while it's open with the Units tool on an instanced Land.
    pub(super) fn switch_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Unit || !self.switching.open || !self.has_switches() {
            self.switching.setting = None;
            return;
        }
        let Some(view) = self.view_rect else {
            return;
        };
        let names = self.switch_names();
        let switches: Vec<Switch> = self.editing.as_ref().map(|e| e.switches()).unwrap_or_default();
        let setting = match &self.switching.setting {
            Some(Setting::Area(p, _) | Setting::Object(p)) => Some(p.clone()),
            None => None,
        };
        let mut open = true;
        let mut changes: Vec<(String, SwitchChange)> = Vec::new();
        let mut asks = Vec::new();
        let (mut add, mut remove, mut keep_area) = (false, None, false);
        egui::Window::new("Switches")
            .open(&mut open)
            .default_size([400.0, (view.height() - 40.0).max(200.0)])
            .constrain_to(view)
            .pivot(egui::Align2::LEFT_TOP)
            .default_pos(view.left_top() + egui::vec2(12.0, 12.0))
            .show(ctx, |ui| {
                ui.weak(
                    "Each copy of this Land keeps them, all off as it starts. One turns on when its condition holds and stays on: for the run, or for a boss's fight till it resets. Objects show by them under Who it's there for, and mobs appear by one.",
                );
                if let Some(Setting::Area(_, polygon)) = &self.switching.setting {
                    ui.horizontal(|ui| {
                        keep_area = ui.add_enabled(polygon.ring().is_some(), egui::Button::new("Keep area")).clicked();
                        if ui.button("Cancel").clicked() {
                            asks.push(None);
                        }
                    });
                }
                egui::ScrollArea::vertical().max_height(view.height() - 200.0).auto_shrink([false, true]).show(ui, |ui| {
                    for s in &switches {
                        egui::CollapsingHeader::new(s.shown()).id_salt(("switch", &s.id)).show(ui, |ui| {
                            let mut name = s.name.clone();
                            ui.horizontal(|ui| {
                                let label = ui.label("Name");
                                let typed = ui
                                    .add(egui::TextEdit::singleline(&mut name).hint_text(&s.id))
                                    .labelled_by(label.id);
                                if typed.lost_focus() && name != s.name {
                                    changes.push((
                                        s.id.clone(),
                                        SwitchChange {
                                            name: Some(name.clone()),
                                            ..SwitchChange::default()
                                        },
                                    ));
                                }
                            });
                            let mut fight = s.fight.clone();
                            let mut lasts = vec![(String::new(), "The whole run".to_string())];
                            lasts.extend(names.units.iter().map(|u| (u.0.clone(), format!("The fight of {}", u.1))));
                            if choose(ui, ui.make_persistent_id(("fight", &s.id)), "Lasts", &mut fight, &lasts) {
                                changes.push((
                                    s.id.clone(),
                                    SwitchChange {
                                        fight: Some(fight),
                                        ..SwitchChange::default()
                                    },
                                ));
                            }
                            ui.label("Turns on when");
                            let mut when = s.when.clone();
                            let mut wanted = Vec::new();
                            if condition_ui(ui, &mut when, &s.id, &[], &names, setting.as_ref(), &mut wanted) {
                                changes.push((
                                    s.id.clone(),
                                    SwitchChange {
                                        when: Some(when),
                                        ..SwitchChange::default()
                                    },
                                ));
                            }
                            asks.extend(wanted.into_iter().map(|Ask::Set(s)| Some(s)));
                            if ui.button("Remove switch").clicked() {
                                remove = Some(s.id.clone());
                            }
                        });
                    }
                });
                add = ui.button("Add switch").clicked();
            });
        self.switching.open = open;
        if keep_area {
            self.keep_switch_area();
        }
        for ask in asks {
            let same = matches!((&ask, &self.switching.setting),
                (Some(Setting::Area(a, _)), Some(Setting::Area(b, _))) | (Some(Setting::Object(a)), Some(Setting::Object(b))) if a == b);
            self.switching.setting = if same { None } else { ask };
        }
        for (id, change) in changes {
            self.change_switch(&id, &change);
        }
        if let Some(id) = remove
            && let Some(editing) = &mut self.editing
        {
            let done = editing.remove_switch(&id);
            self.keep(done);
        }
        if add {
            self.add_switch(&names);
        }
    }

    /// Adds a switch waiting for the first mob's death, or with none placed, for an area to be
    /// drawn.
    fn add_switch(&mut self, names: &Names) {
        let when = match names.units.first() {
            Some(u) => Condition::Died(u.0.clone()),
            None => Condition::Switch(String::new()),
        };
        let Some(editing) = &mut self.editing else {
            return;
        };
        let change = SwitchChange {
            name: Some("Switch".into()),
            ..SwitchChange::default()
        };
        let when = match when {
            Condition::Switch(_) => {
                self.problem = Some("place a mob first: a new switch waits for its death".into());
                return;
            }
            w => w,
        };
        let done = editing.add_switch(when, &change).map(drop);
        self.keep(done);
    }

    /// Puts the area being drawn into the condition it's for.
    fn keep_switch_area(&mut self) {
        let Some(Setting::Area(part, polygon)) = self.switching.setting.take() else {
            return;
        };
        let Some(ring) = polygon.ring() else {
            return;
        };
        self.set_switch_part(&part, Condition::Entered(ring));
    }

    /// Sets the part of a switch's condition at `part` to `now`.
    fn set_switch_part(&mut self, part: &Part, now: Condition) {
        let Some(s) = self
            .editing
            .as_ref()
            .and_then(|e| e.switches().into_iter().find(|s| s.id == part.switch))
        else {
            return;
        };
        let mut when = s.when.clone();
        let Some(at) = part_mut(&mut when, &part.path) else {
            return;
        };
        *at = now;
        let change = SwitchChange {
            when: Some(when),
            ..SwitchChange::default()
        };
        self.change_switch(&part.switch, &change);
    }

    /// The view's clicks while a condition's area is drawn or its object picked: they go to it.
    /// Says whether they did.
    pub(super) fn switch_input(
        &mut self,
        camera: &wanderdelve_render::camera::Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
    ) -> bool {
        let Some(editing) = self.editing.as_ref() else {
            return false;
        };
        match &mut self.switching.setting {
            None => false,
            Some(Setting::Area(_, polygon)) => {
                pointer.lay(polygon, &Seen::of(camera, rect, editing));
                true
            }
            Some(Setting::Object(part)) => {
                if pointer.pressed
                    && let Some(at) = pointer.spot()
                {
                    let part = part.clone();
                    let near = editing.objects_near(at, 6.0);
                    match near.into_iter().find_map(|p| p.id) {
                        Some(id) => {
                            self.switching.setting = None;
                            self.set_switch_part(&part, Condition::Used(id));
                        }
                        None => self.problem = Some("there's no object there: click one".into()),
                    }
                }
                true
            }
        }
    }
}

/// While the window's open, each switch's areas outlined on the ground, and the one being drawn.
pub(super) fn draw_switch_areas(
    switching: &Switching,
    switches: &[Switch],
    painter: &egui::Painter,
    view: &Seen,
    pointer: Option<egui::Pos2>,
) {
    const AREA: egui::Color32 = egui::Color32::from_rgb(140, 220, 255);
    for s in switches {
        for area in s.when.named().areas {
            let shown: Vec<Option<egui::Pos2>> = area.iter().map(|p| view.spot(*p)).collect();
            for k in 0..shown.len() {
                if let (Some(a), Some(b)) = (shown[k], shown[(k + 1) % shown.len()]) {
                    painter.line_segment([a, b], egui::Stroke::new(2.0, AREA));
                }
            }
            if let Some(Some(first)) = shown.first() {
                painter.text(
                    *first + egui::vec2(0.0, -10.0),
                    egui::Align2::LEFT_BOTTOM,
                    s.shown(),
                    egui::FontId::proportional(12.0),
                    AREA,
                );
            }
        }
    }
    if let Some(Setting::Area(_, polygon)) = &switching.setting {
        polygon.draw(painter, view, pointer, super::overlay::PICKED);
    }
}

impl EditScreen {
    /// A mob's switch to appear by, on an instanced Land with switches.
    pub(super) fn unit_appears(&mut self, ui: &mut egui::Ui, u: &wanderdelve_edit::units::Unit) {
        if !self.has_switches() {
            return;
        }
        let switches = self.editing.as_ref().map(|e| e.switches()).unwrap_or_default();
        if switches.is_empty() {
            return;
        }
        let mut all = vec![(String::new(), "From the start".to_string())];
        all.extend(
            switches
                .iter()
                .map(|s| (s.id.clone(), format!("When {} turns on", s.shown()))),
        );
        let mut now = u
            .settings
            .get("appears")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let id = ui.make_persistent_id(("appears", &u.id));
        if choose(ui, id, "There", &mut now, &all) {
            let value = match now.is_empty() {
                true => Value::Null,
                false => Value::from(now),
            };
            self.change_unit(&u.id, &serde_json::Map::from_iter([("appears".into(), value)]));
        }
    }
}

/// The fields of an object's presence that go by its Land's `switches` and its mobs' fights,
/// `units`, by id and as each shows.
pub(super) fn present_switch_fields(
    switches: crate::form::Opts,
    units: crate::form::Opts,
) -> Vec<crate::form::Field> {
    use crate::form::{multi, select};
    vec![
        multi("on", switches.clone()).label("Only while on"),
        multi("off", switches).label("Only while off"),
        select("during", units)
            .none("Any time")
            .label("Only during the fight of"),
    ]
}
