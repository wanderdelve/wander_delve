//! Quests on the open Land. The catalog supplies reference lists only. Every change goes
//! through the same Editing and stroke history as a change made in the view.
mod fields;
mod rewards;
mod world;

use super::EditScreen;
use super::zones::any_zone_box;
use crate::Shared;
use crate::editor::brush::Tool;
use crate::form::{self, Obj, Opts};
use fields::Picks;
use serde_json::{Value, json};
use wanderdelve_edit::Editing;
use wanderdelve_edit::catalog::Catalog;
use wanderdelve_edit::catalog_quests::{
    Known, QUESTS, chain_layout, free_objective_id, kind_of, quest_pay, quest_problems,
};
use wanderdelve_edit::json::text;
use world::Pick;

/// The page that shows a quest's plan, after its own.
const PLAN: usize = 5;

#[derive(Default)]
pub(super) struct Questing {
    refs: Option<References>,
    selected: String,
    search: String,
    name: String,
    issues: bool,
    chain: bool,
    grid: bool,
    zone: String,
    remove: bool,
    pick: Option<Pick>,
    page: usize,
    error: Option<String>,
    /// The quest whose plan's to be opened.
    to_plan: Option<String>,
}
struct References {
    picks: Picks,
    gear: rewards::Gear,
    known: Known,
    other: Vec<Value>,
    dialogues: Vec<(String, String)>,
}

fn rows(e: &Editing, kind: &str) -> Opts {
    form::owned(
        e.land_rows(kind)
            .filter(|(_, r)| kind != "spawns" || r.contains_key("npc"))
            .map(|(id, r)| {
                let name = r
                    .get("name")
                    .or_else(|| r.get("npc"))
                    .and_then(Value::as_str)
                    .unwrap_or(id);
                (id.into(), format!("{name} ({id})"))
            })
            .collect(),
    )
}
impl References {
    fn read(e: &mut Editing, shared: &Shared) -> Result<Self, String> {
        let mut c = Catalog::open(e.folder())?;
        c.read_among(&[shared.folders.packages()])?;
        let known = e.quest_references(&mut c)?;
        let mut named = |kind| form::owned(c.nameable(kind).into_iter().map(|r| (r.id, r.name)).collect());
        let mut items = named("items").as_ref().clone();
        for id in known.items.iter().flatten() {
            if !items.iter().any(|(i, _)| i == id) {
                items.push((id.clone(), id.clone()));
            }
        }
        let types = e
            .objects()
            .map(|objects| {
                objects
                    .library()
                    .into_iter()
                    .flat_map(|s| s.tiles)
                    .flat_map(|t| t.kinds)
                    .map(|id| {
                        let label = objects.name(&id).to_owned();
                        let own = format!("{}:", e.slug());
                        (id.strip_prefix(&own).unwrap_or(&id).to_owned(), label)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut objects = e.terrain().read_placed(|placed| {
            placed
                .all()
                .filter_map(|p| p.id.as_ref().map(|id| (id.clone(), format!("{} ({id})", p.kind))))
                .collect::<Vec<_>>()
        });
        for id in known.objects.iter().flatten() {
            if !objects.iter().any(|(key, _)| key == id) {
                objects.push((id.clone(), id.clone()));
            }
        }
        let picks = Picks {
            npcs: rows(e, "spawns"),
            areas: form::owned(e.areas().into_iter().map(|a| (a.id.clone(), a.label())).collect()),
            zones: rows(e, "zones"),
            hubs: rows(e, "hubs"),
            items: form::owned(items),
            classes: named("classes"),
            creatures: named("creatures"),
            factions: named("factions"),
            flags: named("flags"),
            types: form::owned(types),
            objects: form::owned(objects),
            professions: form::owned(
                known
                    .professions
                    .iter()
                    .flat_map(|m| m.iter())
                    .map(|(k, (n, _))| (k.clone(), n.clone()))
                    .collect(),
            ),
            ..Default::default()
        };
        let other = c
            .land_records(QUESTS)?
            .into_iter()
            .filter(|(land, _, _)| land != e.land())
            .map(|(_, _, r)| Value::Object(r))
            .collect();
        let dialogues = c
            .of("dialogues")
            .map(|(id, d)| (id.to_owned(), json!(d).to_string()))
            .collect();
        Ok(Self {
            gear: rewards::gear(&mut c, &picks.items),
            picks,
            known,
            other,
            dialogues,
        })
    }
}

impl EditScreen {
    pub(super) fn quest_tools(&mut self, ui: &mut egui::Ui) {
        ui.label("Click an NPC or object after choosing Pick in view.");
        if ui.toggle_value(&mut self.questing.chain, "Quest chain").clicked() {
            self.questing.grid = false;
            self.questing.pick = None;
        }
        if ui.toggle_value(&mut self.questing.grid, "Zone rewards").clicked() {
            self.questing.chain = false;
            self.questing.pick = None;
        }
        if self.questing.pick.is_some() && ui.button("Cancel pick").clicked() {
            self.questing.pick = None;
        }
    }

    pub(super) fn quest_window(&mut self, ctx: &egui::Context, shared: &Shared) {
        let q = &mut self.questing;
        if self.brush.tool != Tool::Quest {
            q.refresh();
            return;
        }
        let Some(e) = self.editing.as_mut() else { return };
        if q.refs.is_none() && q.error.is_none() {
            match References::read(e, shared) {
                Ok(r) => q.refs = Some(r),
                Err(err) => q.error = Some(err),
            }
        }
        let Some(view) = self.view_rect else { return };
        // Only a small window while an area's drawn, so the ground shows.
        if matches!(q.pick, Some(Pick::Area(..))) {
            egui::Window::new("Draw an area")
                .resizable(false)
                .constrain_to(view)
                .default_pos(view.left_top() + egui::vec2(8., 8.))
                .show(ctx, |ui| q.draw_area(ui, e));
            return;
        }
        egui::Window::new("Land quests")
            .constrain_to(view)
            .default_pos(view.left_top() + egui::vec2(8., 8.))
            .default_size([640., 510.])
            .show(ctx, |ui| {
                if let Some(err) = &q.error {
                    ui.colored_label(egui::Color32::LIGHT_RED, err);
                    if ui.button("Dismiss").clicked() {
                        q.error = None;
                    }
                }
                if let Some(mut refs) = q.refs.take() {
                    if let Err(err) = q.panel(ui, e, &mut refs) {
                        q.error = Some(err);
                    }
                    q.refs = Some(refs);
                }
            });
        if let Some(id) = q.to_plan.take() {
            self.open_plan(&id);
        }
    }
}

impl Questing {
    pub(super) fn refresh(&mut self) {
        self.refs = None;
        self.pick = None;
        self.error = None;
    }

    pub(super) fn escape(&mut self) -> bool {
        if let Some(Pick::Outline(_, poly) | Pick::Area(_, poly)) = &mut self.pick
            && poly.take_last()
        {
            return true;
        }
        if self.pick.take().is_some() {
            return true;
        }
        if self.remove {
            self.remove = false;
            return true;
        }
        if self.chain || self.grid {
            self.grid = false;
            self.chain = false;
            return true;
        }
        !std::mem::take(&mut self.selected).is_empty()
    }

    /// Opens quest `id`, reading what there is to pick again.
    pub(super) fn open(&mut self, id: &str) {
        self.refresh();
        self.zone.clear();
        self.page = 0;
        self.choose(id);
    }

    fn choose(&mut self, id: &str) {
        self.selected = id.into();
        self.pick = None;
        self.remove = false;
        self.chain = false;
        self.grid = false;
    }

    fn panel(&mut self, ui: &mut egui::Ui, e: &mut Editing, r: &mut References) -> Result<(), String> {
        let mut quests: Vec<Value> = e
            .land_rows(QUESTS)
            .map(|(_, q)| Value::Object(q.clone()))
            .collect();
        quests.sort_by(|a, b| {
            a["level"]
                .as_i64()
                .cmp(&b["level"].as_i64())
                .then_with(|| text(a, "name").cmp(text(b, "name")))
        });
        let all = || quests.iter().chain(&r.other);
        r.known.quests = Some(all().map(|q| text(q, "id").to_string()).collect());
        let add = ui
            .horizontal(|ui| {
                let label = ui.label("New quest");
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .hint_text("New quest name")
                        .desired_width(205.),
                )
                .labelled_by(label.id);
                ui.add_enabled(!self.name.trim().is_empty(), egui::Button::new("Add quest"))
                    .clicked()
            })
            .inner;
        if add {
            let id = e.new_quest(&self.name)?;
            if !self.zone.is_empty() {
                let mut row = e.land_rows(QUESTS).find(|(k, _)| *k == id).unwrap().1.clone();
                row.insert("zone".into(), json!(self.zone));
                e.edit_quest(&id, Some(row))?;
            }
            e.end_stroke();
            self.name.clear();
            self.choose(&id);
            self.page = 0;
            return Ok(());
        }
        if self.chain {
            return self.graph(ui, &quests, e);
        }
        let zones = r
            .picks
            .zones
            .iter()
            .map(|(id, name)| (id.as_str(), name.as_str()));
        any_zone_box(ui, zones, &mut self.zone);
        if self.grid {
            self.reward_grid(ui, e, &quests, &r.gear);
            return Ok(());
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(175.);
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Name, zone or giver"));
                ui.checkbox(&mut self.issues, "Only problems");
                let needle = self.search.to_lowercase();
                egui::ScrollArea::vertical().id_salt("quest list").show(ui, |ui| {
                    for q in &quests {
                        if !self.zone.is_empty() && text(q, "zone") != self.zone {
                            continue;
                        }
                        if !["name", "zone", "giver", "id"]
                            .iter()
                            .any(|k| text(q, k).to_lowercase().contains(&needle))
                        {
                            continue;
                        }
                        let n = quest_problems(q, &r.known).len();
                        if self.issues && n == 0 {
                            continue;
                        }
                        let suffix = if n > 0 { format!("  (!{n})") } else { String::new() };
                        let id = text(q, "id");
                        if ui
                            .selectable_label(
                                id == self.selected,
                                format!("{}  {}{suffix}", q["level"], text(q, "name")),
                            )
                            .on_hover_text(id)
                            .clicked()
                        {
                            self.choose(id);
                        }
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                let id = self.selected.clone();
                let Some(q) = quests.iter().find(|q| text(q, "id") == id) else {
                    ui.label("Choose a quest or add one.");
                    return Ok(());
                };
                ui.horizontal_wrapped(|ui| {
                    ui.strong(text(q, "name"));
                    ui.weak(&id);
                    if ui.small_button("Remove quest").clicked() {
                        self.remove = true;
                    }
                });
                if self.remove {
                    let needle = json!(id).to_string();
                    for other in all().filter(|o| text(o, "id") != id && o.to_string().contains(&needle)) {
                        ui.label(format!("Named by quest {}", text(other, "name")));
                    }
                    for (name, d) in &r.dialogues {
                        if d.contains(&needle) {
                            ui.label(format!("Named by dialogue {name}"));
                        }
                    }
                    if ui.button("Confirm removal").clicked() {
                        e.edit_quest(&id, None)?;
                        e.end_stroke();
                        self.choose("");
                    }
                    if ui.button("Keep quest").clicked() {
                        self.remove = false;
                    }
                    return Ok(());
                }
                let pay = quest_pay(q);
                ui.label(format!(
                    "Pays {} XP and {} copper at its level",
                    pay.xp, pay.money
                ));
                let problems = quest_problems(q, &r.known);
                if !problems.is_empty() {
                    ui.collapsing(format!("{} problems", problems.len()), |ui| {
                        for problem in problems {
                            ui.label(problem);
                        }
                    });
                }
                let plan = super::planning::quests::planned(e, &id);
                if plan.is_empty() && self.page == PLAN {
                    self.page = 0;
                }
                ui.horizontal_wrapped(|ui| {
                    for (n, title) in ["Details", "Objectives", "Rewards", "Chain", "Advanced"]
                        .iter()
                        .enumerate()
                    {
                        if ui.selectable_value(&mut self.page, n, *title).clicked() {
                            self.pick = None;
                        }
                    }
                    if !plan.is_empty() {
                        ui.selectable_value(&mut self.page, PLAN, "Its plan")
                            .on_hover_text("What was planned for it in Zone flow");
                    }
                });
                let mut p = r.picks.clone();
                p.quests = form::owned(
                    all()
                        .filter(|o| text(o, "id") != id)
                        .map(|o| (text(o, "id").into(), text(o, "name").into()))
                        .collect(),
                );
                p.pools = form::owned(
                    q["objectPools"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|o| {
                            let k = text(o, "id");
                            (k.into(), k.into())
                        })
                        .collect(),
                );
                let mut row = q.as_object().unwrap().clone();
                egui::ScrollArea::vertical()
                    .id_salt((&id, self.page))
                    .show(ui, |ui| {
                        let key = ui.scope_id().with((&id, self.page));
                        let fields = match self.page {
                            0 => {
                                self.giver_buttons(ui);
                                p.details()
                            }
                            1 => {
                                self.objectives(ui, key, &mut row, &p);
                                return;
                            }
                            2 => p.rewards(),
                            3 => p.chain(),
                            PLAN => {
                                if ui.button("Open its plan").clicked() {
                                    self.to_plan = Some(id.clone());
                                }
                                for (label, said) in &plan {
                                    ui.weak(*label);
                                    ui.label(said);
                                }
                                return;
                            }
                            _ => {
                                self.pools(ui, key, &mut row, &p);
                                p.advanced()
                            }
                        };
                        form::draw(ui, key, &fields, &mut row);
                    });
                if let Some(at) = form::asked_at(&json!(row)) {
                    self.error = None;
                    self.pick = Some(Pick::Area(at, Default::default()));
                    return Ok(());
                }
                if row.get("after") != q.get("after")
                    && row
                        .get("after")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .any(|before| !can_precede(&quests, before, &id))
                {
                    return Err("That link would make a loop.".into());
                }
                if &row != q.as_object().unwrap() {
                    e.edit_quest(&id, Some(row))?;
                    e.end_stroke();
                }
                Ok(())
            })
            .inner
        })
        .inner
    }

    fn objectives(&mut self, ui: &mut egui::Ui, key: egui::Id, q: &mut Obj, p: &Picks) {
        let mut list = q
            .get("objectives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut move_to = None;
        let len = list.len();
        for (n, o) in list.iter_mut().enumerate() {
            let id = text(o, "id").to_owned();
            let kind = kind_of(o);
            ui.push_id(&id, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("{}. {kind}", n + 1));
                    if n > 0 && ui.small_button("Up").clicked() {
                        move_to = Some((n, Some(n - 1)));
                    }
                    if n + 1 < len && ui.small_button("Down").clicked() {
                        move_to = Some((n, Some(n + 1)));
                    }
                    if ui.small_button("Remove objective").clicked() {
                        move_to = Some((n, None));
                    }
                });
                let Some(obj) = o.as_object_mut() else { return };
                obj.insert("kind".into(), json!(kind));
                form::draw(ui, key.with(&id), &p.objective(), obj);
                obj.remove("kind");
                self.map_fields(ui, &id, obj, p);
                ui.separator();
            });
        }
        if let Some((i, to)) = move_to {
            self.pick = None;
            if let Some(j) = to {
                list.swap(i, j);
            } else {
                list.remove(i);
            }
        }
        if ui.button("Add objective").clicked() {
            let id = free_objective_id(&json!(q));
            list.push(json!({"id":id,"kill":"","count":1}));
        }
        q.insert("objectives".into(), Value::Array(list));
    }

    fn graph(&mut self, ui: &mut egui::Ui, quests: &[Value], e: &mut Editing) -> Result<(), String> {
        let mut link = None;
        let chain = chain_layout(quests);
        ui.label("Drag a quest onto another to make it a prerequisite. Blue shows prerequisites, green the next quest and gold a lead.");
        egui::ScrollArea::both().show(ui, |ui| {
            let start = ui.cursor().min;
            let card = |id: &str| {
                let (col, row) = chain.cards[id];
                egui::Rect::from_min_size(
                    start + egui::vec2(col as f32 * 220., row as f32 * 60.),
                    egui::vec2(148., 46.),
                )
            };
            for link in &chain.links {
                let a = card(&link.from).right_center();
                let b = card(&link.to).left_center();
                let color = match link.kind.as_str() {
                    "after" => egui::Color32::LIGHT_BLUE,
                    "next" => egui::Color32::LIGHT_GREEN,
                    _ => egui::Color32::GOLD,
                };
                ui.painter().arrow(a, b - a, (1.5, color));
            }
            for q in quests {
                let id = text(q, "id");
                let rect = card(id);
                ui.expand_to_include_rect(rect);
                let response = ui.put(
                    rect,
                    egui::Button::selectable(
                        id == self.selected,
                        format!("{}  {}", q["level"], text(q, "name")),
                    )
                    .sense(egui::Sense::click_and_drag()),
                );
                if response.clicked() {
                    self.choose(id);
                }
                response.dnd_set_drag_payload(id.to_string());
                if let Some(from) = response.dnd_release_payload::<String>()
                    && from.as_str() != id
                {
                    link = Some((from, q));
                }
            }
        });
        if let Some((from, to)) = link {
            let id = text(to, "id");
            if !can_precede(quests, &from, id) {
                return Err("That link would make a loop.".into());
            }
            let mut row = to.as_object().unwrap().clone();
            let after = row
                .entry("after")
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or("Invalid prerequisites")?;
            if !after.contains(&json!(from.as_str())) {
                after.push(json!(from.as_str()));
                e.edit_quest(id, Some(row))?;
                e.end_stroke();
            }
        }
        Ok(())
    }
}

fn can_precede<'a>(quests: &'a [Value], from: &'a str, to: &str) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec![from];
    while let Some(id) = pending.pop() {
        if id == to {
            return false;
        }
        if seen.insert(id)
            && let Some(q) = quests.iter().find(|q| text(q, "id") == id)
        {
            pending.extend(
                q["after"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            );
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn land_quests_refuse_a_loop_without_blocking_an_unrelated_link() {
        let qs = [
            json!({"id":"a"}),
            json!({"id":"b","after":["a"]}),
            json!({"id":"c","after":["b"]}),
        ];
        assert!(!can_precede(&qs, "c", "a"));
        assert!(!can_precede(&qs, "a", "a"));
        assert!(can_precede(&qs, "a", "c"));
    }

    #[test]
    fn a_spawn_spot_faces_clockwise_in_degrees_and_keeps_its_radians_the_other_way() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::{NodeT, Queryable};
        let spot = json!({"yaw": -std::f64::consts::FRAC_PI_2})
            .as_object()
            .unwrap()
            .clone();
        let mut h = Harness::new_ui_state(
            |ui, spot: &mut serde_json::Map<String, Value>| {
                crate::theme::install(ui.ctx());
                world::faces(ui, spot);
            },
            spot,
        );
        h.run();
        let shown = h.get_by_label("Faces").accesskit_node().numeric_value();
        assert_eq!(shown, Some(90.0), "a quarter turn clockwise from south");
        let field = h.get_by_label("Faces");
        field.focus();
        field.type_text("180");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        let yaw = h.state()["yaw"].as_f64().unwrap();
        assert!((yaw + std::f64::consts::PI).abs() < 1e-9, "{yaw}");
    }
}
