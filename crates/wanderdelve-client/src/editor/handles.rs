//! Handles to move and turn things picked, for any tool that picks them: an arrow along each axis
//! from their middle, east, up and south, and a ring round it on the level they stand at. An
//! arrow dragged moves them along it, in quarter feet; the ring dragged turns them about their
//! middle, snapping to `TURN_SNAP_DEG` unless they turn freely, by 64ths of a turn. Where an arrow
//! and the ring are both near the pointer, the arrow's taken.

use super::view::{View, distance};

/// How long the arrows are on the screen, and how far round the ring is from their middle, points.
pub const ARROW_PX: f32 = 80.0;
pub const RING_PX: f32 = 60.0;
/// How near an arrow or the ring the pointer has to be to take it, points.
pub const NEAR_PX: f32 = 8.0;
/// The ring's snap, and the least turn when it turns freely, degrees.
pub const TURN_SNAP_DEG: f64 = 22.5;
pub const FREE_DEG: f64 = 5.625;
/// How many points round the ring is drawn with.
const RING_POINTS: usize = 48;

/// A handle: an arrow along x, y or z (0, 1 or 2), or the ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Arrow(usize),
    Ring,
}

/// What dragging a handle changes since it was last asked: a move by x, y and z in feet, or a turn
/// in degrees, which turns things clockwise seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Move([f64; 3]),
    Turn(f64),
}

/// The handles: whether the ring turns freely, and the one held.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Handles {
    pub free: bool,
    held: Option<Held>,
}

#[derive(Clone, Debug, PartialEq)]
struct Held {
    grip: Grip,
    middle: [f64; 3],
    /// Where the pointer was pressed, on the screen and over the level.
    from: [f32; 2],
    from_level: Option<[f64; 2]>,
    /// How far it's moved or turned so far, in quarter feet or snapped degrees.
    done: [f64; 3],
    turned: f64,
}

/// `v` in quarter feet.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

/// The axis `i` goes along.
fn axis(i: usize) -> [f64; 3] {
    let mut a = [0.0; 3];
    a[i] = 1.0;
    a
}

/// The angle round `middle` of `at`, both x and z, degrees, measured from east toward south.
fn angle(middle: [f64; 3], at: [f64; 2]) -> f64 {
    (at[1] - middle[2]).atan2(at[0] - middle[0]).to_degrees()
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

impl Handles {
    /// Where arrow `i`'s point is on the screen, for things whose middle is `middle`.
    pub fn arrow_end(view: &dyn View, middle: [f64; 3], i: usize) -> Option<[f32; 2]> {
        let length = f64::from(ARROW_PX) * view.feet_per_point([middle[0], middle[2]], middle[1]);
        let a = axis(i);
        let end = [0, 1, 2].map(|k| middle[k] + a[k] * length);
        view.screen([end[0], end[2]], end[1])
    }

    /// The ring's points on the screen, round `middle`.
    pub fn ring_points(view: &dyn View, middle: [f64; 3]) -> Vec<[f32; 2]> {
        let radius = f64::from(RING_PX) * view.feet_per_point([middle[0], middle[2]], middle[1]);
        (0..=RING_POINTS)
            .filter_map(|n| {
                let a = n as f64 / RING_POINTS as f64 * std::f64::consts::TAU;
                let at = [middle[0] + radius * a.cos(), middle[2] + radius * a.sin()];
                view.screen(at, middle[1])
            })
            .collect()
    }

    /// The handle near `at` on the screen, for things whose middle is `middle`: an arrow before
    /// the ring.
    pub fn grip_at(view: &dyn View, middle: [f64; 3], at: [f32; 2]) -> Option<Grip> {
        let mid = view.screen([middle[0], middle[2]], middle[1])?;
        let arrow = (0..3)
            .filter_map(|i| Handles::arrow_end(view, middle, i).map(|end| (i, to_segment(at, mid, end))))
            .filter(|&(_, d)| d <= NEAR_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = arrow {
            return Some(Grip::Arrow(i));
        }
        let ring = Handles::ring_points(view, middle);
        ring.windows(2)
            .any(|w| to_segment(at, w[0], w[1]) <= NEAR_PX)
            .then_some(Grip::Ring)
    }

    /// A press at `at` on the screen: takes the handle there, if any, for things whose middle is
    /// `middle`. Gives whether it took one.
    pub fn press(&mut self, view: &dyn View, middle: [f64; 3], at: [f32; 2]) -> bool {
        let Some(grip) = Handles::grip_at(view, middle, at) else {
            return false;
        };
        self.held = Some(Held {
            grip,
            middle,
            from: at,
            from_level: view.on_level(at, middle[1]),
            done: [0.0; 3],
            turned: 0.0,
        });
        true
    }

    /// Whether a handle's held.
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// The handle held, if any.
    pub fn held(&self) -> Option<Grip> {
        self.held.as_ref().map(|h| h.grip)
    }

    /// The pointer moved to `at` with the button held: what that changes since last asked, if
    /// anything.
    pub fn drag_to(&mut self, view: &dyn View, at: [f32; 2]) -> Option<Change> {
        let free = self.free;
        let held = self.held.as_mut()?;
        let m = held.middle;
        match held.grip {
            Grip::Arrow(1) => {
                let per = view.feet_per_point([m[0], m[2]], m[1]);
                let total = quarter(f64::from(held.from[1] - at[1]) * per);
                let by = total - held.done[1];
                held.done[1] = total;
                (by != 0.0).then_some(Change::Move([0.0, by, 0.0]))
            }
            Grip::Arrow(i) => {
                let (from, now) = (held.from_level?, view.on_level(at, m[1])?);
                let k = if i == 0 { 0 } else { 1 };
                let total = quarter(now[k] - from[k]);
                let by = total - held.done[i];
                held.done[i] = total;
                let mut moved = [0.0; 3];
                moved[i] = by;
                (by != 0.0).then_some(Change::Move(moved))
            }
            Grip::Ring => {
                let (from, now) = (held.from_level?, view.on_level(at, m[1])?);
                let swept = (angle(m, from) - angle(m, now) + 540.0).rem_euclid(360.0) - 180.0;
                let step = if free { FREE_DEG } else { TURN_SNAP_DEG };
                let total = (swept / step).round() * step;
                let by = total - held.turned;
                held.turned = total;
                (by != 0.0).then_some(Change::Turn(by))
            }
        }
    }

    /// Lets go of the handle held. Gives whether it changed anything.
    pub fn release(&mut self) -> bool {
        self.held
            .take()
            .is_some_and(|h| h.done != [0.0; 3] || h.turned != 0.0)
    }

    /// Draws the handles round `middle` over the view: red, green and blue arrows, and the ring,
    /// what's held brighter.
    pub fn draw(&self, painter: &egui::Painter, view: &dyn View, middle: [f64; 3]) {
        let Some(mid) = view.screen([middle[0], middle[2]], middle[1]) else {
            return;
        };
        let pos = |p: [f32; 2]| egui::pos2(p[0], p[1]);
        let held = self.held();
        let ring_colour = match held {
            Some(Grip::Ring) => egui::Color32::WHITE,
            _ => egui::Color32::from_rgb(255, 210, 60),
        };
        let ring = Handles::ring_points(view, middle);
        for w in ring.windows(2) {
            painter.line_segment([pos(w[0]), pos(w[1])], egui::Stroke::new(2.5, ring_colour));
        }
        let colours = [
            egui::Color32::from_rgb(240, 70, 70),
            egui::Color32::from_rgb(90, 220, 90),
            egui::Color32::from_rgb(80, 140, 255),
        ];
        for (i, colour) in colours.into_iter().enumerate() {
            let Some(end) = Handles::arrow_end(view, middle, i) else {
                continue;
            };
            let colour = if held == Some(Grip::Arrow(i)) {
                egui::Color32::WHITE
            } else {
                colour
            };
            painter.arrow(pos(mid), pos(end) - pos(mid), egui::Stroke::new(3.0, colour));
        }
        painter.circle_filled(pos(mid), 4.0, egui::Color32::WHITE);
    }
}
