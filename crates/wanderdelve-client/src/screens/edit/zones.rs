//! The Zones tool on the screen: every zone's outline and label over the view, what's left
//! outside every zone in red, the outline being drawn, and the zone picked with its points, the
//! stretches of its edge along neighbours and those labelled with what's beyond. Its panel names
//! the zone picked, sets its levels and group size, shows how it compares with the guidance for
//! its size, and labels stretches of its edge.

use egui::{Key, Modifiers};
use wanderdelve_edit::music::Place;
use wanderdelve_edit::outlines::{area_of, inside, stretch_of};
use wanderdelve_edit::zones::{Beyond, Zone, ZoneChange, ZoneDone, size_text};
use wanderdelve_render::camera::Camera;

use super::overlay::{PICKED, RED, details, take_away};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::outline_tool::{Act, Outlines};
use crate::screens::widgets;

const SQFT_PER_ACRE: f64 = 43_560.0;
const BORDER: egui::Color32 = egui::Color32::from_rgb(170, 140, 240);
const NEIGHBOUR: egui::Color32 = egui::Color32::from_rgb(91, 143, 217);
const BEYOND: egui::Color32 = egui::Color32::from_rgb(217, 130, 43);

/// A zone's name as it shows.
fn name_of(z: &Zone) -> &str {
    if z.name.is_empty() {
        "unnamed zone"
    } else {
        &z.name
    }
}

/// A zone's levels as they show.
fn levels_text(levels: Option<[u32; 2]>) -> String {
    match levels {
        Some([a, b]) if a == b => format!("level {a}"),
        Some([a, b]) => format!("levels {a}-{b}"),
        None => "its hubs' levels".into(),
    }
}

/// A level or a number, or the lowest and the highest, as they're typed: "5" or "3-7".
pub(super) fn span<T: std::fmt::Display + PartialEq>([a, b]: [T; 2]) -> String {
    if a == b { a.to_string() } else { format!("{a}-{b}") }
}

/// Levels as typed: "3-7", "5", or nothing for its hubs'.
pub(crate) fn parse_levels(text: &str) -> Result<Option<[u32; 2]>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let bad = || "levels are a number or two, such as 3-7, or nothing for its hubs'".to_string();
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    let (a, b): (u32, u32) = (
        a.trim().parse().map_err(|_| bad())?,
        b.trim().parse().map_err(|_| bad())?,
    );
    if a == 0 || b < a {
        return Err(bad());
    }
    Ok(Some([a, b]))
}

/// The middle of an outline, as its label's placed.
fn middle(points: &[[f64; 2]]) -> [f64; 2] {
    let n = points.len().max(1) as f64;
    [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    ]
}

/// The zone `chosen`, or where it's gone or none is, the one under `at`, or else the first.
pub(super) fn zone_or_here(zones: &[Zone], chosen: Option<&str>, at: Option<[f64; 2]>) -> Option<String> {
    let there = chosen.and_then(|id| zones.iter().find(|z| z.id == id));
    let here = || zones.iter().find(|z| at.is_some_and(|at| inside(&z.points, at)));
    let zone = there.or_else(here).or(zones.first());
    zone.map(|z| z.id.clone())
}

/// The box that chooses one of `zones`.
pub(super) fn zone_box(ui: &mut egui::Ui, zones: &[Zone], chosen: &mut Option<String>) {
    let now = zones.iter().find(|z| Some(&z.id) == chosen.as_ref());
    egui::ComboBox::from_label("Zone")
        .selected_text(now.map_or("", |z| name_or_id(z)))
        .show_ui(ui, |ui| {
            for z in zones {
                ui.selectable_value(chosen, Some(z.id.clone()), name_or_id(z));
            }
        });
}

/// A zone chooser that can also choose all of them, which `chosen` has as nothing.
pub(super) fn any_zone_box<'a>(
    ui: &mut egui::Ui,
    zones: impl Iterator<Item = (&'a str, &'a str)> + Clone,
    chosen: &mut String,
) {
    let all = std::iter::once(("", "All zones")).chain(zones);
    let now = all.clone().find(|(id, _)| id == chosen);
    egui::ComboBox::from_label("Zone")
        .selected_text(now.map_or("All zones", |(_, name)| name))
        .show_ui(ui, |ui| {
            for (id, name) in all {
                ui.selectable_value(chosen, id.to_string(), name);
            }
        });
}

pub(super) fn name_or_id(z: &Zone) -> &str {
    if z.name.is_empty() { &z.id } else { &z.name }
}

impl EditScreen {
    /// The Land's zones and locations' outlines, as the tool snaps among them.
    pub(super) fn outlines(&self) -> Outlines {
        let Some(editing) = &self.editing else {
            return Outlines::default();
        };
        Outlines {
            own: editing.zones().into_iter().map(|z| (z.id, z.points)).collect(),
            others: editing
                .locations()
                .into_iter()
                .map(|l| l.points)
                .filter(|p| p.len() >= 3)
                .collect(),
        }
    }

    /// A one-line field named `label` showing `now`, with its text kept while it's typed in, and
    /// what's typed once it's left changed.
    pub(super) fn zone_field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        label: &str,
        now: &str,
        hint: &str,
    ) -> Option<String> {
        self.zone_text.field(ui, id, label, now, hint, (160.0, 1))
    }

    /// The tool's settings: the zone picked's name, levels, group size, guidance and stretches,
    /// or how to start.
    pub(super) fn zone_tools(&mut self, ui: &mut egui::Ui) {
        let Some(editing) = &self.editing else {
            return;
        };
        let zones = editing.zones();
        let strays = editing.strays().len();
        let picked = self
            .zoning
            .picked
            .as_ref()
            .and_then(|id| zones.iter().find(|z| &z.id == id))
            .cloned();
        if strays > 0 {
            let s = if strays == 1 { "thing is" } else { "things are" };
            ui.label(egui::RichText::new(format!("{strays} {s} outside every zone, marked red")).color(RED));
        }
        let Some(zone) = picked else {
            self.zoning.pick(None);
            ui.label(match zones.len() {
                0 => "No zones yet".to_string(),
                n => widgets::count(n, "zone"),
            });
            if self.zoning.draft.is_some() {
                ui.label("Click on its first point, or press Enter, to close it");
                if ui.button("Close it").clicked()
                    && let Some(act) = self.zoning.close()
                {
                    self.zone_act(act);
                }
            }
            return;
        };
        ui.label(format!("Picked {}", name_of(&zone)));
    }

    /// The window the zone picked shows in, by the view's right edge.
    pub(super) fn zone_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Zone {
            return;
        }
        let (Some(editing), Some(view)) = (&self.editing, self.view_rect) else {
            return;
        };
        let zones = editing.zones();
        let Some(zone) = self
            .zoning
            .picked
            .as_ref()
            .and_then(|id| zones.iter().find(|z| &z.id == id))
            .cloned()
        else {
            return;
        };
        details(ctx, "Zone", view, |ui| self.zone_details(ui, &zone, &zones));
    }

    /// The zone picked's name, levels, group size, guidance and stretches.
    fn zone_details(&mut self, ui: &mut egui::Ui, zone: &Zone, zones: &[Zone]) {
        ui.strong(name_of(zone));
        let id = zone.id.clone();
        let change = |c: ZoneChange| Some(c);
        let mut wanted: Option<ZoneChange> = None;
        egui::Grid::new("zone fields").num_columns(2).show(ui, |ui| {
            if let Some(name) = self.zone_field(
                ui,
                egui::Id::unique(("zone", "name")),
                "Name",
                &zone.name,
                "unnamed zone",
            ) {
                wanted = change(ZoneChange {
                    name: Some(name.trim().to_string()),
                    ..ZoneChange::default()
                });
            }
            ui.end_row();
            let now = zone.levels.map(span).unwrap_or_default();
            if let Some(typed) = self.zone_field(
                ui,
                egui::Id::unique(("zone", "levels")),
                "Levels",
                &now,
                "its hubs'",
            ) {
                match parse_levels(&typed) {
                    Ok(levels) => {
                        wanted = change(ZoneChange {
                            levels: Some(levels),
                            ..ZoneChange::default()
                        });
                    }
                    Err(e) => self.problem = Some(e),
                }
            }
            ui.end_row();
            let now = zone.group_size.map(|g| g.to_string()).unwrap_or_default();
            if let Some(typed) =
                self.zone_field(ui, egui::Id::unique(("zone", "group")), "Group size", &now, "1")
            {
                match typed.trim() {
                    "" | "1" => {
                        wanted = change(ZoneChange {
                            group_size: Some(None),
                            ..ZoneChange::default()
                        });
                    }
                    t => match t.parse::<u32>() {
                        Ok(n) if n > 1 => {
                            wanted = change(ZoneChange {
                                group_size: Some(Some(n)),
                                ..ZoneChange::default()
                            });
                        }
                        _ => self.problem = Some("a group size is a whole number of players".into()),
                    },
                }
            }
            ui.end_row();
        });
        if let Some(c) = wanted {
            self.change_zone(&id, &c);
        }
        let place = Place::Zone(&id);
        self.music_box(ui, "Music", place, zone.rest.get(place.field()), "the World's");
        let air = wanderdelve_edit::atmospheres::Place::Zone(id.clone());
        self.atmosphere_box(ui, "Atmosphere", air, zone.rest.get("atmosphere"));
        let Some(editing) = &self.editing else {
            return;
        };
        if let Ok(g) = editing.zone_guidance(&id) {
            ui.separator();
            ui.strong(g.text.clone());
            egui::Grid::new("zone guidance").num_columns(3).show(ui, |ui| {
                for m in &g.numbers {
                    ui.label(m.label);
                    let value = m.value.map_or("-".to_string(), |v| format!("{v} {}", m.unit));
                    let value = egui::RichText::new(value.trim_end());
                    ui.label(if m.outside { value.color(RED) } else { value });
                    ui.label(crate::theme::muted(
                        m.range.map_or(String::new(), |[a, b]| format!("{a}-{b}")),
                    ));
                    ui.end_row();
                }
            });
        }
        ui.separator();
        let neighbours = editing.zone_neighbours(&id).unwrap_or_default();
        for n in &neighbours {
            if let Some(other) = zones.iter().find(|z| z.id == n.zone) {
                ui.label(format!("along {}, {}", name_of(other), levels_text(other.levels)));
            }
        }
        let mut beyond = zone.beyond.clone();
        let mut changed = false;
        let mut gone = None;
        for (k, b) in zone.beyond.iter().enumerate() {
            ui.horizontal(|ui| {
                if let Some(t) = self.zone_field(
                    ui,
                    egui::Id::unique(("beyond", k, "label")),
                    "Beyond",
                    &b.label,
                    "what's beyond",
                ) {
                    beyond[k].label = t.trim().to_string();
                    changed = true;
                }
                let level = b.level.map(|l| l.to_string()).unwrap_or_default();
                if let Some(t) = self.zone_field(
                    ui,
                    egui::Id::unique(("beyond", k, "level")),
                    "from level",
                    &level,
                    "",
                ) {
                    beyond[k].level = t.trim().parse().ok().filter(|&l| l >= 1);
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                if let Some(t) =
                    self.zone_field(ui, egui::Id::unique(("beyond", k, "note")), "Note", &b.note, "")
                {
                    beyond[k].note = t.trim().to_string();
                    changed = true;
                }
                if ui
                    .small_button("Other way")
                    .on_hover_text("Take the stretch the other way round the zone")
                    .clicked()
                {
                    let (from, to) = (b.to, b.from);
                    beyond[k].from = from;
                    beyond[k].to = to;
                    changed = true;
                }
                if ui.small_button("Take away").clicked() {
                    gone = Some(k);
                }
            });
        }
        if let Some(k) = gone {
            beyond.remove(k);
            changed = true;
        }
        if changed {
            self.change_zone(
                &id,
                &ZoneChange {
                    beyond: Some(beyond),
                    ..ZoneChange::default()
                },
            );
        }
        let stretching = self.zoning.stretching.is_some();
        let text = if stretching {
            "Click two spots on its edge…"
        } else {
            "Label a stretch"
        };
        if ui
            .add_enabled(!stretching, egui::Button::new(text))
            .on_hover_text("Label a stretch of its edge with what lies beyond it")
            .clicked()
        {
            self.zoning.start_stretch();
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.zoning.point.is_some(), egui::Button::new("Take away point"))
                .clicked()
            {
                self.remove_zone_point();
            }
            if ui.button("Remove zone").clicked() {
                self.remove_zone(&id);
            }
        });
    }

    /// Changes zone `id`, as one change to undo, saying what it left outside.
    fn change_zone(&mut self, id: &str, change: &ZoneChange) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.change_zone(id, change);
        self.zone_done(done, "That change wasn't kept");
    }

    /// Ends a zone added or changed: says if it was cut or left things outside, or why not.
    fn zone_done(&mut self, done: Result<ZoneDone, String>, refused: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match done {
            Ok(done) => {
                editing.end_stroke();
                let mut said = Vec::new();
                if done.cut {
                    said.push("The zones next to it cut it in two, so it kept the larger part.".to_string());
                }
                match done.left_out.len() {
                    0 => {}
                    1 => said.push("1 thing's left outside every zone, marked red.".into()),
                    n => said.push(format!("{n} things are left outside every zone, marked red.")),
                }
                self.zoning.picked = Some(done.zone.id);
                self.problem = (!said.is_empty()).then(|| said.join(" "));
            }
            Err(e) => self.problem = Some(format!("{refused}: {e}.")),
        }
    }

    fn remove_zone(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match editing.remove_zones(&[id.to_string()]) {
            Ok(left) => {
                editing.end_stroke();
                self.zoning.pick(None);
                self.problem = match left.len() {
                    0 => None,
                    n => Some(format!("{n} left outside every zone, marked red.")),
                };
            }
            Err(e) => self.problem = Some(e),
        }
    }

    fn remove_zone_point(&mut self) {
        let outlines = self.outlines();
        match self.zoning.remove_point(&outlines) {
            Some(act) => self.zone_act(act),
            None => self.problem = Some("a zone keeps three points at least".into()),
        }
    }

    /// Does what the tool asks.
    fn zone_act(&mut self, act: Act) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match act {
            Act::Add(points) => {
                let done = editing.add_zone("", &points);
                self.zone_done(done, "That zone wasn't kept");
            }
            Act::Reshape(id, points) => {
                let change = ZoneChange {
                    points: Some(points),
                    ..ZoneChange::default()
                };
                self.change_zone(&id, &change);
            }
            Act::Stretch(id, from, to) => {
                let Ok(zone) = editing.zone(&id) else {
                    return;
                };
                let mut beyond = zone.beyond;
                beyond.push(Beyond {
                    from,
                    to,
                    label: String::new(),
                    level: None,
                    note: String::new(),
                });
                let change = ZoneChange {
                    beyond: Some(beyond),
                    ..ZoneChange::default()
                };
                self.change_zone(&id, &change);
            }
        }
    }

    /// The tool's keys: Enter closes the outline drawn, and Delete, Backspace or X takes the
    /// point picked away.
    pub(super) fn zone_keys(&mut self, ui: &egui::Ui) {
        let (enter, gone) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), take_away(i)));
        if enter && let Some(act) = self.zoning.close() {
            self.zone_act(act);
        }
        if gone && self.zoning.point.is_some() {
            self.remove_zone_point();
        }
    }

    /// The tool's presses and drags over the view.
    pub(super) fn zone_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        if self.brush.tool != Tool::Zone || self.busy() {
            return;
        }
        let (Some(at), Some(editing)) = (pointer.at, self.editing.as_ref()) else {
            return;
        };
        let outlines = self.outlines();
        let hit = pointer.spot();
        let px = [at.x, at.y];
        let view = Seen::of(camera, rect, editing);
        let act = if pointer.pressed {
            self.zoning.press(&outlines, px, hit, &view)
        } else if pointer.down && self.zoning.holding() {
            self.zoning.drag(&outlines, px, hit);
            None
        } else if pointer.released {
            self.zoning.release()
        } else {
            None
        };
        if let Some(act) = act {
            self.zone_act(act);
        }
    }

    /// The zones over the view while the tool's chosen.
    pub(super) fn draw_zones(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        if self.brush.tool != Tool::Zone {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let zones = editing.zones();
        let picked = self.zoning.picked.as_deref();
        for z in &zones {
            if Some(z.id.as_str()) == picked {
                continue;
            }
            view.line(painter, &z.points, true, egui::Stroke::new(2.0, BORDER));
        }
        for z in &zones {
            let Some(at) = view.spot(middle(&z.points)) else {
                continue;
            };
            let size = size_text(area_of(&z.points) / SQFT_PER_ACRE);
            let colour = if Some(z.id.as_str()) == picked {
                PICKED
            } else {
                egui::Color32::WHITE
            };
            painter.text(
                at,
                egui::Align2::CENTER_BOTTOM,
                name_of(z),
                egui::FontId::proportional(14.0),
                colour,
            );
            painter.text(
                at,
                egui::Align2::CENTER_TOP,
                format!("{}, {size}", levels_text(z.levels)),
                egui::FontId::proportional(12.0),
                colour,
            );
        }
        if let Some(z) = picked.and_then(|id| zones.iter().find(|z| z.id == id)) {
            let points = self.zoning.moving.as_ref().unwrap_or(&z.points);
            let clash =
                self.zoning.moving.is_some() && editing.zone_overlapping(points, Some(&z.id)).is_some();
            let colour = if clash { RED } else { PICKED };
            view.line(painter, points, true, egui::Stroke::new(3.0, colour));
            for n in editing.zone_neighbours(&z.id).unwrap_or_default() {
                let chain = if n.whole {
                    let mut ring = z.points.clone();
                    ring.push(z.points[0]);
                    ring
                } else {
                    stretch_of(&z.points, n.from, n.to)
                };
                view.line(painter, &chain, false, egui::Stroke::new(5.0, NEIGHBOUR));
            }
            for b in &z.beyond {
                let chain = stretch_of(&z.points, b.from, b.to);
                view.line(painter, &chain, false, egui::Stroke::new(5.0, BEYOND));
                if let Some(at) = view.spot(chain[chain.len() / 2]) {
                    let text = match b.label.as_str() {
                        "" => "unlabelled",
                        l => l,
                    };
                    painter.text(
                        at,
                        egui::Align2::CENTER_BOTTOM,
                        text,
                        egui::FontId::proportional(12.0),
                        BEYOND,
                    );
                }
            }
            if let Some(Some(first)) = self.zoning.stretching
                && let Some(at) = view.spot(first)
            {
                painter.circle_stroke(at, 6.0, egui::Stroke::new(2.0, BEYOND));
            }
            view.corners(painter, points, self.zoning.point, colour);
        }
        if let Some(draft) = &self.zoning.draft {
            view.draft(painter, draft, pointer, PICKED);
        }
        if self.zoning.draft.is_some() || picked.is_none() {
            view.snap_ring(painter, &self.outlines(), pointer, PICKED);
        }
        for s in editing.strays() {
            if let Some(at) = view.spot(s.at) {
                painter.circle_filled(at, 6.0, RED);
            }
        }
    }
}
