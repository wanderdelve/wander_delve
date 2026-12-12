//! The ridge tool's clicks and drags, on the screen: click, click, click to lay points, a right
//! click or Escape to stop; a point clicked to select it, dragged to move it, dropped on a
//! neighbour to take it away; a crest clicked to add a point on it; a selected point's ring
//! clicked to grow a crest from it; a selected peak's handle above it dragged to raise or lower
//! it, and each of its crests' side handles dragged in or out to steepen or soften that side.

use super::ridge::{Ridge, Side};

/// How near a handle the pointer has to be to take it, points.
pub const HANDLE_PX: f32 = 8.0;
/// How far out a selected point's ring is, points.
pub const RING_PX: f32 = 17.0;
/// How far over a selected peak its height handle is, points.
pub const HEIGHT_PX: f32 = 32.0;
/// How near a crest a click has to be to add a point on it, points.
const CREST_PX: f32 = 6.0;
/// How far the pointer moves before a press on a point drags it, points.
const DRAG_PX: f32 = 3.0;

/// What the tool needs of the view: where places show on the screen, the ground there before the
/// ridge, and how many feet a point covers at a place.
pub trait View {
    /// Where x, z at height `y` shows on the screen, points; None behind the camera.
    fn screen(&self, at: [f64; 2], y: f64) -> Option<[f32; 2]>;
    /// The ground's height before the ridge, feet.
    fn ground(&self, at: [f64; 2]) -> f64;
    /// How many feet one point of the screen covers at x, z at height `y`.
    fn feet_per_point(&self, at: [f64; 2], y: f64) -> f64;
}

/// What a press, drag or release did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing for the ground.
    Nothing,
    /// The ridge changed: raise it again.
    Changed,
    /// The ridge there was is done with, and a new one started.
    NewRidge,
}

/// What's being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    /// Point `i`, from where the press was, moving once past `DRAG_PX`.
    Point { i: usize, from: [f32; 2], moving: bool },
    /// Point `i`'s height, from what it was and where the press was.
    Height { i: usize, from: f64, y: f32 },
    /// Crest `c`'s side `side` near point `i`.
    Side { c: usize, i: usize, side: Side },
}

/// The ridge tool.
#[derive(Clone, Debug, Default)]
pub struct RidgeTool {
    pub ridge: Ridge,
    /// Laying points: Some(the point the next click joins, if any yet).
    pub drawing: Option<Option<usize>>,
    pub selected: Option<usize>,
    drag: Option<Drag>,
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl RidgeTool {
    /// Whether there's a ridge or one being laid.
    pub fn active(&self) -> bool {
        self.drawing.is_some() || !self.ridge.nodes.is_empty()
    }

    /// Where point `i` shows.
    pub fn point_on_screen(&self, view: &dyn View, i: usize) -> Option<[f32; 2]> {
        view.screen(self.ridge.nodes[i].at, self.ridge.height(i))
    }

    /// Where the selected peak's height handle shows.
    pub fn height_handle(&self, view: &dyn View) -> Option<(usize, [f32; 2])> {
        let i = self.selected.filter(|&i| !self.ridge.is_end(i))?;
        let p = self.point_on_screen(view, i)?;
        Some((i, [p[0], p[1] - HEIGHT_PX]))
    }

    /// The selected peak's side handles: each crest at it, which side, and where it shows.
    pub fn side_handles(&self, view: &dyn View) -> Vec<(usize, usize, Side, [f32; 2])> {
        let Some(i) = self.selected.filter(|&i| !self.ridge.is_end(i)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for c in 0..self.ridge.crests.len() {
            let crest = self.ridge.crests[c];
            if crest.a != i && crest.b != i {
                continue;
            }
            for side in [Side::Left, Side::Right] {
                let foot = self.ridge.side_handle(c, i, side, |at| view.ground(at));
                if let Some(p) = view.screen(foot, view.ground(foot)) {
                    out.push((c, i, side, p));
                }
            }
        }
        out
    }

    /// Whether the selected point's ring shows: another crest can start there.
    pub fn ring(&self, view: &dyn View) -> Option<(usize, [f32; 2])> {
        let i = self.selected.filter(|&i| self.ridge.can_branch(i))?;
        Some((i, self.point_on_screen(view, i)?))
    }

    /// The left button pressed at `p` on the screen, over the ground at `hit` (x, z) if any.
    pub fn press(&mut self, view: &dyn View, p: [f32; 2], hit: Option<[f64; 2]>) -> Outcome {
        if self.drawing.is_none() {
            if let Some(&(c, i, side, _)) = self
                .side_handles(view)
                .iter()
                .find(|h| distance(h.3, p) <= HANDLE_PX)
            {
                self.drag = Some(Drag::Side { c, i, side });
                return Outcome::Nothing;
            }
            if let Some((i, at)) = self.height_handle(view)
                && distance(at, p) <= HANDLE_PX
            {
                self.drag = Some(Drag::Height {
                    i,
                    from: self.ridge.nodes[i].height,
                    y: p[1],
                });
                return Outcome::Nothing;
            }
        }
        let on_point = (0..self.ridge.nodes.len())
            .filter_map(|i| Some((i, distance(self.point_on_screen(view, i)?, p))))
            .filter(|&(_, d)| d <= HANDLE_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if self.drawing.is_none() {
            if let Some((i, at)) = self.ring(view)
                && on_point.is_none()
                && (distance(at, p) - RING_PX).abs() <= HANDLE_PX / 2.0 + 2.0
            {
                self.drawing = Some(Some(i));
                return Outcome::Nothing;
            }
            if let Some(i) = on_point {
                self.selected = Some(i);
                self.drag = Some(Drag::Point {
                    i,
                    from: p,
                    moving: false,
                });
                return Outcome::Nothing;
            }
        }
        let Some(at) = hit else {
            return Outcome::Nothing;
        };
        if let Some(from) = self.drawing {
            let ground = view.ground(at);
            let Some(i) = self.ridge.add(at, ground, from) else {
                return Outcome::Nothing;
            };
            self.drawing = Some(Some(i));
            self.selected = None;
            return if self.ridge.op().is_some() {
                Outcome::Changed
            } else {
                Outcome::Nothing
            };
        }
        if let Some((c, t)) = self.crest_near(view, p) {
            let point = {
                let crest = self.ridge.crests[c];
                let (a, b) = (self.ridge.nodes[crest.a].at, self.ridge.nodes[crest.b].at);
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            };
            let i = self.ridge.split(c, t, view.ground(point));
            self.selected = Some(i);
            return Outcome::Changed;
        }
        if self.selected.take().is_some() {
            return Outcome::Nothing;
        }
        // A new ridge, the one there was left as it is.
        let had = !self.ridge.nodes.is_empty();
        let seed = self.ridge.seed;
        let roughness = self.ridge.roughness;
        self.ridge = Ridge {
            roughness,
            seed,
            ..Ridge::default()
        };
        let first = self.ridge.add(at, view.ground(at), None);
        self.drawing = Some(first);
        if had { Outcome::NewRidge } else { Outcome::Nothing }
    }

    /// The crest within `CREST_PX` of `p` on the screen, away from its ends, and how far along.
    fn crest_near(&self, view: &dyn View, p: [f32; 2]) -> Option<(usize, f64)> {
        let mut best: Option<(usize, f64, f32)> = None;
        for (c, crest) in self.ridge.crests.iter().enumerate() {
            let (Some(a), Some(b)) = (
                self.point_on_screen(view, crest.a),
                self.point_on_screen(view, crest.b),
            ) else {
                continue;
            };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length2 = (dx * dx + dy * dy).max(1e-6);
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0);
            let off = distance([a[0] + t * dx, a[1] + t * dy], p);
            let room = HANDLE_PX / length2.sqrt();
            if off <= CREST_PX && t > room && t < 1.0 - room && best.is_none_or(|b| off < b.2) {
                best = Some((c, f64::from(t), off));
            }
        }
        best.map(|(c, t, _)| (c, t))
    }

    /// The pointer moved to `p` with the button held, over the ground at `hit` if any.
    pub fn drag_to(&mut self, view: &dyn View, p: [f32; 2], hit: Option<[f64; 2]>) {
        match self.drag {
            Some(Drag::Point { i, from, moving }) => {
                if !moving && distance(from, p) < DRAG_PX {
                    return;
                }
                self.drag = Some(Drag::Point {
                    i,
                    from,
                    moving: true,
                });
                if let Some(at) = hit {
                    self.ridge.place(i, at, view.ground(at));
                }
            }
            Some(Drag::Height { i, from, y }) => {
                let n = self.ridge.nodes[i];
                let per = view.feet_per_point(n.at, n.height);
                self.ridge.set_height(i, from + f64::from(y - p[1]) * per);
            }
            Some(Drag::Side { c, i, side }) => {
                if let Some(at) = hit {
                    let angle = self.ridge.angle_to(c, i, side, at, view.ground(at));
                    self.ridge.set_side(c, i, side, angle);
                }
            }
            None => {}
        }
    }

    /// The button let go at `p`. A point dropped on one it's joined to is taken away into it.
    pub fn release(&mut self, view: &dyn View, p: [f32; 2]) -> Outcome {
        let Some(drag) = self.drag.take() else {
            return Outcome::Nothing;
        };
        match drag {
            Drag::Point { moving: false, .. } => Outcome::Nothing,
            Drag::Point { i, .. } => {
                let onto = (0..self.ridge.nodes.len()).find(|&j| {
                    j != i
                        && self
                            .point_on_screen(view, j)
                            .is_some_and(|q| distance(q, p) <= HANDLE_PX)
                        && self
                            .ridge
                            .crests
                            .iter()
                            .any(|c| (c.a, c.b) == (i, j) || (c.a, c.b) == (j, i))
                });
                if let Some(j) = onto
                    && self.ridge.merge(i, j)
                {
                    self.selected = Some(if j > i { j - 1 } else { j });
                }
                Outcome::Changed
            }
            Drag::Height { .. } | Drag::Side { .. } => Outcome::Changed,
        }
    }

    /// A right click or Escape: stops laying points, else lets go of the point selected. True
    /// when there was something to stop. A ridge left with no peak is dropped.
    pub fn stop(&mut self) -> (bool, Outcome) {
        if self.drawing.take().is_some() {
            if self.ridge.op().is_none() {
                self.ridge.nodes.clear();
                self.ridge.crests.clear();
                self.selected = None;
                return (true, Outcome::Changed);
            }
            return (true, Outcome::Nothing);
        }
        (self.selected.take().is_some(), Outcome::Nothing)
    }

    /// Done with the ridge: it's left as plain ground.
    pub fn finish(&mut self) {
        let (roughness, seed) = (self.ridge.roughness, self.ridge.seed);
        *self = RidgeTool::default();
        self.ridge.roughness = roughness;
        self.ridge.seed = seed;
    }

    /// What it says to do now.
    pub fn help(&self) -> &'static [&'static str] {
        if self.drawing.is_some() {
            return &[
                "Click to add the next point",
                "Right-click or Escape to stop",
                "The ends sit on the ground; the points between rise 100 ft over it",
            ];
        }
        if let Some(i) = self.selected {
            if self.ridge.is_end(i) {
                return &[
                    "Click the ring to grow a crest from this end",
                    "Drag the point to move it, or onto its neighbour to take it away",
                    "Escape to let go of it",
                ];
            }
            return &[
                "Drag the white handle above the point to raise or lower it",
                "Drag the yellow handles to steepen or soften each side of each crest",
                "Click the ring to branch a crest from here, three at most",
                "Drag the point to move it, or onto its neighbour to take it away",
                "Escape to let go of it",
            ];
        }
        if self.ridge.nodes.is_empty() {
            return &[
                "Click on the ground to start a ridge, then click for each point",
                "Right-click or Escape to stop",
            ];
        }
        &[
            "Click a point to select it, or drag it to move it",
            "Click a crest to add a point on it",
            "Click the ground away from the ridge to start another",
            "It becomes plain ground when you click Done or pick another tool",
        ]
    }
}
