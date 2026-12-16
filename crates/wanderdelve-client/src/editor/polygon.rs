//! A polygon laid on the ground by clicks, for any tool that works on an area: a click lays a
//! point, joined after the last; a point pressed is dragged to move it; a press on an edge adds a
//! point there and drags it; a right click or Escape takes back the last point. Three points or
//! more make a ring, closed from the last back to the first, unless it's `open`: then it's a line.

use super::view::{View, distance};

/// How near a point or an edge the pointer has to be to take it, points.
pub const NEAR_PX: f32 = 8.0;

/// A polygon on the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Polygon {
    /// Its points, x and z in feet, in order.
    pub points: Vec<[f64; 2]>,
    /// It's a line, not closed into a ring.
    pub open: bool,
    /// The point being dragged.
    dragging: Option<usize>,
}

impl Polygon {
    /// The ring it makes, once it has three points.
    pub fn ring(&self) -> Option<Vec<[f64; 2]>> {
        (self.points.len() >= 3).then(|| self.points.clone())
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.dragging = None;
    }

    /// Takes back the last point; false when there was none.
    pub fn take_last(&mut self) -> bool {
        self.dragging = None;
        self.points.pop().is_some()
    }

    /// How many edges join its points.
    fn edges(&self) -> usize {
        match self.points.len() {
            n if n >= 3 && !self.open => n,
            n => n.saturating_sub(1),
        }
    }

    /// Where point `i` shows, on the ground.
    pub fn on_screen(&self, view: &dyn View, i: usize) -> Option<[f32; 2]> {
        let at = self.points[i];
        view.screen(at, view.ground(at))
    }

    /// A press at `at` on the screen, over the ground at `hit`: takes the point there to drag,
    /// adds one on the edge there and takes it, or lays a new point at the end.
    pub fn press(&mut self, view: &dyn View, at: [f32; 2], hit: Option<[f64; 2]>) {
        let n = self.points.len();
        let near = (0..n)
            .filter_map(|i| self.on_screen(view, i).map(|p| (i, distance(p, at))))
            .filter(|&(_, d)| d <= NEAR_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = near {
            self.dragging = Some(i);
            return;
        }
        let Some(hit) = hit else { return };
        let edges = self.edges();
        let on_edge = (0..edges).find(|&i| {
            let (a, b) = (self.on_screen(view, i), self.on_screen(view, (i + 1) % n));
            a.zip(b).is_some_and(|(a, b)| to_segment(at, a, b) <= NEAR_PX)
        });
        let i = on_edge.map_or(n, |i| i + 1);
        self.points.insert(i, hit);
        self.dragging = Some(i);
    }

    /// The pointer moved to `at`, over the ground at `hit`, with the button held.
    pub fn drag_to(&mut self, hit: Option<[f64; 2]>) {
        if let (Some(i), Some(hit)) = (self.dragging, hit) {
            self.points[i] = hit;
        }
    }

    pub fn release(&mut self) {
        self.dragging = None;
    }

    /// Draws it over the view in `colour`: its points, its edges, closed once it's a ring, and a
    /// line from the last point to the pointer, `to`, while it's over the view and nothing's
    /// dragged.
    pub fn draw(
        &self,
        painter: &egui::Painter,
        view: &dyn View,
        to: Option<egui::Pos2>,
        colour: egui::Color32,
    ) {
        let pos = |p: [f32; 2]| egui::pos2(p[0], p[1]);
        let shown: Vec<Option<egui::Pos2>> = (0..self.points.len())
            .map(|i| self.on_screen(view, i).map(pos))
            .collect();
        let n = shown.len();
        let edges = self.edges();
        for i in 0..edges {
            if let (Some(a), Some(b)) = (shown[i], shown[(i + 1) % n]) {
                painter.line_segment([a, b], egui::Stroke::new(2.0, colour));
            }
        }
        if let (Some(Some(last)), Some(to), None) = (shown.last(), to, self.dragging) {
            painter.line_segment(
                [*last, to],
                egui::Stroke::new(1.5, egui::Color32::from_white_alpha(160)),
            );
        }
        let dark = egui::Stroke::new(1.5, egui::Color32::from_black_alpha(200));
        for p in shown.into_iter().flatten() {
            painter.circle(p, 5.0, colour, dark);
        }
    }
}

/// How far `p` is from the segment from `a` to `b`, points.
fn to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    distance(p, [a[0] + dx * t, a[1] + dy * t])
}
