//! The Areas and Worn ground tools: outlines on the ground, which may overlap. Areas are what
//! quests, marks on the map and rest areas name; worn ground is squares, yards and camp floors.
//! Drawing an outline and keeping it makes one, a click inside one picks it, and another click
//! there picks the next under it. Its window says what it's for or how it's worn, reshapes it and
//! removes it, asking first about an area something names.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Color32, Key, Modifiers, Stroke};
use serde_json::json;
use wanderdelve_edit::areas::Area;
use wanderdelve_edit::outlines::{area_of, inside};
use wanderdelve_edit::worn::Worn;
use wanderdelve_ground::road_cells::{FRAY_FT, FRAY_MAX_FT, WORN_SURFACES};
use wanderdelve_render::camera::Camera;

use super::overlay::{details, take_away};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::polygon::Polygon;
use crate::screens::widgets;

const AREA: Color32 = Color32::from_rgb(110, 200, 210);
const WORN: Color32 = Color32::from_rgb(214, 170, 110);
const PICKED: Color32 = Color32::from_rgb(255, 224, 102);

/// What names each area, by its id.
type Uses = BTreeMap<String, BTreeSet<String>>;

/// One of the two tools' state.
#[derive(Default)]
pub(super) struct Outlining {
    /// The outline being drawn, and what it reshapes, if anything.
    drawing: Option<(Polygon, Option<String>)>,
    pub(super) picked: Option<String>,
    /// The area asked about before it's removed, as something names it.
    asking: Option<String>,
    /// The place in WORN_SURFACES of what's drawn next.
    surface: usize,
    /// How far the picked one's edge wanders, as it's dragged.
    fray: Option<f64>,
    /// What names each area, as of these edits.
    uses: Option<([u64; 2], Uses)>,
}

/// One of the tool's outlines on the Land.
struct Drawn {
    id: String,
    points: Vec<[f64; 2]>,
    name: String,
}

/// What a surface is called.
fn surface_name(surface: &str) -> &str {
    match surface {
        "earth" => "Packed earth",
        "trodden" => "Trodden grass",
        "cobbles" => "Cobbles",
        other => other,
    }
}

/// What names an area, in words: `quests/wolves` is "quest wolves", and `far/quests/wolves` is
/// "quest wolves on far".
fn user_name(by: &str) -> String {
    let parts: Vec<&str> = by.split('/').collect();
    let (land, kind, id) = match parts[..] {
        [kind, id] => (None, kind, id),
        [land, kind, id] => (Some(land), kind, id),
        _ => return by.to_string(),
    };
    let kind = match kind {
        "quests" => "quest",
        "spawns" => "mob or NPC",
        "spawn-areas" => "spawn area",
        "factions" => "faction",
        other => other,
    };
    match land {
        Some(land) => format!("{kind} {id} on {land}"),
        None => format!("{kind} {id}"),
    }
}

/// Which of those under a click to pick: the first, or the one after that picked already.
fn next_of(under: &[String], picked: Option<&str>) -> Option<String> {
    let after = under
        .iter()
        .position(|id| Some(id.as_str()) == picked)
        .map_or(0, |i| i + 1);
    under.get(after % under.len().max(1)).cloned()
}

impl EditScreen {
    /// The state of whichever of the two tools is chosen.
    fn outlining(&mut self) -> &mut Outlining {
        match self.brush.tool {
            Tool::Worn => &mut self.wearing,
            _ => &mut self.areas,
        }
    }

    /// The tool's outlines, those a click picks first before the rest: the smallest area, and the
    /// worn ground that shows over the others.
    fn outlined(&self) -> Vec<Drawn> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        if self.brush.tool == Tool::Worn {
            let worn = editing.worn().into_iter().rev();
            return worn
                .map(|w| Drawn {
                    name: surface_name(&w.surface).to_string(),
                    id: w.id,
                    points: w.outline,
                })
                .collect();
        }
        let mut areas: Vec<Drawn> = editing
            .areas()
            .into_iter()
            .map(|a| Drawn {
                name: a.label(),
                id: a.id,
                points: a.points,
            })
            .collect();
        areas.sort_by(|a, b| area_of(&a.points).total_cmp(&area_of(&b.points)));
        areas
    }

    /// The tool's row: how many there are, and drawing one.
    pub(super) fn outlined_tools(&mut self, ui: &mut egui::Ui) {
        let worn = self.brush.tool == Tool::Worn;
        let n = self.outlined().len();
        ui.label(match (worn, n) {
            (false, 0) => "No areas yet".to_string(),
            (false, n) => widgets::count(n, "area"),
            (true, 0) => "No worn ground yet".to_string(),
            (true, 1) => "1 patch".to_string(),
            (true, n) => format!("{n} patches"),
        });
        let state = self.outlining();
        if worn && state.drawing.as_ref().is_none_or(|(_, of)| of.is_none()) {
            let label = ui.label("Draw it in");
            egui::ComboBox::from_id_salt("worn next")
                .selected_text(surface_name(WORN_SURFACES[state.surface]))
                .show_ui(ui, |ui| {
                    for (i, s) in WORN_SURFACES.iter().enumerate() {
                        ui.selectable_value(&mut state.surface, i, surface_name(s));
                    }
                })
                .response
                .labelled_by(label.id);
        }
        let Some((polygon, _)) = &state.drawing else {
            if ui
                .button("Draw outline")
                .on_hover_text("Click its corners on the ground, then keep it")
                .clicked()
            {
                state.drawing = Some((Polygon::default(), None));
            }
            return;
        };
        let ready = polygon.ring().is_some();
        if ui
            .add_enabled(ready, egui::Button::new("Keep outline (Enter)"))
            .clicked()
        {
            self.keep_outline();
        }
        if ui.button("Cancel").clicked() {
            self.outlining().drawing = None;
        }
    }

    /// Keeps the outline being drawn. One that's refused stays, to put right.
    fn keep_outline(&mut self) {
        let worn = self.brush.tool == Tool::Worn;
        let state = self.outlining();
        let surface = WORN_SURFACES[state.surface];
        let Some((ring, of)) = state
            .drawing
            .as_ref()
            .and_then(|(p, of)| Some((p.ring()?, of.clone())))
        else {
            return;
        };
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = match (worn, of) {
            (false, None) => editing.add_area(&ring, None).map(|a| a.id),
            (false, Some(id)) => editing.area(&id).and_then(|mut a| {
                a.points = ring;
                editing.put_area(&a).map(|a| a.id)
            }),
            (true, None) => editing.add_worn(&ring, surface).map(|w| w.id),
            (true, Some(id)) => editing.worn_ground(&id).and_then(|mut w| {
                w.outline = ring;
                editing.put_worn(&w).map(|w| w.id)
            }),
        };
        let id = done.as_ref().ok().cloned();
        if self.keep(done) {
            let state = self.outlining();
            state.drawing = None;
            state.picked = id;
        }
    }

    /// The window the one picked shows in, by the view's right edge.
    pub(super) fn outlined_window(&mut self, ctx: &egui::Context) {
        if !matches!(self.brush.tool, Tool::Area | Tool::Worn) {
            return;
        }
        self.ask_to_remove_area(ctx);
        let (Some(id), Some(view)) = (self.outlining().picked.clone(), self.view_rect) else {
            return;
        };
        let Some(editing) = &self.editing else {
            return;
        };
        if self.brush.tool == Tool::Worn {
            if let Ok(w) = editing.worn_ground(&id) {
                details(ctx, "Worn ground", view, |ui| self.worn_details(ui, w));
            }
        } else if let Ok(a) = editing.area(&id) {
            details(ctx, "Area", view, |ui| self.area_details(ui, a));
        }
    }

    /// What names area `id`, looked up again once the Land's changed.
    fn named_by(&mut self, id: &str) -> Vec<String> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        let now = editing.edits();
        if self.areas.uses.as_ref().is_none_or(|(then, _)| *then != now) {
            self.areas.uses = Some((now, editing.area_uses()));
        }
        let uses = self.areas.uses.as_ref().and_then(|(_, uses)| uses.get(id));
        uses.into_iter().flatten().map(|by| user_name(by)).collect()
    }

    fn area_details(&mut self, ui: &mut egui::Ui, mut a: Area) {
        ui.strong("Picked area");
        let id = egui::Id::unique(("area", "notes", &a.id));
        let now = a.notes.clone().unwrap_or_default();
        let hint = "What it's for; players never see it";
        if let Some(notes) = self.zone_text.field(ui, id, "Notes", &now, hint, (240.0, 3)) {
            a.notes = Some(notes);
            let done = self.editing.as_mut().map(|e| e.put_area(&a));
            done.map(|done| self.keep(done));
        }
        ui.separator();
        let by = self.named_by(&a.id);
        if by.is_empty() {
            ui.label("Nothing names it yet");
        } else {
            ui.label("Named by");
            for by in &by {
                ui.label(format!("· {by}"));
            }
        }
        ui.separator();
        self.outline_buttons(ui, &a.id, &a.points);
    }

    fn worn_details(&mut self, ui: &mut egui::Ui, mut w: Worn) {
        ui.strong("Picked worn ground");
        let mut changed = false;
        for s in WORN_SURFACES {
            if ui.radio(w.surface == s, surface_name(s)).clicked() && w.surface != s {
                w.surface = s.to_string();
                changed = true;
            }
        }
        let kept = w.rest.get("fray").and_then(|f| f.as_f64()).unwrap_or(FRAY_FT);
        let mut fray = self.wearing.fray.unwrap_or(kept);
        let label = ui.label("Its edge wanders (ft)");
        let slider = ui
            .add(egui::Slider::new(&mut fray, 0.0..=FRAY_MAX_FT).step_by(0.5))
            .labelled_by(label.id)
            .on_hover_text("How far its edge goes in and out of its outline; 0 is a clean edge");
        // One dragged is kept when it's let go, as one change to undo.
        if slider.dragged() {
            self.wearing.fray = Some(fray);
        } else {
            self.wearing.fray = None;
            if fray != kept && (slider.changed() || slider.drag_stopped()) {
                w.rest.insert("fray".into(), json!(fray));
                changed = true;
            }
        }
        if changed {
            let done = self.editing.as_mut().map(|e| e.put_worn(&w));
            done.map(|done| self.keep(done));
        }
        let under = self.editing.as_ref().is_some_and(|e| e.worn_under(&w.id));
        if under
            && ui
                .button("Put on top")
                .on_hover_text("Other worn ground shows over some of it; this puts it over them")
                .clicked()
            && let Some(done) = self.editing.as_mut().map(|e| e.raise_worn(&w.id))
        {
            let id = done.as_ref().ok().map(|w| w.id.clone());
            if self.keep(done) {
                self.wearing.picked = id;
                // One being reshaped has another id now.
                self.wearing.drawing = None;
            }
            return;
        }
        ui.separator();
        self.outline_buttons(ui, &w.id, &w.outline);
    }

    fn outline_buttons(&mut self, ui: &mut egui::Ui, id: &str, points: &[[f64; 2]]) {
        ui.horizontal(|ui| {
            if ui
                .button("Reshape")
                .on_hover_text("Drag its corners, or press on its edge to add one, then keep it")
                .clicked()
            {
                let mut polygon = Polygon::default();
                polygon.points = points.to_vec();
                self.outlining().drawing = Some((polygon, Some(id.to_string())));
            }
            if ui.button("Remove (Delete)").clicked() {
                self.remove_outlined(id);
            }
        });
    }

    /// Removes one, asking first about an area something names.
    fn remove_outlined(&mut self, id: &str) {
        if self.brush.tool == Tool::Worn {
            let done = self.editing.as_mut().map(|e| e.remove_worn(id));
            if done.is_some_and(|done| self.keep(done)) {
                self.wearing.picked = None;
                self.wearing.drawing = None;
            }
        } else if self.named_by(id).is_empty() {
            self.remove_area(id);
        } else {
            self.areas.asking = Some(id.to_string());
        }
    }

    fn remove_area(&mut self, id: &str) {
        let done = self.editing.as_mut().map(|e| e.remove_area(id, true));
        if done.is_some_and(|done| self.keep(done)) {
            self.areas.picked = None;
            self.areas.drawing = None;
        }
    }

    fn ask_to_remove_area(&mut self, ctx: &egui::Context) {
        let Some(id) = self.areas.asking.clone() else {
            return;
        };
        let why = format!(
            "These name it, and would point at nothing: {}.",
            self.named_by(&id).join(", ")
        );
        if let Some(yes) = widgets::ask(ctx, "Remove this area?", why, "Remove it anyway") {
            self.areas.asking = None;
            if yes {
                self.remove_area(&id);
            }
        }
    }

    /// The tool's keys: Enter keeps the outline being drawn, and Delete, Backspace or X removes
    /// the one picked.
    pub(super) fn outlined_keys(&mut self, ui: &egui::Ui) {
        if self.areas.asking.is_some() {
            return;
        }
        let (enter, gone) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), take_away(i)));
        if enter {
            self.keep_outline();
        }
        let state = self.outlining();
        if gone
            && state.drawing.is_none()
            && let Some(id) = state.picked.clone()
            && self.outlined().iter().any(|d| d.id == id)
        {
            self.remove_outlined(&id);
        }
    }

    /// Escape takes back the last corner drawn, then stops drawing, then lets the one picked go.
    /// Reshaping one, it leaves it as it was.
    pub(super) fn outlined_escape(&mut self) -> bool {
        if self.areas.asking.take().is_some() {
            return true;
        }
        let state = self.outlining();
        if let Some((polygon, of)) = &mut state.drawing {
            if of.is_some() || !polygon.take_last() {
                state.drawing = None;
            }
            return true;
        }
        state.picked.take().is_some()
    }

    /// The tool's presses over the view: drawing an outline, or picking the one clicked in.
    pub(super) fn outlined_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
    ) {
        let worn = match self.brush.tool {
            Tool::Worn => true,
            Tool::Area => false,
            _ => return,
        };
        if self.busy() || self.areas.asking.is_some() {
            return;
        }
        let state = if worn { &mut self.wearing } else { &mut self.areas };
        if let (Some((polygon, of)), Some(editing)) = (&mut state.drawing, &self.editing) {
            let view = Seen::of(camera, rect, editing);
            match of {
                Some(_) => pointer.lay(polygon, &view),
                None => pointer.lay_or_take(polygon, &view),
            }
            return;
        }
        if pointer.pressed
            && let Some(at) = pointer.spot()
        {
            let under: Vec<String> = self
                .outlined()
                .into_iter()
                .filter(|d| inside(&d.points, at))
                .map(|d| d.id)
                .collect();
            let state = self.outlining();
            state.fray = None;
            state.picked = next_of(&under, state.picked.as_deref());
        }
    }

    /// The tool's outlines over the view with their names, the picked one brighter, and the
    /// outline being drawn.
    pub(super) fn draw_outlined(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        let (state, colour) = match self.brush.tool {
            Tool::Area => (&self.areas, AREA),
            Tool::Worn => (&self.wearing, WORN),
            _ => return,
        };
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let reshaping = state.drawing.as_ref().and_then(|(_, of)| of.as_deref());
        for d in self.outlined().iter().rev() {
            if reshaping == Some(d.id.as_str()) {
                continue;
            }
            let picked = state.picked.as_deref() == Some(d.id.as_str());
            let (colour, wide) = if picked { (PICKED, 3.0) } else { (colour, 2.0) };
            view.line(painter, &d.points, true, Stroke::new(wide, colour));
            // At its first corner, as the middles of those within others are near each other.
            if let Some(at) = d.points.first().and_then(|&p| view.spot(p)) {
                let font = egui::FontId::proportional(13.0);
                painter.text(at, egui::Align2::LEFT_BOTTOM, &d.name, font, colour);
            }
        }
        if let Some((polygon, of)) = &state.drawing {
            let to = pointer.filter(|_| of.is_none());
            polygon.draw(painter, &view, to, PICKED);
        }
    }
}

#[cfg(test)]
mod tests;
