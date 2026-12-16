//! The Loot tables tab: the package's loot tables, a new one by name, and the one picked's bands,
//! each from a level with its gold, its chance of gear and its pools of items, each pool with its
//! chance and how many it gives. Every change is checked as the game reads tables.

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_items::{ITEMS, LOOT_TABLES, loot_table_problems};

use super::{RecordsScreen, red};
use crate::form::number_in;

/// The Loot tables tab's state.
#[derive(Default)]
pub(super) struct Loot {
    new_name: String,
    picked: Option<String>,
}

/// A number field's words for `v`, or "".
fn shown(v: Option<&Value>) -> String {
    v.and_then(Value::as_f64)
        .map(|n| n.to_string())
        .unwrap_or_default()
}

/// A pool's count as words: "2", "1-3", or "" for one.
fn count_text(v: Option<&Value>) -> String {
    match v
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_i64).collect::<Vec<_>>())
    {
        Some(c) if c.len() == 2 && c[0] == c[1] => c[0].to_string(),
        Some(c) if c.len() == 2 => format!("{}-{}", c[0], c[1]),
        _ => String::new(),
    }
}

/// A change to the table picked, made where the form says.
enum Change {
    /// A band's or pool's field set, or taken away for null: band, pool, key.
    Set(usize, Option<usize>, &'static str, Value),
    AddBand,
    RemoveBand(usize),
    AddPool(usize),
    RemovePool(usize, usize),
}

impl RecordsScreen {
    pub(super) fn loot_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("loot list")
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| self.loot_list(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.loot_form(ui));
        });
    }

    fn loot_list(&mut self, ui: &mut egui::Ui) {
        let mut add = false;
        ui.horizontal(|ui| {
            let label = ui.label("New loot table");
            ui.add(
                egui::TextEdit::singleline(&mut self.loot.new_name)
                    .hint_text("its name")
                    .desired_width(120.0),
            )
            .labelled_by(label.id);
            add = ui
                .add_enabled(
                    !self.loot.new_name.trim().is_empty(),
                    egui::Button::new("Add table"),
                )
                .clicked();
        });
        if add && let Ok(c) = &mut self.catalog {
            let name = self.loot.new_name.trim().to_string();
            let id = c.new_id(LOOT_TABLES, &name);
            let table = json!({"name": name, "bands": [{"from": 1, "gold": 0}]});
            let done = c.put_loot_table(&id, table.as_object().expect("an object"));
            if done.is_ok() {
                self.loot.picked = Some(id);
                self.loot.new_name.clear();
            }
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        let mut tables = c.loot_tables_own();
        tables.sort_by(|a, b| a.1.cmp(&b.1));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, name) in tables {
                let picked = self.loot.picked.as_deref() == Some(id.as_str());
                if ui.selectable_label(picked, &name).clicked() {
                    self.loot.picked = Some(id);
                    self.typing = None;
                }
            }
        });
    }

    fn loot_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.loot.picked.clone() else {
            ui.label(crate::theme::muted("Pick a loot table, or add one"));
            return;
        };
        let Some(table) = self
            .catalog
            .as_ref()
            .ok()
            .and_then(|c| c.get(LOOT_TABLES, &id).cloned())
        else {
            self.loot.picked = None;
            return;
        };
        let names: Vec<String> = self
            .catalog
            .as_mut()
            .map(|c| c.nameable(ITEMS).into_iter().map(|n| n.id).collect())
            .unwrap_or_default();
        for p in loot_table_problems(&table, &|i| names.iter().any(|n| n == i)) {
            ui.label(red(p));
        }
        let fid = |part: String| egui::Id::unique(("loot", id.clone(), part));
        let name = table
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let typed = ui
            .horizontal(|ui| self.field(ui, fid("name".into()), "Name", &name, ""))
            .inner;
        if let Some(t) = typed {
            let mut t2 = table.clone();
            t2.insert("name".into(), json!(t.trim()));
            self.put_table(&id, t2);
            return;
        }
        let bands = table
            .get("bands")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut change = None;
        for (b, band) in bands.iter().enumerate() {
            ui.separator();
            egui::Grid::new(("band", b)).num_columns(2).show(ui, |ui| {
                for (key, label, hint) in [
                    ("from", "From level", ""),
                    ("gold", "Gold", "copper"),
                    ("gear", "Gear chance", "0 to 1"),
                ] {
                    let now = shown(band.get(key));
                    if let Some(t) = self.field(ui, fid(format!("{b}/{key}")), label, &now, hint) {
                        match t.trim() {
                            "" if key == "gear" => change = Some(Change::Set(b, None, key, Value::Null)),
                            t => match number_in(t) {
                                Some(n) if key == "gear" => {
                                    change = Some(Change::Set(b, None, key, json!(n)))
                                }
                                Some(n) => change = Some(Change::Set(b, None, key, json!(n.round() as i64))),
                                None => self.problem = Some(format!("{} is a number", label.to_lowercase())),
                            },
                        }
                    }
                    ui.end_row();
                }
            });
            let pools = band
                .get("pools")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (p, pool) in pools.iter().enumerate() {
                ui.indent(("pool", b, p), |ui| {
                    egui::Grid::new(("pool", b, p)).num_columns(2).show(ui, |ui| {
                        let chance = shown(pool.get("chance"));
                        if let Some(t) =
                            self.field(ui, fid(format!("{b}/{p}/chance")), "Chance", &chance, "0 to 1")
                        {
                            match number_in(&t) {
                                Some(n) => change = Some(Change::Set(b, Some(p), "chance", json!(n))),
                                None => self.problem = Some("a chance is a number from 0 to 1".into()),
                            }
                        }
                        ui.end_row();
                        let items: Vec<&str> = pool
                            .get("items")
                            .and_then(Value::as_array)
                            .map(|a| a.iter().filter_map(Value::as_str).collect())
                            .unwrap_or_default();
                        let now = items.join(", ");
                        if let Some(t) = self.field(
                            ui,
                            fid(format!("{b}/{p}/items")),
                            "Items",
                            &now,
                            "item ids, by commas",
                        ) {
                            let items: Vec<&str> =
                                t.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
                            change = Some(Change::Set(b, Some(p), "items", json!(items)));
                        }
                        ui.end_row();
                        let count = count_text(pool.get("count"));
                        if let Some(t) = self.field(ui, fid(format!("{b}/{p}/count")), "Count", &count, "1") {
                            match crate::screens::edit::parse_levels(&t) {
                                Ok(Some([a, z])) => {
                                    change = Some(Change::Set(b, Some(p), "count", json!([a, z])))
                                }
                                Ok(None) => change = Some(Change::Set(b, Some(p), "count", Value::Null)),
                                Err(_) => {
                                    self.problem = Some("a count is a number or two, such as 1-3".into())
                                }
                            }
                        }
                        ui.end_row();
                    });
                    if ui.small_button("Take away pool").clicked() {
                        change = Some(Change::RemovePool(b, p));
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Add pool").clicked() {
                    change = Some(Change::AddPool(b));
                }
                if bands.len() > 1 && ui.button("Take away band").clicked() {
                    change = Some(Change::RemoveBand(b));
                }
            });
        }
        ui.separator();
        if ui.button("Add band").clicked() {
            change = Some(Change::AddBand);
        }
        if let Some(change) = change {
            let first_item = names.first().cloned();
            self.change_table(&id, table, change, first_item);
            return;
        }
        ui.separator();
        if ui.button("Remove loot table").clicked()
            && let Ok(c) = &mut self.catalog
        {
            let done = c.remove_loot_table(&id);
            if done.is_ok() {
                self.loot.picked = None;
            }
            self.finish(done);
        }
    }

    fn change_table(
        &mut self,
        id: &str,
        mut table: Map<String, Value>,
        change: Change,
        first_item: Option<String>,
    ) {
        let bands = table.entry("bands").or_insert_with(|| json!([]));
        let Some(bands) = bands.as_array_mut() else {
            return;
        };
        match change {
            Change::Set(b, pool, key, value) => {
                let Some(band) = bands.get_mut(b).and_then(Value::as_object_mut) else {
                    return;
                };
                let target = match pool {
                    None => band,
                    Some(p) => {
                        let Some(pool) = band
                            .get_mut("pools")
                            .and_then(Value::as_array_mut)
                            .and_then(|ps| ps.get_mut(p))
                            .and_then(Value::as_object_mut)
                        else {
                            return;
                        };
                        pool
                    }
                };
                if value.is_null() {
                    target.remove(key);
                } else {
                    target.insert(key.into(), value);
                }
            }
            Change::AddBand => {
                let from = bands
                    .iter()
                    .filter_map(|b| b.get("from")?.as_i64())
                    .max()
                    .unwrap_or(0)
                    + 10;
                bands.push(json!({"from": from, "gold": 0}));
            }
            Change::RemoveBand(b) => {
                bands.remove(b);
            }
            Change::AddPool(b) => {
                let Some(item) = first_item else {
                    self.problem = Some("there are no items to put in a pool".into());
                    return;
                };
                if let Some(band) = bands.get_mut(b).and_then(Value::as_object_mut) {
                    let pools = band.entry("pools").or_insert_with(|| json!([]));
                    if let Some(pools) = pools.as_array_mut() {
                        pools.push(json!({"chance": 0.5, "items": [item]}));
                    }
                }
            }
            Change::RemovePool(b, p) => {
                if let Some(pools) = bands
                    .get_mut(b)
                    .and_then(|band| band.get_mut("pools"))
                    .and_then(Value::as_array_mut)
                {
                    pools.remove(p);
                    if pools.is_empty() {
                        bands[b].as_object_mut().expect("a band").remove("pools");
                    }
                }
            }
        }
        self.put_table(id, table);
    }

    fn put_table(&mut self, id: &str, table: Map<String, Value>) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.put_loot_table(id, &table);
        self.finish(done);
    }
}
