//! The Zone flow tools, which plan how a zone plays: the way through it hub to hub. They share the
//! zone chosen, drawn over the view with its hubs. What they plan are the Land's own records and
//! notes, in its undo, and the game reads only the hubs' and quests'.

use std::sync::Arc;

use egui::{Align2, Color32, FontId, Pos2, Stroke};
use wanderdelve_edit::review::HubReview;
use wanderdelve_render::camera::Camera;

use super::zones::{zone_box, zone_or_here};
use super::{EditScreen, Seen, Tool};
use crate::editor::view::{View, distance};

pub(super) mod path;

const INK: Color32 = Color32::from_rgb(244, 240, 230);
const PICKED: Color32 = Color32::from_rgb(255, 224, 102);
const SHORT: Color32 = Color32::from_rgb(240, 200, 70);
const QUIET: Color32 = Color32::from_rgb(170, 140, 240);
/// How near something, on the screen, a press takes it, points.
const GRAB_PX: f32 = 12.0;
/// How far the pointer moves before a press on something drags it, points.
const DRAG_PX: f32 = 4.0;
/// How far off a thing gone to is looked at from, ft.
const LOOK_FROM_FT: f32 = 300.0;

/// Something read from the Land about a zone, read again once either's another.
pub(super) struct Kept<T>(Option<([u64; 2], String, Arc<T>)>);

impl<T> Default for Kept<T> {
    fn default() -> Kept<T> {
        Kept(None)
    }
}

impl<T: Default> Kept<T> {
    /// What `read` gives for `zone` as of `edits`, or nothing where it can't.
    fn get(&mut self, edits: [u64; 2], zone: &str, read: impl FnOnce() -> Result<T, String>) -> Arc<T> {
        if let Some((then, of, kept)) = &self.0
            && *then == edits
            && of == zone
        {
            return kept.clone();
        }
        let now = Arc::new(read().unwrap_or_default());
        self.0 = Some((edits, zone.to_string(), now.clone()));
        now
    }
}

/// The tools' state: the zone they work on, its hubs against their goals, and each one's own.
#[derive(Default)]
pub(super) struct Planning {
    pub(super) zone: Option<String>,
    hubs: Kept<Vec<HubReview>>,
    pub(super) path: path::Pathing,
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
        self.switch(ui, &[(Tool::Path, Tool::Path.name())]);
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
            p.path = Default::default();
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

    /// Flies to look at the ground at `at`.
    fn look_near(&mut self, at: [f64; 2]) {
        if let (Some(editing), Some(fly)) = (&self.editing, &mut self.fly) {
            let y = editing.terrain().height_at(at[0], at[1]).unwrap_or(0.0);
            fly.look_at(
                glam::Vec3::new(at[0] as f32, y as f32, at[1] as f32),
                LOOK_FROM_FT,
            );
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

    /// The tools' windows: a list by the view's left edge, and what's picked by its right.
    pub(super) fn planning_window(&mut self, ctx: &egui::Context) {
        if self.planning.zone.is_none() {
            return;
        }
        if self.brush.tool == Tool::Path {
            self.path_window(ctx);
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
        if self.brush.tool == Tool::Path {
            self.path_input(camera, rect, pointer);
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
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        if let Ok(zone) = editing.zone(zone) {
            view.line(painter, &zone.points, true, Stroke::new(1.5, QUIET));
        }
        if self.brush.tool == Tool::Path {
            self.draw_path(painter, &view, &hubs, pointer);
        }
    }
}

/// The window the tool's list is in, called `title`.
fn listing(ctx: &egui::Context, title: &str, view: egui::Rect, show: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .resizable(false)
        .constrain_to(view)
        .default_pos(view.left_top() + egui::vec2(8.0, 8.0))
        .show(ctx, |ui| {
            ui.set_width(260.0);
            egui::ScrollArea::vertical()
                .max_height(view.height() - 100.0)
                .show(ui, show);
        });
}

#[cfg(test)]
mod tests;
