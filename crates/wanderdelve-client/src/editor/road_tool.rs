//! The Roads tool's clicks and drags, apart from the screen. A road is drawn by its pins and
//! routed between them. Clicks on the ground lay a new road's pins, and Enter, or a click on its
//! last pin, keeps it. A click on a road picks it; the picked road's pins drag, a press on its line
//! adds a pin there, and a pin clicked can be taken away.

use super::view::{View, distance};

/// How near a pin or a road's line, on the screen, a press takes it, points.
pub const NEAR_PX: f32 = 8.0;
/// How far the pointer moves before a press on a pin drags it, points.
const DRAG_PX: f32 = 3.0;

/// A road as the tool sees it: its id, the line it runs along, and its pins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub id: String,
    pub points: Vec<[f64; 2]>,
    pub pins: Vec<[f64; 2]>,
}

/// What a click, release or key asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Routes a road through these pins and keeps it: road `id` again, or a new one.
    Keep(Option<String>, Vec<[f64; 2]>),
}

/// A pin held: which, where the press was, and whether it's moved.
#[derive(Clone, Debug)]
struct Grab {
    pin: usize,
    from: [f32; 2],
    moved: bool,
}

/// The tool's state.
#[derive(Default)]
pub struct RoadTool {
    /// The road picked, and its pin picked.
    pub picked: Option<String>,
    pub pin: Option<usize>,
    /// A new road's pins as they're laid.
    pub draft: Option<Vec<[f64; 2]>>,
    /// The picked road's pins as they're dragged.
    pub moving: Option<Vec<[f64; 2]>>,
    grab: Option<Grab>,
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

/// The segment of `points` nearest `px` on the screen within NEAR_PX: the index of its start.
fn on_line(points: &[[f64; 2]], px: [f32; 2], view: &dyn View) -> Option<usize> {
    let shown: Vec<Option<[f32; 2]>> = points.iter().map(|&p| view.screen(p, view.ground(p))).collect();
    (1..shown.len())
        .filter_map(|k| {
            let (a, b) = (shown[k - 1]?, shown[k]?);
            Some((k - 1, to_segment(px, a, b)))
        })
        .filter(|&(_, d)| d <= NEAR_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// The pin of `pins` nearest `px` on the screen within NEAR_PX.
fn on_pin(pins: &[[f64; 2]], px: [f32; 2], view: &dyn View) -> Option<usize> {
    pins.iter()
        .enumerate()
        .filter_map(|(i, &p)| view.screen(p, view.ground(p)).map(|s| (i, distance(s, px))))
        .filter(|&(_, d)| d <= NEAR_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

impl RoadTool {
    /// Picks road `id`, or none.
    pub fn pick(&mut self, id: Option<String>) {
        self.picked = id;
        self.pin = None;
        self.moving = None;
        self.grab = None;
    }

    /// The pins a route's wanted for now: the draft's, or the picked road's as they're dragged.
    pub fn wanted(&self) -> Option<&Vec<[f64; 2]>> {
        self.draft
            .as_ref()
            .or(self.moving.as_ref())
            .filter(|p| p.len() >= 2)
    }

    /// A press at `px` on the screen, over the ground at `hit`.
    pub fn press(
        &mut self,
        roads: &[Line],
        px: [f32; 2],
        hit: Option<[f64; 2]>,
        view: &dyn View,
    ) -> Option<Act> {
        if let Some(draft) = &mut self.draft {
            if on_pin(&draft[draft.len() - 1..], px, view).is_some() {
                return self.close();
            }
            draft.extend(hit);
            return None;
        }
        if let Some(road) = self
            .picked
            .as_ref()
            .and_then(|id| roads.iter().find(|r| &r.id == id))
        {
            if let Some(i) = on_pin(&road.pins, px, view) {
                self.pin = Some(i);
                self.grab = Some(Grab {
                    pin: i,
                    from: px,
                    moved: false,
                });
                return None;
            }
            if let (Some(k), Some(hit)) = (on_line(&road.points, px, view), hit) {
                // The new pin goes after the pins at or before the segment pressed.
                let before = road
                    .pins
                    .iter()
                    .filter(|&&p| {
                        road.points[..=k]
                            .iter()
                            .any(|q| (q[0] - p[0]).abs() < 0.5 && (q[1] - p[1]).abs() < 0.5)
                    })
                    .count()
                    .clamp(1, road.pins.len() - 1);
                let mut pins = road.pins.clone();
                pins.insert(before, hit);
                self.moving = Some(pins);
                self.pin = Some(before);
                self.grab = Some(Grab {
                    pin: before,
                    from: px,
                    moved: true,
                });
                return None;
            }
        }
        if let Some(road) = roads.iter().find(|r| on_line(&r.points, px, view).is_some()) {
            self.pick(Some(road.id.clone()));
            return None;
        }
        self.pick(None);
        self.draft = hit.map(|h| vec![h]);
        None
    }

    /// The pointer's at `px` with the button down, over the ground at `hit`.
    pub fn drag(&mut self, roads: &[Line], px: [f32; 2], hit: Option<[f64; 2]>) {
        let Some(grab) = &mut self.grab else { return };
        if !grab.moved && distance(grab.from, px) < DRAG_PX {
            return;
        }
        grab.moved = true;
        let Some(hit) = hit else { return };
        if self.moving.is_none() {
            self.moving = self
                .picked
                .as_ref()
                .and_then(|id| roads.iter().find(|r| &r.id == id))
                .map(|r| r.pins.clone());
        }
        if let Some(p) = self.moving.as_mut().and_then(|m| m.get_mut(grab.pin)) {
            *p = hit;
        }
    }

    /// The button's let go: pins dragged route the road again.
    pub fn release(&mut self) -> Option<Act> {
        let grab = self.grab.take()?;
        if !grab.moved {
            return None;
        }
        Some(Act::Keep(self.picked.clone(), self.moving.clone()?))
    }

    /// Whether the road being drawn has the two pins it needs to keep.
    pub fn close_ready(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| d.len() >= 2)
    }

    /// Keeps the road being drawn, once it has two pins.
    pub fn close(&mut self) -> Option<Act> {
        if self.draft.as_ref().is_none_or(|d| d.len() < 2) {
            return None;
        }
        self.draft.take().map(|pins| Act::Keep(None, pins))
    }

    /// Takes the picked pin away from the picked road, which keeps two at least.
    pub fn remove_pin(&mut self, roads: &[Line]) -> Option<Act> {
        let id = self.picked.clone()?;
        let mut pins = roads.iter().find(|r| r.id == id)?.pins.clone();
        let i = self.pin.take()?;
        if pins.len() <= 2 || i >= pins.len() {
            return None;
        }
        pins.remove(i);
        self.moving = Some(pins.clone());
        Some(Act::Keep(Some(id), pins))
    }

    /// Escape: takes back the last pin laid, or lets the road picked go. False when there was
    /// nothing to do.
    pub fn escape(&mut self) -> bool {
        if let Some(draft) = &mut self.draft {
            draft.pop();
            if draft.is_empty() {
                self.draft = None;
            }
            return true;
        }
        if self.picked.is_some() {
            self.pick(None);
            return true;
        }
        false
    }

    /// Whether a pin's held.
    pub fn holding(&self) -> bool {
        self.grab.is_some()
    }
}
