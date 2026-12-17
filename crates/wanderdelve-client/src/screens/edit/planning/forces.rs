//! The Forces tool: what pushes on what in a zone. Each force has a colour, notes, strokes drawn
//! freehand from where it acts to where it pushes, and loci, the places its activity comes from.

use crate::screens::edit::tool_panel::next_row;
use std::collections::BTreeSet;
use std::sync::Arc;

use egui::{Align2, Color32, Painter, Pos2, Stroke};
use wanderdelve_edit::forces::{FORCE_COLORS, Force, MAX_LOCI};
use wanderdelve_render::camera::Camera;

use super::{DRAG_PX, INK, Kept, PICKED, arrow_tip, initial, listing, nearest, on_line, write};
use crate::editor::view::{View, distance};
use crate::screens::edit::grabs::Takes;
use crate::screens::edit::overlay::{details, take_away};
use crate::screens::edit::pick::Pointer;
use crate::screens::edit::{EditScreen, Seen};
use crate::screens::widgets;

/// How far apart a stroke's points are kept as it's drawn, points on the screen.
const APART_PX: f32 = 4.0;
/// How far round the pointer the eraser reaches, points.
const ERASE_PX: f32 = 10.0;
/// How strongly the others show while one's picked.
const DIM: f32 = 0.3;

/// What a press over the view does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Pick,
    Draw,
    Locus,
    Erase,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::Pick, Mode::Draw, Mode::Locus, Mode::Erase];

    fn name(self) -> &'static str {
        match self {
            Mode::Pick => "Select",
            Mode::Draw => "Draw strokes",
            Mode::Locus => "Put loci",
            Mode::Erase => "Erase strokes",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Mode::Pick => "Click a force's stroke or locus to pick it; drag a locus to move it",
            Mode::Draw => "Drag from where the force acts to where it pushes",
            Mode::Locus => "Click where the force's activity comes from",
            Mode::Erase => "Drag over strokes to rub them out",
        }
    }
}

/// One of a force's loci or strokes, by its place among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Locus(usize),
    Stroke(usize),
}

/// The tool's state: the force picked and which part of it, what presses do, the forces not shown,
/// the next one's name, and the stroke being drawn or whatever else is being done in one go.
#[derive(Default)]
pub(in crate::screens::edit) struct Forcing {
    picked: Option<String>,
    part: Option<Part>,
    mode: Mode,
    hidden: BTreeSet<String>,
    name: String,
    drawing: Vec<[f64; 2]>,
    /// Where on the screen the last point was kept, or the press was.
    last: [f32; 2],
    held: bool,
    /// A colour's being dragged to, as one change.
    colouring: bool,
    /// The zone's forces, as last read.
    all: Kept<Vec<Force>>,
}

impl Forcing {
    /// Escape lets go of a step at a time: the part picked, then drawing, then the force.
    pub(in crate::screens::edit) fn escape(&mut self) -> bool {
        self.drawing.clear();
        if self.part.take().is_some() {
            return true;
        }
        if self.mode != Mode::Pick {
            self.mode = Mode::Pick;
            return true;
        }
        self.picked.take().is_some()
    }

    /// Lets go of the part picked and whatever's held, which an undo may have changed.
    pub(super) fn let_go(&mut self) {
        self.part = None;
        self.held = false;
        self.drawing.clear();
    }

    #[cfg(test)]
    pub(super) fn pick_first(&mut self, id: &str) {
        self.pick(id, None);
    }

    fn pick(&mut self, id: &str, part: Option<Part>) {
        self.picked = Some(id.to_string());
        self.part = part;
        self.hidden.remove(id);
    }
}

fn colour_of(force: &Force) -> Color32 {
    Color32::from_hex(&force.color).unwrap_or(INK)
}

fn name_of(force: &Force) -> &str {
    if force.name.is_empty() {
        "unnamed force"
    } else {
        &force.name
    }
}

impl EditScreen {
    /// The zone's forces.
    fn zone_forces(&self) -> Arc<Vec<Force>> {
        let (Some(editing), Some(zone)) = (&self.editing, &self.planning.zone) else {
            return Arc::default();
        };
        let read = || Ok(editing.forces(Some(zone)));
        self.planning.forces.all.get(editing.edits(), zone, read)
    }

    /// Those that show.
    fn forces_shown<'a>(&self, all: &'a [Force]) -> Vec<&'a Force> {
        let hidden = &self.planning.forces.hidden;
        all.iter().filter(|f| !hidden.contains(&f.id)).collect()
    }

    fn force_picked(&self) -> Option<Force> {
        let id = self.planning.forces.picked.as_ref()?;
        self.zone_forces().iter().find(|f| f.id == *id).cloned()
    }

    /// Changes the force picked, within the change being made.
    fn change_force(&mut self, change: impl FnOnce(&mut Force)) -> bool {
        let (Some(mut force), Some(editing)) = (self.force_picked(), &mut self.editing) else {
            return false;
        };
        change(&mut force);
        self.problem = editing.put_force(&force).err();
        self.problem.is_none()
    }

    /// The tool's row: what presses do.
    pub(in crate::screens::edit) fn force_tools(&mut self, ui: &mut egui::Ui) {
        if self.planning.zone.is_none() {
            return;
        }
        let any = self.force_picked().is_some();
        let state = &mut self.planning.forces;
        next_row(ui);
        for mode in Mode::ALL {
            let on = any || !matches!(mode, Mode::Draw | Mode::Locus);
            let button = egui::Button::selectable(state.mode == mode, mode.name());
            let button = ui.add_enabled(on, button).on_hover_text(mode.tip());
            if button
                .on_disabled_hover_text("Pick a force first, or add one")
                .clicked()
            {
                state.mode = mode;
                state.part = None;
            }
        }
        if !any && matches!(state.mode, Mode::Draw | Mode::Locus) {
            state.mode = Mode::Pick;
        }
    }

    pub(super) fn force_window(&mut self, ctx: &egui::Context) {
        let (Some(view), Some(zone)) = (self.view_rect, self.planning.zone.clone()) else {
            return;
        };
        let all = self.zone_forces();
        let mut add = false;
        listing(ctx, "Forces", view, |ui| {
            let state = &mut self.planning.forces;
            if all.is_empty() {
                ui.label("None in this zone yet");
            }
            for force in all.iter() {
                ui.horizontal(|ui| {
                    let mut shown = !state.hidden.contains(&force.id);
                    if ui.checkbox(&mut shown, "").on_hover_text("Show it").changed() {
                        if shown {
                            state.hidden.remove(&force.id);
                        } else {
                            state.hidden.insert(force.id.clone());
                        }
                    }
                    let name = egui::RichText::new(name_of(force)).color(colour_of(force));
                    let lit = state.picked.as_ref() == Some(&force.id);
                    if ui.selectable_label(lit, name).clicked() {
                        state.pick(&force.id, None);
                    }
                    ui.weak(match force.loci.len() {
                        1 => "1 locus".to_string(),
                        n => format!("{n} loci"),
                    });
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                let label = ui.label("New force");
                ui.add(egui::TextEdit::singleline(&mut state.name).desired_width(110.0))
                    .labelled_by(label.id);
                let named = !state.name.trim().is_empty();
                add = ui.add_enabled(named, egui::Button::new("Add force")).clicked();
            });
        });
        if add && let Some(editing) = &mut self.editing {
            let done = editing.add_force(&zone, self.planning.forces.name.trim());
            let id = done.as_ref().ok().map(|f| f.id.clone());
            if self.keep(done)
                && let Some(id) = id
            {
                let state = &mut self.planning.forces;
                state.name.clear();
                state.pick(&id, None);
                state.mode = Mode::Draw;
            }
        }
        if let Some(force) = self.force_picked() {
            details(ctx, "Force", view, |ui| self.force_details(ui, &force));
        }
    }

    fn force_details(&mut self, ui: &mut egui::Ui, force: &Force) {
        ui.strong("Picked force");
        let id = |key: &str| egui::Id::unique(("force", &force.id, key));
        if let Some(name) = self.zone_field(ui, id("name"), "Name", &force.name, "") {
            let done = self.change_force(|f| f.name = name);
            if done {
                self.keep(Ok(()));
            }
        }
        ui.horizontal(|ui| {
            for hex in FORCE_COLORS {
                let fill = Color32::from_hex(hex).unwrap_or(INK);
                let on = force.color.eq_ignore_ascii_case(hex);
                let edge = if on { INK } else { Color32::TRANSPARENT };
                let swatch = egui::Button::new("")
                    .fill(fill)
                    .stroke(Stroke::new(2.0, edge))
                    .min_size(egui::Vec2::splat(18.0));
                let swatch = ui.add(swatch);
                swatch.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Colour {hex}"))
                });
                if swatch.clicked() && self.change_force(|f| f.color = hex.to_string()) {
                    self.keep(Ok(()));
                }
            }
            let [r, g, b, _] = colour_of(force).to_array();
            let mut rgb = [r, g, b];
            let picker = ui
                .color_edit_button_srgb(&mut rgb)
                .on_hover_text("Any other colour");
            if picker.changed() {
                let [r, g, b] = rgb;
                self.planning.forces.colouring = true;
                self.change_force(|f| f.color = format!("#{r:02x}{g:02x}{b:02x}"));
            }
            let down = ui.input(|i| i.pointer.any_down());
            if !down && std::mem::take(&mut self.planning.forces.colouring) {
                self.keep(Ok(()));
            }
        });
        let now = force.notes.clone().unwrap_or_default();
        let hint = "What it wants, who's behind it, how it shows";
        let typed = self
            .zone_text
            .field(ui, id("notes"), "Notes", &now, hint, (260.0, 4));
        if let Some(notes) = typed
            && self.change_force(|f| f.notes = Some(notes))
        {
            self.keep(Ok(()));
        }
        ui.separator();
        let strokes = widgets::count(force.strokes.len(), "stroke");
        ui.label(format!("{strokes}, {} of {MAX_LOCI} loci", force.loci.len()));
        let part = match self.planning.forces.part {
            Some(Part::Locus(_)) => Some("Remove locus (Delete)"),
            Some(Part::Stroke(_)) => Some("Remove stroke (Delete)"),
            None => None,
        };
        if let Some(label) = part
            && ui.button(label).clicked()
        {
            self.remove_part();
        }
        if ui.button("Remove force").clicked()
            && let Some(editing) = &mut self.editing
        {
            let done = editing.remove_force(&force.id);
            if self.keep(done) {
                let state = &mut self.planning.forces;
                (state.picked, state.part) = (None, None);
            }
        }
    }

    fn remove_part(&mut self) {
        let Some(part) = self.planning.forces.part.take() else {
            return;
        };
        let done = self.change_force(|f| match part {
            Part::Locus(n) if n < f.loci.len() => drop(f.loci.remove(n)),
            Part::Stroke(n) if n < f.strokes.len() => drop(f.strokes.remove(n)),
            _ => {}
        });
        if done {
            self.keep(Ok(()));
        }
    }

    /// The tool's keys: Delete, Backspace or X takes the locus or stroke picked away.
    pub(in crate::screens::edit) fn force_keys(&mut self, ui: &egui::Ui) {
        if ui.input_mut(take_away) {
            self.remove_part();
        }
    }

    /// What a drag from `at` on the screen does: draws or rubs out, or moves the locus there.
    pub(in crate::screens::edit) fn force_takes(
        &self,
        at: [f32; 2],
        over_ground: bool,
        view: &Seen,
    ) -> Takes {
        match self.planning.forces.mode {
            Mode::Draw | Mode::Erase if over_ground => Takes::Tool,
            Mode::Pick => match part_under(&self.forces_shown(&self.zone_forces()), at, view) {
                Some((_, Part::Locus(_))) => Takes::Thing,
                _ => Takes::Nothing,
            },
            _ => Takes::Nothing,
        }
    }

    pub(super) fn force_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        // A part an undo took away is let go.
        let there = self.force_picked();
        let gone = self.planning.forces.part.is_some_and(|part| {
            there.as_ref().is_none_or(|f| match part {
                Part::Locus(n) => n >= f.loci.len(),
                Part::Stroke(n) => n >= f.strokes.len(),
            })
        });
        if gone {
            self.planning.forces.part = None;
        }
        let (Some(editing), Some(at)) = (&self.editing, pointer.at.map(|p| [p.x, p.y])) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let spot = pointer.spot();
        let picks = pointer.pressed && self.planning.forces.mode == Mode::Pick;
        let under = picks
            .then(|| part_under(&self.forces_shown(&self.zone_forces()), at, &view))
            .flatten();
        let reach = spot.map(|p| view.feet_per_point(p, view.ground(p)) * f64::from(ERASE_PX));
        if pointer.pressed {
            let state = &mut self.planning.forces;
            (state.last, state.held) = (at, true);
            match state.mode {
                Mode::Pick => match under {
                    Some((id, part)) => state.pick(&id, Some(part)),
                    None => (state.picked, state.part) = (None, None),
                },
                Mode::Draw => state.drawing = spot.into_iter().collect(),
                Mode::Locus => {
                    if let Some(spot) = spot
                        && self.change_force(|f| f.loci.push(spot))
                    {
                        self.keep(Ok(()));
                    }
                }
                Mode::Erase => {}
            }
        }
        let state = &mut self.planning.forces;
        if !state.held {
            return;
        }
        let far = distance(state.last, at);
        match (state.mode, spot) {
            (Mode::Draw, Some(spot)) if far >= APART_PX && pointer.down => {
                state.drawing.push(spot);
                state.last = at;
            }
            (Mode::Erase, Some(spot)) if pointer.down => {
                self.erase_at(spot, reach.unwrap_or_default());
            }
            (Mode::Pick, Some(spot)) if pointer.down => {
                if let Some(Part::Locus(n)) = state.part
                    && (far >= DRAG_PX || state.last == [f32::MAX; 2])
                {
                    // Once it's moved it follows the pointer, however near where it was.
                    state.last = [f32::MAX; 2];
                    self.change_force(|f| {
                        if let Some(locus) = f.loci.get_mut(n) {
                            *locus = spot;
                        }
                    });
                }
            }
            _ => {}
        }
        if pointer.released {
            let state = &mut self.planning.forces;
            state.held = false;
            let stroke = std::mem::take(&mut state.drawing);
            let drawn = stroke.len() >= 2;
            if state.mode != Mode::Locus && (!drawn || self.change_force(|f| f.strokes.push(stroke))) {
                self.keep(Ok(()));
            }
        }
    }

    /// Rubs out what shows of the zone's strokes round `at`.
    fn erase_at(&mut self, at: [f64; 2], reach: f64) {
        let (Some(editing), Some(zone)) = (&mut self.editing, &self.planning.zone) else {
            return;
        };
        let hidden = &self.planning.forces.hidden;
        let shows = |f: &Force| f.zone == *zone && !hidden.contains(&f.id);
        self.problem = editing.erase_strokes(at, reach, shows).err();
    }

    pub(super) fn draw_forces(&self, painter: &Painter, view: &Seen, pointer: Option<Pos2>) {
        let state = &self.planning.forces;
        let picked = self.force_picked().map(|f| f.id);
        for force in self.forces_shown(&self.zone_forces()) {
            let mine = picked.as_ref() == Some(&force.id);
            let strong = if mine || picked.is_none() { 1.0 } else { DIM };
            let colour = colour_of(force).gamma_multiply(strong);
            for (n, stroke) in force.strokes.iter().enumerate() {
                let lit = mine && state.part == Some(Part::Stroke(n));
                if lit {
                    view.line(
                        painter,
                        stroke,
                        false,
                        Stroke::new(8.0, PICKED.gamma_multiply(0.6)),
                    );
                }
                draw_stroke(painter, view, stroke, colour);
            }
            for (n, &locus) in force.loci.iter().enumerate() {
                let Some(at) = view.spot(locus) else { continue };
                let lit = mine && state.part == Some(Part::Locus(n));
                let edge = if lit { PICKED } else { INK.gamma_multiply(strong) };
                painter.circle(at, 10.0, colour, Stroke::new(2.0, edge));
                write(
                    painter,
                    at,
                    Align2::CENTER_CENTER,
                    &initial(&force.name),
                    13.0,
                    INK.gamma_multiply(strong),
                );
            }
        }
        if let Some(force) = self.force_picked() {
            draw_stroke(painter, view, &state.drawing, colour_of(&force));
        }
        if let (Mode::Erase, Some(at)) = (state.mode, pointer) {
            painter.circle_stroke(at, ERASE_PX, Stroke::new(1.5, INK));
        }
    }
}

/// The locus or stroke under `pointer` on the screen, and whose it is: a locus first, as strokes
/// often start at them.
fn part_under(forces: &[&Force], pointer: [f32; 2], view: &Seen) -> Option<(String, Part)> {
    let loci = forces.iter().flat_map(|f| {
        let of = f.loci.iter().enumerate();
        of.map(|(n, &p)| ((f.id.clone(), Part::Locus(n)), p))
    });
    if let Some((found, _)) = nearest(loci, pointer, view) {
        return Some(found);
    }
    let strokes = forces.iter().flat_map(|f| {
        let of = f.strokes.iter().enumerate();
        of.filter_map(|(n, s)| Some((on_line(s, pointer, view)?.0, (f.id.clone(), Part::Stroke(n)))))
    });
    strokes.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, found)| found)
}

/// A stroke along the ground, with an arrowhead at its end.
fn draw_stroke(painter: &Painter, view: &Seen, points: &[[f64; 2]], colour: Color32) {
    view.line(painter, points, false, Stroke::new(3.5, colour));
    let spots: Vec<Pos2> = points.iter().filter_map(|&p| view.spot(p)).collect();
    let Some(&tip) = spots.last() else { return };
    // Its way's from far enough back that a wobble at the end doesn't turn it.
    let from = spots
        .iter()
        .rev()
        .find(|p| p.distance(tip) > 12.0)
        .or(spots.first());
    if let Some(&from) = from.filter(|f| f.distance(tip) > 1.0) {
        arrow_tip(painter, tip, (tip - from).normalized(), 16.0, colour);
    }
}

#[cfg(test)]
mod tests;
