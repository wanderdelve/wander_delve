//! A template's parts arranged on the lawn as play draws them: objects and structures put down with
//! a click, and any part picked, dragged, turned and taken out. Whatever's done goes straight in
//! the template.
mod panel;
#[cfg(test)]
mod tests;

use super::drawing::Lists;
use super::preview::{Preview, Stand};
use super::{Catalog, Value, json};
use crate::{
    Shared,
    editor::{
        handles::{Change, Handles, TURN_SNAP_DEG},
        object_tool::ObjectTool,
        pick::{FARTHEST_FT, placed_hit},
        slab_tool::top_hit,
        view::{Shown, View},
    },
    theme,
};
use egui::{Key, Modifiers, PointerButton, Pos2};
use glam::Vec3;
use wanderdelve_edit::{
    building::on_grid,
    placing::cylinder_hit,
    plan_problems::problems,
    slab_shapes::SlabShape,
    template_parts::{Part, put, yaw_of},
};
use wanderdelve_ground::PlacedStructure;
use wanderdelve_render::Camera;

/// The least of the way up a slab's top faces for an object to stand on it.
const STANDS_UP: f64 = 0.7;
/// How far across the lawn's shown at the least when the view's fitted, so there's room to put
/// more down, feet.
const ROOM_FT: f32 = 60.;
/// How far the pointer goes before it's dragging, points.
const STILL_PX: f32 = 4.;
const PICKED: egui::Color32 = egui::Color32::from_rgb(240, 200, 80);

/// What a part takes up, to be picked by.
pub(super) enum Solid {
    Object { foot: [f64; 3], reach: f64, height: f64 },
    Structure(Box<PlacedStructure>),
    Slab(Box<SlabShape>),
}

impl Solid {
    /// How far along the way `way` from `from` it's met, feet.
    fn hit(&self, from: [f64; 3], way: [f64; 3], within: f64) -> Option<f64> {
        match self {
            Solid::Object { foot, reach, height } => cylinder_hit(from, way, *foot, *reach, *height),
            Solid::Structure(s) => placed_hit(s, from, way, within),
            Solid::Slab(s) => Some(top_hit(std::slice::from_ref(&**s), from, way)?.0),
        }
        .filter(|t| *t < within)
    }

    /// A ring round it, to show it's picked.
    fn ring(&self) -> Vec<[f64; 3]> {
        match self {
            Solid::Object { foot, reach, .. } => (0..24)
                .map(|k| (f64::from(k) * 15.).to_radians().sin_cos())
                .map(|(s, c)| [foot[0] + reach * c, foot[1], foot[2] + reach * s])
                .collect(),
            Solid::Structure(s) => {
                let [x0, y0, z0, x1, _, z1] = s.prepared().bounds();
                let corner = |(x, z)| {
                    let (x, z) = s.world(x, z);
                    [x, s.at()[1] + y0.max(0.), z]
                };
                [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(corner).to_vec()
            }
            Solid::Slab(s) => s.top(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Tool {
    #[default]
    Select,
    Object,
    Structure,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    /// A part, from where the pointer held it, at its height.
    Part(Part, [f64; 2], f64),
    /// The picked part's handles.
    Handles(Part),
    /// The view, by the place on the lawn it was held at.
    View([f64; 2]),
}

#[derive(Default)]
pub(super) struct Arranging {
    tool: Tool,
    picked: Option<Part>,
    /// What the Object tool places.
    object: ObjectTool,
    /// What the Structure tool places, and the way it's turned, as an object's turn goes.
    structure: String,
    turn: f64,
    find: String,
    /// Where the view aims, and how far it is from there, none till it's been fitted.
    view: Option<(Vec3, f32)>,
    handles: Handles,
    drag: Option<Drag>,
    /// Where the pointer was pressed to begin it.
    pressed: Option<Pos2>,
    /// The template as it'll be once what's dragged is let go of.
    next: Option<Value>,
    /// What's shown where it would go.
    ghost: Value,
    note: Option<String>,
}

/// `v` to a tenth of a foot.
fn tenth(v: f64) -> f64 {
    (v * 10.).round() / 10. + 0.
}

fn floats(v: Vec3) -> [f64; 3] {
    v.to_array().map(f64::from)
}

impl Arranging {
    /// Lets go of what's dragged, the tool, or what's picked. Gives whether there was any.
    pub fn escape(&mut self) -> bool {
        self.next = None;
        self.handles.release();
        if self.drag.take().is_some() {
            return true;
        }
        if self.tool != Tool::Select {
            self.take_up(Tool::Select);
            return true;
        }
        self.picked.take().is_some()
    }

    /// Lets go of everything, as after an undo, when what was held may be gone.
    pub fn let_go(&mut self) {
        self.next = None;
        self.handles.release();
        (self.drag, self.picked) = (None, None);
    }

    pub fn refused(&mut self, why: String) {
        self.let_go();
        self.note = Some(why);
    }

    /// It's on a new lawn, with nothing shown on it yet.
    pub fn stood_again(&mut self) {
        self.ghost = Value::Null;
    }

    fn take_up(&mut self, tool: Tool) {
        self.tool = tool;
        self.find.clear();
        self.note = None;
        self.let_go();
    }

    /// The nearest part the way through `p` meets, how far off it is.
    fn under(&self, stand: &Stand, shown: &Shown, p: Pos2) -> Option<(f64, Part)> {
        let (from, way) = (floats(shown.camera.at), floats(shown.ray(p)));
        let mut best: Option<(f64, Part)> = None;
        for (part, solid) in &stand.solids {
            let within = best.map_or(f64::from(FARTHEST_FT), |b| b.0);
            if let Some(t) = solid.hit(from, way, within) {
                best = Some((t, *part));
            }
        }
        best
    }

    /// Where something put down at `p` stands: on a slab's top, or the lawn. Gives whether it's a
    /// slab.
    fn footing(stand: &Stand, shown: &Shown, p: Pos2) -> Option<([f64; 3], bool)> {
        let (from, way) = (floats(shown.camera.at), floats(shown.ray(p)));
        let slabs: Vec<SlabShape> = stand
            .solids
            .iter()
            .filter_map(|(_, s)| match s {
                Solid::Slab(s) if s.up()[1] > STANDS_UP => Some((**s).clone()),
                _ => None,
            })
            .collect();
        if let Some((_, at, _)) = top_hit(&slabs, from, way) {
            return Some((at, true));
        }
        let [x, z] = shown.on_level([p.x, p.y], 0.)?;
        Some(([x, 0., z], false))
    }

    /// What the tool would put down at `p`, and the list it goes in.
    fn placing(&self, slug: &str, stand: &Stand, shown: &Shown, p: Pos2) -> Option<(&'static str, Value)> {
        match self.tool {
            Tool::Select => None,
            Tool::Object => {
                let (at, raised) = Self::footing(stand, shown, p)?;
                let new = self.object.placement([at[0], at[2]], slug)?;
                let mut o = json!({"type": new.kind, "at": [tenth(at[0]), tenth(at[2])],
                    "yaw": yaw_of(new.turn), "scale": new.scale});
                if raised {
                    o["y"] = json!((at[1] * 100.).round() / 100.);
                }
                Some(("objects", o))
            }
            Tool::Structure => {
                let [x, z] = shown.on_level([p.x, p.y], 0.)?;
                let turn = (-self.turn).rem_euclid(360.);
                let at = [on_grid(x), 0., on_grid(z)];
                (!self.structure.is_empty()).then(|| {
                    (
                        "structures",
                        json!({"structure": self.structure, "at": at, "turn": turn}),
                    )
                })
            }
        }
    }

    /// Puts down what the tool holds at `p`.
    fn place(
        &mut self,
        c: &mut Catalog,
        stand: &Stand,
        shown: &Shown,
        p: Pos2,
        v: &mut Value,
        lists: &Lists,
    ) {
        let Some((key, new)) = self.placing(c.slug(), stand, shown, p) else {
            self.note = Some("Choose what to put there first.".into());
            return;
        };
        self.note = None;
        if key == "structures" {
            let plan = c.named("structures", &self.structure).map(Value::Object);
            let plan = plan.unwrap_or_default();
            let wrong = problems(&plan, lists.looks, &c.recipes())
                .into_iter()
                .find(|p| p.error);
            if let Some(wrong) = wrong {
                let name = plan["name"].as_str().unwrap_or(&self.structure);
                self.note = Some(format!(
                    "{name} has to be fixed before it's placed: {}",
                    wrong.text
                ));
                return;
            }
        }
        put(v, key, new);
        if key == "objects" {
            let kind = self.object.kind.clone().unwrap_or_default();
            let (from, id) = wanderdelve_source::names::split(c.slug(), &kind);
            let kind = format!("{from}:{id}");
            let sets = c.set().map(crate::packages::catalogue);
            let mut sets = sets.iter().flat_map(|all| all.sets.values());
            let variants = sets.find(|set| set.contains(&kind)).cloned().unwrap_or_default();
            if !variants.is_empty() {
                self.object.kind = Some(kind);
            }
            self.object.placed(&variants);
        }
    }

    fn pointer(
        &mut self,
        r: &egui::Response,
        c: &mut Catalog,
        stand: &Stand,
        shown: &Shown,
        v: &mut Value,
        lists: &Lists,
    ) {
        let pressed = r.ctx.input(|i| i.pointer.press_origin());
        if r.drag_started_by(PointerButton::Primary)
            && let Some(p) = pressed
        {
            self.note = None;
            self.pressed = Some(p);
            let middle = self.picked.and_then(|part| Some((part, part.place(v)?)));
            let level = |y| shown.on_level([p.x, p.y], y);
            self.drag = match (middle, self.under(stand, shown, p)) {
                (Some((part, middle)), _) if self.handles.press(shown, middle, [p.x, p.y]) => {
                    Some(Drag::Handles(part))
                }
                (_, Some((_, part))) if self.tool == Tool::Select => {
                    self.picked = Some(part);
                    let y = part.place(v).map_or(0., |at| at[1]);
                    level(y).map(|from| Drag::Part(part, from, y))
                }
                _ => level(0.).map(Drag::View),
            };
        }
        let Some(p) = r.interact_pointer_pos() else { return };
        match self.drag {
            Some(Drag::Part(part, from, y)) => {
                if let Some(to) = shown.on_level([p.x, p.y], y) {
                    // An anchor stays on the grid it was on.
                    let step = if matches!(part, Part::Structure(_)) {
                        1.
                    } else {
                        4.
                    };
                    let [x, z] = [0, 1].map(|k| ((to[k] - from[k]) * step).round() / step);
                    let mut next = v.clone();
                    part.shift(&mut next, [x, 0., z]);
                    self.next = (next != *v).then_some(next);
                }
            }
            Some(Drag::Handles(part)) => {
                if let Some(change) = self.handles.drag_to(shown, [p.x, p.y]) {
                    let next = self.next.get_or_insert_with(|| v.clone());
                    match change {
                        Change::Move(by) => part.shift(next, by),
                        Change::Turn(by) => part.turn_to(next, part.turned(next) + by),
                    }
                }
            }
            Some(Drag::View(from)) => {
                if let (Some(to), Some((aim, _))) = (shown.on_level([p.x, p.y], 0.), &mut self.view) {
                    aim.x += (from[0] - to[0]) as f32;
                    aim.z += (from[1] - to[1]) as f32;
                }
            }
            None => {}
        }
        let mut clicked = r.clicked();
        if r.drag_stopped_by(PointerButton::Primary) {
            // One held a while without moving is still a click.
            let still = self.pressed.is_some_and(|from| from.distance(p) < STILL_PX);
            let on_handles = matches!(self.drag.take(), Some(Drag::Handles(_)));
            clicked |= still && !on_handles;
            self.handles.release();
            if let Some(next) = self.next.take().filter(|_| !clicked) {
                *v = next;
            }
        }
        if clicked {
            match self.tool {
                Tool::Select => self.picked = self.under(stand, shown, p).map(|(_, part)| part),
                _ => self.place(c, stand, shown, p, v, lists),
            }
        }
    }

    /// C and V turn what's picked or held, as they do in a Land, and Delete takes out what's picked.
    fn keys(&mut self, ui: &egui::Ui, v: &mut Value) {
        if ui.ctx().egui_wants_keyboard_input() || self.drag.is_some() {
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let steps = i32::from(pressed(Key::C)) - i32::from(pressed(Key::V));
        if steps != 0 {
            self.turn_by(v, f64::from(steps) * TURN_SNAP_DEG);
        }
        if self.picked.is_some() && (pressed(Key::Delete) | pressed(Key::Backspace)) {
            self.take_out(v);
        }
    }

    fn turn_by(&mut self, v: &mut Value, deg: f64) {
        match (self.tool, self.picked) {
            (Tool::Object, _) => self.object.turn_by(deg),
            (Tool::Structure, _) => self.turn = (self.turn + deg).rem_euclid(360.),
            (Tool::Select, Some(part)) => part.turn_to(v, part.turned(v) + deg),
            _ => {}
        }
    }

    fn take_out(&mut self, v: &mut Value) {
        if let Some(part) = self.picked.take() {
            part.take_out(v);
        }
    }

    /// The part to show where it would go, as a template of its own.
    fn shown_next(&self, slug: &str, stand: &Stand, shown: &Shown, at: Option<Pos2>) -> Value {
        if let (Some(next), Some(Drag::Part(part, ..) | Drag::Handles(part))) = (&self.next, self.drag) {
            let key = match part {
                Part::Object(_) => "objects",
                Part::Structure(_) => "structures",
                Part::Slab(_) => "slabs",
            };
            return json!({key: [part.of(next)]});
        }
        match at.and_then(|p| self.placing(slug, stand, shown, p)) {
            Some((key, new)) if self.drag.is_none() => json!({key: [new]}),
            _ => Value::Null,
        }
    }

    /// A ring round what's picked, and its handles.
    fn paint(&self, painter: &egui::Painter, stand: &Stand, shown: &Shown, v: &Value) {
        let Some(part) = self.picked.filter(|_| self.tool == Tool::Select) else {
            return;
        };
        let solid = stand.solids.iter().find(|(p, _)| *p == part);
        let ring = solid.map(|(_, s)| s.ring()).unwrap_or_default();
        let spot = |p: &[f64; 3]| shown.screen([p[0], p[2]], p[1]).map(|[x, y]| egui::pos2(x, y));
        if let Some(ring) = ring.iter().map(spot).collect::<Option<Vec<_>>>() {
            painter.add(egui::Shape::closed_line(ring, (2., PICKED)));
        }
        if let Some(middle) = part.place(self.next.as_ref().unwrap_or(v)) {
            self.handles.draw(painter, shown, middle);
        }
    }
}

impl Preview {
    /// Arranges template `v`, in all the room there is.
    pub(super) fn arrange(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        c: &mut Catalog,
        v: &mut Value,
        lists: &Lists,
    ) {
        ui.horizontal_top(|ui| {
            let size = egui::vec2((ui.available_width() - 300.).max(240.), ui.available_height());
            let size = size.max(egui::vec2(240., 360.));
            let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Template"));
            ui.painter().rect_filled(rect, 4., theme::PANEL);
            let mut a = std::mem::take(&mut self.arranging);
            if self.scene.is_some() {
                self.look_round(ui, &r, &mut a);
            }
            if let Some(stand) = &self.scene {
                let camera = self.arranged_from(&a, rect);
                let shown = Shown {
                    camera: &camera,
                    rect,
                };
                a.pointer(&r, c, stand, &shown, v, lists);
                a.keys(ui, v);
                let next = a.shown_next(c.slug(), stand, &shown, r.hover_pos());
                if next != a.ghost {
                    stand.lawn.ghost(super::preview::gathered(c, &next).0);
                    a.ghost = next;
                }
                self.picture(ui, rect, shared, camera);
                a.paint(&ui.painter_at(rect), stand, &shown, v);
            }
            let corner = egui::Rect::from_min_size(rect.min + egui::Vec2::splat(8.), egui::vec2(110., 30.));
            if ui.place(corner, egui::Button::new("Fit in view")).clicked() {
                a.view = None;
            }
            ui.painter().text(
                rect.left_bottom() + egui::vec2(10., -8.),
                egui::Align2::LEFT_BOTTOM,
                "Scroll to zoom. Drag the lawn to look around, or with the right button to turn.",
                egui::FontId::proportional(13.),
                theme::MUTED,
            );
            ui.add_space(8.);
            egui::ScrollArea::vertical()
                .id_salt("template tools")
                .show(ui, |ui| {
                    ui.vertical(|ui| a.panel(ui, c, self.scene.as_ref(), v, lists));
                });
            self.arranging = a;
        });
    }

    /// Turns and zooms the view, and fits it where it isn't yet.
    fn look_round(&mut self, ui: &egui::Ui, r: &egui::Response, a: &mut Arranging) {
        if a.view.is_none() {
            let Some(stand) = &self.scene else { return };
            a.view = Some((
                Vec3::from(stand.aim),
                super::preview::away(stand.size.max(ROOM_FT)),
            ));
            (self.angle, self.elevation) = (0.45, 0.6);
        }
        if r.dragged_by(PointerButton::Secondary) || r.dragged_by(PointerButton::Middle) {
            self.angle += r.drag_delta().x * 0.01;
            self.elevation = (self.elevation + r.drag_delta().y * 0.01).clamp(0.05, 1.55);
        }
        if let (true, Some((_, away))) = (r.hovered(), &mut a.view) {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            *away = (*away / ((scroll * 0.004).exp() * zoom)).clamp(5., 900.);
        }
    }

    fn arranged_from(&self, a: &Arranging, rect: egui::Rect) -> Camera {
        let (aim, away) = a.view.unwrap_or((Vec3::ZERO, 20.));
        let mut camera = self.turned_round(aim, away);
        camera.aspect = rect.aspect_ratio();
        camera
    }
}
