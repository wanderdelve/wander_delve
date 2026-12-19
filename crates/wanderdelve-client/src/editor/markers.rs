//! Markers on the ground, as the Graveyards and Arrivals tools edit them: a click on the ground
//! adds one, a click on one picks it, dragging it moves it, and an arrival's facing handle, a grip
//! out along the way it faces, turns it.

use super::view::{View, distance};

/// How near a marker, on the screen, a press takes it, points.
pub const GRAB_PX: f32 = 12.0;
/// How far out its facing handle's grip is, points.
pub const FACING_PX: f32 = 48.0;
/// How far the pointer moves before a press on a marker drags it, points.
const DRAG_PX: f32 = 4.0;

/// A marker: its record's id, name, place on the ground, and for an arrival, the way it faces,
/// radians, 0 facing +z.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    pub name: String,
    pub at: [f64; 2],
    /// A height of its own, ft, or None on the ground.
    pub y: Option<f64>,
    pub yaw: Option<f64>,
}

impl Marker {
    /// The height it's shown at in `view`.
    pub fn height(&self, view: &dyn View) -> f64 {
        self.y.unwrap_or_else(|| view.ground(self.at))
    }
}

/// What of a marker's held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Body,
    Facing,
}

/// What a press, drag or release does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Adds one at [x, z].
    Add([f64; 2]),
    /// Moves marker `id` to [x, z].
    Move(String, [f64; 2]),
    /// Turns marker `id` to face `yaw`.
    Face(String, f64),
    /// A drag's over: the change it made is one to undo.
    Done,
}

/// The tool's state: the marker picked, what's held of it and where the press was, and the name
/// the next one takes.
#[derive(Default)]
pub struct Markers {
    pub picked: Option<String>,
    holding: Option<(Grip, [f32; 2], bool)>,
    pub name: String,
}

/// The way from `at` toward `to`, as a yaw: 0 faces +z.
pub fn yaw_toward(at: [f64; 2], to: [f64; 2]) -> f64 {
    (to[0] - at[0]).atan2(to[1] - at[1])
}

/// Where marker `m`'s facing grip is on the ground, at height `y`, in `view`.
pub fn facing_end(m: &Marker, y: f64, view: &dyn View) -> Option<[f64; 2]> {
    let yaw = m.yaw?;
    let out = view.feet_per_point(m.at, y) * f64::from(FACING_PX);
    Some([m.at[0] + yaw.sin() * out, m.at[1] + yaw.cos() * out])
}

/// The marker of `markers` under `pointer` on the screen, and what of it: a facing grip first.
pub fn under(markers: &[Marker], pointer: [f32; 2], view: &dyn View) -> Option<(String, Grip)> {
    let mut best: Option<(f32, String, Grip)> = None;
    for m in markers {
        let y = m.height(view);
        let grips = [(Some(m.at), Grip::Body), (facing_end(m, y, view), Grip::Facing)];
        for (at, grip) in grips {
            let Some(s) = at.and_then(|at| view.screen(at, y)) else {
                continue;
            };
            // A facing grip wins a tie, so it's never lost under its marker.
            let d = distance(s, pointer) - if grip == Grip::Facing { 0.5 } else { 0.0 };
            if d <= GRAB_PX && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, m.id.clone(), grip));
            }
        }
    }
    best.map(|(_, id, grip)| (id, grip))
}

impl Markers {
    /// A press at `pointer` on the screen, over the ground at `ground`: picks the marker there
    /// and holds it, or adds one on the ground.
    pub fn press(
        &mut self,
        markers: &[Marker],
        pointer: [f32; 2],
        ground: Option<[f64; 2]>,
        view: &dyn View,
    ) -> Option<Act> {
        if let Some((id, grip)) = under(markers, pointer, view) {
            self.picked = Some(id);
            self.holding = Some((grip, pointer, false));
            return None;
        }
        ground.map(Act::Add)
    }

    /// The pointer's at `pointer` with the button down, over the ground at `ground`: what's held
    /// follows it, once it's moved a little.
    pub fn drag(&mut self, markers: &[Marker], pointer: [f32; 2], ground: Option<[f64; 2]>) -> Option<Act> {
        let (grip, from, moving) = self.holding.as_mut()?;
        if !*moving && distance(*from, pointer) < DRAG_PX {
            return None;
        }
        *moving = true;
        let id = self.picked.clone()?;
        let to = ground?;
        Some(match grip {
            Grip::Body => Act::Move(id, to),
            Grip::Facing => {
                let m = markers.iter().find(|m| m.id == id)?;
                Act::Face(id, yaw_toward(m.at, to))
            }
        })
    }

    /// The button's let go: a drag that moved something is done.
    pub fn release(&mut self) -> Option<Act> {
        let (_, _, moved) = self.holding.take()?;
        moved.then_some(Act::Done)
    }

    /// Whether a marker's held.
    pub fn holding(&self) -> bool {
        self.holding.is_some()
    }
}
