//! The Factions tab: the package's reputation factions, a new one by name, and the one picked's
//! name, group, text, the standing characters start at, whether it can be set at war, the factions
//! that share in standing gained with it, and the areas it keeps characters below a standing out of.

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_factions::Uses;
use wanderdelve_world::factions::STANDINGS;

use super::items::combo;
use super::{RecordsScreen, red};

/// The Factions tab's state.
#[derive(Default)]
pub(super) struct Factions {
    new_name: String,
    picked: Option<String>,
    /// A faction in use, asked about before it's taken away.
    removing: Option<(String, Uses)>,
}

/// What a faction's uses come to, as words.
fn uses_words(u: &Uses) -> String {
    [
        (u.factions, "faction"),
        (u.mobs, "mob"),
        (u.creatures, "creature"),
        (u.quests, "quest"),
        (u.items, "item"),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, w)| format!("{n} {w}{}", if *n == 1 { "" } else { "s" }))
    .collect::<Vec<_>>()
    .join(", ")
}

impl RecordsScreen {
    pub(super) fn faction_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("faction list")
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| self.faction_list(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.faction_form(ui));
        });
        self.faction_removing(ui.ctx());
    }

    fn faction_list(&mut self, ui: &mut egui::Ui) {
        let mut add = false;
        ui.horizontal(|ui| {
            let label = ui.label("New faction");
            ui.add(
                egui::TextEdit::singleline(&mut self.factions.new_name)
                    .hint_text("its name")
                    .desired_width(130.0),
            )
            .labelled_by(label.id);
            add = ui
                .add_enabled(
                    !self.factions.new_name.trim().is_empty(),
                    egui::Button::new("Add faction"),
                )
                .clicked();
        });
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_faction(self.factions.new_name.trim()).map(|id| {
                self.factions.picked = Some(id);
                self.factions.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut group = None;
            for r in c.factions() {
                if group.as_ref() != Some(&r.group) {
                    let g = if r.group.is_empty() {
                        "No group"
                    } else {
                        r.group.as_str()
                    };
                    ui.label(crate::theme::muted(g));
                    group = Some(r.group.clone());
                }
                let picked = self.factions.picked.as_deref() == Some(r.id.as_str());
                if ui
                    .selectable_label(picked, format!("{} · {}", r.name, r.start))
                    .clicked()
                {
                    self.factions.picked = Some(r.id);
                    self.typing = None;
                }
            }
        });
    }

    fn change_faction(&mut self, id: &str, key: &str, value: Value) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c
            .change_faction(id, &Map::from_iter([(key.to_string(), value)]))
            .map(drop);
        self.finish(done);
    }

    fn faction_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.factions.picked.clone() else {
            ui.label(crate::theme::muted("Pick a faction, or add one"));
            return;
        };
        let Some(f) = self.catalog.as_ref().ok().and_then(|c| c.faction(&id).ok()) else {
            self.factions.picked = None;
            return;
        };
        let (names, areas) = match &mut self.catalog {
            Ok(c) => (c.faction_names(), c.areas().unwrap_or_default()),
            Err(_) => return,
        };
        let s = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        ui.heading(s("name"));
        ui.label(crate::theme::muted(format!("id {id}")));
        if let Ok(c) = &mut self.catalog {
            for p in c.check_faction(&f).unwrap_or_default() {
                ui.label(red(p));
            }
        }
        let fid = |part: &str| egui::Id::unique(("faction", id.clone(), part.to_string()));
        let mut set: Option<(&str, Value)> = None;
        egui::Grid::new("faction fields").num_columns(2).show(ui, |ui| {
            for (key, label) in [("name", "Name"), ("group", "Group"), ("text", "Text")] {
                if let Some(t) = self.field(ui, fid(key), label, &s(key), "") {
                    let t = t.trim().to_string();
                    let v = if t.is_empty() && key != "name" {
                        Value::Null
                    } else {
                        json!(t)
                    };
                    set = Some((key, v));
                }
                ui.end_row();
            }
            let start = match f.get("start") {
                Some(Value::Number(_)) => "points".to_string(),
                Some(Value::String(st)) => st.clone(),
                _ => "neutral".to_string(),
            };
            let choices = STANDINGS
                .iter()
                .map(|st| (st.id, st.name))
                .chain([("points", "points…")]);
            combo(ui, "Starts at", &start, choices, |picked| {
                set = Some(match picked {
                    "points" => ("start", json!(0)),
                    "neutral" => ("start", Value::Null),
                    st => ("start", json!(st)),
                });
            });
            ui.end_row();
            if let Some(Value::Number(n)) = f.get("start") {
                if let Some(t) = self.field(ui, fid("points"), "Start points", &n.to_string(), "") {
                    match t.trim().parse::<i64>() {
                        Ok(p) => set = Some(("start", json!(p))),
                        Err(_) => self.problem = Some("start points are a whole number".into()),
                    }
                }
                ui.end_row();
            }
        });
        let mut peaceful = f.get("peaceful").and_then(Value::as_bool).unwrap_or(false);
        if ui.checkbox(&mut peaceful, "Can't be set at war").changed() {
            set = Some(("peaceful", if peaceful { json!(true) } else { Value::Null }));
        }
        if let Some((key, value)) = set {
            self.change_faction(&id, key, value);
            return;
        }
        ui.separator();
        self.faction_links(ui, &id, &f, &names);
        ui.separator();
        self.faction_closes(ui, &id, &f, &areas);
        ui.separator();
        if ui.button("Remove faction").clicked()
            && let Ok(c) = &mut self.catalog
        {
            match c.faction_uses(&id) {
                Ok(u) if u.any() => self.factions.removing = Some((id.clone(), u)),
                Ok(_) => self.remove_faction(&id, false),
                Err(e) => self.problem = Some(e),
            }
        }
    }

    /// The factions that share in standing gained with it, and how much.
    fn faction_links(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        f: &Map<String, Value>,
        names: &std::collections::BTreeMap<String, String>,
    ) {
        ui.strong("Shares standing with");
        let links: Vec<Value> = f
            .get("links")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut now = links.clone();
        let others: Vec<(&str, &str)> = names
            .iter()
            .filter(|(k, _)| *k != id)
            .map(|(k, n)| (k.as_str(), n.as_str()))
            .collect();
        let mut gone = None;
        for (n, link) in links.iter().enumerate() {
            ui.horizontal(|ui| {
                let to = link.get("faction").and_then(Value::as_str).unwrap_or_default();
                combo(
                    ui,
                    &format!("Link {}", n + 1),
                    to,
                    others.iter().copied(),
                    |picked| {
                        now[n]["faction"] = json!(picked);
                    },
                );
                let mut share = link.get("share").and_then(Value::as_f64).unwrap_or(0.0);
                let label = ui.label("shares");
                if ui
                    .add(egui::DragValue::new(&mut share).range(-2.0..=2.0).speed(0.05))
                    .labelled_by(label.id)
                    .changed()
                {
                    now[n]["share"] = json!((share * 100.0).round() / 100.0);
                }
                if ui.small_button(format!("Take away link {}", n + 1)).clicked() {
                    gone = Some(n);
                }
            });
        }
        if let Some(n) = gone {
            now.remove(n);
        }
        if ui.button("Add link").clicked() {
            match others.first() {
                Some((other, _)) => now.push(json!({"faction": other, "share": 0.5})),
                None => self.problem = Some("there's no other faction to link to".into()),
            }
        }
        if now != links {
            let v = if now.is_empty() { Value::Null } else { json!(now) };
            self.change_faction(id, "links", v);
        }
    }

    /// The areas it keeps characters below a standing out of.
    fn faction_closes(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        f: &Map<String, Value>,
        areas: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    ) {
        ui.strong("Keeps out of areas");
        let closes: Vec<Value> = f
            .get("closes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut now = closes.clone();
        let mut gone = None;
        let standings: Vec<(&str, &str)> = STANDINGS.iter().map(|st| (st.id, st.name)).collect();
        for (n, c) in closes.iter().enumerate() {
            let s = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            ui.horizontal(|ui| {
                let continent = s("continent");
                let lands = areas.keys().map(|k| (k.as_str(), k.as_str()));
                combo(ui, &format!("Area {} Land", n + 1), &continent, lands, |picked| {
                    now[n]["continent"] = json!(picked);
                    let first = areas
                        .get(picked)
                        .and_then(|a| a.iter().next())
                        .cloned()
                        .unwrap_or_default();
                    now[n]["area"] = json!(first);
                });
                let on = areas
                    .get(&continent)
                    .into_iter()
                    .flatten()
                    .map(|a| (a.as_str(), a.as_str()));
                combo(ui, &format!("Area {}", n + 1), &s("area"), on, |picked| {
                    now[n]["area"] = json!(picked);
                });
                combo(
                    ui,
                    &format!("Area {} below", n + 1),
                    &s("below"),
                    standings.iter().copied(),
                    |picked| {
                        now[n]["below"] = json!(picked);
                    },
                );
                if ui.small_button(format!("Take away area {}", n + 1)).clicked() {
                    gone = Some(n);
                }
            });
        }
        if let Some(n) = gone {
            now.remove(n);
        }
        if ui.button("Add closed area").clicked() {
            match areas.iter().find_map(|(land, a)| Some((land, a.iter().next()?))) {
                Some((land, area)) => now.push(json!({"continent": land, "area": area, "below": "friendly"})),
                None => self.problem = Some("the package's Lands have no areas".into()),
            }
        }
        if now != closes {
            let v = if now.is_empty() { Value::Null } else { json!(now) };
            self.change_faction(id, "closes", v);
        }
    }

    fn remove_faction(&mut self, id: &str, anyway: bool) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.remove_faction(id, anyway);
        if done.is_ok() {
            self.factions.picked = None;
        }
        self.finish(done);
    }

    /// Asks before taking away a faction in use.
    fn faction_removing(&mut self, ctx: &egui::Context) {
        let Some((id, uses)) = &self.factions.removing else {
            return;
        };
        let (id, words) = (id.clone(), uses_words(uses));
        let mut answer = None;
        egui::Window::new("Remove faction?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!("It's named by {words}."));
                ui.horizontal(|ui| {
                    if ui.button("Remove anyway").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(yes) = answer {
            self.factions.removing = None;
            if yes {
                self.remove_faction(&id, true);
            }
        }
    }
}
