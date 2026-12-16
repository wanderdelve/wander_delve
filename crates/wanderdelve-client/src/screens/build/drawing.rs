//! One floor of a plan from above, or its roofs, and the tools that draw on it: pieces added and cut,
//! walls, openings, rooms, the entrance, and stairs and passages to other floors. Whatever's drawn
//! goes straight in the plan.
mod canvas;
mod decor;
mod marks;
mod panel;
mod stories;
#[cfg(test)]
mod tests;

use super::{Value, json};
use crate::theme;
use egui::{Key, PointerButton, Pos2, Vec2};
use wanderdelve_edit::plan_marks::{Spot, spot_near};
use wanderdelve_edit::{
    plan_hull::Within,
    plan_moves::{self, Climb, Grip, anchor_at, doorstep, slope_dragged, write_plan},
    plan_problems::{Problem, problems},
    plan_shapes::{
        Handle, bend, line_along, moved_piece, piece_handles, reshape_within, resized_piece, unwall,
    },
    plan_stories::top_floor,
    plan_tools::{
        Part, Slide, WallAt, add_opening, new_opening, opening_near, part_at, roof_at, room_at, slid_opening,
        snapped, wall_near,
    },
    plan_walls::{Point, number, wall_point},
};
use wanderdelve_render::structures::cuts::Recipes;

use canvas::{DRAWN, PICKED};
use wanderdelve_ground::StructureLooks;

pub(super) use panel::{Lists, Picture, amount, find_in};

/// How near the pointer a wall has to be to pick it, feet.
const PICK_FT: f64 = 1.5;
/// How near the pointer a corner or handle has to be to take it, points on screen.
const SNAP_PX: f64 = 10.;
/// How far the pointer can stray in a click, points on screen.
const CLICK_PX: f64 = 4.;
/// How many points a foot spans, at the least and the most.
const SCALE: std::ops::RangeInclusive<f64> = 1.0..=80.;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Tool {
    #[default]
    Select,
    Rectangle,
    Circle,
    Outline,
    Wall,
    Opening,
    Room,
    Entrance,
    Stairs,
    Passage,
    Move,
    Object,
    Light,
    Mark,
}

/// What's being drawn or dragged.
#[derive(Clone, PartialEq, Debug)]
enum Drag {
    /// A rectangle, circle or wall, from where it began.
    New(Point),
    Piece {
        index: usize,
        handle: Option<Handle>,
        from: Point,
    },
    /// A curved wall, by its middle.
    Bend(WallAt),
    /// A new opening, from how far along its wall it began.
    Cut(WallAt, f64),
    Slide(WallAt, usize, Slide),
    /// Stairs, by one of their grips.
    Grip(usize, Grip),
    /// The whole floor, or a roof, from where it's held.
    Floor(Point),
    Roof(usize, Point),
    /// Something built in, or a light, from where it's held.
    Object(usize, Point),
    Light(usize, Point),
    /// A mark, from where on its wall it's held.
    Mark(WallAt, usize, Spot),
    View,
}

pub(super) struct Drawing {
    /// The floor shown, by its id.
    floor: String,
    /// Another shown faint behind it, to line things up by.
    behind: String,
    centre: Point,
    /// Points a foot spans, none till the floor's been fitted in the view.
    scale: Option<f64>,
    tool: Tool,
    /// What a piece drawn does: add floor, cut it away or open a hole.
    op: &'static str,
    opening: &'static str,
    /// Stairs or a ramp, and how they climb.
    slope: (&'static str, Climb),
    /// Whether it's the roofs that are shown, over the top floor.
    roofs: bool,
    roof: &'static str,
    arming: decor::Arming,
    /// The looks the plan wears.
    looks: Option<&'static StructureLooks>,
    /// The doorway a passage starts from: its floor and its middle.
    from: Option<(String, Point)>,
    /// What's wrong with the plan, and the plan that's so of.
    problems: (Value, Vec<Problem>),
    picked: Option<Part>,
    /// What a click on what's picked already goes on to, and where it was pressed.
    next: Option<(Point, Option<Part>)>,
    /// The corners clicked so far of an outline or a room.
    chain: Vec<Point>,
    drag: Option<Drag>,
    /// Where the pointer is, exactly, and on the grid or what it snaps to.
    pointer: Option<(Point, Point)>,
    rect: egui::Rect,
    note: Option<String>,
    /// How far what's been drawn has moved everything about the anchor.
    pub moved: [f64; 3],
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            floor: String::new(),
            behind: String::new(),
            centre: [0.; 2],
            scale: None,
            tool: Tool::Select,
            op: "add",
            opening: "doorway",
            slope: ("stairs", Climb::Straight),
            roofs: false,
            roof: "gable",
            arming: Default::default(),
            looks: None,
            from: None,
            problems: Default::default(),
            picked: None,
            next: None,
            chain: vec![],
            drag: None,
            pointer: None,
            rect: egui::Rect::NOTHING,
            note: None,
            moved: [0.; 3],
        }
    }
}

fn number_at(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or_default()
}

impl Drawing {
    /// Lets go of everything, as after an undo, when what was held may be gone.
    pub fn let_go(&mut self) {
        self.escape();
        self.picked = None;
    }

    /// Puts the view back where it was before what was drawn, which didn't go in the plan, and says
    /// why not.
    pub fn refused(&mut self, why: String) {
        let by = std::mem::take(&mut self.moved);
        self.centre = [self.centre[0] - by[0], self.centre[1] - by[2]];
        self.let_go();
        self.note = Some(why);
    }

    /// Lets go of what's being drawn, or what's picked. Gives whether there was either.
    pub fn escape(&mut self) -> bool {
        let begun = self.drag.take().is_some() | self.from.take().is_some() | !self.chain.is_empty();
        self.chain.clear();
        begun || self.picked.take().is_some()
    }

    /// Where the floor shown is in the plan. The ground floor, till one's picked.
    fn index(&self, plan: &Value) -> Option<usize> {
        let floors = plan["floors"].as_array()?;
        if self.roofs {
            let top = top_floor(plan)?;
            return floors.iter().position(|f| f["id"] == top["id"]);
        }
        let at = |id: &Value| floors.iter().position(|f| &f["id"] == id);
        at(&json!(self.floor))
            .or_else(|| at(&plan["ground"]))
            .or((!floors.is_empty()).then_some(0))
    }

    fn show_floor(&mut self, id: &str) {
        self.floor = id.into();
        if self.roofs {
            self.roofs = false;
            self.tool = Tool::Select;
        }
        self.let_go();
    }

    fn take_up(&mut self, tool: Tool) {
        self.tool = tool;
        self.from = None;
        self.chain.clear();
        self.drag = None;
        self.note = None;
    }

    /// Changes the plan and writes it out, or says why it can't be changed so.
    fn change(
        &mut self,
        plan: &mut Value,
        change: impl FnOnce(&mut Value, usize) -> Result<(), String>,
    ) -> bool {
        let Some(n) = self.index(plan) else { return false };
        let looks = self.looks;
        let mut next = plan.clone();
        let done = change(&mut next, n).and_then(|()| write_plan(&mut next, plan, looks));
        match done {
            Ok(moved) => {
                self.follow(moved);
                self.note = None;
                *plan = next;
                true
            }
            Err(why) => {
                self.note = Some(why);
                false
            }
        }
    }

    /// Changes the pieces or lines of the floor shown.
    fn shape(&mut self, plan: &mut Value, change: impl FnOnce(&mut Value)) -> bool {
        let looks = self.looks;
        self.change(plan, |plan, n| {
            let within = Within::of(plan, &plan["floors"][n], looks)?;
            reshape_within(&mut plan["floors"][n], within.as_ref(), change)
        })
    }

    /// Keeps the view on what it was on once everything's moved.
    fn follow(&mut self, by: [f64; 3]) {
        self.centre = [self.centre[0] + by[0], self.centre[1] + by[2]];
        for (total, by) in self.moved.iter_mut().zip(by) {
            *total += by;
        }
    }

    fn feet(&self, p: Pos2) -> Point {
        let d = (p - self.rect.center()) / self.scale.unwrap_or(1.) as f32;
        [self.centre[0] + d.x as f64, self.centre[1] + d.y as f64]
    }

    fn screen(&self, p: Point) -> Pos2 {
        let d = [p[0] - self.centre[0], p[1] - self.centre[1]].map(|v| v * self.scale.unwrap_or(1.));
        self.rect.center() + Vec2::new(d[0] as f32, d[1] as f32)
    }

    /// How many feet `SNAP_PX` spans.
    fn reach(&self) -> f64 {
        SNAP_PX / self.scale.unwrap_or(1.)
    }

    /// Takes the floor shown in whole.
    fn fit(&mut self, plan: &Value) {
        let bounds = self
            .index(plan)
            .and_then(|n| plan_moves::floor_bounds(&plan["floors"][n]));
        let [x0, z0, x1, z1] = bounds.unwrap_or([-20., -30., 20., 10.]);
        self.centre = [(x0 + x1) / 2., (z0 + z1) / 2.];
        let size = self.rect.size();
        let fits = (size.x as f64 / (x1 - x0 + 16.)).min(size.y as f64 / (z1 - z0 + 16.));
        self.scale = Some(fits.clamp(*SCALE.start(), 24.));
    }

    /// Draws the plan with its tools beside it, `recipes` finding the definitions of its objects.
    pub fn draw(&mut self, ui: &mut egui::Ui, plan: &mut Value, lists: &Lists, recipes: Recipes<'_>) {
        self.looks = lists.looks;
        ui.horizontal_top(|ui| {
            let size = egui::vec2((ui.available_width() - 300.).max(240.), ui.available_height());
            let size = size.max(egui::vec2(240., 360.));
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Floor plan"));
            self.rect = rect;
            if self.scale.is_none() {
                self.fit(plan);
            }
            self.input(ui, &response, plan);
            if self.problems.0 != *plan {
                self.problems = (plan.clone(), problems(plan, lists.looks, recipes));
            }
            ui.painter().rect_filled(rect, 4., theme::PANEL);
            self.paint(&ui.painter_at(rect), plan, lists);
            let corner = egui::Rect::from_min_size(rect.min + Vec2::splat(8.), egui::vec2(110., 30.));
            if ui.place(corner, egui::Button::new("Fit in view")).clicked() {
                self.scale = None;
            }
            ui.painter().text(
                rect.left_bottom() + egui::vec2(10., -8.),
                egui::Align2::LEFT_BOTTOM,
                "Scroll to zoom. Drag with the right button to look around.",
                egui::FontId::proportional(13.),
                theme::MUTED,
            );
            ui.add_space(8.);
            egui::ScrollArea::vertical().id_salt("plan tools").show(ui, |ui| {
                ui.vertical(|ui| self.panel(ui, plan, lists));
            });
        });
    }

    fn input(&mut self, ui: &mut egui::Ui, r: &egui::Response, plan: &mut Value) {
        self.pointer = None;
        let Some(n) = self.index(plan) else { return };
        if let Some(at) = r.hover_pos() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let by = (scroll as f64 * 0.004).exp() * zoom as f64;
            if by != 1. {
                // Toward what's under the pointer.
                let held = self.feet(at);
                let scale = self.scale.unwrap_or(1.) * by;
                self.scale = Some(scale.clamp(*SCALE.start(), *SCALE.end()));
                let now = self.feet(at);
                self.centre = [0, 1].map(|k| self.centre[k] + held[k] - now[k]);
            }
        }
        let others = [PointerButton::Secondary, PointerButton::Middle];
        if self.drag == Some(Drag::View) || others.iter().any(|b| r.dragged_by(*b)) {
            let d = r.drag_delta() / self.scale.unwrap_or(1.) as f32;
            self.centre = [self.centre[0] - d.x as f64, self.centre[1] - d.y as f64];
        }
        let at = r.hover_pos().or(self.drag.as_ref().and(r.interact_pointer_pos()));
        if let Some(at) = at {
            let exact = self.feet(at);
            let floor = &plan["floors"][n];
            self.pointer = Some((exact, snapped(floor, exact, self.reach())));
        }
        let (pressed, released) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released()));
        if let Some((exact, p)) = self.pointer {
            if pressed && r.hovered() {
                self.press(plan, n, exact, p);
            }
            if released {
                self.release(plan, n, exact, p);
            }
        }
        if released {
            self.drag = None;
        }
        if self.picked.is_some() && !ui.ctx().egui_wants_keyboard_input() {
            let delete = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, Key::Delete)
                    || i.consume_key(egui::Modifiers::NONE, Key::Backspace)
            });
            if delete {
                self.remove_picked(plan);
            }
        }
    }

    fn press(&mut self, plan: &mut Value, n: usize, exact: Point, p: Point) {
        self.note = None;
        self.next = None;
        if self.roofs && self.tool == Tool::Select {
            self.picked = roof_at(plan, exact).map(Part::Roof);
            self.drag = Some(match self.picked {
                Some(Part::Roof(k)) => Drag::Roof(k, p),
                _ => Drag::View,
            });
            return;
        }
        let floor = &plan["floors"][n];
        let reach = self.reach();
        match self.tool {
            Tool::Rectangle | Tool::Circle | Tool::Wall | Tool::Stairs => self.drag = Some(Drag::New(p)),
            Tool::Move => self.drag = Some(Drag::Floor(p)),
            Tool::Passage => self.join(plan, exact),
            Tool::Object | Tool::Light => self.furnish(plan, n, exact),
            Tool::Mark => self.put_mark(plan, n, exact),
            Tool::Opening => {
                self.drag = wall_near(plan, n, exact, PICK_FT, true).map(|(at, along)| Drag::Cut(at, along));
            }
            Tool::Entrance => {
                if let Some(at) = doorstep(plan, exact, reach) {
                    let ground = plan["ground"].as_str().unwrap_or_default().to_owned();
                    let mut by = [0.; 3];
                    self.change(plan, |plan, _| {
                        by = anchor_at(plan, at, &ground);
                        Ok(())
                    });
                    self.follow(by);
                }
            }
            Tool::Outline | Tool::Room => {
                if self.tool == Tool::Room
                    && self.chain.is_empty()
                    && let Some(k) = room_at(floor, exact)
                {
                    self.picked = Some(Part::Room(k));
                    return;
                }
                self.corner(plan, p);
            }
            Tool::Select => {
                let near = |q: Point| (q[0] - exact[0]).hypot(q[1] - exact[1]) <= reach;
                if let Some(at) = self.picked_curve(plan)
                    && near(wall_point(at.of(plan).unwrap_or(&Value::Null), 0.5))
                {
                    self.drag = Some(Drag::Bend(at));
                    return;
                }
                if let Some(Part::Piece(index)) = self.picked
                    && let Some(piece) = floor["pieces"].get(index)
                    && let Some((handle, _)) = piece_handles(piece).into_iter().find(|h| near(h.1))
                {
                    self.drag = Some(Drag::Piece {
                        index,
                        handle: Some(handle),
                        from: p,
                    });
                    return;
                }
                if let Some(grip) = self.grip_at(plan, exact, reach) {
                    self.drag = Some(grip);
                    return;
                }
                // What's picked already is dragged, and only a click goes on to what's under it.
                let (under, round) = self.under(plan, n, exact);
                let was = under.iter().position(|part| self.picked == Some(*part));
                if let Some(k) = was {
                    let next = under.get(k + 1).or(under.first().filter(|_| round));
                    self.next = Some((exact, next.copied()));
                } else {
                    self.picked = under.first().copied();
                }
                self.drag = match self.picked {
                    Some(Part::Piece(index)) => Some(Drag::Piece {
                        index,
                        handle: None,
                        from: p,
                    }),
                    Some(Part::Opening(at, k)) => {
                        let o = &at.of(plan).unwrap_or(&Value::Null)["openings"][k];
                        let (from, width) = (number_at(o, "along"), number_at(o, "width"));
                        opening_near(plan, n, exact, PICK_FT).map(|(_, _, along)| {
                            let end = reach.clamp(0.6, (width / 3.).max(0.6));
                            let how = if (along - from).abs() <= end {
                                Slide::Near
                            } else if (along - from - width).abs() <= end {
                                Slide::Far
                            } else {
                                Slide::From(along)
                            };
                            Drag::Slide(at, k, how)
                        })
                    }
                    Some(Part::Object(k)) => Some(Drag::Object(k, exact)),
                    Some(Part::Light(k)) => Some(Drag::Light(k, exact)),
                    Some(Part::Mark(at, k)) => {
                        spot_near(plan, n, exact, self.looks).map(|from| Drag::Mark(at, k, from))
                    }
                    Some(_) => None,
                    None => Some(Drag::View),
                };
            }
        }
    }

    /// Clicks another corner of an outline or a room, closing it where the first is.
    fn corner(&mut self, plan: &mut Value, p: Point) {
        if self.chain.last() == Some(&p) {
            self.chain.clear();
            return;
        }
        if self.chain.first() != Some(&p) || self.chain.len() < 3 {
            self.chain.push(p);
            return;
        }
        let outline = json!(
            std::mem::take(&mut self.chain)
                .iter()
                .map(|c| c.map(number))
                .collect::<Vec<_>>()
        );
        if self.roofs {
            self.add_roof(plan, outline);
        } else if self.tool == Tool::Room {
            let mut at = 0;
            let drawn = self.change(plan, |plan, n| {
                let f = &mut plan["floors"][n];
                if !f["rooms"].is_array() {
                    f["rooms"] = json!([]);
                }
                let rooms = f["rooms"].as_array_mut().ok_or("no rooms")?;
                rooms.push(json!({"outline": outline}));
                at = rooms.len() - 1;
                Ok(())
            });
            if drawn {
                self.picked = Some(Part::Room(at));
            }
        } else {
            self.add_piece(plan, json!({"op": self.op, "outline": outline}));
        }
    }

    fn add_piece(&mut self, plan: &mut Value, piece: Value) {
        let mut at = 0;
        let added = self.shape(plan, |f| {
            if let Some(pieces) = f["pieces"].as_array_mut() {
                pieces.push(piece);
                at = pieces.len() - 1;
            }
        });
        if added {
            self.picked = Some(Part::Piece(at));
        }
    }

    /// The rectangle or circle drawn from `a` to `b`, once it's big enough to be one.
    fn new_piece(&self, a: Point, b: Point) -> Option<Value> {
        if self.tool == Tool::Rectangle {
            let sides = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
            return (a[0] != b[0] && a[1] != b[1]).then(|| json!({"op": self.op, "rect": sides.map(number)}));
        }
        let r = (b[0] - a[0]).hypot(b[1] - a[1]).round();
        let circle = [a[0], a[1], r].map(number);
        (self.tool == Tool::Circle && r >= 1.).then(|| json!({"op": self.op, "circle": circle}))
    }

    /// A piece as it's being dragged to `p`.
    fn dragged_piece(piece: &Value, handle: Option<Handle>, from: Point, p: Point) -> Value {
        match handle {
            Some(h) => resized_piece(piece, h, p),
            None => moved_piece(piece, [p[0] - from[0], p[1] - from[1]]),
        }
    }

    /// The opening being cut from `from` to `to` ft along a wall, if it fits.
    fn new_cut(&self, plan: &Value, n: usize, at: WallAt, from: f64, to: f64) -> Option<Value> {
        let floors = &plan["floors"];
        let (keeper, onto) = (&floors[at.floor]["id"], &floors[n]["id"]);
        new_opening(at.of(plan)?, self.opening, from, to, keeper, onto)
    }

    /// What's at `p` to pick, the first first, and whether a click on the last picks the first again.
    fn under(&self, plan: &Value, n: usize, p: Point) -> (Vec<Part>, bool) {
        let mut out = self.marks_under(plan, n, p);
        let mut last = None;
        while let Some(part) = part_at(plan, n, p, PICK_FT, last) {
            if out.contains(&part) {
                return (out, true);
            }
            out.push(part);
            last = Some(part);
        }
        (out, false)
    }

    fn release(&mut self, plan: &mut Value, n: usize, exact: Point, p: Point) {
        if let Some((at, next)) = self.next.take()
            && (at[0] - exact[0]).hypot(at[1] - exact[1]) * self.scale.unwrap_or(1.) < CLICK_PX
        {
            self.drag = None;
            self.picked = next;
            return;
        }
        match self.drag.take() {
            Some(Drag::New(a)) if self.tool == Tool::Wall => {
                if a != p {
                    self.shape(plan, |f| {
                        let line = json!({"from": a.map(number), "to": p.map(number)});
                        match f.get_mut("lines").and_then(Value::as_array_mut) {
                            Some(lines) => lines.push(line),
                            None => f["lines"] = json!([line]),
                        }
                    });
                }
            }
            Some(Drag::New(a)) if self.tool == Tool::Stairs => self.add_slope(plan, a, p),
            Some(Drag::New(a)) => {
                if let Some(piece) = self.new_piece(a, p) {
                    if self.roofs {
                        let [x0, z0, x1, z1] = [0, 1, 2, 3].map(|k| piece["rect"][k].clone());
                        let corners = json!([[x0, z0], [x1, z0], [x1, z1], [x0, z1]]);
                        self.add_roof(plan, corners);
                    } else {
                        self.add_piece(plan, piece);
                    }
                }
            }
            Some(Drag::Grip(k, grip)) => {
                self.change(plan, |plan, _| {
                    let dragged = slope_dragged(plan, &plan["connections"][k], grip, p);
                    plan["connections"][k] = dragged;
                    Ok(())
                });
            }
            Some(Drag::Floor(from)) if from != p => {
                let by = [p[0] - from[0], 0., p[1] - from[1]];
                self.move_floor(plan, by, 0);
            }
            Some(ref held @ (Drag::Object(_, from) | Drag::Light(_, from))) if from != exact => {
                self.put_down(plan, n, held, exact);
            }
            Some(Drag::Mark(at, k, from)) => self.move_mark(plan, n, (at, k, from), exact),
            Some(Drag::Roof(k, from)) if from != p => {
                self.change(plan, |plan, _| {
                    let roof = &mut plan["roofs"][k];
                    *roof = moved_piece(roof, [p[0] - from[0], p[1] - from[1]]);
                    Ok(())
                });
            }
            Some(Drag::Piece { index, handle, from }) if handle.is_some() || from != p => {
                self.shape(plan, |f| {
                    let piece = &mut f["pieces"][index];
                    *piece = Self::dragged_piece(piece, handle, from, p);
                });
            }
            Some(Drag::Bend(at)) => {
                if let Some(w) = at.of(plan).cloned() {
                    self.shape(plan, |f| bend(f, &w, p));
                    self.pick_wall(plan, n, &w);
                }
            }
            Some(Drag::Cut(at, from)) => {
                let to = along_wall(plan, at, exact);
                match self.new_cut(plan, n, at, from, to) {
                    Some(o) => {
                        let mut k = 0;
                        let cut = self.change(plan, |plan, _| {
                            k = add_opening(at.of_mut(plan).ok_or("no wall there")?, o);
                            Ok(())
                        });
                        if cut {
                            self.picked = Some(Part::Opening(at, k));
                        }
                    }
                    None => self.note = Some("It doesn't fit there.".into()),
                }
            }
            Some(Drag::Slide(at, k, how)) => {
                let to = along_wall(plan, at, exact);
                let wall = at.of(plan);
                if let Some(o) = wall.and_then(|w| slid_opening(w, k, how, to))
                    && how != Slide::From(to)
                {
                    self.change(plan, |plan, _| {
                        at.of_mut(plan).ok_or("no wall there")?["openings"][k] = o;
                        Ok(())
                    });
                }
            }
            _ => {}
        }
    }

    /// Picks the wall that now runs between the ends `w` had, after a change to it.
    fn pick_wall(&mut self, plan: &Value, n: usize, w: &Value) {
        let walls = plan["floors"][n]["walls"].as_array();
        let ends = |v: &Value| [v["from"].clone(), v["to"].clone()];
        let [a, b] = ends(w);
        self.picked = walls
            .and_then(|all| {
                all.iter()
                    .position(|x| ends(x) == [a.clone(), b.clone()] || ends(x) == [b.clone(), a.clone()])
            })
            .map(|wall| Part::Wall(WallAt { floor: n, wall }));
    }

    /// The picked wall, if it's a curve its floor can bend.
    fn picked_curve(&self, plan: &Value) -> Option<WallAt> {
        let Some(Part::Wall(at)) = self.picked else {
            return None;
        };
        let n = self.index(plan)?;
        let line = line_along(&plan["floors"][n], at.of(plan)?)?;
        (at.floor == n && line["curved"] == true).then_some(at)
    }

    fn remove_picked(&mut self, plan: &mut Value) {
        match self.picked {
            Some(Part::Piece(k)) => {
                self.shape(plan, |f| {
                    if let Some(pieces) = f["pieces"].as_array_mut().filter(|p| k < p.len()) {
                        pieces.remove(k);
                    }
                });
            }
            Some(Part::Wall(at)) => {
                if self.index(plan) != Some(at.floor) {
                    self.note = Some(
                        "The floor under this one keeps that wall. Show it to take the wall away.".into(),
                    );
                    return;
                }
                if let Some(w) = at.of(plan).cloned() {
                    self.shape(plan, |f| unwall(f, &w));
                }
            }
            Some(Part::Opening(at, k)) => {
                self.change(plan, |plan, _| {
                    remove_at(at.of_mut(plan).ok_or("no wall there")?, "openings", k);
                    Ok(())
                });
            }
            Some(Part::Room(k)) => {
                self.change(plan, |plan, n| {
                    remove_at(&mut plan["floors"][n], "rooms", k);
                    Ok(())
                });
            }
            Some(Part::Object(k)) => {
                self.change(plan, |plan, n| {
                    remove_at(&mut plan["floors"][n], "objects", k);
                    Ok(())
                });
            }
            Some(Part::Light(k)) => {
                self.change(plan, |plan, n| {
                    remove_at(&mut plan["floors"][n], "lights", k);
                    Ok(())
                });
            }
            Some(Part::Mark(at, k)) => {
                self.change(plan, |plan, _| {
                    remove_at(at.of_mut(plan).ok_or("no wall there")?, "marks", k);
                    Ok(())
                });
            }
            Some(Part::Connection(k)) => {
                self.change(plan, |plan, _| {
                    remove_at(plan, "connections", k);
                    Ok(())
                });
            }
            Some(Part::Roof(k)) => {
                self.change(plan, |plan, _| {
                    remove_at(plan, "roofs", k);
                    Ok(())
                });
            }
            None => {}
        }
        self.picked = None;
    }
}

/// Takes entry `k` out of a list, and the list too once it's empty.
fn remove_at(v: &mut Value, key: &str, k: usize) {
    if let Some(list) = v[key].as_array_mut().filter(|l| k < l.len()) {
        list.remove(k);
    }
    if v[key].as_array().is_some_and(Vec::is_empty)
        && let Some(o) = v.as_object_mut()
    {
        o.remove(key);
    }
}

/// How far along a wall `p` is, feet.
fn along_wall(plan: &Value, at: WallAt, p: Point) -> f64 {
    at.of(plan)
        .map_or(0., |w| wanderdelve_edit::plan_walls::along(w, p))
}
