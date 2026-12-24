//! The Professions tab: the professions the World lists and the package's own, a new one by name,
//! and the one picked's name, kind, words, ranks, what it needs and gathers, and its entries: its
//! recipes, items, nodes, corpses, catches and drops, each kept whole. Another package's profession
//! changes only through the World's change to it: its entries and notes.

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_professions::ENTRY_LISTS;
use wanderdelve_edit::json::text;

use super::RecordsScreen;
use super::items::combo;
use super::profession_fields::{Lists, entry_fields, gathering_fields};
use crate::form;
use crate::screens::widgets::{new_named, pick, red};

/// The Professions tab's state.
#[derive(Default)]
pub(super) struct Professions {
    new_name: String,
    picked: Option<String>,
    /// The list of entries shown.
    list: usize,
    /// The name an unlisted one's to be listed under.
    listing: String,
    /// The entry opened to edit: its list and id.
    open: Option<(String, String)>,
}

/// A line saying what an entry is, its id and the name or item it gives.
fn summary(e: &Value) -> String {
    let s = |k: &str| text(e, k);
    let id = s("id");
    let rest = [s("name"), s("item"), s("makes")]
        .into_iter()
        .find(|t| !t.is_empty());
    match rest {
        Some(r) => format!("{id} · {r}"),
        None => id.to_string(),
    }
}

impl RecordsScreen {
    pub(super) fn profession_tab(&mut self, ui: &mut egui::Ui, shared: &mut crate::Shared) {
        self.staged_sides(
            ui,
            shared,
            "profession list",
            Self::profession_list,
            Self::profession_staged,
            Self::profession_form,
        );
    }

    /// The ability the item entry open casts, if it's one that casts one.
    fn profession_staged(&mut self) -> Option<(Vec<String>, Value, Vec<Value>)> {
        let name = self.professions.picked.clone()?;
        let (list, id) = self.professions.open.clone()?;
        if list != "items" {
            return None;
        }
        let p = self.catalog.as_mut().ok()?.profession(&name).ok()?;
        let entry = p
            .get("items")?
            .as_array()?
            .iter()
            .find(|e| e.get("id").and_then(Value::as_str) == Some(&id))?
            .as_object()?
            .clone();
        super::items::item_ability(&entry, vec!["profession".into(), name, id])
    }

    fn profession_list(&mut self, ui: &mut egui::Ui) {
        let (_, add) = new_named(
            ui,
            "New profession",
            "Add profession",
            &mut self.professions.new_name,
            120.0,
        );
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_profession(&self.professions.new_name).map(|id| {
                self.professions.picked = Some(id);
                self.professions.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let rows = c.professions();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for r in rows {
                let how = match (r.own, r.changed, r.listed) {
                    (_, _, false) => "not listed",
                    (true, _, _) => "own",
                    (false, true, _) => "changed",
                    (false, false, _) => "as it is",
                };
                let line = format!("{} · {how}", r.title);
                if pick(ui, &mut self.professions.picked, &r.name, &line) {
                    self.professions.open = None;
                    self.typing.clear();
                }
            }
        });
    }

    fn change_profession(&mut self, name: &str, key: &str, value: Value) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.change_profession(name, &Map::from_iter([(key.to_string(), value)]));
        self.finish(done);
    }

    fn profession_form(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.professions.picked.clone() else {
            ui.label(crate::theme::muted("Pick a profession, or add one"));
            return;
        };
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let p = match c.profession(&name) {
            Ok(p) => p,
            Err(e) => {
                ui.label(red(e));
                return;
            }
        };
        let row = c.professions().into_iter().find(|r| r.name == name);
        let own = row.as_ref().is_none_or(|r| r.own);
        let listed = row.as_ref().is_some_and(|r| r.listed);
        let problems = c.check_profession(&name).unwrap_or_default();
        let s = |k: &str| text(&p, k).to_string();
        ui.heading(s("name"));
        let id = row.as_ref().map_or(name.clone(), |r| r.id.clone());
        ui.label(crate::theme::muted(if own {
            format!("listed as {name}, its own")
        } else {
            format!("listed as {name}, from {id}: only its entries and notes change here")
        }));
        for problem in problems {
            ui.label(red(problem));
        }
        let fid = |part: &str| egui::Id::unique(("profession", name.clone(), part.to_string()));
        let mut set: Option<(&str, Value)> = None;
        egui::Grid::new("profession fields")
            .num_columns(2)
            .show(ui, |ui| {
                let words: &[(&str, &str)] = if own {
                    &[
                        ("name", "Name"),
                        ("icon", "Icon"),
                        ("description", "Description"),
                        ("notes", "Notes"),
                    ]
                } else {
                    &[("notes", "Notes")]
                };
                for (key, label) in words {
                    if let Some(t) = self.field(ui, fid(key), label, &s(key), "") {
                        let t = t.trim().to_string();
                        let v = if t.is_empty() && *key != "name" {
                            Value::Null
                        } else {
                            json!(t)
                        };
                        set = Some((key, v));
                    }
                    ui.end_row();
                }
                if own {
                    let kinds = [("primary", "primary"), ("secondary", "secondary")].into_iter();
                    combo(ui, "Kind", &s("kind"), kinds, |k| set = Some(("kind", json!(k))));
                    ui.end_row();
                }
            });
        let lists = self.profession_lists(&name, &p);
        if own {
            let mut held = p.clone();
            let fid = egui::Id::unique(("profession gathering", name.clone()));
            if form::draw(ui, fid, &gathering_fields(&lists), &mut held) {
                for key in ["gathers", "needs"] {
                    if held.get(key) != p.get(key) && set.is_none() {
                        set = Some((key, held.get(key).cloned().unwrap_or(Value::Null)));
                    }
                }
            }
        }
        if own {
            self.profession_ranks(ui, &p, &mut set);
        }
        if let Some((key, value)) = set {
            self.change_profession(&name, key, value);
            return;
        }
        ui.separator();
        self.profession_entries(ui, &name, &p, &lists);
        ui.separator();
        self.profession_listing(ui, &name, &id, own, listed);
    }

    /// Its ranks, each a row of name, highest skill, level to learn it and cost.
    fn profession_ranks(
        &mut self,
        ui: &mut egui::Ui,
        p: &Map<String, Value>,
        set: &mut Option<(&str, Value)>,
    ) {
        ui.strong("Ranks");
        let ranks: Vec<Value> = p
            .get("ranks")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut now = ranks.clone();
        egui::Grid::new("ranks").num_columns(8).show(ui, |ui| {
            for (n, rank) in ranks.iter().enumerate() {
                let fid = |key: &str| egui::Id::unique(("rank", n, key.to_string()));
                let name = rank
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if let Some(t) = self.field(ui, fid("name"), &format!("Rank {}", n + 1), &name, "") {
                    now[n]["name"] = json!(t.trim());
                }
                for (key, what) in [("max", "up to"), ("level", "from level"), ("cost", "costs")] {
                    let v = rank
                        .get(key)
                        .and_then(Value::as_i64)
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    if let Some(t) = self.field(ui, fid(key), &format!("Rank {} {what}", n + 1), &v, "") {
                        match t.trim().parse::<i64>() {
                            Ok(v) => now[n][key] = json!(v),
                            Err(_) => self.problem = Some(format!("a rank's {what} is a whole number")),
                        }
                    }
                }
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Add rank").clicked() {
                let last = ranks
                    .last()
                    .cloned()
                    .unwrap_or_else(|| json!({"max": 0, "level": 1, "cost": 10}));
                let max = last.get("max").and_then(Value::as_i64).unwrap_or(0) + 75;
                let level = last.get("level").and_then(Value::as_i64).unwrap_or(1) + 15;
                let cost = last.get("cost").and_then(Value::as_i64).unwrap_or(10) * 10;
                now.push(json!({"name": "New rank", "max": max, "level": level, "cost": cost}));
            }
            if ranks.len() > 1 && ui.button("Take away last rank").clicked() {
                now.pop();
            }
        });
        if now != ranks && set.is_none() {
            *set = Some(("ranks", json!(now)));
        }
    }

    /// What its forms pick from.
    fn profession_lists(&mut self, name: &str, p: &Map<String, Value>) -> Lists {
        let Ok(c) = &mut self.catalog else {
            return Lists::default();
        };
        let pairs = |list: Vec<(String, String)>| form::owned(list);
        let items = pairs(
            c.nameable("items")
                .into_iter()
                .map(|n| (n.id.clone(), format!("{} ({})", n.name, n.id)))
                .collect(),
        );
        let professions = pairs(
            c.professions()
                .into_iter()
                .filter(|r| r.listed && r.name != name)
                .map(|r| (r.name.clone(), r.title))
                .collect(),
        );
        let factions = pairs(c.factions().into_iter().map(|f| (f.id, f.name)).collect());
        let ids = |list: &str| -> Vec<(String, String)> {
            p.get(list)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|e| {
                    let id = e.get("id")?.as_str()?.to_string();
                    let shown = e
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|n| !n.is_empty())
                        .unwrap_or(&id)
                        .to_string();
                    Some((id, shown))
                })
                .collect()
        };
        let recipes = ids("recipes")
            .into_iter()
            .map(|(id, shown)| (format!("{name}/{id}"), shown))
            .collect();
        Lists {
            items,
            professions,
            factions,
            recipes: pairs(recipes),
            nodes: pairs(ids("nodes")),
        }
    }

    /// Its entries, a list at a time: each a line, opened to edit in a form, copied or taken away.
    fn profession_entries(&mut self, ui: &mut egui::Ui, name: &str, p: &Map<String, Value>, lists: &Lists) {
        ui.horizontal(|ui| {
            for (n, (list, _)) in ENTRY_LISTS.iter().enumerate() {
                let count = p.get(*list).and_then(Value::as_array).map_or(0, Vec::len);
                let label = format!("{list} ({count})");
                if ui.selectable_label(self.professions.list == n, label).clicked() {
                    self.professions.list = n;
                    self.professions.open = None;
                }
            }
        });
        let (list, one) = ENTRY_LISTS[self.professions.list];
        let entries: Vec<Value> = p.get(list).and_then(Value::as_array).cloned().unwrap_or_default();
        let mut done = None;
        for e in &entries {
            let id = e
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let open = self
                .professions
                .open
                .as_ref()
                .is_some_and(|(l, i)| l == list && *i == id);
            ui.horizontal(|ui| {
                ui.label(summary(e));
                let toggle = if open {
                    format!("Close {id}")
                } else {
                    format!("Edit {id}")
                };
                if ui.small_button(toggle).clicked() {
                    self.professions.open = (!open).then(|| (list.to_string(), id.clone()));
                }
                if ui.small_button(format!("Copy {id}")).clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    done = Some(c.add_entry(name, list, Some(e)).map(drop));
                }
                if ui.small_button(format!("Take away {id}")).clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    done = Some(c.remove_entry(name, list, &id));
                }
            });
            if open {
                let mut entry = e.as_object().cloned().unwrap_or_default();
                let fields = entry_fields(list, lists, &entry);
                let fid = egui::Id::unique(("profession entry", name.to_string(), list, id.clone()));
                let changed = ui
                    .indent(fid, |ui| form::draw(ui, fid, &fields, &mut entry))
                    .inner;
                if changed && let Ok(c) = &mut self.catalog {
                    done = Some(c.put_entry(name, list, &Value::Object(entry)));
                }
            }
        }
        if ui.button(format!("Add {one}")).clicked()
            && let Ok(c) = &mut self.catalog
        {
            done = Some(c.add_entry(name, list, None).map(|id| {
                self.professions.open = Some((list.to_string(), id));
            }));
        }
        if let Some(done) = done {
            self.finish(done);
        }
    }

    /// Where the World lists it, and taking it away.
    fn profession_listing(&mut self, ui: &mut egui::Ui, name: &str, id: &str, own: bool, listed: bool) {
        let mut done = None;
        ui.horizontal(|ui| {
            if listed {
                if ui.button("Unlist from the World").clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    done = Some(c.unlist_profession(name));
                }
            } else {
                let label = ui.label("List as");
                ui.add(egui::TextEdit::singleline(&mut self.professions.listing).desired_width(120.0))
                    .labelled_by(label.id);
                if ui.button("List in the World").clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    let under = self.professions.listing.trim().to_string();
                    let under = if under.is_empty() { id.to_string() } else { under };
                    done = Some(c.list_profession(&under, id).map(|()| {
                        self.professions.picked = Some(under.clone());
                        self.professions.listing.clear();
                    }));
                }
            }
        });
        if own
            && ui.button("Remove profession").clicked()
            && let Ok(c) = &mut self.catalog
        {
            let removed = c.remove_profession(id);
            if removed.is_ok() {
                self.professions.picked = None;
            }
            done = Some(removed);
        }
        if let Some(done) = done {
            self.finish(done);
        }
    }
}
