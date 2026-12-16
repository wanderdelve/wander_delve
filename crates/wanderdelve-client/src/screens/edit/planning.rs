//! The Zone flow tools, which plan how a zone plays: the way through it hub to hub, the forces at
//! work in it, and its quests and NPCs before they're made. They share the
//! zone chosen, drawn over the view with its hubs. What they plan are the Land's own records and
//! notes, in its undo, and the game reads only the hubs' and quests'.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Align2, Color32, FontId, Pos2, Stroke, Vec2};
use serde_json::{Map, Value, json};
use wanderdelve_edit::review::HubReview;
use wanderdelve_render::camera::Camera;

use super::overlay::PICKED;
use super::zones::{zone_box, zone_or_here};
use super::{EditScreen, Seen, Tool};
use crate::editor::view::{View, distance, to_segment};

pub(super) mod forces;
pub(super) mod npcs;
pub(super) mod path;
pub(super) mod quests;

const INK: Color32 = Color32::from_rgb(244, 240, 230);
const SHORT: Color32 = Color32::from_rgb(240, 200, 70);
const QUIET: Color32 = Color32::from_rgb(170, 140, 240);
/// How near something, on the screen, a press takes it, points.
const GRAB_PX: f32 = 12.0;
/// The same, for a line.
const LINE_PX: f32 = 9.0;
/// How far the pointer moves before a press on something drags it, points.
const DRAG_PX: f32 = 4.0;
/// How big the mark of something planned is, points.
const MARK_PX: f32 = 10.0;
/// How far out from its hub a mark is, at the least.
const RING_PX: f32 = 30.0;
/// How far apart two marks are round it, and how far they all reach at most, radians.
const FAN_STEP: f32 = 1.0;
const FAN_MOST: f32 = 4.0;
/// How far off a thing gone to is looked at from, ft.
const LOOK_FROM_FT: f32 = 300.0;
/// How wide the tools' lists are, points.
const LIST_WIDE: f32 = 330.0;
/// How wide a note's boxes are, points.
const NOTE_WIDE: f32 = 280.0;

type Fields = Map<String, Value>;

/// What was read, with the Land's edits and the zone it was read for.
type Read<T> = ([u64; 2], String, Arc<T>);

/// Something read from the Land about a zone, read again once either's another.
pub(super) struct Kept<T>(RefCell<Option<Read<T>>>);

impl Planning {
    /// Planning zone `zone`, with nothing picked.
    fn of(zone: Option<String>) -> Planning {
        Planning {
            zone,
            ..Planning::default()
        }
    }

    /// Lets go of what's held, and of parts picked by their place among others, as an undo may
    /// have changed them.
    pub(super) fn let_go(&mut self) {
        self.path.let_go();
        self.forces.let_go();
    }
}

impl<T> Default for Kept<T> {
    fn default() -> Kept<T> {
        Kept(RefCell::new(None))
    }
}

impl<T: Default> Kept<T> {
    /// What `read` gives for `zone` as of `edits`, or nothing where it can't.
    fn get(&self, edits: [u64; 2], zone: &str, read: impl FnOnce() -> Result<T, String>) -> Arc<T> {
        if let Some((then, of, kept)) = &*self.0.borrow()
            && *then == edits
            && of == zone
        {
            return kept.clone();
        }
        let now = Arc::new(read().unwrap_or_default());
        *self.0.borrow_mut() = Some((edits, zone.to_string(), now.clone()));
        now
    }
}

/// A box for one of a note's fields.
struct NoteBox {
    key: &'static str,
    label: &'static str,
    /// What it asks.
    hint: &'static str,
    rows: usize,
    /// It's a list, typed with commas between.
    words: bool,
}

impl NoteBox {
    const fn new(key: &'static str, label: &'static str, hint: &'static str, rows: usize) -> NoteBox {
        NoteBox {
            key,
            label,
            hint,
            rows,
            words: false,
        }
    }
}

/// The tools' state: the zone they work on, its hubs against their goals, and each one's own.
#[derive(Default)]
pub(super) struct Planning {
    pub(super) zone: Option<String>,
    hubs: Kept<Vec<HubReview>>,
    pub(super) path: path::Pathing,
    pub(super) forces: forces::Forcing,
    pub(super) quests: quests::Plotting,
    pub(super) npcs: npcs::Casting,
}

/// A hub's name as it shows.
fn hub_name(hub: &HubReview) -> &str {
    if hub.name.is_empty() {
        "unnamed hub"
    } else {
        &hub.name
    }
}

/// Writes `text` at `at`, dark behind so it reads over any ground.
fn write(painter: &egui::Painter, at: Pos2, align: Align2, text: &str, size: f32, colour: Color32) {
    let font = FontId::proportional(size);
    let dark = Color32::from_black_alpha(colour.a());
    painter.text(at + egui::vec2(1.0, 1.0), align, text, font.clone(), dark);
    painter.text(at, align, text, font, colour);
}

/// The thing whose mark's nearest `pointer`, near enough to press.
fn nearest_mark<'a, T>(marks: &[(&'a T, Pos2)], pointer: Pos2) -> Option<&'a T> {
    let near = marks.iter().map(|(thing, at)| (at.distance(pointer), *thing));
    let near = near.filter(|(d, _)| *d <= GRAB_PX);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, thing)| thing)
}

/// The letter a thing called `name` is marked with.
fn initial(name: &str) -> String {
    name.chars().take(1).flat_map(char::to_uppercase).collect()
}

/// Which of `things` is nearest `pointer` on the screen, no further than a press takes.
fn nearest<T>(
    things: impl IntoIterator<Item = (T, [f64; 2])>,
    pointer: [f32; 2],
    view: &Seen,
) -> Option<(T, f32)> {
    let far = |at| view.screen(at, view.ground(at)).map(|s| distance(s, pointer));
    let near = things
        .into_iter()
        .filter_map(|(t, at)| Some((t, far(at)?)))
        .filter(|(_, d)| *d <= GRAB_PX);
    near.min_by(|a, b| a.1.total_cmp(&b.1))
}

impl EditScreen {
    /// The row the tools share: which of them, and the zone they work on.
    pub(super) fn planning_switch(&mut self, ui: &mut egui::Ui) {
        let tools = [Tool::Path, Tool::Forces, Tool::QuestPlans, Tool::NpcPlans];
        self.switch(ui, &tools.map(|t| (t, t.name())));
        let Some(editing) = &self.editing else { return };
        let zones = editing.zones();
        let under = self.fly.map(|f| [f64::from(f.at.x), f64::from(f.at.z)]);
        let p = &mut self.planning;
        let was = p.zone.clone();
        p.zone = zone_or_here(&zones, p.zone.as_deref(), under);
        if p.zone.is_none() {
            ui.label("Draw a zone with the Zones tool, then plan it here.");
            return;
        }
        zone_box(ui, &zones, &mut p.zone);
        if p.zone != was {
            *p = Planning::of(p.zone.take());
        }
        let points = zones.iter().find(|z| Some(&z.id) == p.zone.as_ref());
        if ui
            .button("Look over it")
            .on_hover_text("Fly up to where the whole zone shows")
            .clicked()
            && let Some(zone) = points
        {
            self.look_over(&zone.points.clone());
        }
        if ui
            .button("Annotate…")
            .on_hover_text("Notes on the zone, and on its hubs, camps, dungeons, areas and NPCs")
            .clicked()
            && let Some(zone) = self.planning.zone.clone()
        {
            self.finds.open_notes(zone);
            self.harden();
            self.brush.pick(Tool::Finds);
        }
    }

    /// Flies to where all of `points` show, looking steeply down.
    fn look_over(&mut self, points: &[[f64; 2]]) {
        let (Some(editing), Some(fly)) = (&self.editing, &mut self.fly) else {
            return;
        };
        let ends = |k: usize| {
            let all = points.iter().map(|p| p[k]);
            (
                all.clone().fold(f64::INFINITY, f64::min),
                all.fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let ((west, east), (north, south)) = (ends(0), ends(1));
        let (x, z) = ((west + east) / 2.0, (north + south) / 2.0);
        let wide = (east - west).max(south - north);
        if wide.is_finite() {
            let y = editing.terrain().height_at(x, z).unwrap_or(0.0);
            fly.tilt = -65.0;
            let at = glam::Vec3::new(x as f32, y as f32, z as f32);
            fly.look_at(at, (wide * 1.1).max(200.0) as f32);
        }
    }

    /// The zone's hubs, with what their quests come to.
    fn planning_hubs(&mut self) -> Arc<Vec<HubReview>> {
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return Arc::default();
        };
        let read = || editing.hub_goals(zone);
        self.planning.hubs.get(editing.edits(), zone, read)
    }

    /// Boxes for the fields of the note `id`, which is `note` now. Each is kept as it's left.
    fn note_boxes(&mut self, ui: &mut egui::Ui, id: &str, note: &Fields, boxes: &[NoteBox]) {
        let mut change = Fields::new();
        for b in boxes {
            let value = note.get(b.key);
            let now = match value {
                Some(Value::Array(words)) => {
                    let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
                    words.join(", ")
                }
                value => value.and_then(Value::as_str).unwrap_or_default().to_string(),
            };
            let field = egui::Id::unique(("plan", id, b.key));
            let size = (NOTE_WIDE, b.rows);
            if let Some(typed) = self.zone_text.field(ui, field, b.label, &now, b.hint, size) {
                let typed = typed.trim();
                let kept = match typed {
                    "" => Value::Null,
                    _ if b.words || value.is_some_and(Value::is_array) => {
                        let words = typed.split(',').map(str::trim).filter(|w| !w.is_empty());
                        json!(words.collect::<Vec<_>>())
                    }
                    _ => json!(typed),
                };
                change.insert(b.key.into(), kept);
            }
        }
        if !change.is_empty() {
            self.note_change(id, change);
        }
    }

    /// Changes the note `id`, as one change to undo.
    fn note_change(&mut self, id: &str, fields: Fields) {
        let done = self.editing.as_mut().map(|e| e.change_note(id, Some(&fields)));
        done.map(|done| self.keep(done));
    }

    /// The tools' windows: a list by the view's left edge, and what's picked by its right.
    pub(super) fn planning_window(&mut self, ctx: &egui::Context) {
        if self.planning.zone.is_none() {
            return;
        }
        match self.brush.tool {
            Tool::Path => self.path_window(ctx),
            Tool::Forces => self.force_window(ctx),
            Tool::QuestPlans => self.plot_window(ctx),
            Tool::NpcPlans => self.cast_window(ctx),
            _ => {}
        }
    }

    /// The chosen tool's presses and drags over the view.
    pub(super) fn planning_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
    ) {
        if !self.brush.tool.plans() || self.busy() || self.planning.zone.is_none() {
            return;
        }
        match self.brush.tool {
            Tool::Path => self.path_input(camera, rect, pointer),
            Tool::Forces => self.force_input(camera, rect, pointer),
            Tool::QuestPlans => self.plot_input(camera, rect, pointer),
            _ => self.cast_input(camera, rect, pointer),
        }
    }

    /// The zone's outline and the chosen tool's drawing over the view.
    pub(super) fn draw_planning(
        &mut self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<Pos2>,
    ) {
        if !self.brush.tool.plans() {
            return;
        }
        let hubs = self.planning_hubs();
        let npcs = match self.brush.tool {
            Tool::NpcPlans => self.npc_plans(),
            _ => Arc::default(),
        };
        let plans = match self.brush.tool {
            Tool::QuestPlans => self.quest_plans(),
            _ => Arc::default(),
        };
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        if let Ok(zone) = editing.zone(zone) {
            view.line(painter, &zone.points, true, Stroke::new(1.5, QUIET));
        }
        match self.brush.tool {
            Tool::Path => self.draw_path(painter, &view, &hubs, pointer),
            Tool::Forces => {
                draw_hubs(painter, &view, &hubs);
                self.draw_forces(painter, &view, pointer);
            }
            Tool::NpcPlans => {
                draw_hubs(painter, &view, &hubs);
                self.planning.npcs.draw(painter, &view, &npcs, pointer);
            }
            _ => {
                draw_hubs(painter, &view, &hubs);
                self.planning.quests.draw(painter, &view, &plans, &hubs, pointer);
            }
        }
    }
}

/// The zone's hubs and their names, quietly, for what's planned to be placed by.
fn draw_hubs(painter: &egui::Painter, view: &Seen, hubs: &[HubReview]) {
    for hub in hubs {
        if let Some(at) = view.spot(hub.at) {
            painter.circle(at, 5.0, INK, Stroke::new(1.5, Color32::BLACK));
            let under = at + egui::vec2(0.0, 8.0);
            write(painter, under, Align2::CENTER_TOP, hub_name(hub), 13.0, INK);
        }
    }
}

/// Where each of `things` shows: those at the same place fanned over it, as its name's under it, and
/// far enough out that they don't touch.
fn fanned<T>(things: impl IntoIterator<Item = (T, [f64; 2])>, view: &Seen) -> Vec<(T, Pos2)> {
    let mut at: BTreeMap<[i64; 2], Vec<(T, [f64; 2])>> = BTreeMap::new();
    for (thing, p) in things {
        let place = p.map(|v| (v * 10.0) as i64);
        at.entry(place).or_default().push((thing, p));
    }
    let mut out = Vec::new();
    for all in at.into_values() {
        let Some(middle) = view.spot(all[0].1) else {
            continue;
        };
        let gaps = (all.len() - 1) as f32;
        let fan = (gaps * FAN_STEP).min(FAN_MOST);
        let ring = RING_PX.max(gaps * (MARK_PX * 2.0 + 4.0) / fan.max(FAN_STEP));
        let first = -(std::f32::consts::PI + fan) / 2.0;
        for (k, (thing, _)) in all.into_iter().enumerate() {
            let turn = first + fan * k as f32 / gaps.max(1.0);
            out.push((thing, middle + Vec2::angled(turn) * ring));
        }
    }
    out
}

/// A circle of dashes, for something planned and not made.
fn dashed(painter: &egui::Painter, at: Pos2, radius: f32, stroke: Stroke) {
    const DASHES: usize = 8;
    let on = |n: f32| at + Vec2::angled(n / DASHES as f32 * std::f32::consts::TAU) * radius;
    for n in 0..DASHES {
        let n = n as f32;
        painter.add(egui::Shape::line(vec![on(n), on(n + 0.3), on(n + 0.6)], stroke));
    }
}

/// How far `pointer` is on the screen from the line through `points`, and which of its stretches
/// is nearest, where that's near enough to press.
fn on_line(points: &[[f64; 2]], pointer: [f32; 2], view: &Seen) -> Option<(f32, usize)> {
    let on = |p: [f64; 2]| view.screen(p, view.ground(p));
    let far = points.windows(2).enumerate().filter_map(|(n, pair)| {
        let d = to_segment(pointer, on(pair[0])?, on(pair[1])?);
        (d <= LINE_PX).then_some((d, n))
    });
    far.min_by(|a, b| a.0.total_cmp(&b.0))
}

/// An arrowhead `long` points long whose point's at `tip`, the way `way` runs.
fn arrow_tip(painter: &egui::Painter, tip: Pos2, way: egui::Vec2, long: f32, colour: Color32) {
    let side = way.rot90() * long * 0.5;
    let back = tip - way * long;
    let corners = vec![tip, back + side, back - side];
    painter.add(egui::Shape::convex_polygon(corners, colour, Stroke::NONE));
}

/// The window the tool's list is in, called `title`.
fn listing(ctx: &egui::Context, title: &str, view: egui::Rect, show: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .resizable(false)
        .constrain_to(view)
        .default_pos(view.left_top() + egui::vec2(8.0, 8.0))
        .show(ctx, |ui| {
            ui.set_width(LIST_WIDE);
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(view.height() - 100.0)
                .show(ui, show);
        });
}

#[cfg(test)]
mod tests;
