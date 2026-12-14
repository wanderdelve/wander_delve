//! The route through a zone, with the gear its quests give at each hub.
use super::{Catalog, Editing, Opts, Questing, Value, word};
use std::collections::BTreeMap;
use wanderdelve_edit::{outlines::inside, sketch::Pin};
use wanderdelve_rules::items::{ARMOR_TYPES, OFF_HANDS, ONE_HANDED, TWO_HANDED};

pub(super) struct Item {
    slot: String,
    name: String,
    level: i64,
}
pub(super) type Gear = BTreeMap<String, Item>;

pub(super) fn gear(c: &mut Catalog, items: &Opts) -> Gear {
    let mut out = Gear::new();
    for (id, name) in items.iter() {
        let Some(item) = c.named("items", id) else {
            continue;
        };
        let Some(slot) = item.get("slot").and_then(Value::as_str) else {
            continue;
        };
        let slot = if let Some(t) = item.get("weaponType").and_then(Value::as_str) {
            t.to_owned()
        } else if let Some(a) = item.get("armorType").and_then(Value::as_str) {
            format!("{a} {slot}")
        } else {
            slot.to_owned()
        };
        let level = item
            .get("itemLevel")
            .or_else(|| item.get("level"))
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let key = id.split_once('/').map_or(id.as_str(), |(_, k)| k);
        out.entry(key.into()).or_insert_with(|| Item {
            slot: slot.clone(),
            name: name.clone(),
            level,
        });
        out.insert(
            id.clone(),
            Item {
                slot,
                name: name.clone(),
                level,
            },
        );
    }
    out
}

fn hub_level(h: &Pin) -> Option<i64> {
    h.rest.get("levels")?.get(0)?.as_i64()
}

fn hub_of<'a>(q: &Value, hubs: &'a [Pin], e: &Editing) -> Option<&'a Pin> {
    if let Some(h) = hubs.iter().find(|h| h.id == word(q, "hub")) {
        return Some(h);
    }
    let giver = e.unit(word(q, "giver"))?;
    hubs.iter()
        .filter_map(|h| {
            let d = (h.at[0] - giver.at.0).hypot(h.at[1] - giver.at.2);
            (d <= h.rest.get("reach").and_then(Value::as_f64).unwrap_or(400.)).then_some((h, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| h)
}

impl Questing {
    pub(super) fn reward_grid(&mut self, ui: &mut egui::Ui, e: &Editing, quests: &[Value], gear: &Gear) {
        let Ok(zone) = e.zone(&self.zone) else {
            ui.label("Choose a zone to see what each hub rewards.");
            return;
        };
        let route = e
            .routes()
            .into_iter()
            .find(|r| r.zone == zone.id)
            .map(|r| r.hubs)
            .unwrap_or_default();
        let mut hubs = e.pins("hubs").unwrap_or_default();
        hubs.retain(|h| inside(&zone.points, h.at));
        hubs.sort_by_key(|h| {
            (
                route.iter().position(|id| id == &h.id).unwrap_or(usize::MAX),
                hub_level(h).unwrap_or(0),
                h.name.clone(),
            )
        });
        let mut columns = vec![];
        for a in ARMOR_TYPES {
            for slot in [
                "head",
                "shoulders",
                "chest",
                "wrists",
                "hands",
                "waist",
                "legs",
                "feet",
            ] {
                columns.push(format!("{a} {slot}"));
            }
        }
        for slot in ["neck", "back", "finger", "trinket"]
            .iter()
            .chain(ONE_HANDED)
            .chain(TWO_HANDED)
            .chain(OFF_HANDS)
        {
            if !columns.iter().any(|s| s == slot) {
                columns.push(slot.to_string());
            }
        }
        let mut cells = BTreeMap::<(&str, &str), Vec<(&Item, &Value)>>::new();
        let mut levels = BTreeMap::new();
        for q in quests.iter().filter(|q| word(q, "zone") == zone.id) {
            let hub = hub_of(q, &hubs, e).map_or("", |h| h.id.as_str());
            levels.entry(hub).or_insert(q["level"].as_i64().unwrap_or(1));
            for key in ["items", "choice"] {
                for entry in q["rewards"][key].as_array().into_iter().flatten() {
                    let id = entry
                        .as_str()
                        .or_else(|| entry["item"].as_str())
                        .or_else(|| entry["id"].as_str());
                    if let Some(item) = id.and_then(|id| gear.get(id)) {
                        cells.entry((hub, &item.slot)).or_default().push((item, q));
                    }
                }
            }
        }
        ui.label("Click an item level to open its quest. Red marks a gap of five levels or more.");
        let mut last = BTreeMap::new();
        let mut first = None;
        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("zone gear").striped(true).show(ui, |ui| {
                ui.strong("Hub");
                for col in &columns {
                    if cells.keys().any(|(_, s)| s == col) {
                        ui.strong(col);
                    } else {
                        ui.weak(col);
                    }
                }
                ui.end_row();
                for h in hubs
                    .iter()
                    .map(Some)
                    .chain(levels.contains_key("").then_some(None))
                {
                    let id = h.map_or("", |h| h.id.as_str());
                    ui.label(h.map_or("No hub", |h| h.name.as_str()));
                    let level = h.and_then(hub_level).or_else(|| levels.get(id).copied());
                    first = first.or(level);
                    for col in &columns {
                        if let Some(got) = cells.get(&(id, col.as_str())) {
                            ui.horizontal(|ui| {
                                for (item, q) in got {
                                    let tip = format!("{} from {}", item.name, word(q, "name"));
                                    if ui.link(item.level.to_string()).on_hover_text(tip).clicked() {
                                        self.choose(word(q, "id"));
                                        self.page = 2;
                                    }
                                }
                            });
                            last.insert(col, got.iter().filter_map(|(_, q)| q["level"].as_i64()).max());
                        } else if h.is_some()
                            && cells.keys().any(|(_, s)| s == col)
                            && level
                                .zip(last.get(col).copied().unwrap_or(first))
                                .is_some_and(|(l, prev)| l - prev >= 5)
                        {
                            ui.colored_label(egui::Color32::LIGHT_RED, "Gap");
                        } else {
                            ui.weak("·");
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}
