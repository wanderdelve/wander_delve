//! A dungeon's masses, the second stage of designing it: plain spaces at true scale, each a box or a
//! round, that you can stand in to feel the dungeon's size. A structure or cave mass has a floor and
//! a ceiling; a surface mass, such as a clearing, is open to the sky. Masses that overlap make one
//! space. Markings show where the doors, stairs, ladders and holes between them will go. Each is a
//! record of the dungeon's or the flow's own, kept as `masses` and `mass-marks`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::source::Source;

/// The records a dungeon's masses are.
pub const MASSES: &str = "masses";
/// The records the markings between masses are.
pub const MARKS: &str = "mass-marks";
/// How far outside a mass a point can be and still be in it, ft: a door's mark on its wall, or a
/// hole's on its ceiling.
pub const TOUCHING_FT: f64 = 0.5;
/// A dungeon's wall width, ft, unless its settings say: how far apart masses are put by default.
pub const WALL_WIDTH_FT: f64 = 2.0;
/// How thick a mass's floor is, ft, and its colour.
pub const FLOOR_FT: f64 = 1.0;
pub const FLOOR_COLOR: &str = "#b8b1a2";
/// How many sides a round's outline has when it's drawn or walked.
pub const ROUND_SIDES: usize = 32;

/// The shape of a mass's footprint.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Box,
    Round,
}

/// What a mass is: a building's room, a cave's, or ground open to the sky.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MassType {
    #[default]
    Structure,
    Cave,
    Surface,
}

impl MassType {
    pub const ALL: [(MassType, &'static str); 3] = [
        (MassType::Structure, "structure"),
        (MassType::Cave, "cave"),
        (MassType::Surface, "surface"),
    ];

    /// Its name, as records and commands give it.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map(|(_, n)| *n)
            .unwrap_or_default()
    }

    /// The type called `name`.
    pub fn named(name: &str) -> Result<MassType, String> {
        let found = Self::ALL.iter().find(|(_, n)| *n == name.trim());
        found.map(|(k, _)| *k).ok_or_else(|| {
            let all: Vec<&str> = Self::ALL.iter().map(|(_, n)| *n).collect();
            format!("there's no type of mass {name}: they're {}", all.join(", "))
        })
    }

    fn is_structure(&self) -> bool {
        *self == MassType::Structure
    }
}

/// A mass: a space you stand inside, from its floor up to its ceiling, or up to the sky.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mass {
    pub id: String,
    pub name: String,
    #[serde(rename = "type", default, skip_serializing_if = "MassType::is_structure")]
    pub kind: MassType,
    /// The graph space it's made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<String>,
    /// The name of the structure its draft floor plan goes in; None for the dungeon's usual one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<String>,
    #[serde(default)]
    pub shape: Shape,
    /// The middle of its floor, [x, y, z] in feet. A surface mass's y is the ground's there unless
    /// it's lifted.
    pub at: [f64; 3],
    /// A surface mass lifted to its y, which the ground under it is meant to come up to: what the
    /// terrain is to become, not what it is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lifted: bool,
    /// A box's width along x and depth along z before it turns, ft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 2]>,
    /// A round's radius, ft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    /// From its floor up to its ceiling, ft: 0 for a surface mass, which has none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub height: f64,
    /// Degrees it's turned about its middle, as a structure's placement turns.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f64,
    /// A straight line it's cut along, keeping one side: a round with a strip cut off, or the strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<Cut>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A straight cut across a mass: it keeps what's no further than `at` ft from its middle toward
/// `toward` degrees (0 toward +z, 90 toward +x), so a negative `at` keeps only the far strip.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Cut {
    pub toward: f64,
    pub at: f64,
}

impl Cut {
    /// How far past the cut point (x, z) is, about `middle`: 0 or less where it's kept.
    pub fn past(&self, middle: [f64; 2], [x, z]: [f64; 2]) -> f64 {
        let (sin, cos) = self.toward.to_radians().sin_cos();
        (x - middle[0]) * sin + (z - middle[1]) * cos - self.at
    }
}

fn is_zero(n: &f64) -> bool {
    *n == 0.0
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Mass {
    /// Its floor's corners, [x, z], going round: a box's four, or a round's many, less what its cut
    /// takes off.
    pub fn outline(&self) -> Vec<[f64; 2]> {
        let whole = self.whole_outline();
        match self.cut {
            Some(cut) => clipped(&whole, |p| cut.past([self.at[0], self.at[2]], p)),
            None => whole,
        }
    }

    /// Its floor's corners as if it weren't cut.
    fn whole_outline(&self) -> Vec<[f64; 2]> {
        let [x, _, z] = self.at;
        match self.shape {
            Shape::Round => {
                let r = self.radius.unwrap_or(0.0);
                let step = std::f64::consts::TAU / ROUND_SIDES as f64;
                (0..ROUND_SIDES)
                    .map(|i| {
                        let a = step * i as f64;
                        [x + r * a.cos(), z + r * a.sin()]
                    })
                    .collect()
            }
            Shape::Box => {
                let [w, d] = self.size.unwrap_or([0.0, 0.0]);
                let (hw, hd) = (w / 2.0, d / 2.0);
                let corners = [[-hw, -hd], [hw, -hd], [hw, hd], [-hw, hd]];
                corners.iter().map(|&[u, v]| self.turned(u, v)).collect()
            }
        }
    }

    /// The point (u, v) feet from its middle in its own axes, turned into the dungeon's.
    fn turned(&self, u: f64, v: f64) -> [f64; 2] {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        [self.at[0] + u * cos - v * sin, self.at[2] + u * sin + v * cos]
    }

    /// Point (x, z) in its own axes, about its middle.
    fn own(&self, x: f64, z: f64) -> [f64; 2] {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let (dx, dz) = (x - self.at[0], z - self.at[2]);
        [dx * cos + dz * sin, -dx * sin + dz * cos]
    }

    /// Whether it's open to the sky, with no floor or ceiling of its own.
    pub fn is_surface(&self) -> bool {
        self.kind == MassType::Surface
    }

    /// Whether point `p` is in it, or within `TOUCHING_FT` of it: on its floor, by its walls or
    /// under its ceiling. Over a surface mass is in it however high, and so is under one on the
    /// ground, since its floor is the ground's.
    pub fn holds(&self, [x, y, z]: [f64; 3]) -> bool {
        let floor = self.at[1];
        let (low, high) = match (self.is_surface(), self.lifted) {
            (true, true) => (floor - TOUCHING_FT, f64::INFINITY),
            (true, false) => (f64::NEG_INFINITY, f64::INFINITY),
            _ => (floor - TOUCHING_FT, floor + self.height + TOUCHING_FT),
        };
        if y < low || y > high {
            return false;
        }
        if let Some(cut) = self.cut
            && cut.past([self.at[0], self.at[2]], [x, z]) > TOUCHING_FT
        {
            return false;
        }
        let [u, v] = self.own(x, z);
        match self.shape {
            Shape::Round => u.hypot(v) <= self.radius.unwrap_or(0.0) + TOUCHING_FT,
            Shape::Box => {
                let [w, d] = self.size.unwrap_or([0.0, 0.0]);
                u.abs() <= w / 2.0 + TOUCHING_FT && v.abs() <= d / 2.0 + TOUCHING_FT
            }
        }
    }

    /// Its floor as a slab's record, a foot thick, its top face at its floor: what's stood on in
    /// it. None for a surface mass, stood on by the ground.
    pub fn floor_slab(&self) -> Option<Value> {
        if self.is_surface() {
            return None;
        }
        let [x, _, z] = self.at;
        let outline: Vec<[f64; 2]> = self.outline().iter().map(|[u, v]| [u - x, v - z]).collect();
        Some(json!({
            "at": self.at,
            "outline": outline,
            "turn": [0.0, 0.0, 0.0],
            "thickness": FLOOR_FT,
            "surface": {"preset": "flagstones", "color": FLOOR_COLOR},
        }))
    }

    /// How much floor it has, sq ft, on its own.
    pub fn floor_area(&self) -> f64 {
        if self.cut.is_some() {
            return area(&self.outline());
        }
        match self.shape {
            Shape::Round => std::f64::consts::PI * self.radius.unwrap_or(0.0).powi(2),
            Shape::Box => self.size.map(|[w, d]| w * d).unwrap_or(0.0),
        }
    }

    /// Why it can't be, if it can't: a box needs a size and a round a radius, each over 0, and a
    /// structure or cave mass needs a height over 0. A surface mass has no height, and only it is
    /// lifted.
    pub fn refusal(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("A mass needs a name.".into());
        }
        if !self.at.iter().all(|n| n.is_finite()) || !self.turn.is_finite() {
            return Some("A mass's place and turn are numbers.".into());
        }
        if self.is_surface() {
            if self.height != 0.0 {
                return Some("A surface mass has no height: it's open to the sky.".into());
            }
        } else if !(self.height.is_finite() && self.height > 0.0) {
            return Some(format!("A {} mass's height is over 0 ft.", self.kind.name()));
        } else if self.lifted {
            return Some(
                "Only a surface mass is lifted: a structure or cave mass stands where it's put.".into(),
            );
        }
        match self.shape {
            Shape::Box => match self.size {
                Some([w, d]) if w.is_finite() && d.is_finite() && w > 0.0 && d > 0.0 => None,
                _ => Some("A box is over 0 ft wide and deep: give its size.".into()),
            },
            Shape::Round => match self.radius {
                Some(r) if r.is_finite() && r > 0.0 => None,
                _ => Some("A round's radius is over 0 ft.".into()),
            },
        }
        .or_else(|| self.cut_refusal())
    }

    /// Why its cut can't be: it's numbers, and leaves some of it and takes some off.
    fn cut_refusal(&self) -> Option<String> {
        let cut = self.cut?;
        if !cut.toward.is_finite() || !cut.at.is_finite() {
            return Some("A cut's way and place are numbers.".into());
        }
        let (kept, whole) = (area(&self.outline()), area(&self.whole_outline()));
        if kept < 1.0 {
            return Some("The cut leaves nothing of it: move it nearer its middle.".into());
        }
        (kept > whole - 1.0).then(|| "The cut takes nothing off: move it nearer its middle.".into())
    }
}

/// `ring` with what `past` gives over 0 cut away, along the line where it's 0.
fn clipped(ring: &[[f64; 2]], past: impl Fn([f64; 2]) -> f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let (da, db) = (past(a), past(b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da <= 0.0) != (db <= 0.0) {
            let t = da / (da - db);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// The area inside `ring`, sq ft.
fn area(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// What a marking stands for.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MarkKind {
    #[default]
    Door,
    Stairs,
    /// Climbed, not walked: up a cliff, or through a hole in a floor.
    Ladder,
    Hole,
    Gap,
}

impl MarkKind {
    pub const ALL: [(MarkKind, &'static str); 5] = [
        (MarkKind::Door, "door"),
        (MarkKind::Stairs, "stairs"),
        (MarkKind::Ladder, "ladder"),
        (MarkKind::Hole, "hole"),
        (MarkKind::Gap, "gap"),
    ];

    /// Its name, as records and commands give it.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map(|(_, n)| *n)
            .unwrap_or_default()
    }

    /// The kind called `name`.
    pub fn named(name: &str) -> Result<MarkKind, String> {
        let found = Self::ALL.iter().find(|(_, n)| *n == name.trim());
        found.map(|(k, _)| *k).ok_or_else(|| {
            let all: Vec<&str> = Self::ALL.iter().map(|(_, n)| *n).collect();
            format!("there's no kind of marking {name}: they're {}", all.join(", "))
        })
    }
}

/// One end of a marking: a point in a mass.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MarkEnd {
    pub mass: String,
    /// [x, y, z] in feet.
    pub at: [f64; 3],
}

/// A marking: where a door, stairs, a ladder, a hole or a gap between two masses will go, from a
/// point in one to a point in the other.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    pub id: String,
    #[serde(default)]
    pub kind: MarkKind,
    /// The graph path it stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub from: MarkEnd,
    pub to: MarkEnd,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Mark {
    /// How far it goes, ft, and how far up from its first end to its last.
    pub fn length_and_climb(&self) -> (f64, f64) {
        let [a, b] = [self.from.at, self.to.at];
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(), d[1])
    }
}

/// The masses and markings of dungeon `id`, one of the World's, as its package keeps them; those
/// that can't be read or can't be are left out.
pub fn masses_in(source: &Source, id: &str) -> (Vec<Mass>, Vec<Mark>) {
    let masses = source.dungeon_records(id, MASSES).into_iter();
    let masses: Vec<Mass> = masses
        .filter_map(|(_, v)| serde_json::from_value::<Mass>(v).ok())
        .filter(|m| m.refusal().is_none())
        .collect();
    let marks = source.dungeon_records(id, MARKS).into_iter();
    let marks = marks
        .filter_map(|(_, v)| serde_json::from_value(v).ok())
        .collect();
    (masses, marks)
}
