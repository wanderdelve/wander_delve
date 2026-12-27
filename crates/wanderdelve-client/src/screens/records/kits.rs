//! The Creature abilities tab: the package's kits, named sets of abilities any creature can pick
//! and set the parameters of, and its own creature abilities, each a new one by name. A kit's
//! abilities and statuses open in forms of their fields, an ability with what a creature can set
//! of it, and an ability opened plays on the stage, cast by a creature that picks it.

use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_kits::KIT_LISTS;
use wanderdelve_edit::json::text;

use super::fields::{Made, ability_fields, status_fields};
use super::{RecordsScreen, Staged};
use crate::form::{self, Field, Obj, list, number, words};
use crate::screens::widgets::{ask, new_named, pick};

/// What's picked on the left: a kit, or one of the package's own creature abilities.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Picked {
    Kit(String),
    Ability(String),
}

/// The Creature abilities tab's state.
#[derive(Default)]
pub(super) struct Kits {
    new_kit: String,
    new_ability: String,
    picked: Option<Picked>,
    /// The list of a kit's parts shown.
    list: usize,
    /// The kit's part opened to edit: its list and id.
    open: Option<(String, String)>,
    /// What's asked about before it's taken away, and why it was kept.
    removing: Option<(Removing, String)>,
}

/// Something creatures pick, asked about before it's taken away.
#[derive(Clone, Debug)]
enum Removing {
    Kit(String),
    Part(String, String, String),
    Ability(String),
}

/// What a creature can set of a kit's ability, a row each: its key, name, default, least, most
/// and where in the ability it goes. They're kept by key.
fn param_fields() -> Field {
    list(
        "params",
        "parameter",
        || {
            vec![
                form::text("key").hint("what creatures set it by"),
                form::text("name"),
                number("default"),
                number("min").label("least"),
                number("max").label("most"),
                words("at").hint("where in the ability it goes, such as effects.0.amount"),
            ]
        },
        |rows| {
            let taken: Vec<&str> = rows.iter().filter_map(|r| r.get("key")?.as_str()).collect();
            let key = (1..)
                .map(|n| format!("param-{n}"))
                .find(|k| !taken.contains(&k.as_str()))?;
            json!({"key": key, "name": "", "default": 0, "min": 0, "max": 100, "at": []})
                .as_object()
                .cloned()
        },
    )
    .list_read_write(
        |v| {
            v.and_then(Value::as_object)
                .into_iter()
                .flatten()
                .map(|(key, p)| {
                    let mut row = p.as_object().cloned().unwrap_or_default();
                    row.insert("key".into(), json!(key));
                    row
                })
                .collect()
        },
        |rows| {
            let mut out = Map::new();
            for mut row in rows {
                let key = text(&row, "key").trim().to_string();
                row.remove("key");
                if !key.is_empty() {
                    out.insert(key, Value::Object(row));
                }
            }
            Value::Object(out)
        },
    )
}

/// A kit's part's fields: an ability's, what creatures can set of it and the ability itself, or a
/// status's, offering what `made` holds.
fn kit_part_fields(list: &str, made: &std::rc::Rc<Made>) -> Vec<Field> {
    match list {
        "abilities" => {
            let made = made.clone();
            vec![
                param_fields(),
                form::group("ability", move || ability_fields(&made)).label("the ability"),
            ]
        }
        _ => status_fields(made),
    }
}

impl RecordsScreen {
    /// The creatures among the packages read, by id and name, for a summon to bring.
    fn creature_choices(&mut self) -> form::Opts {
        let named = self
            .catalog
            .as_mut()
            .map(|c| c.nameable("creatures"))
            .unwrap_or_default();
        form::owned(named.into_iter().map(|n| (n.id, n.name)).collect())
    }

    pub(super) fn kit_tab(&mut self, ui: &mut egui::Ui, shared: &mut crate::Shared) {
        self.staged_sides(
            ui,
            shared,
            "kit list",
            Self::kit_list,
            Self::kit_staged,
            Self::kit_form,
        );
        self.kit_removing(ui.ctx());
    }

    fn kit_list(&mut self, ui: &mut egui::Ui) {
        let (_, add) = new_named(ui, "New kit", "Add kit", &mut self.kits.new_kit, 130.0);
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_kit(&self.kits.new_kit).map(|id| {
                self.kits.picked = Some(Picked::Kit(id));
                self.kits.new_kit.clear();
                self.kits.open = None;
            });
            self.finish(done);
        }
        let (_, add) = new_named(
            ui,
            "New ability",
            "Add ability",
            &mut self.kits.new_ability,
            130.0,
        );
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_creature_ability(&self.kits.new_ability).map(|id| {
                self.kits.picked = Some(Picked::Ability(id));
                self.kits.new_ability.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        let (kits, abilities) = (c.kits(), c.creature_abilities());
        let names: Vec<String> = abilities
            .iter()
            .map(|id| {
                c.creature_ability(id)
                    .map(|a| text(&a, "name").to_string())
                    .unwrap_or_default()
            })
            .collect();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.strong("Kits");
            for id in &kits {
                let mut now = match &self.kits.picked {
                    Some(Picked::Kit(k)) => Some(k.clone()),
                    _ => None,
                };
                if pick(ui, &mut now, id, &format!("{id} · kit")) {
                    self.kits.picked = Some(Picked::Kit(id.clone()));
                    self.kits.open = None;
                    self.typing.clear();
                }
            }
            ui.strong("Its own abilities");
            for (id, name) in abilities.iter().zip(&names) {
                let mut now = match &self.kits.picked {
                    Some(Picked::Ability(a)) => Some(a.clone()),
                    _ => None,
                };
                if pick(ui, &mut now, id, &format!("{name} · {id}")) {
                    self.kits.picked = Some(Picked::Ability(id.clone()));
                    self.typing.clear();
                }
            }
        });
    }

    /// The ability opened, if one is, to play on the stage, cast by a creature that picks it.
    fn kit_staged(&mut self) -> Option<Staged> {
        let c = self.catalog.as_ref().ok()?;
        match self.kits.picked.as_ref()? {
            Picked::Ability(id) => Some(Staged {
                key: vec!["ability".into(), id.clone()],
                ability: Value::Object(c.creature_ability(id).ok()?),
                statuses: vec![],
                look: c.picker_look(id),
            }),
            Picked::Kit(kit) => {
                let (list, id) = self.kits.open.as_ref()?;
                if list != "abilities" {
                    return None;
                }
                let k = c.kit(kit).ok()?;
                let of = |key: &str| k.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
                let part = of("abilities")
                    .into_iter()
                    .find(|a| a.get("id").and_then(Value::as_str) == Some(id))?;
                let mut ability = part.get("ability").cloned().unwrap_or_else(|| json!({}));
                ability["id"] = json!(id);
                Some(Staged {
                    key: vec!["kit".into(), kit.clone(), id.clone()],
                    ability,
                    statuses: of("statuses"),
                    look: c.picker_look(&format!("{kit}/{id}")),
                })
            }
        }
    }

    fn kit_form(&mut self, ui: &mut egui::Ui) {
        match self.kits.picked.clone() {
            None => {
                ui.label(crate::theme::muted(
                    "Pick a kit or an ability, or add one. Creatures pick their abilities from these.",
                ));
            }
            Some(Picked::Kit(id)) => self.kit_parts(ui, &id),
            Some(Picked::Ability(id)) => self.creature_ability_form(ui, &id),
        }
    }

    /// A kit's parts, a list at a time: each a line, opened to edit in a form or taken away.
    fn kit_parts(&mut self, ui: &mut egui::Ui, kit: &str) {
        let Some(k) = self.catalog.as_ref().ok().and_then(|c| c.kit(kit).ok()) else {
            self.kits.picked = None;
            return;
        };
        ui.heading(kit);
        ui.label(crate::theme::muted(format!(
            "creatures pick its abilities as {kit}/<id>"
        )));
        ui.horizontal(|ui| {
            for (n, (list, _)) in KIT_LISTS.iter().enumerate() {
                let count = k.get(*list).and_then(Value::as_array).map_or(0, Vec::len);
                if ui
                    .selectable_label(self.kits.list == n, format!("{list} ({count})"))
                    .clicked()
                {
                    self.kits.list = n;
                    self.kits.open = None;
                }
            }
        });
        let (list, _) = KIT_LISTS[self.kits.list];
        let parts: Vec<Value> = k.get(list).and_then(Value::as_array).cloned().unwrap_or_default();
        let made = Made::of_kit(&k, self.creature_choices());
        let mut done = None;
        for part in &parts {
            let pid = part
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let open = self
                .kits
                .open
                .as_ref()
                .is_some_and(|(l, i)| l == list && *i == pid);
            let name = match list {
                "abilities" => part.get("ability").map(|a| text(a, "name")).unwrap_or_default(),
                _ => text(part, "name"),
            };
            ui.horizontal(|ui| {
                ui.label(if name.is_empty() {
                    pid.clone()
                } else {
                    format!("{pid} · {name}")
                });
                let toggle = if open {
                    format!("Close {pid}")
                } else {
                    format!("Edit {pid}")
                };
                if ui.small_button(toggle).clicked() {
                    self.kits.open = (!open).then(|| (list.to_string(), pid.clone()));
                }
                if ui.small_button(format!("Take away {pid}")).clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    match c.remove_kit_part(kit, list, &pid, false) {
                        Ok(()) => done = Some(Ok(())),
                        Err(why) => {
                            let part = Removing::Part(kit.into(), list.into(), pid.clone());
                            self.kits.removing = Some((part, why));
                        }
                    }
                }
            });
            if open {
                let mut held: Obj = part.as_object().cloned().unwrap_or_default();
                let fid = egui::Id::unique(("kit part", kit.to_string(), list, pid.clone()));
                let fields = kit_part_fields(list, &made);
                let changed = ui.indent(fid, |ui| form::draw(ui, fid, &fields, &mut held)).inner;
                if changed && let Ok(c) = &mut self.catalog {
                    done = Some(c.put_kit_part(kit, list, &Value::Object(held)));
                }
            }
        }
        if ui.button(format!("Add to {list}")).clicked()
            && let Ok(c) = &mut self.catalog
        {
            done = Some(c.add_kit_part(kit, list).map(|id| {
                self.kits.open = Some((list.to_string(), id));
            }));
        }
        ui.separator();
        if ui.button("Remove kit").clicked()
            && let Ok(c) = &mut self.catalog
        {
            match c.remove_kit(kit, false) {
                Ok(()) => {
                    self.kits.picked = None;
                    done = Some(Ok(()));
                }
                Err(why) => self.kits.removing = Some((Removing::Kit(kit.into()), why)),
            }
        }
        if let Some(done) = done {
            self.finish(done);
        }
    }

    /// One of the package's own creature abilities, in a form of its fields.
    fn creature_ability_form(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(a) = self
            .catalog
            .as_ref()
            .ok()
            .and_then(|c| c.creature_ability(id).ok())
        else {
            self.kits.picked = None;
            return;
        };
        ui.heading(text(&a, "name"));
        ui.label(crate::theme::muted(format!("creatures pick it as {id}")));
        let mut held = a.clone();
        let fid = egui::Id::unique(("creature ability", id.to_string()));
        let fields = ability_fields(&Made::of_kit(&Map::new(), self.creature_choices()));
        if form::draw(ui, fid, &fields, &mut held)
            && let Ok(c) = &mut self.catalog
        {
            let done = c.put_creature_ability(id, held);
            self.finish(done);
            return;
        }
        ui.separator();
        if ui.button("Remove ability").clicked()
            && let Ok(c) = &mut self.catalog
        {
            match c.remove_creature_ability(id, false) {
                Ok(()) => {
                    self.kits.picked = None;
                    self.finish(Ok(()));
                }
                Err(why) => self.kits.removing = Some((Removing::Ability(id.into()), why)),
            }
        }
    }

    /// Asks before taking away what creatures pick.
    fn kit_removing(&mut self, ctx: &egui::Context) {
        let Some((what, why)) = self.kits.removing.clone() else {
            return;
        };
        let why = format!("{why}, and would lose it.");
        let Some(yes) = ask(ctx, "Take it away?", why, "Take it away anyway") else {
            return;
        };
        self.kits.removing = None;
        if !yes {
            return;
        }
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = match &what {
            Removing::Kit(kit) => c.remove_kit(kit, true),
            Removing::Part(kit, list, id) => c.remove_kit_part(kit, list, id, true),
            Removing::Ability(id) => c.remove_creature_ability(id, true),
        };
        match what {
            Removing::Kit(_) | Removing::Ability(_) => self.kits.picked = None,
            Removing::Part(..) => self.kits.open = None,
        }
        self.finish(done);
    }
}
