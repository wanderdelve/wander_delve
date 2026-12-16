//! The Spawn areas tool: the Land's spawn areas outlined over the view with their mobs. Drawing an
//! outline and keeping it makes one, a click inside one picks it, and its window names it, sets it
//! refilling, sets its spawns, scatters its mobs again after a warning, reshapes and removes it.

use serde_json::{Map, Value, json};
use wanderdelve_edit::spawn_areas::{Spawn, SpawnArea, mobs_for};
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::polygon::Polygon;
use crate::editor::view::View;
use crate::screens::widgets;

const AREA: egui::Color32 = egui::Color32::from_rgb(240, 150, 90);
const PICKED: egui::Color32 = egui::Color32::from_rgb(255, 224, 102);

/// What's asked before a change that can't be told apart from a mistake.
pub(super) enum Asking {
    /// Scatter again, in place of the mobs it has.
    Scatter(String, usize),
    /// Remove it, and whether its mobs go with it.
    Remove(String, usize),
}

/// The Spawn areas tool's state.
#[derive(Default)]
pub(super) struct Spawning {
    /// The outline being drawn, and the area it reshapes, if any.
    drawing: Option<(Polygon, Option<String>)>,
    pub(super) picked: Option<String>,
    asking: Option<Asking>,
    /// The seed the next scatter uses, so each one lays them out anew.
    seed: u32,
}

/// Levels as typed into a field: a level, or [lowest, highest].
fn levels_value(typed: &str) -> Option<Value> {
    match super::zones::parse_levels(typed) {
        Ok(Some([a, b])) if a == b => Some(json!(a)),
        Ok(Some(l)) => Some(json!(l)),
        _ => None,
    }
}

/// Levels as a field shows them.
fn levels_text(v: &Value) -> String {
    match v {
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(Value::to_string).collect::<Vec<_>>().join("-"),
        _ => String::new(),
    }
}

impl EditScreen {
    fn spawn_picked(&self) -> Option<SpawnArea> {
        let id = self.spawning.picked.as_ref()?;
        self.editing.as_ref()?.spawn_area(id).ok()
    }

    /// The tool's row: how many areas, and drawing one.
    pub(super) fn spawn_tools(&mut self, ui: &mut egui::Ui) {
        let n = self.editing.as_ref().map_or(0, |e| e.spawn_areas().len());
        ui.label(match n {
            0 => "No spawn areas yet".to_string(),
            1 => "1 spawn area".to_string(),
            n => format!("{n} spawn areas"),
        });
        match &self.spawning.drawing {
            Some((polygon, reshaping)) => {
                let ring = polygon.ring();
                let keep = if reshaping.is_some() {
                    "Keep outline"
                } else {
                    "Keep area"
                };
                if ui.add_enabled(ring.is_some(), egui::Button::new(keep)).clicked()
                    && let Some(ring) = ring
                {
                    let reshaping = reshaping.clone();
                    self.spawning.drawing = None;
                    self.keep_spawn_outline(ring, reshaping);
                }
                if ui.button("Cancel").clicked() {
                    self.spawning.drawing = None;
                }
            }
            None => {
                if ui
                    .button("Draw area")
                    .on_hover_text("Click its corners on the ground, then keep it")
                    .clicked()
                {
                    self.spawning.drawing = Some((Polygon::default(), None));
                }
            }
        }
    }

    fn keep_spawn_outline(&mut self, ring: Vec<[f64; 2]>, reshaping: Option<String>) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = match reshaping {
            Some(id) => editing
                .change_spawn_area(&id, &Map::from_iter([("points".into(), json!(ring))]))
                .map(drop),
            None => editing
                .add_spawn_area("", ring, Vec::new(), false, 0)
                .map(|(a, _)| {
                    self.spawning.picked = Some(a.id);
                }),
        };
        self.finish_spawn(done);
    }

    fn finish_spawn(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => {
                if let Some(editing) = &mut self.editing {
                    editing.end_stroke();
                }
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    fn change_spawn(&mut self, id: &str, key: &str, value: Value) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing
            .change_spawn_area(id, &Map::from_iter([(key.to_string(), value)]))
            .map(drop);
        self.finish_spawn(done);
    }

    /// The window the area picked shows in, by the view's right edge.
    pub(super) fn spawn_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::SpawnArea {
            return;
        }
        self.spawn_asking(ctx);
        let (Some(a), Some(view)) = (self.spawn_picked(), self.view_rect) else {
            return;
        };
        egui::Window::new("Spawn area")
            .title_bar(false)
            .resizable(false)
            .constrain_to(view)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(view.right_top() + egui::vec2(-12.0, 12.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(view.height() - 60.0)
                    .show(ui, |ui| self.spawn_details(ui, &a));
            });
    }

    fn spawn_details(&mut self, ui: &mut egui::Ui, a: &SpawnArea) {
        let mobs = self.editing.as_ref().map_or(0, |e| e.area_mobs(&a.id).len());
        ui.strong("Picked spawn area");
        let name = ui
            .horizontal(|ui| self.zone_field(ui, egui::Id::unique(("spawn", "name")), "Name", &a.name, ""))
            .inner;
        if let Some(name) = name {
            let name = name.trim();
            self.change_spawn(
                &a.id,
                "name",
                if name.is_empty() { Value::Null } else { json!(name) },
            );
        }
        let mut refill = a.refill;
        if ui
            .checkbox(&mut refill, "Refills")
            .on_hover_text("Its mobs come back faster the fewer of them are alive")
            .changed()
        {
            self.change_spawn(&a.id, "refill", if refill { json!(true) } else { Value::Null });
        }
        ui.label(format!("{} in it", widgets::count(mobs, "mob")));
        ui.separator();
        let creatures: Vec<(String, String)> = self
            .editing
            .as_mut()
            .map(|e| e.unit_kinds())
            .unwrap_or_default()
            .into_iter()
            .filter(|k| !k.npc)
            .map(|k| (k.id, k.name))
            .collect();
        let mut spawns = a.spawns.clone();
        let mut changed = false;
        let mut gone = None;
        for (k, s) in spawns.iter_mut().enumerate() {
            let id = |key: &str| egui::Id::unique(("spawn row", k, key.to_string()));
            egui::Grid::new(("spawn row", k)).num_columns(2).show(ui, |ui| {
                let label = ui.label("Creature");
                let name = creatures
                    .iter()
                    .find(|(c, _)| *c == s.creature)
                    .map_or(s.creature.as_str(), |(_, n)| n.as_str());
                let was = s.creature.clone();
                egui::ComboBox::from_id_salt(("spawn creature", k))
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        for (c, n) in &creatures {
                            ui.selectable_value(&mut s.creature, c.clone(), n);
                        }
                    })
                    .response
                    .labelled_by(label.id);
                changed |= s.creature != was;
                ui.end_row();
                let label = ui.label("Density");
                changed |= ui
                    .add(egui::DragValue::new(&mut s.density).range(0.0..=200.0).speed(0.1))
                    .labelled_by(label.id)
                    .on_hover_text("Mobs to a square 512 ft across")
                    .changed();
                ui.end_row();
                if let Some(t) = self.zone_field(ui, id("levels"), "Levels", &levels_text(&s.levels), "") {
                    match levels_value(&t) {
                        Some(v) => {
                            s.levels = v;
                            changed = true;
                        }
                        None => self.problem = Some("levels are a number or two, such as 3-7".into()),
                    }
                }
                ui.end_row();
                let pack = s
                    .pack
                    .map(|[a, b]| if a == b { a.to_string() } else { format!("{a}-{b}") });
                if let Some(t) = self.zone_field(ui, id("pack"), "Pack", &pack.unwrap_or_default(), "1") {
                    match super::zones::parse_levels(&t) {
                        Ok(p) => {
                            s.pack = p.map(|[a, b]| [a as i64, b as i64]);
                            changed = true;
                        }
                        Err(_) => self.problem = Some("a pack is a number or two, such as 2-3".into()),
                    }
                }
                ui.end_row();
                let respawn = s.respawn.map(|r| r.to_string()).unwrap_or_default();
                if let Some(t) = self.zone_field(ui, id("respawn"), "Respawn", &respawn, "300 s") {
                    match t.trim() {
                        "" => {
                            s.respawn = None;
                            changed = true;
                        }
                        t => match t.parse() {
                            Ok(r) => {
                                s.respawn = Some(r);
                                changed = true;
                            }
                            Err(_) => self.problem = Some("respawn is a number of seconds".into()),
                        },
                    }
                }
                ui.end_row();
            });
            ui.horizontal(|ui| {
                let n = mobs_for(s.density, &a.points);
                ui.label(format!("Gives {}", widgets::count(n, "mob")));
                if ui.small_button("Take away spawn").clicked() {
                    gone = Some(k);
                }
            });
            ui.separator();
        }
        if let Some(k) = gone {
            spawns.remove(k);
            changed = true;
        }
        if ui.button("Add spawn").clicked() {
            match creatures.first() {
                Some((c, _)) => {
                    let lowest = self
                        .editing
                        .as_mut()
                        .and_then(|e| e.unit_kind(false, c))
                        .and_then(|k| k.levels)
                        .map_or(1, |[a, _]| a);
                    spawns.push(Spawn {
                        creature: c.clone(),
                        density: 4.0,
                        levels: json!(lowest),
                        ..Spawn::default()
                    });
                    changed = true;
                }
                None => self.problem = Some("there are no creatures to spawn".into()),
            }
        }
        if changed {
            self.change_spawn(&a.id, "spawns", json!(spawns));
        }
        ui.separator();
        let text = if mobs == 0 {
            "Scatter mobs"
        } else {
            "Scatter again…"
        };
        if ui
            .add_enabled(!a.spawns.is_empty(), egui::Button::new(text))
            .clicked()
        {
            if mobs == 0 {
                self.scatter(&a.id);
            } else {
                self.spawning.asking = Some(Asking::Scatter(a.id.clone(), mobs));
            }
        }
        if ui.button("Reshape").clicked() {
            let mut polygon = Polygon::default();
            polygon.points = a.points.clone();
            self.spawning.drawing = Some((polygon, Some(a.id.clone())));
        }
        if ui.button("Remove area…").clicked() {
            self.spawning.asking = Some(Asking::Remove(a.id.clone(), mobs));
        }
    }

    fn scatter(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        self.spawning.seed = self.spawning.seed.wrapping_add(1);
        let done = editing.scatter_spawn_area(id, self.spawning.seed).map(drop);
        self.finish_spawn(done);
    }

    /// The window a scatter again or a removal asks in.
    fn spawn_asking(&mut self, ctx: &egui::Context) {
        let Some(asking) = &self.spawning.asking else {
            return;
        };
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let mut answer: Option<Option<bool>> = None;
        let (title, question, yes, no) = match asking {
            Asking::Scatter(_, n) => (
                "Scatter again",
                format!(
                    "Scatter again in place of its {n} mob{}, those changed by hand too?",
                    s(*n)
                ),
                "Scatter again",
                None,
            ),
            Asking::Remove(_, n) => (
                "Remove spawn area",
                format!("Remove it? It has {n} mob{}.", s(*n)),
                "Remove it and its mobs",
                Some("Remove it, leave its mobs"),
            ),
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(question);
                ui.horizontal(|ui| {
                    if ui.button(yes).clicked() {
                        answer = Some(Some(true));
                    }
                    if let Some(no) = no
                        && ui.button(no).clicked()
                    {
                        answer = Some(Some(false));
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(None);
                    }
                });
            });
        let Some(answer) = answer else {
            return;
        };
        let asking = self.spawning.asking.take().expect("asking");
        let Some(all) = answer else {
            return;
        };
        match asking {
            Asking::Scatter(id, _) => self.scatter(&id),
            Asking::Remove(id, _) => {
                let Some(editing) = &mut self.editing else {
                    return;
                };
                let done = editing.remove_spawn_area(&id, !all);
                if done.is_ok() {
                    self.spawning.picked = None;
                }
                self.finish_spawn(done);
            }
        }
    }

    /// Escape takes back the last corner drawn, then stops drawing, then lets the area go.
    pub(super) fn spawn_escape(&mut self) -> bool {
        if let Some((polygon, _)) = &mut self.spawning.drawing {
            if !polygon.take_last() {
                self.spawning.drawing = None;
            }
            return true;
        }
        self.spawning.picked.take().is_some()
    }

    /// The tool's presses over the view: drawing an outline, or picking the area clicked in.
    pub(super) fn spawn_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
        hovered: bool,
    ) {
        if self.brush.tool != Tool::SpawnArea || self.busy() || self.spawning.asking.is_some() {
            return;
        }
        let (Some(at), Some(editing)) = (pointer.at, self.editing.as_ref()) else {
            return;
        };
        let ground = pointer.ground.map(|g| [f64::from(g.x), f64::from(g.z)]);
        if let Some((polygon, _)) = &mut self.spawning.drawing {
            let view = Seen {
                camera,
                rect,
                editing,
            };
            if pointer.pressed && hovered {
                polygon.press(&view, [at.x, at.y], ground);
            } else if pointer.down {
                polygon.drag_to(ground);
            } else if pointer.released {
                polygon.release();
            }
            return;
        }
        if pointer.pressed
            && hovered
            && let Some([x, z]) = ground
        {
            self.spawning.picked = editing.spawn_areas_at(x, z).into_iter().next().map(|a| a.id);
        }
    }

    /// The areas' outlines and their mobs over the view, the picked one brighter, and the outline
    /// being drawn.
    pub(super) fn draw_spawn_areas(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        if self.brush.tool != Tool::SpawnArea {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let shown = |p: [f64; 2]| view.screen(p, view.ground(p)).map(|s| egui::pos2(s[0], s[1]));
        let reshaping = self.spawning.drawing.as_ref().and_then(|(_, r)| r.as_deref());
        for a in editing.spawn_areas() {
            if reshaping == Some(a.id.as_str()) {
                continue;
            }
            let colour = if self.spawning.picked.as_deref() == Some(a.id.as_str()) {
                PICKED
            } else {
                AREA
            };
            let n = a.points.len();
            for k in 0..n {
                if let (Some(p), Some(q)) = (shown(a.points[k]), shown(a.points[(k + 1) % n])) {
                    painter.line_segment([p, q], egui::Stroke::new(2.0, colour));
                }
            }
            for u in editing.area_mobs(&a.id) {
                if let Some(s) = shown([u.at.0, u.at.2]) {
                    painter.circle_filled(s, 3.5, colour);
                }
            }
            if let Some(first) = a.points.first().and_then(|p| shown(*p))
                && !a.name.is_empty()
            {
                painter.text(
                    first,
                    egui::Align2::LEFT_BOTTOM,
                    &a.name,
                    egui::FontId::proportional(13.0),
                    colour,
                );
            }
        }
        if let Some((polygon, _)) = &self.spawning.drawing {
            polygon.draw(painter, &view, pointer, PICKED);
        }
    }
}
