//! The Flags tab: the package's character flags, what the game remembers of each character, a new
//! one by name, and the one picked's name and notes.

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_flags::FlagUses;
use wanderdelve_edit::json::text;

use super::RecordsScreen;
use crate::screens::widgets::{ask, count, new_named, pick};

/// The Flags tab's state.
#[derive(Default)]
pub(super) struct Flags {
    new_name: String,
    picked: Option<String>,
    /// A flag in use, asked about before it's taken away.
    removing: Option<(String, FlagUses)>,
}

/// What a flag's uses come to, as words.
fn uses_words(u: &FlagUses) -> String {
    [(u.quests, "quest"), (u.objects, "placed object")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, w)| count(*n, w))
        .collect::<Vec<_>>()
        .join(", ")
}

impl RecordsScreen {
    pub(super) fn flag_tab(&mut self, ui: &mut egui::Ui) {
        self.scrolled_sides(ui, "flag list", Self::flag_list, Self::flag_form);
        self.flag_removing(ui.ctx());
    }

    fn flag_list(&mut self, ui: &mut egui::Ui) {
        let (_, add) = new_named(ui, "New flag", "Add flag", &mut self.flags.new_name, 130.0);
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_flag(self.flags.new_name.trim()).map(|id| {
                self.flags.picked = Some(id);
                self.flags.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            for r in c.flags() {
                if pick(ui, &mut self.flags.picked, &r.id, &r.name) {
                    self.typing.clear();
                }
            }
        });
    }

    fn flag_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.flags.picked.clone() else {
            ui.label(crate::theme::muted(
                "Pick a flag, or add one. Quests give them to characters, and placed objects can be there only for those with one, or without.",
            ));
            return;
        };
        let Some(f) = self.catalog.as_ref().ok().and_then(|c| c.flag(&id).ok()) else {
            self.flags.picked = None;
            return;
        };
        ui.heading(text(&f, "name"));
        ui.label(crate::theme::muted(format!("id {id}")));
        let mut set: Option<(&str, Value)> = None;
        egui::Grid::new("flag fields").num_columns(2).show(ui, |ui| {
            for (key, label, rows) in [("name", "Name", 1), ("notes", "Notes", 3)] {
                let field = egui::Id::unique(("flag", id.clone(), key));
                let now = text(&f, key).to_string();
                if let Some(t) = self.sized_field(ui, field, label, &now, "", (300.0, rows)) {
                    let t = t.trim().to_string();
                    let gone = t.is_empty() && key != "name";
                    set = Some((key, if gone { Value::Null } else { json!(t) }));
                }
                ui.end_row();
            }
        });
        if let Some((key, value)) = set {
            if let Ok(c) = &mut self.catalog {
                let done = c.change_flag(&id, &Map::from_iter([(key.to_string(), value)]));
                self.finish(done.map(drop));
            }
            return;
        }
        ui.separator();
        if ui.button("Remove flag").clicked()
            && let Ok(c) = &mut self.catalog
        {
            match c.flag_uses(&id) {
                Ok(u) if u.any() => self.flags.removing = Some((id, u)),
                Ok(_) => self.remove_flag(&id, false),
                Err(e) => self.problem = Some(e),
            }
        }
    }

    fn remove_flag(&mut self, id: &str, anyway: bool) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.remove_flag(id, anyway);
        if done.is_ok() {
            self.flags.picked = None;
        }
        self.finish(done);
    }

    /// Asks before taking away a flag in use.
    fn flag_removing(&mut self, ctx: &egui::Context) {
        let Some((id, uses)) = &self.flags.removing else {
            return;
        };
        let (id, why) = (id.clone(), format!("It's named by {}.", uses_words(uses)));
        if let Some(yes) = ask(ctx, "Remove flag?", why, "Remove anyway") {
            self.flags.removing = None;
            if yes {
                self.remove_flag(&id, true);
            }
        }
    }
}
