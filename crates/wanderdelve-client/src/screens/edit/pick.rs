//! The editor's Pick tool on the screen: objects, structures and slabs picked by a click on them or a box
//! round them, dragged over the ground together, turned, raised, lowered and taken away by keys,
//! each one change to undo, and rings under those picked. A structure can't be moved to overlap
//! another, and then nothing picked moves.

use egui::{Event, Key, Modifiers};
use glam::Vec3;
use wanderdelve_edit::building::StructurePlacement;
use wanderdelve_edit::slab_shapes::turn_point;
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::handles::{Change, FREE_DEG};
use crate::editor::markers::{Act, Marker, Markers};
use crate::editor::pick::{FARTHEST_FT, placed_hit};
use crate::editor::picked::{self, Picked, structure_turn};
use crate::editor::polygon::Polygon;
use crate::editor::selection::holds;
use crate::editor::slab_tool;
use crate::editor::view::{Shown, View};

/// How far C and V turn what's picked, degrees, unless it turns freely.
pub(super) const TURN_KEY_DEG: f64 = 22.5;
/// How far the up and down arrows raise and lower it, ft.
const RAISE_FT: f64 = 0.5;
/// How far a drag goes before it moves anything, ft.
const DRAG_FT: f64 = 0.25;
/// What the ghost of what was copied is known as.
const COPIED: &str = "~copied";
/// How far off a box picks objects, ft.
const BOX_FT: f64 = 4000.0;

/// What's picked being dragged: over the level at height `y`, from where it started, and how far
/// it's moved so far, in quarter feet.
pub(super) struct Moving {
    y: f64,
    from: [f64; 2],
    moved: [f64; 2],
}

/// The pointer's input over the view this frame.
pub(super) struct Pointer {
    /// Where it is on the screen, and the ground under it.
    pub at: Option<egui::Pos2>,
    pub ground: Option<Vec3>,
    /// Whether it's over the view, with nothing on top.
    pub hovered: bool,
    /// The button's pressed over the view.
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    /// Shift is held, to add to what's picked.
    pub add: bool,
    /// A right click over the view, to take the last thing back.
    pub back: bool,
}

impl Pointer {
    /// The ground under it, x and z in feet.
    pub fn spot(&self) -> Option<[f64; 2]> {
        self.ground.map(|g| [f64::from(g.x), f64::from(g.z)])
    }

    /// Lays and drags `polygon`'s points.
    pub fn lay(&self, polygon: &mut Polygon, view: &Seen) {
        match self.at {
            Some(at) if self.pressed => polygon.press(view, [at.x, at.y], self.spot()),
            _ if self.released => polygon.release(),
            _ if self.down => polygon.drag_to(self.spot()),
            _ => {}
        }
    }

    /// The same, a right click taking back the last point.
    pub fn lay_or_take(&self, polygon: &mut Polygon, view: &Seen) {
        self.lay(polygon, view);
        if self.back && !(self.pressed || self.down || self.released) {
            polygon.take_last();
        }
    }

    /// Picks, drags or adds one of `all` with tool `markers`, and gives what that does. One picked
    /// that isn't among them, as after an undo, is let go.
    pub fn mark(&self, markers: &mut Markers, all: &[Marker], view: &Seen) -> Option<Act> {
        let gone = |id: &String| !all.iter().any(|m| &m.id == id);
        if markers.picked.as_ref().is_some_and(gone) {
            markers.picked = None;
        }
        let at = self.at.map(|p| [p.x, p.y])?;
        if self.pressed {
            markers.press(all, at, self.spot(), view)
        } else if self.down && markers.holding() {
            markers.drag(all, at, self.spot())
        } else if self.released {
            markers.release()
        } else {
            None
        }
    }
}

/// `v` in quarter feet.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

/// The way from the camera through `p` on the screen, shown in `rect`.
fn ray(camera: &Camera, rect: egui::Rect, p: egui::Pos2) -> Vec3 {
    Shown { camera, rect }.ray(p)
}

/// Where the way through `p` meets the level at height `y`, x and z in feet.
pub(super) fn on_level(camera: &Camera, rect: egui::Rect, p: egui::Pos2, y: f64) -> Option<[f64; 2]> {
    Shown { camera, rect }.on_level([p.x, p.y], y)
}

impl EditScreen {
    /// Where what's picked stands: an object's foot, a structure's anchor, or the middle of a
    /// slab's top, x, y and z in feet.
    fn foot(&self, picked: &Picked) -> Option<[f64; 3]> {
        let p = match picked {
            Picked::Object(p) => p,
            Picked::Structure(s) => return Some(s.at),
            Picked::Slab(s) => return Some(slab_middle(s)),
        };
        let y = match p.y() {
            Some(y) => y,
            None => self.editing.as_ref()?.terrain().height_at(p.x(), p.z())? + p.lift,
        };
        Some([p.x(), y, p.z()])
    }

    /// The object, structure or slab under `p` on the screen, the nearest, nearer than the ground
    /// there.
    pub(super) fn thing_under(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        p: egui::Pos2,
        ground: Option<Vec3>,
    ) -> Option<Picked> {
        let way = ray(camera, rect, p);
        let within = f64::from(ground.map_or(FARTHEST_FT, |g| g.distance(camera.at) + 1.0));
        let from = [camera.at.x, camera.at.y, camera.at.z].map(f64::from);
        let along = [way.x, way.y, way.z].map(f64::from);
        let editing = self.editing.as_mut()?;
        let slabs = editing.slabs();
        let slab = slab_tool::top_hit(&slabs, from, along).filter(|(t, _, _)| *t < within);
        let within = slab.map_or(within, |(t, _, _)| t);
        let object = editing.object_hit(from, along, within);
        let within = object.as_ref().map_or(within, |(_, d)| *d);
        match structure_hit(editing, from, along, within) {
            Some(s) => Some(Picked::Structure(s)),
            None => object
                .map(|(p, _)| Picked::Object(p))
                .or_else(|| slab.map(|(_, _, i)| Picked::Slab(slabs[i].clone()))),
        }
    }

    /// The Pick tool's clicks, drags and boxes over the view.
    pub(super) fn pick_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        if self.brush.tool != Tool::Pick {
            self.pasting = None;
        }
        if self.brush.tool != Tool::Pick || self.busy() {
            return;
        }
        if self.pasting.is_some() {
            self.paste_input(pointer);
            return;
        }
        let Some(at) = pointer.at else {
            return;
        };
        if pointer.pressed && self.press_handle(camera, rect, at) {
            return;
        }
        if self.handles.holding() {
            if pointer.down {
                self.drag_handle(camera, rect, at);
            }
            if pointer.released
                && self.handles.release()
                && let Some(editing) = &mut self.editing
            {
                editing.end_stroke();
            }
            return;
        }
        if pointer.pressed {
            let hit = self.thing_under(camera, rect, at, pointer.ground);
            let start = hit.as_ref().and_then(|p| self.foot(p));
            let drags = self.pick.press([at.x, at.y], hit, pointer.add);
            self.moving = None;
            if let (true, Some([_, y, _])) = (drags, start)
                && let Some(from) = on_level(camera, rect, at, y)
            {
                self.moving = Some(Moving {
                    y,
                    from,
                    moved: [0.0, 0.0],
                });
            }
        } else if pointer.down {
            self.pick.drag_to([at.x, at.y]);
            self.drag_picked(camera, rect, at);
        }
        if pointer.released {
            if self.moving.take().is_some_and(|m| m.moved != [0.0, 0.0])
                && let Some(editing) = &mut self.editing
            {
                editing.end_stroke();
            }
            let Some(editing) = &self.editing else {
                return;
            };
            let middle = on_level(camera, rect, rect.center(), f64::from(camera.at.y) - 1.0)
                .or_else(|| pointer.spot())
                .unwrap_or([f64::from(camera.at.x), f64::from(camera.at.z)]);
            let view = Seen::of(camera, rect, editing);
            let terrain = editing.terrain();
            self.pick.release(|corners| {
                let objects = editing.objects_near(middle, BOX_FT).into_iter().filter(|p| {
                    let y = p
                        .y()
                        .or_else(|| terrain.height_at(p.x(), p.z()).map(|g| g + p.lift));
                    let shown = y.and_then(|y| view.screen([p.x(), p.z()], y));
                    shown.is_some_and(|s| holds(corners, s))
                });
                let structures = editing.structures_near(middle, BOX_FT).into_iter().filter(|s| {
                    let shown = view.screen([s.at[0], s.at[2]], s.at[1]);
                    shown.is_some_and(|s| holds(corners, s))
                });
                let slabs = editing.slabs().into_iter().filter(|s| {
                    let [x, y, z] = slab_middle(s);
                    view.screen([x, z], y).is_some_and(|s| holds(corners, s))
                });
                picked::of(objects.collect(), structures.collect(), slabs.collect())
            });
        }
    }

    /// While pasting, shows what was copied over the ground under the pointer, its anchor on the
    /// 4 ft grid, and a click stamps it, as one change to undo.
    fn paste_input(&mut self, pointer: &Pointer) {
        let (Some(turn), Some(copied)) = (self.pasting, self.copied.clone()) else {
            return;
        };
        let hit = pointer
            .ground
            .filter(|_| pointer.hovered)
            .map(|g| [f64::from(g.x), f64::from(g.z)]);
        if self.ghost_template(Some((COPIED, &copied)), hit, turn) && pointer.pressed {
            self.stamp_ghost(&copied);
        }
    }

    /// Copies what's picked, or starts pasting what was copied, as the keys ask.
    fn copy_and_paste(&mut self, ui: &egui::Ui) {
        let (copy, paste) = ui.input_mut(|i| {
            let copy = i.events.iter().any(|e| matches!(e, Event::Copy));
            let paste = i.events.iter().any(|e| matches!(e, Event::Paste(_)));
            (
                copy | i.consume_key(Modifiers::COMMAND, Key::C),
                paste | i.consume_key(Modifiers::COMMAND, Key::V),
            )
        });
        if copy
            && !self.pick.is_empty()
            && let Some(editing) = &mut self.editing
        {
            let objects = picked::objects(&self.pick.picked);
            let structures = picked::structure_ids(&self.pick.picked);
            let slabs = picked::slab_ids(&self.pick.picked);
            match editing.capture_template("copied", &objects, &structures, &slabs, false) {
                Ok(t) => {
                    self.copied = Some(t);
                    self.template_ghost = None;
                }
                Err(e) => self.problem = Some(e),
            }
        }
        if paste && self.copied.is_some() {
            self.pasting = Some(0.0);
            self.pick.clear();
        }
    }

    /// The middle of what's picked, where its handles are: x, y and z in feet.
    pub(super) fn picked_middle(&self) -> Option<[f64; 3]> {
        let feet: Vec<[f64; 3]> = self.pick.picked.iter().filter_map(|p| self.foot(p)).collect();
        if feet.is_empty() {
            return None;
        }
        let n = feet.len() as f64;
        let sum = feet
            .iter()
            .fold([0.0; 3], |s, f| [s[0] + f[0], s[1] + f[1], s[2] + f[2]]);
        Some(sum.map(|v| v / n))
    }

    /// A press at `at` on a handle takes it. Gives whether it did.
    fn press_handle(&mut self, camera: &Camera, rect: egui::Rect, at: egui::Pos2) -> bool {
        let (Some(middle), Some(editing)) = (self.picked_middle(), &self.editing) else {
            return false;
        };
        let view = Seen::of(camera, rect, editing);
        self.handles.press(&view, middle, [at.x, at.y])
    }

    /// Moves what's picked by `by`, [dx, dz], and `dy` up, turning it `turn` degrees about its
    /// middle, as an object turns: its structures first, so where one would overlap another
    /// nothing moves.
    fn move_picked(&mut self, by: [f64; 2], dy: f64, turn: f64) -> Result<(), String> {
        let about = self.picked_middle().map(|[x, _, z]| [x, z]);
        let Some(editing) = &mut self.editing else {
            return Ok(());
        };
        let ids = picked::structure_ids(&self.pick.picked);
        let structures = match ids.is_empty() {
            true => Vec::new(),
            false => editing.move_structures(&ids, &[by[0], dy, by[1]], structure_turn(turn), about)?,
        };
        let slabs = picked::slabs(&self.pick.picked);
        let slabs = match slabs.is_empty() {
            true => Vec::new(),
            false => {
                // A slab's yaw turns the way an object's does. They turn together about the middle
                // of their places, so the difference turning about `about` makes is added.
                let n = slabs.len() as f64;
                let own = [0, 2].map(|k| slabs.iter().map(|s| s.at[k]).sum::<f64>() / n);
                let off = about.map_or([0.0; 3], |a| [own[0] - a[0], 0.0, own[1] - a[1]]);
                let turned = turn_point(off, [turn, 0.0, 0.0]);
                let by = [by[0] + turned[0] - off[0], dy, by[1] + turned[2] - off[2]];
                editing.move_slabs(&picked::slab_ids(&self.pick.picked), by, turn)?
            }
        };
        let objects = picked::objects(&self.pick.picked);
        let objects = match objects.is_empty() {
            true => Vec::new(),
            false => editing.move_objects(&objects, by, dy, turn, about)?,
        };
        self.pick.picked = picked::of(objects, structures, slabs);
        Ok(())
    }

    /// Moves or turns what's picked as the handle held is dragged to `at`, as one change to undo.
    fn drag_handle(&mut self, camera: &Camera, rect: egui::Rect, at: egui::Pos2) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let change = {
            let view = Seen::of(camera, rect, editing);
            self.handles.drag_to(&view, [at.x, at.y])
        };
        let done = match change {
            Some(Change::Move([x, y, z])) => self.move_picked([x, z], y, 0.0),
            Some(Change::Turn(deg)) => self.move_picked([0.0, 0.0], 0.0, deg),
            None => return,
        };
        if let Err(e) = done {
            self.problem = Some(e);
        }
    }

    /// The Pick tool's settings: how many are picked, and whether they turn freely.
    pub(super) fn pick_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(copied) = &self.copied
            && self.pasting.is_some()
        {
            let n = copied.objects.len() + copied.structures.len() + copied.slabs.len();
            ui.label(format!("Pasting {n}: click to place, C and V turn, Escape stops"));
            self.turn_tools(ui);
            return;
        }
        let n = self.pick.picked.len();
        ui.label(match n {
            0 => "Nothing picked".to_string(),
            1 => "1 picked".to_string(),
            n => format!("{n} picked"),
        });
        if n > 0 {
            ui.label(egui::RichText::new("Ctrl+C copies").weak());
        }
        if self.copied.is_some() {
            ui.label(egui::RichText::new("Ctrl+V pastes").weak());
        }
        self.turn_tools(ui);
    }

    /// Whether things turn freely, by the ring and by C and V.
    pub(super) fn turn_tools(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.handles.free, "Turn freely")
            .on_hover_text("Turn by 64ths of a turn rather than 22.5°");
    }

    /// How far C and V turn things, degrees.
    pub(super) fn turn_step(&self) -> f64 {
        if self.handles.free { FREE_DEG } else { TURN_KEY_DEG }
    }

    /// Moves what's picked to follow the pointer at `at`, over the level it started at, in
    /// quarter feet, as one change to undo.
    fn drag_picked(&mut self, camera: &Camera, rect: egui::Rect, at: egui::Pos2) {
        let Some(moving) = &mut self.moving else {
            return;
        };
        let Some(now) = on_level(camera, rect, at, moving.y) else {
            return;
        };
        let total = [now[0] - moving.from[0], now[1] - moving.from[1]];
        if moving.moved == [0.0, 0.0] && total[0].hypot(total[1]) < DRAG_FT {
            return;
        }
        let to = total.map(quarter);
        let by = [to[0] - moving.moved[0], to[1] - moving.moved[1]];
        if by == [0.0, 0.0] {
            return;
        }
        match self.move_picked(by, 0.0, 0.0) {
            Ok(()) => {
                if let Some(moving) = &mut self.moving {
                    moving.moved = to;
                }
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The Pick tool's keys: C and V turn what's picked about its middle, the up and down arrows
    /// raise and lower it, and Delete, Backspace or X take it away, each one change to undo.
    pub(super) fn pick_keys(&mut self, ui: &egui::Ui) {
        self.copy_and_paste(ui);
        if let Some(turn) = &mut self.pasting {
            let step = if self.handles.free { FREE_DEG } else { TURN_KEY_DEG };
            let (c, v) = ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::C),
                    i.consume_key(Modifiers::NONE, Key::V),
                )
            });
            *turn += step * (f64::from(u8::from(c)) - f64::from(u8::from(v)));
            return;
        }
        if self.pick.is_empty() || self.moving.is_some() || self.handles.holding() {
            return;
        }
        let (c, v, up, down, gone) = ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            (
                key(Key::C),
                key(Key::V),
                key(Key::ArrowUp),
                key(Key::ArrowDown),
                key(Key::Delete) | key(Key::Backspace) | key(Key::X),
            )
        });
        let step = self.turn_step();
        let turn = step * (f64::from(u8::from(c)) - f64::from(u8::from(v)));
        let dy = RAISE_FT * (f64::from(u8::from(up)) - f64::from(u8::from(down)));
        let done = if gone {
            self.remove_picked()
        } else if turn != 0.0 || dy != 0.0 {
            self.move_picked([0.0, 0.0], dy, turn)
        } else {
            return;
        };
        let Some(editing) = &mut self.editing else {
            return;
        };
        match done {
            Ok(()) => {
                editing.end_stroke();
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Takes away what's picked.
    fn remove_picked(&mut self) -> Result<(), String> {
        let Some(editing) = &mut self.editing else {
            return Ok(());
        };
        let ids = picked::structure_ids(&self.pick.picked);
        if !ids.is_empty() {
            editing.remove_structures(&ids)?;
        }
        let ids = picked::slab_ids(&self.pick.picked);
        if !ids.is_empty() {
            editing.remove_slabs(&ids)?;
        }
        let objects = picked::objects(&self.pick.picked);
        if !objects.is_empty() {
            editing.remove_objects(&objects)?;
        }
        self.pick.clear();
        Ok(())
    }

    /// Where each thing picked stands and how wide a ring round it is, ft.
    pub(super) fn picked_rings(&mut self) -> Vec<(Vec3, f32)> {
        if self.brush.tool != Tool::Pick {
            return Vec::new();
        }
        let slug = self
            .editing
            .as_ref()
            .map(|e| e.slug().to_string())
            .unwrap_or_default();
        self.pick
            .picked
            .clone()
            .iter()
            .filter_map(|picked| {
                let [x, y, z] = self.foot(picked)?;
                let at = Vec3::new(x as f32, y as f32, z as f32);
                let p = match picked {
                    Picked::Object(p) => p,
                    Picked::Structure(s) => return Some((at, self.structure_reach(s)? as f32)),
                    Picked::Slab(s) => {
                        let reach = s
                            .top()
                            .iter()
                            .map(|p| (p[0] - x).hypot(p[2] - z))
                            .fold(1.5, f64::max);
                        return Some((at, reach as f32));
                    }
                };
                let (s, id) = wanderdelve_source::names::split(&slug, &p.kind);
                let reach = self
                    .objects
                    .as_ref()
                    .and_then(|o| o.reach(&format!("{s}:{id}"), p.scale))
                    .unwrap_or(1.0);
                Some((at, (reach * 1.2).max(1.5) as f32))
            })
            .collect()
    }

    /// How far structure `s` reaches across from its anchor, ft, as its ring shows, worked out
    /// once for each structure.
    fn structure_reach(&mut self, s: &StructurePlacement) -> Option<f64> {
        if let Some(reach) = self.reaches.get(&s.structure) {
            return Some(*reach);
        }
        let plan = self.editing.as_mut()?.plan(&s.structure).ok()?;
        let placed = wanderdelve_ground::place(
            std::sync::Arc::new(wanderdelve_ground::prepare(&plan)),
            s.at,
            s.turn,
        );
        let (middle, radius) = placed.sphere()?;
        let reach = (middle[0] - s.at[0]).hypot(middle[2] - s.at[2]) + radius * 0.75;
        self.reaches.insert(s.structure.clone(), reach);
        Some(reach)
    }

    /// Rings round the objects poking into the structures picked, to show red.
    pub(super) fn inside_rings(&mut self) -> Vec<(Vec3, f32)> {
        if self.brush.tool != Tool::Pick || picked::structure_ids(&self.pick.picked).is_empty() {
            return Vec::new();
        }
        self.objects_inside()
            .into_iter()
            .filter_map(|p| {
                let [x, y, z] = self.foot(&Picked::Object(p))?;
                Some((Vec3::new(x as f32, y as f32, z as f32), 1.5))
            })
            .collect()
    }

    /// The box being dragged, over the view.
    pub(super) fn draw_pick_box(&self, painter: &egui::Painter) {
        if self.brush.tool != Tool::Pick {
            return;
        }
        if let Some([a, b]) = self.pick.boxed() {
            let rect = egui::Rect::from_two_pos(egui::pos2(a[0], a[1]), egui::pos2(b[0], b[1]));
            painter.rect(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(255, 224, 102, 30),
                egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 224, 102)),
                egui::StrokeKind::Middle,
            );
        }
    }
}

/// The structure the way from `from` along `along` meets first, within `within` ft, if any.
fn structure_hit(
    editing: &mut wanderdelve_edit::Editing,
    from: [f64; 3],
    along: [f64; 3],
    within: f64,
) -> Option<StructurePlacement> {
    let length = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
    if length == 0.0 {
        return None;
    }
    let way = along.map(|v| v / length);
    let near = editing.structures_near([from[0], from[2]], within + 400.0);
    let mut best: Option<(f64, StructurePlacement)> = None;
    for s in near {
        let Ok(plan) = editing.plan(&s.structure) else {
            continue;
        };
        let placed = wanderdelve_ground::place(
            std::sync::Arc::new(wanderdelve_ground::prepare(&plan)),
            s.at,
            s.turn,
        );
        let within = best.as_ref().map_or(within, |b| b.0);
        if let Some(d) = placed_hit(&placed, from, way, within) {
            best = Some((d, s));
        }
    }
    best.map(|(_, s)| s)
}

/// The middle of slab `s`'s top, x, y and z in feet.
fn slab_middle(s: &wanderdelve_edit::slab_shapes::SlabShape) -> [f64; 3] {
    let top = s.top();
    let n = top.len().max(1) as f64;
    [0, 1, 2].map(|k| top.iter().map(|p| p[k]).sum::<f64>() / n)
}
