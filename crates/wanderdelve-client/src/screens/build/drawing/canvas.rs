//! What the floor plan shows.
use super::{Drag, Drawing, Part, SCALE, Tool, Value, along_wall, number_at};
use crate::theme;
use egui::{Align2, Color32, FontId, Painter, Shape, Stroke};
use wanderdelve_edit::{
    plan_moves::{doorstep, entrance, is_ship},
    plan_shapes::{WallKind, arc_through, off_floor, outlines, piece_handles, piece_ring, pieces_at},
    plan_tools::{slid_opening, wall_near, walls_seen},
    plan_walls::{Point, wall_length, wall_point, wall_points},
};
use wanderdelve_render::structures::shapes::{difference, triangles};

const FLOOR: Color32 = Color32::from_rgb(0x4a, 0x50, 0x5a);
const WALL: Color32 = Color32::from_rgb(0xe2, 0xdc, 0xcb);
const LOW: Color32 = Color32::from_rgb(0xa8, 0x9d, 0x84);
const RAIL: Color32 = Color32::from_rgb(0xb0, 0x8a, 0x5a);
pub(super) const WRONG: Color32 = Color32::from_rgb(0xe0, 0x41, 0x3a);
pub(super) const PICKED: Color32 = Color32::from_rgb(0xff, 0x6a, 0x5a);
pub(super) const DRAWN: Color32 = Color32::from_rgb(0xff, 0xd5, 0x4a);
pub(super) const ROOM: Color32 = Color32::from_rgb(0x7a, 0xa0, 0xff);
pub(super) const DOOR: Color32 = Color32::from_rgb(0xd0, 0x8a, 0x3e);
const GLASS: Color32 = Color32::from_rgb(0x7f, 0xc4, 0xe8);
pub(super) const WAY_IN: Color32 = Color32::from_rgb(0x3f, 0xe0, 0x6a);

impl Drawing {
    pub(super) fn line(&self, painter: &Painter, points: &[Point], stroke: impl Into<Stroke>) {
        let points = points.iter().map(|p| self.screen(*p)).collect();
        painter.add(Shape::line(points, stroke.into()));
    }

    pub(super) fn ring(&self, painter: &Painter, points: &[Point], stroke: impl Into<Stroke>) {
        let points = points.iter().map(|p| self.screen(*p)).collect();
        painter.add(Shape::closed_line(points, stroke.into()));
    }

    pub(super) fn handle(&self, painter: &Painter, p: Point) {
        painter.circle(self.screen(p), 5., Color32::WHITE, (2., PICKED));
    }

    fn grid(&self, painter: &Painter) {
        let scale = self.scale.unwrap_or(*SCALE.start());
        for (step, alpha) in [(1., 10), (8., 34)] {
            if step * scale < 5. {
                continue;
            }
            let (a, b) = (self.feet(self.rect.min), self.feet(self.rect.max));
            let stroke = (1., Color32::from_white_alpha(alpha));
            for n in (a[0] / step).ceil() as i64..=(b[0] / step) as i64 {
                let x = self.screen([n as f64 * step, 0.]).x;
                painter.vline(x, self.rect.y_range(), stroke);
            }
            for n in (a[1] / step).ceil() as i64..=(b[1] / step) as i64 {
                let y = self.screen([0., n as f64 * step]).y;
                painter.hline(self.rect.x_range(), y, stroke);
            }
        }
    }

    pub(super) fn paint(&self, painter: &Painter, plan: &Value) {
        self.grid(painter);
        let Some(n) = self.index(plan) else { return };
        let floor = &plan["floors"][n];
        let scale = self.scale.unwrap_or(1.);
        let (areas, holes) = (outlines(floor, "areas"), outlines(floor, "holes"));
        let mut mesh = egui::Mesh::default();
        for t in difference(&areas, &holes).iter().flat_map(triangles) {
            let i = mesh.vertices.len() as u32;
            for p in t {
                mesh.colored_vertex(self.screen(p), FLOOR);
            }
            mesh.add_triangle(i, i + 1, i + 2);
        }
        painter.add(mesh);
        if self.roofs {
            self.paint_roofs(painter, plan);
            self.paint_chain(painter);
            return;
        }
        if let Some(behind) = wanderdelve_edit::plan_moves::floor(plan, &self.behind) {
            let faint = Color32::from_rgba_unmultiplied(0x9c, 0xc3, 0xe4, 120);
            for ring in outlines(behind, "areas").iter().chain(&outlines(behind, "holes")) {
                self.ring(painter, ring, (1., faint));
            }
            for w in behind["walls"].as_array().into_iter().flatten() {
                self.line(painter, &wall_points(w, 0., 1.), (2., faint));
            }
        }
        for (k, room) in floor["rooms"].as_array().into_iter().flatten().enumerate() {
            let rings = outlines(&super::json!({"o": [room["outline"]]}), "o");
            let Some(ring) = rings.first() else { continue };
            let picked = self.picked == Some(Part::Room(k));
            let stroke = if picked { (3., PICKED) } else { (1.5, ROOM) };
            self.ring(painter, ring, stroke);
            let middle = [0, 1].map(|k| ring.iter().map(|p| p[k]).sum::<f64>() / ring.len() as f64);
            let name = room["name"]
                .as_str()
                .map_or(format!("Room {}", k + 1), Into::into);
            let font = FontId::proportional(13.);
            painter.text(self.screen(middle), Align2::CENTER_CENTER, name, font, ROOM);
        }
        for at in walls_seen(plan, n) {
            let Some(w) = at.of(plan) else { continue };
            let keeper = &plan["floors"][at.floor]["id"];
            let picked = self.picked == Some(Part::Wall(at));
            let (wide, tint) = match WallKind::of(w) {
                WallKind::Full => (w["thickness"].as_f64().unwrap_or(1.), WALL),
                WallKind::Low => (w["thickness"].as_f64().unwrap_or(1.), LOW),
                WallKind::Rail => (0.4, RAIL),
            };
            let wide = (wide * scale).max(2.) as f32;
            let tint = if picked { PICKED } else { tint };
            self.line(painter, &wall_points(w, 0., 1.), (wide, tint));
            // Round ends fill the corners walls meet at.
            for t in [0., 1.] {
                painter.circle_filled(self.screen(wall_point(w, t)), wide / 2., tint);
            }
            if at.floor == n {
                for [a, b] in off_floor(floor, w) {
                    self.line(painter, &wall_points(w, a, b), (wide, WRONG));
                }
            }
            let length = wall_length(w).max(1e-6);
            for (k, o) in w["openings"].as_array().into_iter().flatten().enumerate() {
                if o.get("floor").unwrap_or(keeper) != &floor["id"] {
                    continue;
                }
                let mut o = o.clone();
                let here = self.picked == Some(Part::Opening(at, k));
                if let Some(Drag::Slide(held, i, how)) = self.drag
                    && (held, i) == (at, k)
                    && let Some((exact, _)) = self.pointer
                    && let Some(slid) = slid_opening(w, k, how, along_wall(plan, at, exact))
                {
                    o = slid;
                    let width = number_at(&o, "width");
                    self.says(painter, format!("{width} ft wide"));
                }
                let (from, width) = (number_at(&o, "along"), number_at(&o, "width"));
                let ends = [from / length, (from + width) / length];
                let points = wall_points(w, ends[0], ends[1]);
                self.line(painter, &points, (wide, FLOOR));
                let tint = match o["kind"].as_str() {
                    _ if here => PICKED,
                    Some("window" | "slit") => GLASS,
                    Some("gap") => theme::MUTED,
                    _ => DOOR,
                };
                self.line(painter, &points, ((wide * 0.5).max(2.), tint));
                if here {
                    for t in ends {
                        self.handle(painter, wall_point(w, t));
                    }
                }
            }
        }
        for door in floor["doors"].as_array().into_iter().flatten() {
            let yaw = number_at(door, "yaw");
            let half = door["footprint"]["rect"][0].as_f64().unwrap_or_default() / 2.;
            let at = [door["at"][0].as_f64(), door["at"][1].as_f64()].map(Option::unwrap_or_default);
            let (dx, dz) = (yaw.cos() * half, -yaw.sin() * half);
            let ends = [[at[0] - dx, at[1] - dz], [at[0] + dx, at[1] + dz]];
            self.line(painter, &ends, (2., DOOR));
        }
        for (key, tint) in [("objects", theme::MUTED), ("lights", DRAWN)] {
            for o in floor[key].as_array().into_iter().flatten() {
                if let (Some(x), Some(z)) = (o["at"][0].as_f64(), o["at"][1].as_f64()) {
                    painter.circle_stroke(self.screen([x, z]), 4., (1.5, tint));
                }
            }
        }
        if let Some(door) = entrance(plan).filter(|_| !is_ship(plan) && floor["id"] == plan["ground"]) {
            let at = self.screen([0., 0.]);
            painter.circle_stroke(at, 7., (3., WAY_IN));
            let out = egui::vec2(door.out[0] as f32, door.out[1] as f32);
            painter.arrow(at + out * 10., out * 18., (3., WAY_IN));
        }
        self.paint_joins(painter, plan, n);
        self.paint_picked(painter, plan, floor);
        self.paint_drawn(painter, plan, n);
    }

    fn paint_picked(&self, painter: &Painter, plan: &Value, floor: &Value) {
        let piece = |k: usize| floor["pieces"].get(k);
        if self.drag.is_none() && self.tool == Tool::Select {
            if let Some((exact, _)) = self.pointer
                && let Some(k) = pieces_at(floor, exact).first()
                && self.picked != Some(Part::Piece(*k))
                && let Some(ring) = piece(*k).and_then(|p| piece_ring(p).ok())
            {
                self.ring(painter, &ring, (1., ROOM));
            }
            if let Some(Part::Piece(k)) = self.picked
                && let Some(p) = piece(k)
            {
                self.ring(painter, &piece_ring(p).unwrap_or_default(), (2., PICKED));
                for (_, at) in piece_handles(p) {
                    self.handle(painter, at);
                }
            }
            if let Some(w) = self.picked_curve(plan).and_then(|at| at.of(plan)) {
                self.handle(painter, wall_point(w, 0.5));
            }
        }
    }

    /// Says something beside the pointer.
    pub(super) fn says(&self, painter: &Painter, text: String) {
        if let Some((exact, _)) = self.pointer {
            let at = self.screen(exact) + egui::vec2(14., 14.);
            let galley = painter.layout_no_wrap(text, FontId::proportional(14.), theme::TEXT);
            let back = egui::Rect::from_min_size(at, galley.size()).expand(4.);
            painter.rect_filled(back, 3., theme::BACKGROUND);
            painter.galley(at, galley, theme::TEXT);
        }
    }

    /// Shows where the pointer draws, and the corners clicked so far.
    fn paint_chain(&self, painter: &Painter) {
        let Some((_, p)) = self.pointer else { return };
        use Tool::{Entrance, Move, Opening, Passage, Select};
        if !matches!(self.tool, Select | Opening | Entrance | Passage | Move) {
            painter.circle_filled(self.screen(p), 3.5, DRAWN);
        }
        let mut chain = self.chain.clone();
        for c in &chain {
            painter.circle_filled(self.screen(*c), 4., DRAWN);
        }
        if !chain.is_empty() {
            chain.push(p);
            self.line(painter, &chain, (2., DRAWN));
        }
    }

    fn paint_drawn(&self, painter: &Painter, plan: &Value, n: usize) {
        self.paint_chain(painter);
        let Some((exact, p)) = self.pointer else { return };
        let floor = &plan["floors"][n];
        let shown = |piece: &Value| {
            let tint = if piece["op"] == "add" { DRAWN } else { PICKED };
            self.ring(painter, &piece_ring(piece).unwrap_or_default(), (2., tint));
            if let Some(size) = size_of(piece) {
                self.says(painter, size);
            }
        };
        match &self.drag {
            Some(Drag::New(a)) if self.tool == Tool::Wall => {
                self.line(painter, &[*a, p], (3., DRAWN));
                let length = (p[0] - a[0]).hypot(p[1] - a[1]);
                self.says(painter, format!("{} ft", (length * 10.).round() / 10.));
            }
            Some(Drag::New(_)) if self.tool == Tool::Stairs => {}
            Some(Drag::New(a)) => {
                if let Some(piece) = self.new_piece(*a, p) {
                    shown(&piece);
                }
            }
            Some(Drag::Piece { index, handle, from }) => {
                if let Some(piece) = floor["pieces"].get(*index) {
                    shown(&Self::dragged_piece(piece, *handle, *from, p));
                }
            }
            Some(Drag::Bend(at)) => {
                if let Some(w) = at.of(plan) {
                    let ends = [wall_point(w, 0.), wall_point(w, 1.)];
                    let arc = arc_through(ends[0], ends[1], p);
                    let bent = super::json!({"from": ends[0], "to": ends[1], "arc": arc});
                    self.line(painter, &wall_points(&bent, 0., 1.), (3., DRAWN));
                    self.says(painter, format!("{}°", arc.abs()));
                }
            }
            Some(Drag::Cut(at, from)) => {
                self.cut(painter, plan, n, (*at, *from), along_wall(plan, *at, exact))
            }
            None if self.tool == Tool::Opening => {
                if let Some((at, along)) = wall_near(plan, n, exact, super::PICK_FT, true) {
                    self.cut(painter, plan, n, (at, along), along);
                }
            }
            None if self.tool == Tool::Entrance => {
                if let Some(at) = doorstep(plan, exact, self.reach()) {
                    painter.circle_filled(self.screen(at), 5., WAY_IN);
                }
            }
            _ => {}
        }
    }

    /// Shows the opening that would go from one place to another along a wall, or that none would.
    fn cut(&self, painter: &Painter, plan: &Value, n: usize, (at, from): (super::WallAt, f64), to: f64) {
        let Some(w) = at.of(plan) else { return };
        match self.new_cut(plan, n, at, from, to) {
            Some(o) => {
                let (along, width) = (number_at(&o, "along"), number_at(&o, "width"));
                let length = wall_length(w).max(1e-6);
                let points = wall_points(w, along / length, (along + width) / length);
                self.line(painter, &points, (5., DRAWN));
                self.says(painter, format!("{width} ft"));
            }
            None => self.line(painter, &wall_points(w, 0., 1.), (3., WRONG)),
        }
    }
}

/// A piece's size in words.
pub(super) fn size_of(piece: &Value) -> Option<String> {
    let n = |v: &Value| v.as_f64().unwrap_or_default();
    if let Some(r) = piece["rect"].as_array().filter(|r| r.len() == 4) {
        return Some(format!("{} × {} ft", n(&r[2]) - n(&r[0]), n(&r[3]) - n(&r[1])));
    }
    let r = piece["circle"].get(2)?;
    Some(format!("{} ft across", n(r) * 2.))
}
