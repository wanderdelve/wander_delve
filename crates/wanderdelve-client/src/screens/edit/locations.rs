//! The Locations tool on the screen: named places in a zone, drawn as outlines that never overlap,
//! each the heart of one of its zone's regions. The location picked shows its zone's regions,
//! whose points drag, whose edges take new points, and whose point picked can be taken away, in
//! every region that has it; the zone keeps its regions as they are from then on, till that's
//! turned off in the location's window and they grow again.

use egui::{Key, Modifiers};
use wanderdelve_edit::locations::Location;
use wanderdelve_edit::music::Place;
use wanderdelve_edit::regions::{Regions, nearest_edge};
use wanderdelve_render::camera::Camera;

use super::overlay::{PICKED, RED, details, take_away};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::outline_tool::{Act, Outlines, SNAP_PX};
use crate::editor::view::{View, distance};
use crate::screens::widgets;

const OUTLINE: egui::Color32 = egui::Color32::from_rgb(110, 210, 200);
const REGION: egui::Color32 = egui::Color32::from_rgb(243, 220, 160);
const ZONE: egui::Color32 = egui::Color32::from_rgba_premultiplied(120, 100, 170, 160);
/// The zone record's mark that it keeps its regions as they are.
const PROTECTED: &str = "regionsProtected";
/// How far the pointer moves before a press on a region point drags it, points.
const DRAG_PX: f32 = 3.0;

/// A region point held: its zone, where it is now, where the press was, and whether it's moved.
pub(super) struct RegionGrab {
    zone: String,
    at: [f64; 2],
    from: [f32; 2],
    moved: bool,
}

/// The Locations tool's region state: the point held, and the point picked, with its zone.
#[derive(Default)]
pub(super) struct RegionEdit {
    grab: Option<RegionGrab>,
    pub(super) point: Option<(String, [f64; 2])>,
}

fn name_of(l: &Location) -> &str {
    if l.name.is_empty() {
        "unnamed location"
    } else {
        &l.name
    }
}

impl EditScreen {
    /// The Land's locations, and the zones' outlines they snap to.
    pub(super) fn location_outlines(&self) -> Outlines {
        let Some(editing) = &self.editing else {
            return Outlines::default();
        };
        Outlines {
            own: editing
                .locations()
                .into_iter()
                .map(|l| (l.id, l.points))
                .collect(),
            others: editing.zones().into_iter().map(|z| z.points).collect(),
        }
    }

    /// The location picked, and the id of the zone it's in.
    fn location_picked(&self) -> Option<(Location, Option<String>)> {
        let editing = self.editing.as_ref()?;
        let id = self.locating.picked.as_ref()?;
        let l = editing.location(id).ok()?;
        let zone = editing.zone_of(&l.points).map(|z| z.id);
        Some((l, zone))
    }

    /// The regions of the picked location's zone.
    fn picked_regions(&self) -> Option<(String, Regions)> {
        let (_, zone) = self.location_picked()?;
        let zone = zone?;
        let regions = self.editing.as_ref()?.zone_regions(&zone).ok()?;
        Some((zone, regions))
    }

    /// The tool's row: how many there are, and closing the one being drawn.
    pub(super) fn location_tools(&mut self, ui: &mut egui::Ui) {
        let Some(editing) = &self.editing else {
            return;
        };
        let n = editing.locations().len();
        if let Some((l, _)) = self.location_picked() {
            ui.label(format!("Picked {}", name_of(&l)));
            return;
        }
        self.locating.pick(None);
        ui.label(match n {
            0 => "No locations yet".to_string(),
            n => widgets::count(n, "location"),
        });
        if self.locating.draft.is_some() {
            ui.label("Click on its first point, or press Enter, to close it");
            if ui.button("Close it").clicked()
                && let Some(act) = self.locating.close()
            {
                self.location_act(act);
            }
        }
    }

    /// The window the location picked shows in, by the view's right edge.
    pub(super) fn location_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Location {
            return;
        }
        let (Some((l, zone)), Some(view)) = (self.location_picked(), self.view_rect) else {
            return;
        };
        details(ctx, "Location", view, |ui| {
            self.location_details(ui, &l, zone.as_deref())
        });
    }

    fn location_details(&mut self, ui: &mut egui::Ui, l: &Location, zone: Option<&str>) {
        ui.strong(name_of(l));
        let named = ui
            .horizontal(|ui| {
                self.zone_field(
                    ui,
                    egui::Id::unique(("location", "name")),
                    "Name",
                    &l.name,
                    "unnamed location",
                )
            })
            .inner;
        if let Some(name) = named
            && let Some(editing) = &mut self.editing
        {
            let done = editing.change_location(&l.id, Some(&name), None).map(drop);
            self.finish_location(done);
        }
        for (label, place, unset) in [
            ("Music", Place::Location(&l.id), "its region's"),
            ("Music round it", Place::Region(&l.id), "its zone's"),
        ] {
            self.music_box(ui, label, place, l.rest.get(place.field()), unset);
        }
        use wanderdelve_edit::atmospheres::Place as Air;
        self.atmosphere_box(
            ui,
            "Atmosphere",
            Air::Location(l.id.clone()),
            l.rest.get("atmosphere"),
        );
        let round = l.rest.get("regionAtmosphere");
        self.atmosphere_box(ui, "Atmosphere round it", Air::Region(l.id.clone()), round);
        let Some(editing) = &self.editing else {
            return;
        };
        let Some(zone) = zone.and_then(|z| editing.zone(z).ok()) else {
            ui.label(egui::RichText::new("In no zone, so it has no region").color(RED));
            self.location_buttons(ui, l);
            return;
        };
        ui.label(format!(
            "In {}",
            if zone.name.is_empty() {
                "an unnamed zone"
            } else {
                &zone.name
            }
        ));
        let mut kept = zone
            .rest
            .get(PROTECTED)
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let was = kept;
        ui.checkbox(&mut kept, "Its zone keeps its regions as they are")
            .on_hover_text("Editing a region by hand keeps them; let go, they grow again from its locations");
        if kept != was
            && let Some(editing) = &mut self.editing
        {
            let done = editing.keep_regions(&zone.id, kept);
            self.finish_location(done);
        }
        let point = self.regioning.point.is_some();
        if ui
            .add_enabled(point, egui::Button::new("Take away region point"))
            .clicked()
        {
            self.remove_region_point();
        }
        self.location_buttons(ui, l);
    }

    fn location_buttons(&mut self, ui: &mut egui::Ui, l: &Location) {
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.locating.point.is_some(),
                    egui::Button::new("Take away point"),
                )
                .clicked()
            {
                self.remove_location_point();
            }
            if ui.button("Remove location").clicked()
                && let Some(editing) = &mut self.editing
            {
                let done = editing.remove_locations(std::slice::from_ref(&l.id));
                if done.is_ok() {
                    self.locating.pick(None);
                }
                self.finish_location(done);
            }
        });
    }

    /// Ends a change made, or says why it wasn't.
    fn finish_location(&mut self, done: Result<(), String>) {
        self.keep(done.map_err(|e| format!("That wasn't kept: {e}.")));
    }

    fn remove_location_point(&mut self) {
        let outlines = self.location_outlines();
        match self.locating.remove_point(&outlines) {
            Some(act) => self.location_act(act),
            None => self.problem = Some("a location keeps three points at least".into()),
        }
    }

    fn remove_region_point(&mut self) {
        let (Some((zone, at)), Some(editing)) = (self.regioning.point.take(), &mut self.editing) else {
            return;
        };
        let done = editing.remove_region_point(&zone, at).map(drop);
        self.finish_location(done);
    }

    /// Does what the outline tool asks.
    fn location_act(&mut self, act: Act) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = match act {
            Act::Add(points) => editing.add_location("", &points).map(|l| {
                self.locating.picked = Some(l.id);
            }),
            Act::Reshape(id, points) => editing.change_location(&id, None, Some(&points)).map(drop),
            Act::Stretch(..) => Ok(()),
        };
        self.finish_location(done);
    }

    /// The tool's keys: Enter closes the outline drawn, and Delete, Backspace or X takes the
    /// region point picked away, or else the location's point picked.
    pub(super) fn location_keys(&mut self, ui: &egui::Ui) {
        let (enter, gone) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), take_away(i)));
        if enter && let Some(act) = self.locating.close() {
            self.location_act(act);
        }
        if gone {
            if self.regioning.point.is_some() {
                self.remove_region_point();
            } else if self.locating.point.is_some() {
                self.remove_location_point();
            }
        }
    }

    /// Escape lets the region point picked go; false when none was.
    pub(super) fn region_escape(&mut self) -> bool {
        self.regioning.point.take().is_some()
    }

    /// The point of the picked location's zone's regions at `px` on the screen, where a press takes
    /// it rather than the location's own outline.
    pub(super) fn region_point_at(&self, px: [f32; 2], view: &Seen) -> Option<[f64; 2]> {
        let outlines = self.location_outlines();
        if self.locating.draft.is_some() || self.locating.on_picked(&outlines, px, view) {
            return None;
        }
        let (_, regions) = self.picked_regions()?;
        let near = regions.values().flatten().filter_map(|&p| {
            let shown = view.screen(p, view.ground(p))?;
            Some((p, distance(shown, px)))
        });
        near.filter(|&(_, d)| d <= SNAP_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| p)
    }

    /// The tool's presses and drags over the view: on the location picked's own points and
    /// edges first, then on its zone's regions', then as the outline tool takes them.
    pub(super) fn location_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
    ) {
        if self.brush.tool != Tool::Location || self.busy() {
            return;
        }
        let (Some(at), Some(editing)) = (pointer.at, self.editing.as_ref()) else {
            return;
        };
        let outlines = self.location_outlines();
        let hit = pointer.spot();
        let px = [at.x, at.y];
        let regions = self.picked_regions();
        let view = Seen::of(camera, rect, editing);
        if pointer.pressed {
            if self.locating.draft.is_none()
                && !self.locating.on_picked(&outlines, px, &view)
                && let Some((zone, regions)) = &regions
            {
                if let Some(p) = self.region_point_at(px, &view) {
                    self.regioning.point = Some((zone.clone(), p));
                    self.regioning.grab = Some(RegionGrab {
                        zone: zone.clone(),
                        at: p,
                        from: px,
                        moved: false,
                    });
                    return;
                }
                if let Some(hit) = hit {
                    let reach = view.feet_per_point(hit, view.ground(hit)) * f64::from(SNAP_PX);
                    if let Some((a, b, on)) = nearest_edge(regions, hit, reach) {
                        let zone = zone.clone();
                        let editing = self.editing.as_mut().expect("open");
                        let done = editing.add_region_point(&zone, a, b, on).map(drop);
                        self.regioning.point = done.is_ok().then_some((zone, on));
                        self.finish_location(done);
                        return;
                    }
                }
            }
            self.regioning.point = None;
            if let Some(act) = self.locating.press(&outlines, px, hit, &view) {
                self.location_act(act);
            }
            return;
        }
        if pointer.down
            && let Some(grab) = self.regioning.grab.as_mut()
        {
            if !grab.moved && distance(grab.from, px) < DRAG_PX {
                return;
            }
            grab.moved = true;
            let (Some(to), Some(editing)) = (hit, self.editing.as_mut()) else {
                return;
            };
            match editing.move_region_point(&grab.zone, grab.at, to) {
                Ok(_) => {
                    grab.at = to;
                    self.regioning.point = Some((grab.zone.clone(), to));
                    self.problem = None;
                }
                Err(e) => self.problem = Some(format!("That point can't go there: {e}.")),
            }
            return;
        }
        if pointer.down && self.locating.holding() {
            self.locating.drag(&outlines, px, hit);
            return;
        }
        if pointer.released {
            if let Some(grab) = self.regioning.grab.take() {
                if grab.moved
                    && let Some(editing) = &mut self.editing
                {
                    editing.end_stroke();
                }
                return;
            }
            if let Some(act) = self.locating.release() {
                self.location_act(act);
            }
        }
    }

    /// The locations over the view while the tool's chosen, zones faint under them, and the
    /// picked one's regions.
    pub(super) fn draw_locations(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        if self.brush.tool != Tool::Location {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        for z in editing.zones() {
            view.line(painter, &z.points, true, egui::Stroke::new(1.5, ZONE));
        }
        if let Some((_, regions)) = self.picked_regions() {
            for points in regions.values() {
                view.line(painter, points, true, egui::Stroke::new(1.5, REGION));
            }
            let picked = self.regioning.point.as_ref().map(|(_, p)| *p);
            for &p in regions.values().flatten() {
                if let Some(at) = view.spot(p) {
                    let fill = if picked == Some(p) {
                        egui::Color32::WHITE
                    } else {
                        REGION
                    };
                    painter.rect_filled(egui::Rect::from_center_size(at, egui::vec2(6.0, 6.0)), 0.0, fill);
                }
            }
        }
        let picked = self.locating.picked.as_deref();
        for l in editing.locations() {
            let mine = Some(l.id.as_str()) == picked;
            let points = match (&self.locating.moving, mine) {
                (Some(moving), true) => moving.clone(),
                _ => l.points.clone(),
            };
            let colour = if mine { PICKED } else { OUTLINE };
            view.line(
                painter,
                &points,
                true,
                egui::Stroke::new(if mine { 3.0 } else { 2.0 }, colour),
            );
            let n = points.len().max(1) as f64;
            let middle = [
                points.iter().map(|p| p[0]).sum::<f64>() / n,
                points.iter().map(|p| p[1]).sum::<f64>() / n,
            ];
            if let Some(at) = view.spot(middle) {
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    name_of(&l),
                    egui::FontId::proportional(13.0),
                    colour,
                );
            }
            if mine {
                view.corners(painter, &points, self.locating.point, PICKED);
            }
        }
        if let Some(draft) = &self.locating.draft {
            view.draft(painter, draft, pointer, PICKED);
        }
        if self.locating.draft.is_some() || picked.is_none() {
            view.snap_ring(painter, &self.location_outlines(), pointer, PICKED);
        }
    }
}
