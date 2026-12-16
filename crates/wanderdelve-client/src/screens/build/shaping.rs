//! An object's pieces shaped on the lawn as play draws them: one picked, then moved, turned and
//! sized by its handles, and the points its light shines from moved. Whatever's done goes straight
//! in the object.
mod faces;
mod panel;
#[cfg(test)]
mod tests;

pub(super) use faces::Wanted;
pub(super) use panel::swatch;

use super::preview::{Preview, pan};
use super::{Catalog, Value, drawing::Picture};
use crate::{
    Shared,
    editor::{
        frame_handles::{Frame, FrameHandles, Mode, Pull},
        view::{Shown, View},
    },
    theme,
};
use egui::{Color32, Key, Modifiers, PointerButton, Pos2};
use wanderdelve_edit::object_parts::{
    Part, corners, light_points, nearest_piece, piece, piece_count, resize,
};
use wanderdelve_render::objects::build::{axes_of, turned_about};

/// What handles snap to: feet, and degrees.
const SNAP_FT: f64 = 0.25;
const SNAP_DEG: f64 = 5.;
/// How much is shown at the least when the view's fitted, feet.
const ROOM_FT: f32 = 10.;
/// How far the pointer goes before it's dragging, and how near a point of light it has to be to
/// pick it, points.
const STILL_PX: f32 = 4.;
const LIGHT_PX: f32 = 9.;
/// How wide the tools beside the view are, points.
const TOOLS_PX: f32 = 345.;
const PICKED: Color32 = Color32::from_rgb(240, 200, 80);
const HOLE: Color32 = Color32::from_rgb(255, 90, 90);
/// The ways to look at it: what each is called, how far it's turned, and how far up it is, radians.
const LOOKS: [(&str, f32, f32); 3] = [
    ("From above", 0., 1.55),
    ("From the front", 0., 0.05),
    ("From the side", -std::f32::consts::FRAC_PI_2, 0.05),
];

#[derive(Clone, PartialEq, Debug)]
enum Drag {
    /// A part, from where the pointer held it, at its height.
    Part(Part, [f64; 2], f64),
    /// The picked part's handles.
    Handles(Part),
    /// The view, by the place on the lawn it was held at.
    View([f64; 2]),
}

pub(super) struct Shaping {
    picked: Option<Part>,
    /// What the handles do to a piece, and the handles as they're held.
    doing: Mode,
    handles: FrameHandles,
    /// Whether the handles snap, and whether they move along the object's axes, not the piece's.
    snap: bool,
    level: bool,
    drag: Option<Drag>,
    /// What's to go on the next face clicked, the images as they're worn, and what's been asked of
    /// one.
    placing: Option<faces::Placing>,
    thumbs: faces::Thumbs,
    pub wanted: Option<Wanted>,
    /// Where the pointer was pressed to begin it.
    pressed: Option<Pos2>,
    /// The object as it'll be once what's dragged is let go of.
    next: Option<Value>,
    /// The object the lawn shows, and why what's shown doesn't stand.
    shown: Value,
    wrong: Option<String>,
    note: Option<String>,
}

impl Default for Shaping {
    fn default() -> Self {
        Self {
            picked: None,
            doing: Mode::default(),
            handles: FrameHandles::default(),
            snap: true,
            level: false,
            drag: None,
            placing: None,
            thumbs: Default::default(),
            wanted: None,
            pressed: None,
            next: None,
            shown: Value::Null,
            wrong: None,
            note: None,
        }
    }
}

/// `v` to the nearest `step`.
fn to_step(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

/// The line of sight through `p` on the screen: where from, and which way.
fn sight(shown: &Shown, p: Pos2) -> ([f64; 3], [f64; 3]) {
    let floats = |v: glam::Vec3| v.to_array().map(f64::from);
    (floats(shown.camera.at), floats(shown.ray(p)))
}

/// What the handles of part `part` of object `o` are round.
fn frame(o: &Value, part: Part, level: bool) -> Option<Frame> {
    let middle = part.place(o)?;
    let own = match part {
        Part::Piece(k) => piece(o, k),
        Part::Light(_) => None,
    };
    let turn = own.as_ref().filter(|_| !level).map_or([0.; 3], |p| p.turn);
    Some(Frame {
        middle,
        axes: axes_of(turn),
        half: own.map_or([0.5; 3], |p| p.size.map(|s| s / 2.)),
    })
}

impl Shaping {
    /// Lets go of what's dragged, or what's picked. Gives whether there was any.
    pub fn escape(&mut self) -> bool {
        self.next = None;
        self.handles.release();
        self.drag.take().is_some() || self.placing.take().is_some() || self.picked.take().is_some()
    }

    /// Lets go of everything, as after an undo, when what was held may be gone.
    pub fn let_go(&mut self) {
        self.next = None;
        self.handles.release();
        (self.drag, self.placing, self.picked) = (None, None, None);
    }

    /// Lets go of what's dragged as it was, saying why it couldn't be so.
    pub fn refused(&mut self, why: String) {
        self.next = None;
        self.handles.release();
        self.drag = None;
        self.note = Some(why);
    }

    /// Whether the handles go along the object's axes. Sizing is always along the piece's own.
    fn levelled(&self, part: Part) -> bool {
        self.mode(part) != Mode::Size && self.level
    }

    /// What the handles do to `part`: a point of light only moves.
    fn mode(&self, part: Part) -> Mode {
        match part {
            Part::Piece(_) => self.doing,
            Part::Light(_) => Mode::Move,
        }
    }

    /// The part at `p` on the screen: a point of light, or else the nearest piece.
    fn under(&self, shown: &Shown, p: Pos2, o: &Value) -> Option<Part> {
        let gap = |at: &[f64; 3]| {
            let at = shown.screen([at[0], at[2]], at[1])?;
            Some(p.distance(at.into()))
        };
        let lights = light_points(o).into_iter().enumerate();
        let nearest = lights
            .filter_map(|(k, at)| Some((gap(&at)?, k)))
            .filter(|(d, _)| *d <= LIGHT_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, k)) = nearest {
            return Some(Part::Light(k));
        }
        let (from, way) = sight(shown, p);
        nearest_piece(o, from, way).map(|(_, k)| Part::Piece(k))
    }

    /// `o` once `part`'s handles have been pulled so far.
    fn pulled(&self, o: &Value, part: Part, pull: Pull) -> Option<Value> {
        let level = self.levelled(part);
        let frame = frame(o, part, level)?;
        let step = |v: f64, step: f64| if self.snap { to_step(v, step) } else { v };
        let mut next = o.clone();
        match pull {
            Pull::Move(k, feet) => {
                let axis = frame.axes[k];
                // Along one of the object's axes it comes to a quarter foot, and along a slanting
                // one it goes by quarter feet.
                let straight = axis.iter().position(|a| a.abs() > 0.9999);
                let feet = match straight {
                    Some(a) => {
                        let from = frame.middle[a] * axis[a].signum();
                        step(from + feet, SNAP_FT) - from
                    }
                    None => step(feet, SNAP_FT),
                };
                part.move_to(
                    &mut next,
                    std::array::from_fn(|a| frame.middle[a] + axis[a] * feet),
                );
            }
            Pull::Turn(k, deg) => {
                let turn = turned_about(part.turned(o), k, step(deg, SNAP_DEG), !level);
                part.turn_to(&mut next, turn);
            }
            Pull::Face(k, side, feet) => {
                let Part::Piece(n) = part else { return None };
                let mut size = piece(o, n)?.size;
                size[k] = step(size[k] + feet, SNAP_FT);
                let mut sides = [0.; 3];
                sides[k] = side;
                resize(&mut next, n, &o["pieces"][n], size, sides);
            }
            Pull::Grow(by) => {
                let Part::Piece(n) = part else { return None };
                let size = piece(o, n)?.size.map(|s| s * by);
                resize(&mut next, n, &o["pieces"][n], size, [0., 1., 0.]);
            }
        }
        Some(next)
    }

    fn pointer(&mut self, r: &egui::Response, shown: &Shown, o: &mut Value) {
        let pressed = r.ctx.input(|i| i.pointer.press_origin());
        if r.drag_started_by(PointerButton::Primary)
            && let Some(p) = pressed
        {
            self.note = None;
            self.pressed = Some(p);
            // A press is on a face, or turns the view, while there's something to put on one.
            let free = self.placing.is_none();
            let on_handles = self.picked.filter(|_| free).filter(|&part| {
                self.handles.mode = self.mode(part);
                let frame = frame(o, part, self.levelled(part));
                frame.is_some_and(|f| self.handles.press(shown, &f, p))
            });
            let level = |y| shown.on_level([p.x, p.y], y);
            self.drag = match (on_handles, self.under(shown, p, o).filter(|_| free)) {
                (Some(part), _) => Some(Drag::Handles(part)),
                (_, Some(part)) => {
                    self.picked = Some(part);
                    let y = part.place(o).map_or(0., |at| at[1]);
                    level(y).map(|from| Drag::Part(part, from, y))
                }
                _ => level(0.).map(Drag::View),
            };
        }
        let Some(p) = r.interact_pointer_pos() else { return };
        match &self.drag {
            Some(Drag::Part(part, from, y)) => {
                if let (Some(to), Some(at)) = (shown.on_level([p.x, p.y], *y), part.place(o)) {
                    let step = if self.snap { SNAP_FT } else { 0.01 };
                    let [x, z] = [0, 1].map(|k| to_step(to[k] - from[k], step));
                    let mut next = o.clone();
                    part.move_to(&mut next, [at[0] + x, at[1], at[2] + z]);
                    self.next = (next != *o).then_some(next);
                }
            }
            Some(Drag::Handles(part)) => {
                if let Some(pull) = self.handles.drag_to(shown, p) {
                    self.next = self.pulled(o, *part, pull).filter(|next| next != o);
                }
            }
            Some(Drag::View(_)) | None => {}
        }
        let mut clicked = r.clicked();
        if r.drag_stopped_by(PointerButton::Primary) {
            // One held a while without moving is still a click.
            let still = self.pressed.is_some_and(|from| from.distance(p) < STILL_PX);
            let on_handles = matches!(self.drag.take(), Some(Drag::Handles(_)));
            clicked |= still && !on_handles;
            self.handles.release();
            if let Some(next) = self.next.take().filter(|_| !clicked) {
                *o = next;
            }
        }
        if clicked && !self.place_laid(shown, p, o) {
            self.picked = self.under(shown, p, o);
        }
    }

    /// G, R and S take up the handles that move, turn and size, and Delete takes out what's picked.
    fn keys(&mut self, ui: &egui::Ui, o: &mut Value) {
        if ui.ctx().egui_wants_keyboard_input() || self.drag.is_some() {
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        for (mode, _, key) in panel::MODES {
            if pressed(key) {
                self.doing = mode;
            }
        }
        if self.picked.is_some() && (pressed(Key::Delete) | pressed(Key::Backspace)) {
            self.take_out(o);
        }
    }

    fn take_out(&mut self, o: &mut Value) {
        let solid = |o: &Value| {
            let pieces = o["pieces"].as_array().into_iter().flatten();
            pieces.filter(|p| p["cut"] != true).count()
        };
        let Some(part) = self.picked else { return };
        let mut next = o.clone();
        part.take_out(&mut next);
        if solid(&next) == 0 {
            self.note = Some("An object needs a piece that isn't a hole.".into());
            return;
        }
        self.picked = None;
        *o = next;
    }

    /// The holes' edges, the points it shines from, a box round what's picked, and its handles.
    fn paint(&self, painter: &egui::Painter, shown: &Shown, o: &Value) {
        let o = self.next.as_ref().unwrap_or(o);
        let spot = |at: [f64; 3]| shown.screen([at[0], at[2]], at[1]).map(Pos2::from);
        for k in 0..piece_count(o) {
            let picked = self.picked == Some(Part::Piece(k));
            let Some(p) = piece(o, k).filter(|p| p.cut || picked) else {
                continue;
            };
            let stroke = (if picked { 2. } else { 1. }, if p.cut { HOLE } else { PICKED });
            let at = corners(&p).map(spot);
            for (a, b) in (0..8).flat_map(|a| [1, 2, 4].map(|bit| (a, a | bit))) {
                if let (true, Some(from), Some(to)) = (a != b, at[a], at[b]) {
                    painter.line_segment([from, to], stroke);
                }
            }
        }
        let glow = crate::look::color_of(o["light"]["color"].as_str().unwrap_or("#ffffff"));
        for (k, at) in light_points(o).into_iter().enumerate() {
            let Some(at) = spot(at) else { continue };
            let ring = if self.picked == Some(Part::Light(k)) {
                PICKED
            } else {
                Color32::BLACK
            };
            painter.circle(at, 6., glow, (2., ring));
        }
        if let Some(part) = self.picked
            && let Some(frame) = frame(o, part, self.levelled(part))
        {
            let mut handles = self.handles.clone();
            handles.mode = self.mode(part);
            handles.draw(painter, shown, &frame);
        }
    }
}

impl Preview {
    /// Shapes object `o`, in all the room there is.
    pub(super) fn shape(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        c: &Catalog,
        o: &mut Value,
        images: &[Picture],
    ) {
        ui.horizontal_top(|ui| {
            let size = egui::vec2((ui.available_width() - TOOLS_PX).max(240.), ui.available_height());
            let size = size.max(egui::vec2(240., 360.));
            let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Object"));
            ui.painter().rect_filled(rect, 4., theme::PANEL);
            let mut s = std::mem::take(&mut self.shaping);
            self.shape_shown(c, &mut s, o);
            self.stand_beside(ui, c);
            self.look_round(ui, &r, ROOM_FT.max(self.room_beside()), 0.35);
            if self.scene.is_some() {
                let camera = self.seen_from(rect);
                let shown = Shown {
                    camera: &camera,
                    rect,
                };
                s.pointer(&r, &shown, o);
                if let (Some(Drag::View(from)), Some(p)) = (&s.drag, r.interact_pointer_pos()) {
                    pan(&mut self.eye, &shown, *from, p);
                }
                s.keys(ui, o);
                self.shape_shown(c, &mut s, o);
                self.picture(ui, rect, shared, camera);
                s.paint(&ui.painter_at(rect), &shown, o);
            }
            self.look_buttons(ui, rect);
            ui.add_space(8.);
            egui::ScrollArea::vertical()
                .id_salt("object tools")
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        self.person_box(ui);
                        s.panel(ui, self.info(), o, images);
                    });
                });
            self.shaping = s;
        });
    }

    /// Puts the object on the lawn as it is now, or as it'll be once what's dragged is let go of.
    fn shape_shown(&mut self, c: &Catalog, s: &mut Shaping, o: &Value) {
        let now = s.next.as_ref().unwrap_or(o);
        if self.scene.is_none() || s.shown != *now {
            let done = self.show_shape(c, now, s.next.is_none());
            s.shown = now.clone();
            if s.next.is_none() {
                s.wrong = done.err();
            }
        }
    }

    /// Buttons for the ways to look at it, along the top of the view, and how to look round it.
    fn look_buttons(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let bar = egui::Rect::from_min_size(
            rect.min + egui::Vec2::splat(8.),
            egui::vec2(rect.width() - 16., 30.),
        );
        // A child of its own, so what's beside the view keeps its place.
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(bar));
        over.horizontal(|ui| {
            if ui.button("Fit in view").clicked() {
                self.stand_again();
            }
            for (name, angle, up) in LOOKS {
                if ui.button(name).clicked() {
                    (self.angle, self.elevation) = (angle, up);
                }
            }
        });
        ui.painter().text(
            rect.left_bottom() + egui::vec2(10., -8.),
            egui::Align2::LEFT_BOTTOM,
            "Scroll to zoom. Drag the lawn to look around, or with the right button to turn.",
            egui::FontId::proportional(13.),
            theme::MUTED,
        );
    }
}
