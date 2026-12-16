//! Polishing a cave by hand, after the old editor's `cavePolish.js`: a brush put where it's aimed
//! carves the rock, fills the air, smooths floors and ceilings or levels them. A block is one voxel.
use crate::{
    cave_air::{Air, Cuts, close_pockets, fill, insert, open, snap},
    cave_ops::{Point, air_of, apart},
    cave_shapes::{Piece, Shape},
    terrain::Terrain,
};
use serde::Deserialize;
use serde_json::Value;
use wanderdelve_source::land::Land;

/// The most and least a brush reaches from its middle, feet.
pub const RADIUS_FT: (f64, f64) = (4., 64.);
/// The most a box is a side, feet.
pub const BOX_MOST_FT: f64 = 400.;
const VOXEL: i32 = 4;
const SIDES: [(i32, i32); 4] = [(4, 0), (-4, 0), (0, 4), (0, -4)];

/// What a brush does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Work {
    /// Opens the rock, leaving 4 ft under the ground.
    Carve,
    Fill,
    /// Moves each floor and ceiling toward those beside it.
    Smooth,
    /// Brings floors, or ceilings, to one height.
    Flatten,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tip {
    #[default]
    Sphere,
    /// Upright, as tall as it's wide.
    Cylinder,
    Box,
    /// The voxel `at` is in.
    Block,
}

/// Which of a cave's faces flattening levels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Face {
    #[default]
    Floor,
    Ceiling,
}

/// One touch of a brush.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brush {
    pub work: Work,
    #[serde(default)]
    pub shape: Tip,
    /// Its middle.
    pub at: Point,
    /// How far it reaches from its middle, feet.
    pub radius: Option<f64>,
    /// A box's width, height and depth in place of a radius, feet.
    pub size: Option<Point>,
    /// The height flattening brings things to, or `at`'s.
    pub level: Option<f64>,
    #[serde(default)]
    pub face: Face,
}

impl Brush {
    /// The brush operation `op` asks for.
    pub(crate) fn read(op: &Value) -> Result<Brush, String> {
        let mut fields = op.as_object().cloned().unwrap_or_default();
        fields.remove("op");
        fields.remove("net");
        let brush: Brush = serde_json::from_value(Value::Object(fields)).map_err(|e| e.to_string())?;
        brush.check()?;
        Ok(brush)
    }

    fn check(&self) -> Result<(), String> {
        if self
            .at
            .iter()
            .chain(&self.level)
            .any(|v| !(-1e7..=1e7).contains(v))
        {
            return Err("give at, [x, y, z] in the Land".into());
        }
        let surface = matches!(self.work, Work::Smooth | Work::Flatten);
        if self.shape == Tip::Block && (surface || self.radius.is_some() || self.size.is_some()) {
            return Err("a block is only carved or filled, and has no size".into());
        }
        if self.work != Work::Flatten && (self.level.is_some() || self.face != Face::Floor) {
            return Err("only flatten takes a level or a face".into());
        }
        if let Some(size) = self.size {
            if self.shape != Tip::Box || self.radius.is_some() {
                return Err("only a box takes a size, in place of a radius".into());
            }
            if size.iter().any(|v| !(4. ..=BOX_MOST_FT).contains(v)) {
                return Err(format!("a box is 4 to {BOX_MOST_FT} ft a side"));
            }
        }
        let (least, most) = RADIUS_FT;
        if self.radius.is_some_and(|r| !(least..=most).contains(&r)) {
            return Err(format!("a brush's radius is {least} to {most} ft"));
        }
        Ok(())
    }

    /// The shape it covers.
    fn piece(&self) -> Piece {
        let r = self.radius.unwrap_or(RADIUS_FT.0);
        let shape = match self.shape {
            Tip::Sphere => Shape::Sphere(r),
            Tip::Cylinder => Shape::Cylinder { radius: r, half: r },
            Tip::Box => Shape::Box(self.size.map_or([r; 3], |s| s.map(|v| v / 2.))),
            Tip::Block => {
                let middle = self.at.map(|v| (v / 4.).floor() * 4. + 2.);
                return Piece::new(Shape::Box([1.8; 3]), middle);
            }
        };
        Piece::new(shape, self.at)
    }

    /// Network `net`'s air once it's touched it.
    pub(crate) fn work(&self, land: &Land, t: &Terrain, net: &str) -> Result<Cuts, String> {
        let before = air_of(land, net);
        let ground = |x: f64, z: f64| t.height_at(x, z);
        let piece = self.piece();
        let mut cols = before.clone();
        match self.work {
            Work::Carve | Work::Fill => {
                let filled = self.work == Work::Fill;
                let mut cuts = Cuts::new();
                for (key, a) in piece.cuts(ground, filled) {
                    insert(cuts.entry(key).or_default(), a);
                }
                if filled {
                    fill(&mut cols, &cuts);
                    if self.shape != Tip::Block {
                        close_pockets(&mut cols, &cuts, ground);
                    }
                } else {
                    open(&mut cols, cuts);
                }
            }
            Work::Smooth | Work::Flatten => {
                for ((x, z), low, high) in piece.covers() {
                    let Some(col) = before.get(&(x, z)) else { continue };
                    let roof = ground(f64::from(x + 2), f64::from(z + 2)).map(|g| snap(g - 4.));
                    let mut now = vec![];
                    for (i, &a) in col.iter().enumerate() {
                        let (lo, hi) = if self.work == Work::Smooth {
                            smoothed(&before, (x, z), a, low, high)
                        } else {
                            let level = snap(self.level.unwrap_or(self.at[1]));
                            let under = i.checked_sub(1).map(|i| col[i].hi);
                            let over = col.get(i + 1).map(|s| s.lo);
                            self.levelled(a, (low, high), level, under, over)
                        };
                        // what's open keeps its top, its mouth's rim, and the rest its rock over it
                        let hi = match roof {
                            _ if a.open => a.hi,
                            Some(roof) => hi.min(roof.max(a.hi)),
                            None => hi.min(a.hi),
                        };
                        let kept = if hi - lo >= VOXEL { Air { lo, hi, ..a } } else { a };
                        insert(&mut now, kept);
                    }
                    cols.insert((x, z), now);
                }
            }
        }
        apart(land, net, &less(&cols, &before))?;
        Ok(cols)
    }

    fn levelled(
        &self,
        a: Air,
        (low, high): (i32, i32),
        level: i32,
        under: Option<i32>,
        over: Option<i32>,
    ) -> (i32, i32) {
        let within = |v: i32| (low..=high).contains(&v);
        match self.face {
            Face::Floor if within(a.lo) => (under.map_or(level, |u| level.max(u)), a.hi),
            Face::Ceiling if within(a.hi) => (a.lo, over.map_or(level, |o| level.min(o))),
            _ => (a.lo, a.hi),
        }
    }
}

/// Span `a` of the column at `(x, z)` with its floor and ceiling, where they're within `low` to
/// `high`, at the middle value of their own and those of the spans it meets beside it.
fn smoothed(cols: &Cuts, (x, z): (i32, i32), a: Air, low: i32, high: i32) -> (i32, i32) {
    if a.hi < low || a.lo > high {
        return (a.lo, a.hi);
    }
    let met: Vec<Air> = SIDES
        .iter()
        .filter_map(|(dx, dz)| {
            cols.get(&(x + dx, z + dz))?
                .iter()
                .find(|o| o.hi > a.lo && o.lo < a.hi)
                .copied()
        })
        .collect();
    let middle = |own: i32, of: fn(&Air) -> i32| {
        let mut all: Vec<i32> = met.iter().map(of).chain([own]).collect();
        all.sort_unstable();
        all[all.len() / 2]
    };
    (
        if a.lo >= low { middle(a.lo, |s| s.lo) } else { a.lo },
        if a.hi <= high {
            middle(a.hi, |s| s.hi)
        } else {
            a.hi
        },
    )
}

/// The air of `cols` that isn't in `other`.
pub(crate) fn less(cols: &Cuts, other: &Cuts) -> Cuts {
    let mut out: Cuts = cols
        .iter()
        .filter(|(key, col)| other.get(key) != Some(col))
        .map(|(key, col)| (*key, col.clone()))
        .collect();
    fill(&mut out, other);
    out
}

/// The voxels of `cols`, each by its low corner.
pub(crate) fn voxels(cols: &Cuts) -> Vec<[i32; 3]> {
    cols.iter()
        .flat_map(|(&(x, z), col)| {
            col.iter()
                .flat_map(move |s| (s.lo..s.hi).step_by(4).map(move |y| [x, y, z]))
        })
        .collect()
}
