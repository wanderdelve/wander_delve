//! The Roads tool on the screen: the Land's roads over the view, red where the ground's steeper
//! than a road's grade or a gap wants a bridge, and a road being drawn or dragged routed live on
//! another thread, as is keeping it. Its row sets the kind, width and grade of the road picked or
//! the next one drawn.

use std::hash::{Hash, Hasher};

use egui::{Key, Modifiers};
use wanderdelve_edit::roads::{KINDS, RoadChange, RoadCheck, RoadRoute, Routed, road_kind};
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::road_tool::{Act, Line};
use crate::editor::view::View;
use crate::loading::Loading;

const PICKED: egui::Color32 = egui::Color32::from_rgb(255, 224, 102);
const LIVE: egui::Color32 = egui::Color32::from_rgb(240, 240, 240);
const RED: egui::Color32 = egui::Color32::from_rgb(230, 80, 70);

/// A road's colour by its kind.
fn colour_of(kind: &str) -> egui::Color32 {
    match kind {
        "road" => egui::Color32::from_rgb(214, 190, 140),
        "footpath" => egui::Color32::from_rgb(190, 220, 170),
        _ => egui::Color32::from_rgb(200, 150, 100),
    }
}

/// A road's pins, [x, z] ft each.
type Pins = Vec<[f64; 2]>;
/// A route worked out, or why it couldn't be.
type Route = Result<Routed, String>;

/// The Roads tool's work: the next road's kind, width and grade, the route being worked out live
/// and the latest one, the road being kept, and the roads' checks.
#[derive(Default)]
pub(super) struct Roading {
    kind: Option<String>,
    width: Option<f64>,
    grade: Option<f64>,
    live: Option<(Pins, Loading<Route>)>,
    seen: Option<(Pins, Route)>,
    keeping: Option<(RoadRoute, Loading<Route>)>,
    checks: Option<(u64, Vec<RoadCheck>)>,
}

impl Roading {
    /// Whether a road's being routed to keep.
    pub(super) fn busy(&self) -> bool {
        self.keeping.is_some()
    }

    fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or("trail")
    }
}

/// The spots `points` runs through from `from` to `to` ft along it.
fn stretch(points: &[[f64; 2]], from: f64, to: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut t = 0.0;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let at = |u: f64| {
            let u = if length > 0.0 {
                (u / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]
        };
        if t + length >= from && t <= to {
            if out.is_empty() {
                out.push(at(from - t));
            }
            out.push(at((to - t).min(length)));
        }
        t += length;
    }
    out
}

impl EditScreen {
    /// The Land's roads as the tool sees them.
    fn road_lines(&self) -> Vec<Line> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        editing
            .roads()
            .into_iter()
            .map(|r| Line {
                pins: r.pin_points(),
                points: r.points.iter().map(|p| [p[0], p[1]]).collect(),
                id: r.id,
            })
            .collect()
    }

    /// The route wanted for the pins `pins`: the picked road's way, or the next one's.
    fn road_route(&self, pins: Vec<[f64; 2]>) -> RoadRoute {
        match (&self.roading.draft, &self.roading.picked) {
            (None, Some(id)) => RoadRoute {
                id: Some(id.clone()),
                pins,
                ..RoadRoute::default()
            },
            _ => RoadRoute {
                id: None,
                pins,
                kind: Some(self.roads.kind().to_string()),
                width: self.roads.width,
                grade: self.roads.grade,
            },
        }
    }

    /// Starts routing `r` on another thread.
    fn start_route(&mut self, ctx: &egui::Context, r: &RoadRoute) -> Result<Loading<Route>, String> {
        let editing = self.editing.as_mut().ok_or("no Land")?;
        let (kind, width, grade) = editing.road_way(r)?;
        let routing = editing.routing(&r.pins, &kind, width, grade)?;
        Ok(Loading::start(ctx, move || routing.work()))
    }

    /// Takes in routes worked out, keeps the road being kept once it's routed, and starts
    /// routing the pins wanted live when they've changed.
    pub(super) fn road_jobs(&mut self, ctx: &egui::Context) {
        if let Some(done) = self.roads.keeping.as_ref().and_then(|(_, l)| l.take()) {
            let (r, _) = self.roads.keeping.take().expect("keeping");
            self.roading.moving = None;
            let kept = done.and_then(|routed| {
                let editing = self.editing.as_mut().ok_or("no Land")?;
                let road = editing.keep_routed(&r, &routed)?;
                editing.end_stroke();
                Ok((road, routed))
            });
            match kept {
                Ok((road, routed)) => {
                    self.roading.pick(Some(road.id));
                    self.problem =
                        (!routed.found).then(|| "Part of it found no way, and runs straight.".to_string());
                }
                Err(e) => self.problem = Some(format!("That road wasn't kept: {e}.")),
            }
        }
        if let Some(done) = self.roads.live.as_ref().and_then(|(_, l)| l.take()) {
            let (pins, _) = self.roads.live.take().expect("live");
            self.roads.seen = Some((pins, done));
        }
        if self.brush.tool != Tool::Road || self.roads.live.is_some() {
            return;
        }
        let Some(wanted) = self.roading.wanted().cloned() else {
            self.roads.seen = None;
            return;
        };
        if self.roads.seen.as_ref().is_some_and(|(pins, _)| *pins == wanted) {
            return;
        }
        let r = self.road_route(wanted.clone());
        match self.start_route(ctx, &r) {
            Ok(loading) => self.roads.live = Some((wanted, loading)),
            Err(e) => self.roads.seen = Some((wanted, Err(e))),
        }
    }

    /// Routes and keeps a road on another thread.
    fn road_act(&mut self, ctx: &egui::Context, act: Act) {
        let Act::Keep(id, pins) = act;
        let mut r = self.road_route(pins);
        r.id = id;
        match self.start_route(ctx, &r) {
            Ok(loading) => self.roads.keeping = Some((r, loading)),
            Err(e) => {
                self.roading.moving = None;
                self.problem = Some(format!("That road wasn't kept: {e}."));
            }
        }
    }

    /// The tool's row: the kind, width and grade of the road picked or the next one, and what can
    /// be done to it.
    pub(super) fn road_tools(&mut self, ui: &mut egui::Ui) {
        self.road_jobs(ui.ctx());
        if self.roads.keeping.is_some() {
            ui.spinner();
            ui.label("Routing…");
            return;
        }
        let picked = self
            .roading
            .picked
            .as_ref()
            .and_then(|id| self.editing.as_ref()?.road(id).ok());
        let (mut kind, mut width, mut grade) = match &picked {
            Some(r) => (r.kind.clone(), r.width(), r.grade()),
            None => {
                let k = road_kind(self.roads.kind()).unwrap_or(KINDS[1]);
                (
                    k.name.to_string(),
                    self.roads.width.unwrap_or(k.width),
                    self.roads.grade.unwrap_or(k.grade),
                )
            }
        };
        let (was_kind, was_width, was_grade) = (kind.clone(), width, grade);
        egui::ComboBox::from_label("Kind")
            .selected_text(&kind)
            .show_ui(ui, |ui| {
                for k in KINDS {
                    ui.selectable_value(&mut kind, k.name.to_string(), k.name);
                }
            });
        let most = road_kind(&kind).map_or(0.4, |k| k.grade);
        ui.label("Width");
        ui.add(
            egui::DragValue::new(&mut width)
                .range(1.0..=60.0)
                .suffix(" ft")
                .speed(0.25),
        );
        ui.label("Grade");
        let mut percent = (grade * 100.0).round();
        ui.add(
            egui::DragValue::new(&mut percent)
                .range(1.0..=most * 100.0)
                .suffix("%"),
        );
        grade = (percent / 100.0).min(most);
        let kind_changed = kind != was_kind;
        if kind_changed {
            let k = road_kind(&kind).unwrap_or(KINDS[1]);
            width = k.width;
            grade = grade.min(k.grade);
        }
        let changed = kind_changed || width != was_width || (grade - was_grade).abs() > 1e-9;
        match (&picked, changed) {
            (Some(r), true) => {
                let change = RoadChange {
                    kind: kind_changed.then(|| kind.clone()),
                    width: (width != was_width || kind_changed).then_some(width),
                    grade: Some(grade),
                };
                if let Some(editing) = &mut self.editing {
                    match editing.change_road(&r.id, &change) {
                        Ok(_) => {
                            editing.end_stroke();
                            self.problem = None;
                        }
                        Err(e) => self.problem = Some(e),
                    }
                }
            }
            (None, true) => {
                self.roads.kind = Some(kind);
                self.roads.width = Some(width);
                self.roads.grade = Some(grade);
            }
            _ => {}
        }
        if let Some((_, seen)) = &self.roads.seen {
            match seen {
                Ok(r) => {
                    let mut said = format!("{} ft", r.length);
                    if !r.found {
                        said.push_str(", part finds no way");
                    }
                    ui.label(said);
                }
                Err(e) => {
                    ui.label(egui::RichText::new(e.clone()).color(RED));
                }
            }
        }
        if self.roading.draft.is_some() {
            if ui
                .add_enabled(self.roading.close_ready(), egui::Button::new("Keep road"))
                .on_hover_text("Route it through its pins and keep it (Enter)")
                .clicked()
                && let Some(act) = self.roading.close()
            {
                self.road_act(ui.ctx(), act);
            }
            return;
        }
        let Some(road) = picked else {
            return;
        };
        if let Some(check) = self.road_check(&road.id) {
            let mut said = format!("steepest {:.0}%", check.steepest * 100.0);
            if !check.trouble.is_empty() {
                said.push_str(&format!(", {} in trouble", check.trouble.len()));
            }
            ui.label(said);
        }
        if ui
            .add_enabled(self.roading.pin.is_some(), egui::Button::new("Take away pin"))
            .clicked()
        {
            self.remove_road_pin(ui.ctx());
        }
        if ui.button("Remove road").clicked()
            && let Some(editing) = &mut self.editing
        {
            match editing.remove_roads(std::slice::from_ref(&road.id)) {
                Ok(_) => {
                    editing.end_stroke();
                    self.roading.pick(None);
                    self.problem = None;
                }
                Err(e) => self.problem = Some(e),
            }
        }
    }

    fn remove_road_pin(&mut self, ctx: &egui::Context) {
        let lines = self.road_lines();
        match self.roading.remove_pin(&lines) {
            Some(act) => self.road_act(ctx, act),
            None => self.problem = Some("a road keeps two pins at least".into()),
        }
    }

    /// The roads' checks, worked out again only when the roads or the ground change.
    fn road_checks(&mut self) -> &[RoadCheck] {
        let Some(editing) = &self.editing else {
            return &[];
        };
        let roads = editing.roads();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        editing.terrain().edits().hash(&mut h);
        for r in &roads {
            r.id.hash(&mut h);
            r.kind.hash(&mut h);
            r.grade().to_bits().hash(&mut h);
            for p in &r.points {
                p.map(f64::to_bits).hash(&mut h);
            }
        }
        let key = h.finish();
        if self.roads.checks.as_ref().is_none_or(|(k, _)| *k != key) {
            let checks = editing.check_roads(&[]).unwrap_or_default();
            self.roads.checks = Some((key, checks));
        }
        &self.roads.checks.as_ref().expect("checked").1
    }

    fn road_check(&mut self, id: &str) -> Option<RoadCheck> {
        self.road_checks().iter().find(|c| c.id == id).cloned()
    }

    /// The tool's keys: Enter keeps the road drawn, and Delete, Backspace or X takes the pin
    /// picked away.
    pub(super) fn road_keys(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() || self.busy() {
            return;
        }
        let (enter, gone) = ui.input_mut(|i| {
            let enter = i.consume_key(Modifiers::NONE, Key::Enter);
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            (enter, key(Key::Delete) | key(Key::Backspace) | key(Key::X))
        });
        if enter && let Some(act) = self.roading.close() {
            self.road_act(ui.ctx(), act);
        }
        if gone && self.roading.pin.is_some() {
            self.remove_road_pin(ui.ctx());
        }
    }

    /// The tool's presses and drags over the view.
    pub(super) fn road_input(
        &mut self,
        ctx: &egui::Context,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
        hovered: bool,
    ) {
        if self.brush.tool != Tool::Road || self.busy() {
            return;
        }
        let (Some(at), Some(editing)) = (pointer.at, self.editing.as_ref()) else {
            return;
        };
        let lines = self.road_lines();
        let hit = pointer.ground.map(|g| [f64::from(g.x), f64::from(g.z)]);
        let px = [at.x, at.y];
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let act = if pointer.pressed && hovered {
            self.roading.press(&lines, px, hit, &view)
        } else if pointer.down && self.roading.holding() {
            self.roading.drag(&lines, px, hit);
            None
        } else if pointer.released {
            self.roading.release()
        } else {
            None
        };
        if let Some(act) = act {
            self.road_act(ctx, act);
        }
    }

    /// The roads over the view while the tool's chosen, and the route being drawn.
    pub(super) fn draw_roads(
        &mut self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        if self.brush.tool != Tool::Road {
            return;
        }
        let checks = self.road_checks().to_vec();
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let shown = |p: [f64; 2]| view.screen(p, view.ground(p)).map(|s| egui::pos2(s[0], s[1]));
        let line = |points: &[[f64; 2]], stroke: egui::Stroke| {
            for w in points.windows(2) {
                if let (Some(a), Some(b)) = (shown(w[0]), shown(w[1])) {
                    painter.line_segment([a, b], stroke);
                }
            }
        };
        let picked = self.roading.picked.as_deref();
        let dragging = self.roading.moving.is_some();
        for r in editing.roads() {
            let points: Vec<[f64; 2]> = r.points.iter().map(|p| [p[0], p[1]]).collect();
            let mine = Some(r.id.as_str()) == picked;
            if mine && dragging {
                continue;
            }
            let colour = if mine { PICKED } else { colour_of(&r.kind) };
            line(&points, egui::Stroke::new(if mine { 4.0 } else { 3.0 }, colour));
            if let Some(check) = checks.iter().find(|c| c.id == r.id) {
                for t in &check.trouble {
                    line(&stretch(&points, t.from, t.to), egui::Stroke::new(4.0, RED));
                }
            }
        }
        if let Some((pins, Ok(routed))) = &self.roads.seen
            && self.roading.wanted().is_some_and(|w| w.len() == pins.len())
        {
            line(&routed.points, egui::Stroke::new(3.0, LIVE));
            for [from, to] in routed.steep.iter().chain(&routed.bridges) {
                line(&stretch(&routed.points, *from, *to), egui::Stroke::new(4.0, RED));
            }
        }
        let pins = self
            .roading
            .draft
            .clone()
            .or_else(|| self.roading.moving.clone())
            .or_else(|| {
                picked
                    .and_then(|id| editing.road(id).ok())
                    .map(|r| r.pin_points())
            });
        let dark = egui::Stroke::new(1.5, egui::Color32::from_black_alpha(200));
        if let Some(pins) = pins {
            if let (Some(draft), Some(to)) = (&self.roading.draft, pointer)
                && let Some(last) = draft.last().and_then(|&p| shown(p))
            {
                painter.line_segment(
                    [last, to],
                    egui::Stroke::new(1.5, egui::Color32::from_white_alpha(160)),
                );
            }
            for (i, &p) in pins.iter().enumerate() {
                if let Some(at) = shown(p) {
                    let fill = if self.roading.pin == Some(i) {
                        egui::Color32::WHITE
                    } else {
                        PICKED
                    };
                    painter.circle(at, 5.0, fill, dark);
                }
            }
        }
    }
}
