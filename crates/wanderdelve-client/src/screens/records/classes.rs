//! The Classes tab: the package's classes, a new one by name, and the one picked's own fields, its
//! parts (abilities, statuses, units, specializations and resources), each kept whole, its talents
//! tier by tier, and a simulator that fights it as saved against a mob of its level.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_classes::{
    FIRST_TALENT_TIER, LAST_TALENT_TIER, PART_LISTS, RESOURCE_KINDS, TALENT_TIER_STEP,
};
use wanderdelve_edit::class_sim::{SimAsk, SimReport, simulate};

use super::{RecordsScreen, red};
use crate::loading::Loading;

/// How many fights a simulation runs.
const RUNS: usize = 20;

/// The fields a class's own form shows as words, and those it shows as JSON.
const WORDS: [(&str, &str); 4] = [
    ("name", "Name"),
    ("description", "Description"),
    ("icon", "Icon"),
    ("notes", "Notes"),
];
const JSON_FIELDS: [(&str, &str); 10] = [
    ("primaryStats", "Primary stats"),
    ("armor", "Armor"),
    ("weapons", "Weapons"),
    ("offhands", "Off hands"),
    ("startingGear", "Starting gear"),
    ("passives", "Passives"),
    ("mastery", "Mastery"),
    ("levelCurve", "Level curve"),
    ("colors", "Colors"),
    ("look", "Look"),
];

/// The Classes tab's state.
#[derive(Default)]
pub(super) struct Classes {
    new_name: String,
    picked: Option<String>,
    /// The list of parts shown.
    list: usize,
    /// A part the class still names, asked about before it's taken away: its list and id.
    removing: Option<(String, String, String)>,
    /// A class in an origin's offer, asked about before it's taken away.
    removing_class: Option<String>,
    sim_level: i64,
    sim_spec: String,
    simulating: Option<Loading<Result<SimReport, String>>>,
    report: Option<Result<SimReport, String>>,
}

/// A line saying what a part or talent is: its id or key, and its name.
fn summary(p: &Value, key: &str) -> String {
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default();
    match s("name") {
        "" => s(key).to_string(),
        name => format!("{} · {name}", s(key)),
    }
}

impl RecordsScreen {
    pub(super) fn class_tab(&mut self, ui: &mut egui::Ui) {
        if let Some(report) = self.classes.simulating.as_ref().and_then(Loading::take) {
            self.classes.simulating = None;
            self.classes.report = Some(report);
        }
        egui::Panel::left("class list")
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| self.class_list(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.class_form(ui));
        });
        self.class_removing(ui.ctx());
    }

    fn class_list(&mut self, ui: &mut egui::Ui) {
        let mut add = false;
        ui.horizontal(|ui| {
            let label = ui.label("New class");
            ui.add(
                egui::TextEdit::singleline(&mut self.classes.new_name)
                    .hint_text("its name")
                    .desired_width(130.0),
            )
            .labelled_by(label.id);
            add = ui
                .add_enabled(
                    !self.classes.new_name.trim().is_empty(),
                    egui::Button::new("Add class"),
                )
                .clicked();
        });
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_class(self.classes.new_name.trim()).map(|id| {
                self.classes.picked = Some(id);
                self.classes.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            for r in c.classes() {
                let trouble = match r.problems {
                    0 => String::new(),
                    n => format!(" · {n} problem{}", if n == 1 { "" } else { "s" }),
                };
                let line = format!("{} · {} abilities{trouble}", r.name, r.abilities);
                let picked = self.classes.picked.as_deref() == Some(r.id.as_str());
                if ui.selectable_label(picked, line).clicked() {
                    self.classes.picked = Some(r.id);
                    self.classes.report = None;
                    self.json = None;
                    self.typing = None;
                }
            }
        });
    }

    fn class_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.classes.picked.clone() else {
            ui.label(crate::theme::muted("Pick a class, or add one"));
            return;
        };
        let Some(class) = self.catalog.as_ref().ok().and_then(|c| c.class(&id).ok()) else {
            self.classes.picked = None;
            return;
        };
        let s = |k: &str| {
            class
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        ui.heading(s("name"));
        ui.label(crate::theme::muted(format!("id {id}")));
        if let Ok(c) = &self.catalog {
            for p in c.check_class(&id).unwrap_or_default() {
                ui.label(red(p));
            }
        }
        let fid = |part: &str| egui::Id::unique(("class", id.clone(), part.to_string()));
        let mut fields = Map::new();
        egui::Grid::new("class fields").num_columns(2).show(ui, |ui| {
            for (key, label) in WORDS {
                if let Some(t) = self.field(ui, fid(key), label, &s(key), "") {
                    let t = t.trim().to_string();
                    let v = if t.is_empty() && key != "name" {
                        Value::Null
                    } else {
                        json!(t)
                    };
                    fields.insert(key.into(), v);
                }
                ui.end_row();
            }
            for (key, label) in JSON_FIELDS {
                let now = class.get(key).map(Value::to_string).unwrap_or_default();
                if let Some(t) = self.field(ui, fid(key), label, &now, "as JSON") {
                    match t.trim() {
                        "" => {
                            fields.insert(key.into(), Value::Null);
                        }
                        t => match serde_json::from_str::<Value>(t) {
                            Ok(v) => {
                                fields.insert(key.into(), v);
                            }
                            Err(e) => {
                                self.problem = Some(format!("{} isn't JSON: {e}", label.to_lowercase()))
                            }
                        },
                    }
                }
                ui.end_row();
            }
        });
        if !fields.is_empty() {
            if let Ok(c) = &mut self.catalog {
                let done = c.change_class(&id, &fields).map(drop);
                self.finish(done);
            }
            return;
        }
        ui.separator();
        self.class_parts(ui, &id, &class);
        ui.separator();
        self.class_talents(ui, &id, &class);
        ui.separator();
        self.class_sim(ui, &id, &class);
        ui.separator();
        if ui.button("Remove class").clicked() {
            match self.catalog.as_mut().map(|c| c.remove_class(&id, false)) {
                Ok(Ok(())) => {
                    self.classes.picked = None;
                    self.finish(Ok(()));
                }
                Ok(Err(_)) => self.classes.removing_class = Some(id.clone()),
                Err(_) => {}
            }
        }
    }

    /// Its parts, a list at a time: each a line, opened to edit whole or taken away.
    fn class_parts(&mut self, ui: &mut egui::Ui, id: &str, class: &Map<String, Value>) {
        ui.horizontal(|ui| {
            for (n, (list, _)) in PART_LISTS.iter().enumerate() {
                let count = class.get(*list).and_then(Value::as_array).map_or(0, Vec::len);
                if ui
                    .selectable_label(self.classes.list == n, format!("{list} ({count})"))
                    .clicked()
                {
                    self.classes.list = n;
                    self.json = None;
                }
            }
        });
        let (list, key) = PART_LISTS[self.classes.list];
        let parts: Vec<Value> = class
            .get(list)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut done = None;
        for part in &parts {
            let pid = part
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let open = self.json_open(list, &pid);
            ui.horizontal(|ui| {
                ui.label(summary(part, key));
                if !open && ui.small_button(format!("Edit {pid}")).clicked() {
                    self.open_json(list, &pid, part);
                }
                if ui.small_button(format!("Take away {pid}")).clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    match c.remove_part(id, list, &pid, false) {
                        Ok(()) => done = Some(Ok(())),
                        Err(why) => self.classes.removing = Some((list.to_string(), pid.clone(), why)),
                    }
                }
            });
            if let Some(v) = self.json_box(ui, list, &pid)
                && let Ok(c) = &mut self.catalog
            {
                let put = c.put_part(id, list, &v);
                if put.is_ok() {
                    self.json = None;
                }
                done = Some(put);
            }
        }
        ui.horizontal(|ui| {
            let Ok(c) = &mut self.catalog else {
                return;
            };
            if list == "resources" {
                for (kind, name, _) in RESOURCE_KINDS {
                    if ui.button(format!("Add {name}")).clicked() {
                        done = Some(c.add_part(id, list, Some(kind)).map(drop));
                    }
                }
            } else if ui.button(format!("Add to {list}")).clicked() {
                done = Some(c.add_part(id, list, None).map(drop));
            }
        });
        if let Some(done) = done {
            self.finish(done);
        }
    }

    /// Its talents, tier by tier, each opened to edit whole or taken away.
    fn class_talents(&mut self, ui: &mut egui::Ui, id: &str, class: &Map<String, Value>) {
        ui.strong("Talents");
        let tiers = class
            .get("talents")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut done = None;
        for level in (FIRST_TALENT_TIER..=LAST_TALENT_TIER).step_by(TALENT_TIER_STEP as usize) {
            let talents: Vec<Value> = tiers
                .get(&level.to_string())
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(format!("Level {level}: {}", talents.len()));
                if ui.small_button(format!("Add talent at {level}")).clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    done = Some(c.add_talent(id, level).map(drop));
                }
            });
            let list = format!("talents {level}");
            for t in &talents {
                let tid = t
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let open = self.json_open(&list, &tid);
                ui.indent(("talent", level, &tid), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(summary(t, "id"));
                        if !open && ui.small_button(format!("Edit {tid}")).clicked() {
                            self.open_json(&list, &tid, t);
                        }
                        if ui.small_button(format!("Take away {tid}")).clicked()
                            && let Ok(c) = &mut self.catalog
                        {
                            done = Some(c.remove_talent(id, &tid));
                        }
                    });
                    if let Some(v) = self.json_box(ui, &list, &tid)
                        && let Ok(c) = &mut self.catalog
                    {
                        let put = c.put_talent(id, level, &v);
                        if put.is_ok() {
                            self.json = None;
                        }
                        done = Some(put);
                    }
                });
            }
        }
        if let Some(done) = done {
            self.finish(done);
        }
    }

    /// The simulator: the class as saved fights a mob of the level picked, on another thread, and
    /// what it found against the base line.
    fn class_sim(&mut self, ui: &mut egui::Ui, id: &str, class: &Map<String, Value>) {
        ui.strong("Simulator");
        if self.classes.sim_level < 1 {
            self.classes.sim_level = 10;
        }
        let specs: Vec<String> = class
            .get("specializations")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|s| s.get("id").and_then(Value::as_str).map(String::from))
            .collect();
        if !specs.contains(&self.classes.sim_spec) {
            self.classes.sim_spec = specs.first().cloned().unwrap_or_default();
        }
        let running = self.classes.simulating.is_some();
        let mut go = false;
        ui.horizontal(|ui| {
            let label = ui.label("Level");
            ui.add(egui::DragValue::new(&mut self.classes.sim_level).range(1..=60))
                .labelled_by(label.id);
            if !specs.is_empty() {
                let choices = specs.iter().map(|s| (s.as_str(), s.as_str()));
                let now = self.classes.sim_spec.clone();
                super::items::combo(ui, "Specialization", &now, choices, |s| {
                    self.classes.sim_spec = s.to_string()
                });
            }
            let text = if self.changed() {
                "Save and simulate"
            } else {
                "Simulate"
            };
            go = ui.add_enabled(!running, egui::Button::new(text)).clicked();
            if running {
                ui.spinner();
                ui.label("Fighting…");
            }
        });
        if go {
            if self.changed() {
                self.save();
            }
            if let (Ok(c), Some(packages), None) = (&self.catalog, &self.packages, &self.problem) {
                let folder = c.folder().to_path_buf();
                let packages = vec![packages.clone()];
                let ask = SimAsk {
                    class: id.to_string(),
                    level: self.classes.sim_level,
                    specialization: self.classes.sim_spec.clone(),
                    talents: BTreeMap::new(),
                    creature: String::new(),
                    quality: String::new(),
                    runs: RUNS,
                    seed: 1,
                };
                self.classes.report = None;
                self.classes.simulating = Some(Loading::start(ui.ctx(), move || {
                    simulate(&folder, &packages, &ask)
                }));
            }
        }
        match &self.classes.report {
            Some(Ok(r)) => {
                ui.label(format!("Against {}, {} fights", r.creature, RUNS));
                let band = |b: &wanderdelve_edit::class_sim::Band| {
                    format!("{:.1} (base line {:.1} to {:.1})", b.median, b.low, b.high)
                };
                ui.label(format!("Time to kill {}", band(&r.time_to_kill)));
                ui.label(format!("Health lost {}", band(&r.health_lost)));
                if !r.judged {
                    ui.label(crate::theme::muted(
                        "Only uncommon gear is judged against the base line.",
                    ));
                } else if r.missed.is_empty() {
                    ui.label("Within the base line.");
                }
                for m in &r.missed {
                    ui.label(red(m));
                }
            }
            Some(Err(e)) => {
                ui.label(red(e));
            }
            None => {}
        }
    }

    /// Asks before taking away a part the class names, or a class an origin opens.
    fn class_removing(&mut self, ctx: &egui::Context) {
        let Some(class) = self.classes.picked.clone() else {
            return;
        };
        let asking = match (&self.classes.removing, &self.classes.removing_class) {
            (Some((_, pid, why)), _) => format!("Take away {pid}? {why}"),
            (None, Some(_)) => "Origins the World offers open it. They stop opening it.".to_string(),
            (None, None) => return,
        };
        let mut answer = None;
        egui::Window::new("Take it away?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(asking);
                ui.horizontal(|ui| {
                    if ui.button("Take it away anyway").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(false);
                    }
                });
            });
        let Some(yes) = answer else {
            return;
        };
        let part = self.classes.removing.take();
        let whole = self.classes.removing_class.take();
        if !yes {
            return;
        }
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = match (part, whole) {
            (Some((list, pid, _)), _) => c.remove_part(&class, &list, &pid, true),
            (None, Some(_)) => {
                let gone = c.remove_class(&class, true);
                if gone.is_ok() {
                    self.classes.picked = None;
                }
                gone
            }
            (None, None) => Ok(()),
        };
        self.finish(done);
    }
}
