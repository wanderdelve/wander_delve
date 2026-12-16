//! The water tools on the screen: Lake, River, Channel, Shallows, Pools and Touch up water. A lake's
//! outline, or a river's or channel's line, sets it on the ground as it's laid, dragged and set
//! otherwise, each time from the ground as it was before, till it's kept (`replace_stroke`); a
//! small window says how it measures up.

use egui::{Color32, Key, Modifiers, Slider};
use wanderdelve_edit::ops::Op;
use wanderdelve_edit::pools;
use wanderdelve_edit::water::Kind;
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen, kind_name};
use crate::editor::brush::{Tool, radii};
use crate::editor::view::{View, distance};
use crate::editor::water_tool::{Touch, lake_says, river_says};

const SHORE: Color32 = Color32::from_rgb(120, 200, 255);
const REFUSED: Color32 = Color32::from_rgb(255, 80, 64);
/// How far apart the arrows along a river's line are, and how big each is, points.
const ARROW_EVERY_PX: f32 = 90.0;
const ARROW_PX: f32 = 7.0;
/// How far apart the ground's looked at within a river's reach for the highest, feet.
const ALONG_FT: f64 = 16.0;

impl EditScreen {
    /// The tool chosen's settings. A change works the water out again.
    pub(super) fn water_tools(&mut self, ui: &mut egui::Ui) {
        let tool = self.brush.tool;
        let w = &mut self.water;
        let mut changed = false;
        let slide = |ui: &mut egui::Ui, v: &mut f64, range, step, label: &str| {
            ui.add(Slider::new(v, range).step_by(step).text(label)).changed()
        };
        match tool {
            Tool::Lake | Tool::River => {
                let (mut level, [low, high]) = (w.level, w.range);
                let slider = Slider::new(&mut level, low..=high)
                    .step_by(0.25)
                    .text("Level (ft)");
                if ui.add_enabled(w.ready(), slider).changed() {
                    (w.level, w.level_set) = (level, true);
                    changed = true;
                }
            }
            _ => {}
        }
        match tool {
            Tool::Lake => {
                let was = w.kind;
                egui::ComboBox::from_label("Kind")
                    .selected_text(kind_name(w.kind))
                    .show_ui(ui, |ui| {
                        for kind in [Kind::Lake, Kind::Pond, Kind::Swamp] {
                            ui.selectable_value(&mut w.kind, kind, kind_name(kind));
                        }
                    });
                changed |= was != w.kind;
                ui.add_enabled(w.ready(), egui::Button::selectable(w.picking, "Pick the hollow"))
                    .on_hover_text("Then click the hollow to fill, in place of the lowest inside")
                    .clicked()
                    .then(|| w.picking = !w.picking);
            }
            Tool::River => {
                changed |= slide(ui, &mut w.reach, 8.0..=200.0, 4.0, "Reach (ft)");
                changed |= slide(ui, &mut w.speed, 0.5..=15.75, 0.25, "Speed (ft/s)");
                let dug = ui.checkbox(&mut w.digs_bed, "Dig its bed").changed();
                if w.digs_bed {
                    changed |= slide(ui, &mut w.bed, 1.0..=20.0, 1.0, "Bed under its level (ft)");
                }
                changed |= dug;
            }
            Tool::Channel => {
                changed |= slide(ui, &mut w.width, 4.0..=60.0, 2.0, "Width (ft)");
                changed |= slide(ui, &mut w.depth, 0.5..=20.0, 0.5, "Depth (ft)");
            }
            Tool::Shallows => {
                slide(
                    ui,
                    &mut w.shelf_width,
                    100.0..=5000.0,
                    50.0,
                    "Out from the shore (ft)",
                );
                changed |= slide(ui, &mut w.shelf_depth, 1.0..=60.0, 1.0, "Depth at the shore (ft)");
                changed |= slide(ui, &mut w.shelf_fade, 0.0..=3000.0, 50.0, "Fade at the edge (ft)");
            }
            Tool::Pools => {
                let (least, most) = radii(self.across);
                let most = most.clamp(least + 1.0, pools::MOST_RADIUS_FT.max(least + 1.0));
                ui.add(
                    Slider::new(&mut self.brush.radius, least..=most)
                        .logarithmic(true)
                        .fixed_decimals(0)
                        .text("Size (ft)"),
                );
                ui.add(Slider::new(&mut w.pools, 1..=40).text("Pools"));
                ui.add(
                    Slider::new(&mut w.pool_size, pools::SIZES_FT)
                        .step_by(4.0)
                        .text("Pool size (ft)"),
                );
                let name = |k: Option<Kind>| k.map_or("What suits the biome", kind_name);
                egui::ComboBox::from_label("Kind")
                    .selected_text(name(w.pool_kind))
                    .show_ui(ui, |ui| {
                        for kind in [None, Some(Kind::Pond), Some(Kind::Swamp)] {
                            ui.selectable_value(&mut w.pool_kind, kind, name(kind));
                        }
                    });
            }
            _ => {
                for touch in Touch::ALL {
                    ui.selectable_value(&mut w.touch, touch, touch.name());
                }
                ui.add(
                    Slider::new(&mut w.touch_radius, 4.0..=64.0)
                        .step_by(4.0)
                        .text("Size (ft)"),
                );
                if w.touch == Touch::Run {
                    ui.add(
                        Slider::new(&mut w.touch_speed, 0.25..=15.75)
                            .step_by(0.25)
                            .text("Speed (ft/s)"),
                    );
                }
            }
        }
        if changed && tool != Tool::Shallows {
            self.work_water();
        }
        if matches!(tool, Tool::Pools | Tool::Touch) {
            return;
        }
        let ready = self.water.ready();
        if tool == Tool::Shallows {
            let shelve = ui
                .add_enabled(ready, egui::Button::new("Raise the sea floor"))
                .on_disabled_hover_text("Click three points round the shallows first");
            if shelve.clicked() {
                let op = self.water.shallows();
                self.do_water(&op, "There's no sea floor inside to raise.");
            }
        } else if ui
            .add_enabled(ready && !self.water.refused, egui::Button::new("Done (Enter)"))
            .on_hover_text("Leave it as it is, to draw another")
            .clicked()
        {
            self.keep_water();
        }
        if matches!(tool, Tool::Lake | Tool::River)
            && ui
                .add_enabled(ready, egui::Button::new("Dry what's there"))
                .on_hover_text("Takes away the water there in place of setting it")
                .clicked()
        {
            let op = match tool {
                Tool::Lake => Op::Lake(self.water.lake(None, true)),
                _ => Op::River(self.water.river(None, true)),
            };
            self.do_water(&op, "There's no water there to dry.");
        }
        let laid = !self.water.shape.is_empty();
        if ui.add_enabled(laid, egui::Button::new("Clear points")).clicked() {
            self.drop_water();
        }
    }

    /// Does `op` in place of what's live, as one change, and starts over, saying `nothing` if it
    /// changed nothing.
    fn do_water(&mut self, op: &Op, nothing: &str) {
        let Some(editing) = &mut self.editing else { return };
        let done = editing.replace_stroke(Some(op));
        editing.end_stroke();
        match done {
            Ok(n) => {
                self.water.start_over(self.brush.tool);
                if n == 0 {
                    self.water.says = nothing.into();
                }
            }
            Err(e) => self.water.refuse(&e),
        }
    }

    /// Leaves the water being set as it is, to undo as one change, and starts over.
    pub(super) fn keep_water(&mut self) {
        if !self.water.shape.is_empty()
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
        self.water.start_over(self.brush.tool);
    }

    /// Takes away the water being set, and starts over.
    fn drop_water(&mut self) {
        if let Some(editing) = &mut self.editing {
            self.problem = editing.replace_stroke(None).err();
        }
        self.water.start_over(self.brush.tool);
    }

    /// Works out the water the line or outline asks for from the ground as it was before, and sets
    /// it there.
    fn work_water(&mut self) {
        let (tool, w) = (self.brush.tool, &mut self.water);
        let Some(editing) = &mut self.editing else { return };
        w.worked.clone_from(&w.shape.points);
        w.forget();
        if tool == Tool::Shallows {
            return;
        }
        if let Err(e) = editing.replace_stroke(None) {
            return w.refuse(&e);
        }
        if !w.ready() {
            return;
        }
        let op = match tool {
            Tool::Lake => {
                let ground = match editing.measure_lake(&w.lake(None, false)) {
                    Ok(m) => m,
                    Err(e) => return w.refuse(&e),
                };
                let (Some(low), Some(high)) = (ground.lowest, ground.highest) else {
                    return w.refuse("there's no ground there");
                };
                w.set_range(low, high, (ground.rim.unwrap_or(high) - 1.0).max(low + 1.0));
                let lake = w.lake(Some(w.level), false);
                match editing.measure_lake(&lake) {
                    Ok(m) => w.says = lake_says(&m),
                    Err(e) => return w.refuse(&e),
                }
                Op::Lake(lake)
            }
            Tool::River => {
                let start = match editing.measure_river(&w.river(None, false)) {
                    Ok(m) => m.level,
                    Err(e) => return w.refuse(&e),
                };
                let low = start - wanderdelve_edit::river::OVER_LOWEST_FT;
                let high = highest_within(&w.shape.points, w.reach, |at| {
                    editing.terrain().height_at(at[0], at[1])
                });
                w.set_range(low, high.unwrap_or(low), start);
                let river = w.river(Some(w.level), false);
                let m = match editing.measure_river(&river) {
                    Ok(m) => m,
                    Err(e) => return w.refuse(&e),
                };
                w.says = river_says(&m, w.digs_bed);
                (w.headless, w.footless) = (m.head.is_none(), m.foot.is_none());
                if m.fall.is_some()
                    && let Ok(objects) = editing.objects()
                {
                    let shapes = objects.fall_shapes();
                    if !w.fall_shape.as_ref().is_some_and(|s| shapes.contains(s)) {
                        w.fall_shape = shapes.into_iter().next();
                    }
                    w.fall = w
                        .fall_shape
                        .as_ref()
                        .and_then(|s| editing.fall_at(&river, s).ok());
                }
                Op::River(river)
            }
            _ => w.channel(),
        };
        if let Err(e) = editing.replace_stroke(Some(&op)) {
            w.refuse(&e);
        }
    }

    /// The window saying how what's drawn measures up, with the fall a river can have at its foot.
    pub(super) fn water_window(&mut self, ctx: &egui::Context) {
        let Some(rect) = self.view_rect.filter(|_| self.brush.tool.waters()) else {
            return;
        };
        if self.water.says.is_empty() && !self.water.picking {
            return;
        }
        let (mut again, mut place) = (false, false);
        egui::Window::new(self.brush.tool.name())
            .id(egui::Id::unique("water"))
            .collapsible(false)
            .resizable(false)
            .fixed_pos(rect.left_top() + egui::vec2(12.0, 12.0))
            .default_width(300.0)
            .show(ctx, |ui| {
                let w = &mut self.water;
                if w.picking {
                    ui.label("Click the hollow to fill.");
                    return;
                }
                let warns = w.refused || w.headless || w.footless;
                let said = egui::RichText::new(&w.says);
                ui.label(if warns { said.color(REFUSED) } else { said });
                if w.fall.is_none() {
                    return;
                }
                let shapes = self.editing.as_mut().and_then(|e| e.objects().ok());
                let shapes = shapes.map(|o| o.fall_shapes()).unwrap_or_default();
                let held = w.fall_shape.clone().unwrap_or_default();
                egui::ComboBox::from_label("Shape of fall")
                    .selected_text(&held)
                    .show_ui(ui, |ui| {
                        for shape in shapes {
                            let shown = shape.clone();
                            again |= ui
                                .selectable_value(&mut w.fall_shape, Some(shape), shown)
                                .changed();
                        }
                    });
                place = ui
                    .button("Place the fall")
                    .on_hover_text("Keeps the river, and stands the fall shown at its foot")
                    .clicked();
            });
        if again {
            self.work_water();
        }
        if place && let Some(fall) = self.water.fall.take() {
            self.keep_water();
            let editing = self.editing.as_mut().expect("open");
            self.problem = editing.place_object(fall).err();
            editing.end_stroke();
        }
    }

    /// Enter keeps what's drawn.
    pub(super) fn water_keys(&mut self, ui: &egui::Ui) {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
            && self.water.ready()
            && !self.water.refused
            && self.brush.tool != Tool::Shallows
        {
            self.keep_water();
        }
    }

    /// Escape: stops picking a hollow, or takes back the last point. False when there was neither.
    pub(super) fn water_escape(&mut self) -> bool {
        if std::mem::take(&mut self.water.picking) {
            return true;
        }
        let took = self.water.shape.take_last();
        if took {
            self.work_water();
        }
        took
    }

    /// The tool's presses and drags over the view; `back`, a right click, takes back a point.
    pub(super) fn water_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
        (hovered, back): (bool, bool),
    ) {
        let tool = self.brush.tool;
        let Some(editing) = self.editing.as_mut().filter(|_| tool.waters()) else {
            return;
        };
        let hit = pointer.ground.map(|p| [f64::from(p.x), f64::from(p.z)]);
        let pressed = pointer.pressed && hovered;
        let w = &mut self.water;
        match tool {
            Tool::Pools => {
                if let (true, Some(at)) = (pressed, hit) {
                    let op = w.scatter(at, self.brush.radius);
                    w.forget();
                    match editing.apply(&op) {
                        Ok(0) => w.says = "No pool fits there.".into(),
                        Ok(_) => {}
                        Err(e) => w.refuse(&e),
                    }
                    editing.end_stroke();
                }
            }
            Tool::Touch => {
                let mut ops = Vec::new();
                if let (true, Some(at)) = (pressed, hit) {
                    w.forget();
                    ops.extend(w.touch_down(at));
                } else if let (true, Some(at)) = (pointer.down, hit) {
                    ops = w.touch_to(at);
                }
                for op in ops {
                    // Where there's no water it's refused, which is said once the drag's done.
                    w.did |= match editing.apply(&op) {
                        Ok(n) => n > 0 || matches!(op, Op::WaterFlow { .. }),
                        Err(_) => false,
                    };
                }
                if !pointer.down && w.touch_up() {
                    editing.end_stroke();
                    if !w.did {
                        w.says = match w.touch {
                            Touch::Wet => "Nothing to wet: it only spreads water already in the same 64 ft square, where the ground's under its level.",
                            Touch::Dry => "There's no water there to dry.",
                            Touch::Run => "Nothing to set running: drag over water, the way it should run. The sea stays still.",
                            Touch::Still => "There's no running water there.",
                        }
                        .into();
                    }
                }
            }
            _ if w.picking => {
                if let (true, Some(at)) = (pressed, hit) {
                    w.hollow = Some(at);
                    w.picking = false;
                    self.work_water();
                }
            }
            _ => {
                let view = Seen {
                    camera,
                    rect,
                    editing,
                };
                match pointer.at {
                    Some(at) if pressed => w.shape.press(&view, [at.x, at.y], hit),
                    _ if pointer.released => w.shape.release(),
                    _ if pointer.down => w.shape.drag_to(hit),
                    _ if back => {
                        w.shape.take_last();
                    }
                    _ => {}
                }
                if w.shape.points != w.worked {
                    self.work_water();
                }
                self.ghosts.extend(self.water.fall.clone());
            }
        }
    }

    /// Draws the line or outline over the view: a river's with arrows the way it runs, and its ends
    /// red where there's no water to start or end in.
    pub(super) fn draw_water(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        let w = &self.water;
        let Some(editing) = self.editing.as_ref().filter(|_| self.brush.tool.waters()) else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let colour = if w.refused { REFUSED } else { SHORE };
        w.shape
            .draw(painter, &view, pointer.filter(|_| !w.picking), colour);
        let dark = egui::Stroke::new(1.5, Color32::from_black_alpha(200));
        if let Some(p) = w.hollow.and_then(|at| view.screen(at, view.ground(at))) {
            painter.circle(egui::pos2(p[0], p[1]), 6.0, Color32::WHITE, dark);
        }
        if !w.shape.open {
            return;
        }
        let spots: Vec<_> = (0..w.shape.points.len())
            .map(|i| w.shape.on_screen(&view, i))
            .collect();
        for pair in spots.windows(2) {
            if let [Some(a), Some(b)] = pair {
                arrows(painter, *a, *b, colour);
            }
        }
        let ends = [(w.headless, spots.first()), (w.footless, spots.last())];
        for (dry, spot) in ends {
            if let (true, Some(Some(p))) = (dry, spot) {
                painter.circle(egui::pos2(p[0], p[1]), 7.0, REFUSED, dark);
            }
        }
    }
}

/// The highest ground within `reach` ft of the line through `points`, feet.
fn highest_within(points: &[[f64; 2]], reach: f64, height: impl Fn([f64; 2]) -> Option<f64>) -> Option<f64> {
    let mut highest = None;
    let across = (2.0 * reach / ALONG_FT).ceil() as usize;
    for w in points.windows(2) {
        let way = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let far = way[0].hypot(way[1]).max(1e-9);
        let steps = (far / ALONG_FT).ceil() as usize;
        for (k, n) in (0..=steps).flat_map(|k| (0..=across).map(move |n| (k, n))) {
            let t = k as f64 / steps.max(1) as f64;
            let off = (n as f64 / across as f64 * 2.0 - 1.0) * reach / far;
            let at = [
                w[0][0] + way[0] * t - way[1] * off,
                w[0][1] + way[1] * t + way[0] * off,
            ];
            if let Some(h) = height(at) {
                highest = Some(highest.map_or(h, |was: f64| was.max(h)));
            }
        }
    }
    highest
}

/// Arrowheads from `a` to `b` on the screen, at least one, each pointing the way it goes.
fn arrows(painter: &egui::Painter, a: [f32; 2], b: [f32; 2], colour: Color32) {
    let far = distance(a, b);
    if far < ARROW_PX * 3.0 {
        return;
    }
    let way = egui::vec2((b[0] - a[0]) / far, (b[1] - a[1]) / far) * ARROW_PX;
    let count = (far / ARROW_EVERY_PX).ceil();
    for k in 0..count as usize {
        let t = (k as f32 + 0.5) / count;
        let at = egui::pos2(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        let points = vec![at + way, at - way + way.rot90(), at - way - way.rot90()];
        painter.add(egui::Shape::convex_polygon(points, colour, egui::Stroke::NONE));
    }
}

#[cfg(test)]
mod tests;
