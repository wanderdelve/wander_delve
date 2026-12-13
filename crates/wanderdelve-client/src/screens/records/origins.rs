//! The Origins tab: the package's origins, a new one by name, and the one picked's name, words and
//! body, and the World's offer of it: the classes it opens, every one when it doesn't say, and the
//! arrivals its characters start at, in the order character making shows the offers.

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_origins::Offer;

use super::items::combo;
use super::{RecordsScreen, red};

/// The Origins tab's state.
#[derive(Default)]
pub(super) struct Origins {
    new_name: String,
    picked: Option<String>,
    /// An origin the World offers, asked about before it's taken away.
    removing: Option<String>,
}

impl RecordsScreen {
    pub(super) fn origin_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("origin list")
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| self.origin_list(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.origin_form(ui));
        });
        self.origin_removing(ui.ctx());
    }

    fn origin_list(&mut self, ui: &mut egui::Ui) {
        let mut add = false;
        ui.horizontal(|ui| {
            let label = ui.label("New origin");
            ui.add(
                egui::TextEdit::singleline(&mut self.origins.new_name)
                    .hint_text("its name")
                    .desired_width(130.0),
            )
            .labelled_by(label.id);
            add = ui
                .add_enabled(
                    !self.origins.new_name.trim().is_empty(),
                    egui::Button::new("Add origin"),
                )
                .clicked();
        });
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_origin(self.origins.new_name.trim()).map(|id| {
                self.origins.picked = Some(id);
                self.origins.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            for r in c.origins() {
                let offered = if r.offered { " · offered" } else { "" };
                let picked = self.origins.picked.as_deref() == Some(r.id.as_str());
                if ui
                    .selectable_label(picked, format!("{} · {}{offered}", r.name, r.body))
                    .clicked()
                {
                    self.origins.picked = Some(r.id);
                    self.typing = None;
                }
            }
        });
    }

    fn origin_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.origins.picked.clone() else {
            ui.label(crate::theme::muted("Pick an origin, or add one"));
            return;
        };
        let Some(o) = self.catalog.as_ref().ok().and_then(|c| c.origin(&id).ok()) else {
            self.origins.picked = None;
            return;
        };
        let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        ui.heading(s("name"));
        ui.label(crate::theme::muted(format!("id {id}")));
        let bodies = self.catalog.as_ref().map(|c| c.bodies()).unwrap_or_default();
        let fid = |part: &str| egui::Id::unique(("origin", id.clone(), part.to_string()));
        let mut fields = Map::new();
        egui::Grid::new("origin fields").num_columns(2).show(ui, |ui| {
            for (key, label) in [
                ("name", "Name"),
                ("description", "Description"),
                ("notes", "Notes"),
            ] {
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
            combo(
                ui,
                "Body",
                &s("body"),
                bodies.iter().map(|b| (b.as_str(), b.as_str())),
                |b| {
                    fields.insert("body".into(), json!(b));
                },
            );
            ui.end_row();
        });
        if !fields.is_empty() {
            if let Ok(c) = &mut self.catalog {
                let done = c.change_origin(&id, &fields).map(drop);
                self.finish(done);
            }
            return;
        }
        ui.separator();
        self.origin_offer(ui, &id);
        ui.separator();
        if ui.button("Remove origin").clicked() {
            let offered = self
                .catalog
                .as_ref()
                .is_ok_and(|c| c.offers().iter().any(|o| o.origin == id));
            if offered {
                self.origins.removing = Some(id.clone());
            } else {
                self.remove_origin(&id, false);
            }
        }
    }

    /// The World's offer of origin `id`: whether it offers it, where among the offers, the classes
    /// it opens and the arrivals it starts at.
    fn origin_offer(&mut self, ui: &mut egui::Ui, id: &str) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let offers = c.offers();
        let classes: Vec<(String, String)> = c
            .nameable("classes")
            .into_iter()
            .map(|n| (n.id, n.name))
            .collect();
        let arrivals: Vec<(String, String)> = c
            .land_records("arrivals")
            .unwrap_or_default()
            .into_iter()
            .map(|(land, a, r)| {
                let name = r.get("name").and_then(Value::as_str).unwrap_or(&a).to_string();
                (a, format!("{name}, {land}"))
            })
            .collect();
        ui.strong("The World's offer");
        let Some(at) = offers.iter().position(|o| o.origin == id) else {
            ui.label("The World doesn't offer it.");
            if ui.button("Offer it").clicked() {
                match arrivals.first() {
                    Some((a, _)) => {
                        let offer = Offer {
                            origin: id.to_string(),
                            classes: None,
                            arrivals: vec![a.clone()],
                        };
                        let done = c.set_offer(&offer);
                        self.finish(done);
                    }
                    None => self.problem = Some("the package's Lands have no arrivals to start at".into()),
                }
            }
            return;
        };
        let offer = &offers[at];
        ui.label(format!("Offered {} of {}", at + 1, offers.len()));
        let mut now = offer.clone();
        let mut every = offer.classes.is_none();
        if ui.checkbox(&mut every, "Opens every class").changed() {
            now.classes = if every {
                None
            } else {
                Some(classes.iter().take(1).map(|(c, _)| c.clone()).collect())
            };
        }
        if let Some(open) = &offer.classes {
            ui.horizontal_wrapped(|ui| {
                for (class, name) in &classes {
                    let mut on = open.contains(class);
                    if ui.checkbox(&mut on, name).changed() {
                        let list = now.classes.get_or_insert_with(Vec::new);
                        if on {
                            list.push(class.clone());
                        } else {
                            list.retain(|c| c != class);
                        }
                    }
                }
            });
        }
        ui.label("Starts at");
        ui.horizontal_wrapped(|ui| {
            for (a, name) in &arrivals {
                let mut on = offer.arrivals.contains(a);
                if ui.checkbox(&mut on, name).changed() {
                    if on {
                        now.arrivals.push(a.clone());
                    } else {
                        now.arrivals.retain(|x| x != a);
                    }
                }
            }
        });
        for a in offer
            .arrivals
            .iter()
            .filter(|a| !arrivals.iter().any(|(x, _)| x == *a))
        {
            ui.label(crate::theme::muted(format!("and {a}")));
        }
        let mut done = None;
        if now != *offer {
            done = Some(c.set_offer(&now));
        }
        ui.horizontal(|ui| {
            if at > 0 && ui.button("Offer it earlier").clicked() {
                done = Some(c.move_offer(id, at - 1));
            }
            if ui.button("Withdraw offer").clicked() {
                done = Some(c.withdraw_offer(id));
            }
        });
        if let Some(done) = done {
            self.finish(done);
        }
    }

    fn remove_origin(&mut self, id: &str, anyway: bool) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.remove_origin(id, anyway);
        if done.is_ok() {
            self.origins.picked = None;
        }
        self.finish(done);
    }

    /// Asks before taking away an origin the World offers.
    fn origin_removing(&mut self, ctx: &egui::Context) {
        let Some(id) = self.origins.removing.clone() else {
            return;
        };
        let mut answer = None;
        egui::Window::new("Remove origin?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(red("The World offers it. Its offer goes too."));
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
            self.origins.removing = None;
            if yes {
                self.remove_origin(&id, true);
            }
        }
    }
}
