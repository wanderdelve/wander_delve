//! The Classes tab: the package's classes, a new one by name, and the one picked's own fields, its
//! parts (abilities, statuses, units, specializations and resources) and its talents tier by tier,
//! each opened in a form of its fields, and a simulator that fights it as saved against a mob of its level.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use wanderdelve_edit::catalog_classes::{
    FIRST_TALENT_TIER, LAST_TALENT_TIER, PART_LISTS, RESOURCE_KINDS, TALENT_TIER_STEP,
};
use wanderdelve_edit::class_sim::{SimAsk, SimReport, simulate};
use wanderdelve_edit::json::text;

use super::RecordsScreen;
use super::class_fields::{class_fields, part_fields, talent_fields};
use super::fields::Made;
use crate::Shared;
use crate::ability_stage::AbilityStage;
use crate::form;
use crate::loading::Loading;
use crate::screens::widgets::{ask, count, new_named, pick, red};

/// How many fights a simulation runs.
const RUNS: usize = 20;

/// The Classes tab's state.
#[derive(Default)]
pub(super) struct Classes {
    new_name: String,
    picked: Option<String>,
    /// The list of parts shown.
    list: usize,
    /// The part or talent opened to edit: its list, or "talents <level>", and its id.
    open: Option<(String, String)>,
    /// What's asked about before it's taken away.
    removing: Option<Removing>,
    sim_level: i64,
    sim_spec: String,
    simulating: Option<Loading<Result<SimReport, String>>>,
    report: Option<Result<SimReport, String>>,
    /// The stage playing the ability opened, and which class's and ability it is.
    stage: AbilityStage,
    staged: Option<(String, String)>,
}

/// How a class's caster looks on the stage.
static CASTER_LOOK: std::sync::LazyLock<Value> =
    std::sync::LazyLock::new(|| serde_json::json!({"body": "human"}));

/// A part its class still names, or a class an origin opens, asked about before it's taken away.
struct Removing {
    class: String,
    /// The part's list and id, or None for the class itself.
    part: Option<(String, String)>,
    /// Why it was kept.
    why: String,
}

/// A line saying what a part or talent is: its id or key, and its name.
fn summary(p: &Value, key: &str) -> String {
    let s = |k: &str| text(p, k);
    match s("name") {
        "" => s(key).to_string(),
        name => format!("{} · {name}", s(key)),
    }
}

impl RecordsScreen {
    pub(super) fn class_tab(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        if let Some(report) = self.classes.simulating.as_ref().and_then(Loading::take) {
            self.classes.simulating = None;
            self.classes.report = Some(report);
        }
        self.sides(ui, "class list", Self::class_list, |records, ui| {
            records.class_stage(ui, shared);
            egui::ScrollArea::vertical().show(ui, |ui| records.class_form(ui));
        });
        self.class_removing(ui.ctx());
    }

    /// The ability opened to edit, if one is: its class and id, the ability as it is now, and
    /// its class's statuses, whose auras it may show.
    fn staged(&self) -> Option<((String, String), Value, Vec<Value>)> {
        let class_id = self.classes.picked.as_ref()?;
        let (list, id) = self.classes.open.as_ref()?;
        if list != "abilities" {
            return None;
        }
        let class = self.catalog.as_ref().ok()?.class(class_id).ok()?;
        let of = |key: &str| {
            class
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let ability = of("abilities")
            .into_iter()
            .find(|a| a.get("id").and_then(Value::as_str) == Some(id))?;
        Some(((class_id.clone(), id.clone()), ability, of("statuses")))
    }

    /// The stage over the form while an ability's open, playing it as it's changed.
    fn class_stage(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let Some((key, ability, statuses)) = self.staged() else {
            return;
        };
        if self.classes.staged.as_ref() != Some(&key) {
            self.classes.stage = AbilityStage::default();
            self.classes.staged = Some(key);
        }
        let pool;
        let set = match self.catalog.as_ref().ok().and_then(|c| c.set()) {
            Some(set) => set,
            None => {
                pool = crate::packages::pool(&crate::packages::folder(&shared.folders.packages()));
                &pool
            }
        };
        let stage = &mut self.classes.stage;
        egui::CollapsingHeader::new("Stage")
            .default_open(true)
            .show(ui, |ui| {
                stage.show(ui, shared, &ability, &CASTER_LOOK, &statuses, set)
            });
        ui.separator();
    }

    fn class_list(&mut self, ui: &mut egui::Ui) {
        let (_, add) = new_named(ui, "New class", "Add class", &mut self.classes.new_name, 130.0);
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
                    n => format!(" · {}", count(n, "problem")),
                };
                let line = format!("{} · {} abilities{trouble}", r.name, r.abilities);
                if pick(ui, &mut self.classes.picked, &r.id, &line) {
                    self.classes.report = None;
                    self.classes.open = None;
                    self.typing.clear();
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
        ui.heading(text(&class, "name"));
        ui.label(crate::theme::muted(format!("id {id}")));
        if let Ok(c) = &self.catalog {
            for p in c.check_class(&id).unwrap_or_default() {
                ui.label(red(p));
            }
        }
        let made = Made::of(&class);
        let fields = class_fields(&made);
        let mut held = class.clone();
        let fid = egui::Id::unique(("class form", id.clone()));
        if form::draw(ui, fid, &fields, &mut held) {
            let mut changes = Map::new();
            for f in &fields {
                if held.get(&f.key) != class.get(&f.key) {
                    changes.insert(f.key.clone(), held.get(&f.key).cloned().unwrap_or(Value::Null));
                }
            }
            if let Ok(c) = &mut self.catalog {
                let done = c.change_class(&id, &changes).map(drop);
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
                Ok(Err(why)) => {
                    self.classes.removing = Some(Removing {
                        class: id.clone(),
                        part: None,
                        why,
                    });
                }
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
                    self.classes.open = None;
                }
            }
        });
        let (list, key) = PART_LISTS[self.classes.list];
        let parts: Vec<Value> = class
            .get(list)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let made = Made::of(class);
        let mut done = None;
        for part in &parts {
            let pid = part
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let open = self
                .classes
                .open
                .as_ref()
                .is_some_and(|(l, i)| l == list && *i == pid);
            ui.horizontal(|ui| {
                ui.label(summary(part, key));
                let toggle = if open {
                    format!("Close {pid}")
                } else {
                    format!("Edit {pid}")
                };
                if ui.small_button(toggle).clicked() {
                    self.classes.open = (!open).then(|| (list.to_string(), pid.clone()));
                }
                if ui.small_button(format!("Take away {pid}")).clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    match c.remove_part(id, list, &pid, false) {
                        Ok(()) => done = Some(Ok(())),
                        Err(why) => {
                            self.classes.removing = Some(Removing {
                                class: id.to_string(),
                                part: Some((list.to_string(), pid.clone())),
                                why,
                            });
                        }
                    }
                }
            });
            if open {
                let mut held = part.as_object().cloned().unwrap_or_default();
                let fid = egui::Id::unique(("class part", id.to_string(), list, pid.clone()));
                let fields = part_fields(list, &made);
                let changed = ui.indent(fid, |ui| form::draw(ui, fid, &fields, &mut held)).inner;
                if changed && let Ok(c) = &mut self.catalog {
                    done = Some(c.put_part(id, list, &Value::Object(held)));
                }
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
        let made = Made::of(class);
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
                let open = self
                    .classes
                    .open
                    .as_ref()
                    .is_some_and(|(l, i)| *l == list && *i == tid);
                ui.indent(("talent", level, &tid), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(summary(t, "id"));
                        let toggle = if open {
                            format!("Close {tid}")
                        } else {
                            format!("Edit {tid}")
                        };
                        if ui.small_button(toggle).clicked() {
                            self.classes.open = (!open).then(|| (list.clone(), tid.clone()));
                        }
                        if ui.small_button(format!("Take away {tid}")).clicked()
                            && let Ok(c) = &mut self.catalog
                        {
                            done = Some(c.remove_talent(id, &tid));
                        }
                    });
                    if open {
                        let mut held = t.as_object().cloned().unwrap_or_default();
                        let fid = egui::Id::unique(("talent form", id.to_string(), tid.clone()));
                        if form::draw(ui, fid, &talent_fields(&made, level), &mut held)
                            && let Ok(c) = &mut self.catalog
                        {
                            done = Some(c.put_talent(id, level, &Value::Object(held)));
                        }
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
        let Some(Removing { class, part, why }) = &self.classes.removing else {
            return;
        };
        let asking = match part {
            Some((_, pid)) => format!("Take away {pid}? {why}"),
            None => format!("Remove {class}? {why}. They stop opening it."),
        };
        let answer = ask(ctx, "Take it away?", asking, "Take it away anyway");
        let Some(yes) = answer else {
            return;
        };
        let Some(Removing { class, part, .. }) = self.classes.removing.take().filter(|_| yes) else {
            return;
        };
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = match part {
            Some((list, pid)) => c.remove_part(&class, &list, &pid, true),
            None => {
                let gone = c.remove_class(&class, true);
                if gone.is_ok() && self.classes.picked.as_ref() == Some(&class) {
                    self.classes.picked = None;
                }
                gone
            }
        };
        self.finish(done);
    }
}
