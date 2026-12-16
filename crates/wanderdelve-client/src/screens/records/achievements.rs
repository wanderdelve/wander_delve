//! The Achievements tab: every achievement the World has by category, the stock ones made from the
//! World with a box each to turn them off and on, and its own, each opened in a form. What makes
//! one that no character can complete shows in red. What the World has is read from its files on
//! another thread, and again once it's saved.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_achievements::Facts;
use wanderdelve_edit::json::text;
use wanderdelve_world::World;
use wanderdelve_world::achievements::{DEFAULT_MAIL_FROM, stock_achievements};

use super::RecordsScreen;
use super::achievement_fields::{
    CRITERIA, criterion_fields, criterion_of, criterion_words, new_criterion, own_fields,
};
use super::items::combo;
use crate::editor::checked::Checked;
use crate::form::{self, Obj, Opts};
use crate::loading::Loading;
use crate::screens::widgets::{ask, count, new_named, pick, red};
use crate::theme::muted;

/// What the list can show, each with what it's called.
const SHOWING: [(&str, &str); 5] = [
    ("", "all"),
    ("own", "the World's own"),
    ("stock", "stock"),
    ("off", "turned off"),
    ("problems", "with problems"),
];

/// Every achievement, or why they don't read.
type Read = Result<Rc<All>, String>;

/// The Achievements tab's state.
#[derive(Default)]
pub(super) struct Achievements {
    new_name: String,
    find: String,
    showing: String,
    pub(super) picked: Option<String>,
    removing: Option<String>,
    /// What the World has, as of these saves.
    facts: Checked<u64, Arc<Facts>>,
    /// Every achievement, as of these edits and saves.
    all: Option<((u64, u64), Read)>,
}

/// Every achievement, those on and the stock ones turned off.
struct All {
    on: Vec<Obj>,
    off: Vec<Obj>,
    /// Where each stock one comes among them, by id, whether it's on or off.
    order: BTreeMap<String, usize>,
    /// What's wrong with each of the World's own, by id.
    problems: BTreeMap<String, Vec<String>>,
}

impl All {
    fn read(v: &Value, facts: &Facts) -> All {
        let records = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_object);
        let mut problems: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in records("problems") {
            let of = problems.entry(text(p, "id").to_string()).or_default();
            of.push(text(p, "text").to_string());
        }
        All {
            on: records("achievements").cloned().collect(),
            off: records("off").cloned().collect(),
            order: stock_achievements(&facts.stock)
                .into_iter()
                .enumerate()
                .map(|(n, a)| (a.id, n))
                .collect(),
            problems,
        }
    }
}

impl RecordsScreen {
    pub(super) fn achievement_tab(&mut self, ui: &mut egui::Ui) {
        let file = match &self.catalog {
            Ok(c) => c.achievement_file(),
            Err(_) => return,
        };
        let file = match file {
            Ok(file) => file,
            Err(_) => {
                ui.label(muted(
                    "Achievements are a World's, and this package isn't a World",
                ));
                return;
            }
        };
        self.read_facts(ui.ctx());
        let facts = match self.achievements.facts.have() {
            Some(Ok(facts)) => facts.clone(),
            Some(Err(e)) => {
                ui.label(red(e));
                return;
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(muted("Reading the World…"));
                });
                return;
            }
        };
        let all = match self.all_achievements(&facts) {
            Ok(all) => all,
            Err(e) => {
                ui.label(red(e));
                return;
            }
        };
        self.scrolled_sides(
            ui,
            "achievement list",
            |records, ui| records.achievement_list(ui, &file, &all, &facts),
            |records, ui| records.achievement_form(ui, &all, &facts),
        );
        self.achievement_removing(ui.ctx(), &all);
    }

    /// Reads what the World has on another thread, once and after each save.
    fn read_facts(&mut self, ctx: &egui::Context) {
        let (Ok(c), Some(packages)) = (&self.catalog, &self.packages) else {
            return;
        };
        let (folder, packages) = (c.folder().to_path_buf(), packages.clone());
        self.achievements.facts.keep_up(ctx, self.saves, || {
            Loading::start(ctx, move || {
                let world = World::open_among(&folder, &packages);
                let world = world.map_err(|e| format!("couldn't read the World: {e}"))?;
                Ok(Arc::new(Facts::of(&world)))
            })
        });
    }

    /// Every achievement, worked out again once something's changed or the World's been read.
    fn all_achievements(&mut self, facts: &Facts) -> Read {
        let saves = if self.achievements.facts.is_for(&self.saves) {
            self.saves
        } else {
            self.saves.wrapping_sub(1)
        };
        let now = (self.edits, saves);
        if let Some((then, all)) = &self.achievements.all
            && *then == now
        {
            return all.clone();
        }
        let c = self.catalog.as_ref().map_err(String::clone)?;
        let all = c.achievements(facts).map(|v| Rc::new(All::read(&v, facts)));
        self.achievements.all = Some((now, all.clone()));
        all
    }

    fn achievement_list(&mut self, ui: &mut egui::Ui, file: &Obj, all: &All, facts: &Facts) {
        let name = &mut self.achievements.new_name;
        let (_, add) = new_named(ui, "New", "Add achievement", name, 130.0);
        if add && let Ok(c) = &mut self.catalog {
            let name = self.achievements.new_name.trim();
            let new = json!({"name": name, "text": "", "category": "General", "coin": {"count": 10000}});
            let new = new.as_object().cloned().unwrap_or_default();
            let done = c.put_achievement(None, &new).map(|a| {
                self.achievements.picked = Some(text(&a, "id").to_string());
                self.achievements.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let every_off = file["off"]
            .as_array()
            .is_some_and(|off| off.iter().any(|o| o == "stock/*" || o == "stock"));
        let mut every = !every_off;
        let boxed = ui.checkbox(&mut every, "Stock achievements, made from the World");
        if boxed.changed() {
            self.turn_stock("stock/*", every, facts);
        }
        let from = text(file, "mailFrom");
        let id = egui::Id::unique("achievement letters from");
        if let Some(t) = self.sized_field(ui, id, "Letters come from", from, DEFAULT_MAIL_FROM, (260.0, 1))
            && let Ok(c) = &mut self.catalog
        {
            let done = c.achievement_mail_from(Some(t.trim()).filter(|t| !t.is_empty()));
            self.finish(done);
        }
        ui.separator();
        egui::Grid::new("achievement filters")
            .num_columns(2)
            .show(ui, |ui| {
                let label = ui.label("Find");
                ui.add(egui::TextEdit::singleline(&mut self.achievements.find).desired_width(170.0))
                    .labelled_by(label.id);
                ui.end_row();
                let now = self.achievements.showing.clone();
                combo(ui, "Show", &now, SHOWING.into_iter(), |s| {
                    self.achievements.showing = s.into();
                });
                ui.end_row();
            });
        let stock = all.on.iter().filter(|a| a.contains_key("stock")).count();
        ui.label(muted(format!(
            "{}, {stock} stock, {} turned off",
            count(all.on.len(), "achievement"),
            all.off.len()
        )));
        let words = self.achievements.find.trim().to_lowercase();
        let showing = self.achievements.showing.clone();
        let fits = |a: &Obj, on: bool| {
            let said = ["name", "text", "category", "id"].map(|k| text(a, k)).join(" ");
            let stock = a.contains_key("stock") || !on;
            said.to_lowercase().contains(&words)
                && match showing.as_str() {
                    "own" => !stock,
                    "stock" => stock && on,
                    "off" => !on,
                    "problems" => all.problems.contains_key(text(a, "id")),
                    _ => true,
                }
        };
        let mut by_category: Vec<(&str, Vec<(&Obj, bool)>)> = Vec::new();
        let on = all.on.iter().map(|a| (a, true));
        let mut every: Vec<_> = on.chain(all.off.iter().map(|a| (a, false))).collect();
        // One turned off stays where it was, the World's own after the stock ones.
        every.sort_by_key(|(a, _)| all.order.get(text(a, "id")).copied().unwrap_or(usize::MAX));
        for (a, on) in every {
            if !fits(a, on) {
                continue;
            }
            let category = text(a, "category");
            match by_category.iter_mut().find(|(c, _)| *c == category) {
                Some((_, list)) => list.push((a, on)),
                None => by_category.push((category, vec![(a, on)])),
            }
        }
        if by_category.is_empty() {
            ui.label(muted("Nothing fits"));
        }
        let mut turned = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (category, list) in by_category {
                ui.strong(format!("{category} ({})", list.len()));
                for (a, on) in list {
                    let (id, name) = (text(a, "id"), text(a, "name"));
                    if id.starts_with("stock/") {
                        let mut ticked = on;
                        let boxed = ui.add_enabled(!every_off, egui::Checkbox::new(&mut ticked, name));
                        if boxed.changed() {
                            turned = Some((id.to_string(), ticked));
                        }
                    } else if pick(ui, &mut self.achievements.picked, id, name) {
                        self.typing.clear();
                    }
                    ui.label(muted(criterion_words(a, facts)));
                    for p in all.problems.get(id).into_iter().flatten() {
                        ui.label(red(p));
                    }
                }
                ui.add_space(6.0);
            }
        });
        if let Some((id, on)) = turned {
            self.turn_stock(&id, on, facts);
        }
    }

    /// Turns stock achievement `id` on or off, or every one for stock/*.
    fn turn_stock(&mut self, id: &str, on: bool, facts: &Facts) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = match on && id != "stock/*" {
            true => c.achievement_stock_on(id, facts),
            false => c.achievement_stock(id, on),
        };
        self.finish(done);
    }

    fn achievement_form(&mut self, ui: &mut egui::Ui, all: &All, facts: &Facts) {
        let picked = self.achievements.picked.clone();
        let is = |a: &&Obj| Some(text(a, "id")) == picked.as_deref();
        let Some(a) = all.on.iter().find(is) else {
            ui.label(muted("Pick one of the World's own, or add one"));
            return;
        };
        let id = text(a, "id").to_string();
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let items = c.nameable("items").into_iter();
        let items = form::owned(
            items
                .map(|n| (n.id.clone(), format!("{} ({})", n.name, n.id)))
                .collect(),
        );
        let others = all.on.iter().filter(|o| text(o, "id") != id);
        let others: Opts = form::owned(
            others
                .map(|o| {
                    let shown = format!("{} · {}", text(o, "name"), text(o, "category"));
                    (text(o, "id").to_string(), shown)
                })
                .collect(),
        );
        ui.heading(text(a, "name"));
        ui.label(muted(format!("id {id}")));
        for p in all.problems.get(&id).into_iter().flatten() {
            ui.label(red(p));
        }
        let form = egui::Id::unique(("achievement", id.clone()));
        let mut now = a.clone();
        let mut changed = form::draw(ui, form, &own_fields(&items), &mut now);
        ui.separator();
        let key = criterion_of(a);
        let mut to = None;
        ui.horizontal(|ui| {
            combo(ui, "Completed by", key, CRITERIA.into_iter(), |k| {
                to = Some(k.to_string());
            });
        });
        changed |= form::draw(ui, form, &criterion_fields(a, facts, &others), &mut now);
        ui.separator();
        let notes = form::area("notes").hint("for the World's makers; the game never shows it");
        changed |= form::draw(ui, form, &[notes], &mut now);
        if ui.button("Remove achievement").clicked() {
            self.achievements.removing = Some(id.clone());
        }
        if let Some(to) = to {
            match new_criterion(&to, facts, &others) {
                Ok(new) => {
                    now.remove(key);
                    now.remove("scope");
                    now.insert(to, new);
                    changed = true;
                }
                Err(e) => self.problem = Some(e),
            }
        }
        if !changed {
            return;
        }
        // It has to say something of what it asks, if only nothing.
        now.entry("text").or_insert(json!(""));
        let gone = a.keys().filter(|k| !now.contains_key(*k));
        let mut fields: Obj = gone.map(|k| (k.clone(), Value::Null)).collect();
        fields.extend(
            now.iter()
                .filter(|(k, v)| a.get(*k) != Some(*v))
                .map(|(k, v)| (k.clone(), v.clone())),
        );
        self.change_achievement(&id, &fields);
    }

    fn change_achievement(&mut self, id: &str, fields: &Map<String, Value>) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.put_achievement(Some(id), fields).map(drop);
        self.finish(done);
    }

    /// Asks before taking an achievement away, saying which others need it.
    fn achievement_removing(&mut self, ctx: &egui::Context, all: &All) {
        let Some(id) = self.achievements.removing.clone() else {
            return;
        };
        let needs = |a: &&Obj| {
            let parts = a.get("achievements").and_then(Value::as_array);
            parts.is_some_and(|parts| parts.iter().any(|p| *p == id))
        };
        let needing: Vec<&str> = all.on.iter().filter(needs).map(|a| text(a, "name")).collect();
        let why = match needing.is_empty() {
            true => "Undo brings it back.".to_string(),
            false => format!("These need it: {}.", needing.join(", ")),
        };
        let Some(yes) = ask(ctx, "Remove this achievement?", why, "Remove it") else {
            return;
        };
        self.achievements.removing = None;
        if yes && let Ok(c) = &mut self.catalog {
            let done = c.remove_achievement(&id);
            self.finish(done);
        }
    }
}

#[cfg(test)]
mod tests;
