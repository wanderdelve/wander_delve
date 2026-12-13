//! Drawing outlines that never overlap, apart from the screen, as the Zones and Locations tools
//! do. A click outside every outline of its own kind, or on an outline's edge, starts drawing
//! one; its points snap to every outline's points and edges, two clicks on the same outline trace
//! along it, and a click on its first point, or Enter, closes it. A click in one picks it; the
//! picked one's points drag, a press on its edge adds a point there, and a point clicked can be
//! taken away. Labelling a stretch of its edge takes two clicks on it.

use wanderdelve_edit::outlines::{inside, on_outline, perimeter, trace_along};

use super::view::{View, distance};

/// How near a point or edge, on the screen, a click snaps to it, points.
pub const SNAP_PX: f32 = 10.0;
/// How far the pointer moves before a press on a point drags it, points.
const DRAG_PX: f32 = 3.0;

/// The outlines on the Land: those of the tool's own kind, by id, then the others it snaps to.
#[derive(Clone, Debug, Default)]
pub struct Outlines {
    pub own: Vec<(String, Vec<[f64; 2]>)>,
    pub others: Vec<Vec<[f64; 2]>>,
}

impl Outlines {
    fn all(&self) -> impl Iterator<Item = &Vec<[f64; 2]>> {
        self.own.iter().map(|(_, p)| p).chain(&self.others)
    }

    fn outline(&self, id: &str) -> Option<&Vec<[f64; 2]>> {
        self.own.iter().find(|(z, _)| z == id).map(|(_, p)| p)
    }
}

/// Where a click snaps: which outline, of `Outlines::all`, and the spot on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub outline: usize,
    pub at: [f64; 2],
}

/// Where the click at `px` on the screen snaps among `outlines`: the nearest point within
/// SNAP_PX, or else the nearest spot on an edge.
pub fn snap_at(outlines: &Outlines, px: [f32; 2], view: &dyn View) -> Option<Snap> {
    let shown = |p: [f64; 2]| view.screen(p, view.ground(p));
    let mut point: Option<(f32, Snap)> = None;
    let mut edge: Option<(f32, Snap)> = None;
    for (k, points) in outlines.all().enumerate() {
        let n = points.len();
        let on: Vec<Option<[f32; 2]>> = points.iter().map(|&p| shown(p)).collect();
        for i in 0..n {
            let Some(a) = on[i] else { continue };
            let d = distance(a, px);
            if d <= SNAP_PX && point.is_none_or(|b| d < b.0) {
                point = Some((
                    d,
                    Snap {
                        outline: k,
                        at: points[i],
                    },
                ));
            }
            let Some(b) = on[(i + 1) % n] else { continue };
            let (t, d) = along_segment(px, a, b);
            if d <= SNAP_PX && edge.is_none_or(|e| d < e.0) {
                let (p, q) = (points[i], points[(i + 1) % n]);
                let at = [
                    p[0] + (q[0] - p[0]) * f64::from(t),
                    p[1] + (q[1] - p[1]) * f64::from(t),
                ];
                edge = Some((d, Snap { outline: k, at }));
            }
        }
    }
    point.or(edge).map(|(_, s)| s)
}

/// How far along the segment from `a` to `b` the spot nearest `p` is, 0 to 1, and how far `p`
/// is from it, points.
fn along_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (t, distance(p, [a[0] + dx * t, a[1] + dy * t]))
}

/// What a click, drag, release or key does to the Land.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Keeps an outline drawn round these points.
    Add(Vec<[f64; 2]>),
    /// Gives outline `id` these points.
    Reshape(String, Vec<[f64; 2]>),
    /// Labels the stretch of outline `id`'s edge from one spot to another, the way its points run.
    Stretch(String, [f64; 2], [f64; 2]),
}

/// A point of the picked outline held: which, where the press was, and whether it's moved.
#[derive(Clone, Debug)]
struct Grab {
    point: usize,
    from: [f32; 2],
    moved: bool,
}

/// The tool's state.
#[derive(Default)]
pub struct OutlineTool {
    /// The outline picked, and its point picked.
    pub picked: Option<String>,
    pub point: Option<usize>,
    /// The outline being drawn, and where its last point snapped.
    pub draft: Option<Vec<[f64; 2]>>,
    last_snap: Option<Snap>,
    grab: Option<Grab>,
    /// The picked outline's points as it's being dragged.
    pub moving: Option<Vec<[f64; 2]>>,
    /// Labelling a stretch: Some(None) till its first spot's clicked, then Some(that spot).
    pub stretching: Option<Option<[f64; 2]>>,
}

impl OutlineTool {
    /// Picks outline `id`, or none.
    pub fn pick(&mut self, id: Option<String>) {
        self.picked = id;
        self.point = None;
        self.stretching = None;
        self.grab = None;
        self.moving = None;
    }

    /// Starts labelling a stretch of the picked outline's edge.
    pub fn start_stretch(&mut self) {
        if self.picked.is_some() {
            self.stretching = Some(None);
        }
    }

    /// The spot on the picked outline's edge nearest `px` on the screen, within SNAP_PX.
    pub fn edge_spot(&self, outlines: &Outlines, px: [f32; 2], view: &dyn View) -> Option<[f64; 2]> {
        let id = self.picked.as_ref()?;
        let mine = Outlines {
            own: vec![(id.clone(), outlines.outline(id)?.clone())],
            others: Vec::new(),
        };
        snap_at(&mine, px, view).map(|s| s.at)
    }

    /// Whether `px` on the screen is on the picked outline's points or edges.
    pub fn on_picked(&self, outlines: &Outlines, px: [f32; 2], view: &dyn View) -> bool {
        self.edge_spot(outlines, px, view).is_some()
    }

    /// A press at `px` on the screen, over the ground at `hit`.
    pub fn press(
        &mut self,
        outlines: &Outlines,
        px: [f32; 2],
        hit: Option<[f64; 2]>,
        view: &dyn View,
    ) -> Option<Act> {
        if let Some(first) = self.stretching {
            let spot = self.edge_spot(outlines, px, view)?;
            let Some(first) = first else {
                self.stretching = Some(Some(spot));
                return None;
            };
            self.stretching = None;
            let id = self.picked.clone()?;
            let points = outlines.outline(&id)?;
            let round = perimeter(points);
            let (a, b) = (on_outline(points, first).along, on_outline(points, spot).along);
            let forward = (b - a + round) % round <= round / 2.0;
            let (from, to) = if forward { (first, spot) } else { (spot, first) };
            return Some(Act::Stretch(id, from, to));
        }
        if self.draft.is_some() {
            return self.draw_click(outlines, px, hit, view);
        }
        let shown = |p: [f64; 2]| view.screen(p, view.ground(p));
        if let Some(id) = self.picked.clone()
            && let Some(points) = outlines.outline(&id)
        {
            let near = points
                .iter()
                .enumerate()
                .filter_map(|(i, &p)| shown(p).map(|s| (i, distance(s, px))))
                .filter(|&(_, d)| d <= SNAP_PX)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = near {
                self.point = Some(i);
                self.grab = Some(Grab {
                    point: i,
                    from: px,
                    moved: false,
                });
                return None;
            }
            let n = points.len();
            let on_edge = (0..n).find(|&i| {
                let (a, b) = (shown(points[i]), shown(points[(i + 1) % n]));
                a.zip(b)
                    .is_some_and(|(a, b)| along_segment(px, a, b).1 <= SNAP_PX)
            });
            if let (Some(i), Some(hit)) = (on_edge, hit) {
                let mut moving = points.clone();
                moving.insert(i + 1, hit);
                self.moving = Some(moving);
                self.point = Some(i + 1);
                self.grab = Some(Grab {
                    point: i + 1,
                    from: px,
                    moved: true,
                });
                return None;
            }
        }
        let hit = hit?;
        let snap = snap_at(outlines, px, view);
        let within = outlines.own.iter().find(|(_, p)| inside(p, hit));
        if let (Some((id, _)), None) = (within, snap) {
            self.pick(Some(id.clone()));
            return None;
        }
        self.pick(None);
        self.draft = Some(vec![snap.map_or(hit, |s| s.at)]);
        self.last_snap = snap;
        None
    }

    /// A click while drawing: closes the outline on its first point, or adds a point, tracing
    /// along an outline from the last when both snapped to it.
    fn draw_click(
        &mut self,
        outlines: &Outlines,
        px: [f32; 2],
        hit: Option<[f64; 2]>,
        view: &dyn View,
    ) -> Option<Act> {
        let draft = self.draft.as_ref()?;
        let near = |p: [f64; 2]| {
            view.screen(p, view.ground(p))
                .is_some_and(|s| distance(s, px) <= SNAP_PX)
        };
        if draft.last().is_some_and(|&p| near(p)) {
            return None;
        }
        if draft.len() >= 3 && near(draft[0]) {
            return self.close();
        }
        let snap = snap_at(outlines, px, view);
        let add = match (snap, self.last_snap) {
            (Some(s), Some(last)) if s.outline == last.outline => {
                let points = outlines.all().nth(s.outline)?;
                trace_along(points, last.at, s.at)
            }
            (Some(s), _) => vec![s.at],
            (None, _) => hit.into_iter().collect(),
        };
        let draft = self.draft.as_mut()?;
        for p in add {
            // A trace starting on a corner gives it again.
            let same = |q: &[f64; 2]| (p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6;
            if !draft.last().is_some_and(same) {
                draft.push(p);
            }
        }
        self.last_snap = snap;
        None
    }

    /// Closes the outline being drawn, once it has three points.
    pub fn close(&mut self) -> Option<Act> {
        if self.draft.as_ref().is_none_or(|d| d.len() < 3) {
            return None;
        }
        self.last_snap = None;
        self.draft.take().map(Act::Add)
    }

    /// The pointer's at `px` with the button down, over the ground at `hit`.
    pub fn drag(&mut self, outlines: &Outlines, px: [f32; 2], hit: Option<[f64; 2]>) {
        let Some(grab) = &mut self.grab else { return };
        if !grab.moved && distance(grab.from, px) < DRAG_PX {
            return;
        }
        grab.moved = true;
        let (Some(hit), Some(id)) = (hit, &self.picked) else {
            return;
        };
        if self.moving.is_none() {
            self.moving = outlines.outline(id).cloned();
        }
        if let Some(p) = self.moving.as_mut().and_then(|m| m.get_mut(grab.point)) {
            *p = hit;
        }
    }

    /// The button's let go: a point dragged reshapes the outline.
    pub fn release(&mut self) -> Option<Act> {
        let grab = self.grab.take()?;
        let moving = self.moving.take();
        if !grab.moved {
            return None;
        }
        Some(Act::Reshape(self.picked.clone()?, moving?))
    }

    /// Takes the picked point away from the picked outline, which keeps three at least.
    pub fn remove_point(&mut self, outlines: &Outlines) -> Option<Act> {
        let id = self.picked.clone()?;
        let mut points = outlines.outline(&id)?.clone();
        let i = self.point.take()?;
        if points.len() <= 3 || i >= points.len() {
            return None;
        }
        points.remove(i);
        Some(Act::Reshape(id, points))
    }

    /// Escape: stops labelling a stretch, takes back the last point drawn, or lets the outline
    /// picked go. False when there was nothing to do.
    pub fn escape(&mut self) -> bool {
        if self.stretching.take().is_some() {
            return true;
        }
        if let Some(draft) = &mut self.draft {
            draft.pop();
            if draft.is_empty() {
                self.draft = None;
            }
            self.last_snap = None;
            return true;
        }
        if self.picked.is_some() {
            self.pick(None);
            return true;
        }
        false
    }

    /// Whether a point's held.
    pub fn holding(&self) -> bool {
        self.grab.is_some()
    }
}
