//! The editor's Pick tool on the screen: objects picked by a click on them or a box round them,
//! dragged over the ground together, turned, raised, lowered and taken away by keys, each one
//! change to undo, and rings under those picked.

use egui::{Event, Key, Modifiers};
use glam::Vec3;
use wanderdelve_render::camera::Camera;
use wanderdelve_source::placements::Placement;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::copied::Copied;
use crate::editor::handles::{Change, FREE_DEG};
use crate::editor::pick::FARTHEST_FT;
use crate::editor::selection::holds;
use crate::editor::view::View;

/// How far C and V turn what's picked, degrees, unless it turns freely.
pub(super) const TURN_KEY_DEG: f64 = 22.5;
/// How far the up and down arrows raise and lower it, ft.
const RAISE_FT: f64 = 0.5;
/// How far a drag goes before it moves anything, ft.
const DRAG_FT: f64 = 0.25;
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
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    /// Shift is held, to add to what's picked.
    pub add: bool,
}

/// `v` in quarter feet.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

/// The way from the camera through `p` on the screen, shown in `rect`.
fn ray(camera: &Camera, rect: egui::Rect, p: egui::Pos2) -> Vec3 {
    let x = (p.x - rect.left()) / rect.width() * 2.0 - 1.0;
    let y = 1.0 - (p.y - rect.top()) / rect.height() * 2.0;
    camera.ray(x, y)
}

/// Where the way through `p` meets the level at height `y`, x and z in feet.
pub(super) fn on_level(camera: &Camera, rect: egui::Rect, p: egui::Pos2, y: f64) -> Option<[f64; 2]> {
    let way = ray(camera, rect, p);
    let t = (y as f32 - camera.at.y) / way.y;
    (t > 0.0 && t < FARTHEST_FT).then(|| {
        let at = camera.at + way * t;
        [f64::from(at.x), f64::from(at.z)]
    })
}

impl EditScreen {
    /// Where placement `p`'s foot is, x, y and z in feet.
    fn foot(&self, p: &Placement) -> Option<[f64; 3]> {
        let y = match p.y() {
            Some(y) => y,
            None => self.editing.as_ref()?.terrain().height_at(p.x(), p.z())? + p.lift,
        };
        Some([p.x(), y, p.z()])
    }

    /// The object under `p` on the screen, nearer than the ground there.
    fn object_under(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        p: egui::Pos2,
        ground: Option<Vec3>,
    ) -> Option<Placement> {
        let way = ray(camera, rect, p);
        let within = ground.map_or(FARTHEST_FT, |g| g.distance(camera.at) + 1.0);
        let from = [camera.at.x, camera.at.y, camera.at.z].map(f64::from);
        let along = [way.x, way.y, way.z].map(f64::from);
        let editing = self.editing.as_mut()?;
        editing.object_hit(from, along, f64::from(within)).map(|(p, _)| p)
    }

    /// The Pick tool's clicks, drags and boxes over the view.
    pub(super) fn pick_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer, hovered: bool) {
        if self.brush.tool != Tool::Pick {
            self.pasting = None;
        }
        if self.brush.tool != Tool::Pick || self.busy() {
            return;
        }
        if self.pasting.is_some() {
            self.paste_input(pointer, hovered);
            return;
        }
        let Some(at) = pointer.at else {
            return;
        };
        if pointer.pressed && hovered && self.press_handle(camera, rect, at) {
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
        if pointer.pressed && hovered {
            let hit = self.object_under(camera, rect, at, pointer.ground);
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
                .or_else(|| pointer.ground.map(|g| [f64::from(g.x), f64::from(g.z)]))
                .unwrap_or([f64::from(camera.at.x), f64::from(camera.at.z)]);
            let view = Seen {
                camera,
                rect,
                editing,
            };
            let terrain = editing.terrain();
            self.pick.release(|corners| {
                let near = editing.objects_near(middle, BOX_FT);
                near.into_iter()
                    .filter(|p| {
                        let y = p
                            .y()
                            .or_else(|| terrain.height_at(p.x(), p.z()).map(|g| g + p.lift));
                        let shown = y.and_then(|y| view.screen([p.x(), p.z()], y));
                        shown.is_some_and(|s| holds(corners, s))
                    })
                    .collect()
            });
        }
    }

    /// While pasting, shows the copies over the ground under the pointer, on the grid where it's
    /// on, and a click places them, as one change to undo.
    fn paste_input(&mut self, pointer: &Pointer, hovered: bool) {
        let (Some(turn), Some(copied), Some(editing)) = (self.pasting, &self.copied, &mut self.editing)
        else {
            return;
        };
        let anchor = pointer
            .ground
            .filter(|_| hovered || pointer.pressed)
            .map(|g| self.grid.snap([f64::from(g.x), f64::from(g.z)]));
        let copies = anchor
            .and_then(|a| {
                editing
                    .terrain()
                    .height_at(a[0], a[1])
                    .map(|under| copied.at(a, turn, under))
            })
            .unwrap_or_default();
        if let Some(tiles) = &self.tiles {
            tiles.set_ghosts(copies.clone());
        }
        if !(pointer.pressed && hovered) || copies.is_empty() {
            return;
        }
        match editing.place_objects(copies) {
            Ok(_) => {
                editing.end_stroke();
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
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
        if copy && let Some(editing) = &self.editing {
            let terrain = editing.terrain();
            if let Some(copied) = Copied::of(&self.pick.picked, |x, z| terrain.height_at(x, z)) {
                self.copied = Some(copied);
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
        let view = Seen {
            camera,
            rect,
            editing,
        };
        self.handles.press(&view, middle, [at.x, at.y])
    }

    /// Moves or turns what's picked as the handle held is dragged to `at`, as one change to undo.
    fn drag_handle(&mut self, camera: &Camera, rect: egui::Rect, at: egui::Pos2) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let change = {
            let view = Seen {
                camera,
                rect,
                editing,
            };
            self.handles.drag_to(&view, [at.x, at.y])
        };
        let done = match change {
            Some(Change::Move([x, y, z])) => editing.move_objects(&self.pick.picked, [x, z], y, 0.0, None),
            Some(Change::Turn(deg)) => editing.move_objects(&self.pick.picked, [0.0, 0.0], 0.0, deg, None),
            None => return,
        };
        match done {
            Ok(after) => self.pick.picked = after,
            Err(e) => self.problem = Some(e),
        }
    }

    /// The Pick tool's settings: how many are picked, and whether they turn freely.
    pub(super) fn pick_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(copied) = &self.copied
            && self.pasting.is_some()
        {
            let n = copied.pieces.len();
            ui.label(format!("Pasting {n}: click to place, C and V turn, Escape stops"));
            self.turn_tools(ui);
            ui.separator();
            self.grid_tools(ui);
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
        let Some(editing) = &mut self.editing else {
            return;
        };
        match editing.move_objects(&self.pick.picked, by, 0.0, 0.0, None) {
            Ok(after) => {
                self.pick.picked = after;
                moving.moved = to;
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
        let Some(editing) = &mut self.editing else {
            return;
        };
        let turn = step * (f64::from(u8::from(c)) - f64::from(u8::from(v)));
        let dy = RAISE_FT * (f64::from(u8::from(up)) - f64::from(u8::from(down)));
        let done = if gone {
            editing.remove_objects(&self.pick.picked).map(|_| {
                self.pick.clear();
            })
        } else if turn != 0.0 || dy != 0.0 {
            editing
                .move_objects(&self.pick.picked, [0.0, 0.0], dy, turn, None)
                .map(|after| self.pick.picked = after)
        } else {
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

    /// Where each object picked stands and how wide a ring round it is, ft.
    pub(super) fn picked_rings(&self) -> Vec<(Vec3, f32)> {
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
            .iter()
            .filter_map(|p| {
                let [x, y, z] = self.foot(p)?;
                let (s, id) = wanderdelve_source::names::split(&slug, &p.kind);
                let reach = self
                    .objects
                    .as_ref()
                    .and_then(|o| o.reach(&format!("{s}:{id}"), p.scale))
                    .unwrap_or(1.0);
                let at = Vec3::new(x as f32, y as f32, z as f32);
                Some((at, (reach * 1.2).max(1.5) as f32))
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
