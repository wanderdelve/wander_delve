//! The tools that work a cave's rock by hand, from inside it: where they work, what each touch asks
//! of the editor's model, and the outlines shown as they're aimed. The operations are
//! `wanderdelve_edit::cave_ops`'.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use wanderdelve_edit::cave_ops::Preview;
use wanderdelve_edit::cave_stamps::KINDS;
use wanderdelve_edit::drawn_caves::CaveHit;

use super::brush::Tool;
use super::cave_tool::Place;

/// How far from the camera the tools work, feet.
pub const REACH_FT: f64 = 64.0;
pub const VOXEL_FT: f64 = 4.0;
/// The brushes' reaches from their middles, in blocks.
pub const SIZES: [u32; 6] = [1, 2, 3, 4, 8, 16];
/// How far C, V and the buttons turn a stamp, degrees.
pub const TURN_DEG: f64 = 15.0;
/// The stamps that face into the wall they're put on, not out of it.
const FACING_IN: [&str; 2] = ["alcove", "niche"];

/// What Sculpt works with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tip {
    #[default]
    Sphere,
    Cube,
    Cylinder,
    /// The box between two blocks clicked.
    Box,
}

impl Tip {
    pub const ALL: [Tip; 4] = [Tip::Sphere, Tip::Cube, Tip::Cylinder, Tip::Box];

    pub fn name(self) -> &'static str {
        match self {
            Tip::Sphere => "Sphere",
            Tip::Cube => "Cube",
            Tip::Cylinder => "Cylinder",
            Tip::Box => "Box",
        }
    }
}

/// A stamp to put: its kind, size and how far it's turned from the way it'd face, degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub kind: String,
    pub size: Place,
    pub turn: f64,
    pub mirror: bool,
}

impl Default for Stamp {
    fn default() -> Stamp {
        let mut stamp = Stamp {
            kind: String::new(),
            size: [0.0; 3],
            turn: 0.0,
            mirror: false,
        };
        stamp.take_kind("pillar");
        stamp
    }
}

impl Stamp {
    /// Takes kind `kind`, at its own size.
    pub fn take_kind(&mut self, kind: &str) {
        if let Some(k) = KINDS.iter().find(|k| k.name == kind) {
            (self.kind, self.size) = (k.name.into(), k.size);
        }
    }

    /// The operation that puts it where `hit` is, aimed `way`: on a floor or under a roof, facing
    /// away from you, and on a wall, out of it or into it.
    pub fn op(&self, hit: &CaveHit, way: Place) -> Value {
        let [x, y, z] = hit.at.map(f64::round);
        let heading = |dx: f64, dz: f64| dx.atan2(dz).to_degrees();
        let (y, yaw) = match hit.out[1] {
            0 => {
                let out = heading(hit.out[0] as f64, hit.out[2] as f64);
                let into = FACING_IN.contains(&self.kind.as_str());
                (snap(y), out + if into { 180.0 } else { 0.0 })
            }
            up => {
                let face = hit.rock[1] + if up > 0 { 4 } else { 0 };
                let away = (heading(way[0], way[2]) / TURN_DEG).round() * TURN_DEG;
                (face as f64, away)
            }
        };
        json!({"op": "caveStamp", "net": hit.net, "kind": self.kind, "at": [x, y, z], "size": self.size,
            "yaw": (yaw + self.turn).rem_euclid(360.0), "mirror": self.mirror})
    }
}

/// A drag being worked: where it began and the way out of the rock there, where it last worked, the
/// height flattening brings things to, whether it's floors it works, and whether it did anything.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub net: String,
    pub from: Place,
    pub out: [i64; 3],
    pub last: Option<Place>,
    pub level: f64,
    pub floors: bool,
    pub problem: Option<String>,
}

impl Drag {
    /// One starting where `hit` is, aimed `way`.
    pub fn new(hit: &CaveHit, way: Place) -> Drag {
        Drag {
            net: hit.net.clone(),
            from: hit.at,
            out: hit.out,
            last: None,
            level: snap(hit.at[1]),
            floors: way[1] < 0.0,
            problem: None,
        }
    }

    /// Whether a brush reaching `radius` ft works at `at`: once it's half that from where it last
    /// worked, and no further than that in front of or behind the face it began on, so holding it on
    /// the hole it digs doesn't bore on into the rock. Either's a block at least.
    pub fn works(&self, at: Place, radius: f64) -> bool {
        let off: f64 = (0..3).map(|k| (at[k] - self.from[k]) * self.out[k] as f64).sum();
        let moved = self.last.is_none_or(|last| {
            let d: f64 = (0..3).map(|k| (at[k] - last[k]).powi(2)).sum();
            d.sqrt() >= (radius / 2.0).max(VOXEL_FT)
        });
        off.abs() <= radius.max(VOXEL_FT) && moved
    }
}

/// The box Sculpt's marking: the low corners of the blocks at its ends, the second once it's
/// clicked.
#[derive(Clone, Debug, PartialEq)]
pub struct Corners {
    pub net: String,
    pub a: [i64; 3],
    pub b: Option<[i64; 3]>,
}

impl Corners {
    /// Its low corner and high, once both its ends are marked.
    pub fn span(&self) -> Option<[Place; 2]> {
        let b = self.b?;
        Some([
            std::array::from_fn(|k| self.a[k].min(b[k]) as f64),
            std::array::from_fn(|k| (self.a[k].max(b[k]) + 4) as f64),
        ])
    }

    /// Moves the side nearest facing a camera looking `way` a block out, or in where `out` is -1.
    pub fn grow(&mut self, way: Place, out: i64) {
        let Some(b) = &mut self.b else { return };
        let axis = (0..3).max_by(|&i, &j| way[i].abs().total_cmp(&way[j].abs()));
        let axis = axis.expect("three axes");
        let (low, high) = match self.a[axis] <= b[axis] {
            true => (&mut self.a[axis], &mut b[axis]),
            false => (&mut b[axis], &mut self.a[axis]),
        };
        match way[axis] > 0.0 {
            true => *low = (*low - out * 4).min(*high),
            false => *high = (*high + out * 4).max(*low),
        }
    }
}

/// The hand tools' settings and what's under way.
pub struct Hands {
    pub tip: Tip,
    /// How far the brush reaches, in blocks, one of `SIZES`.
    pub size: u32,
    /// Whether Blocks and Sculpt put rock in, not take it out.
    pub fills: bool,
    /// Whether the rock's shown as the blocks it's made of.
    pub as_blocks: bool,
    pub stamp: Stamp,
    pub drag: Option<Drag>,
    pub corners: Option<Corners>,
    /// The outlines of what's aimed at would change, what they were worked out for, and why it
    /// can't be done.
    pub shown: Option<(Aimed, Outlines, Option<String>)>,
}

/// What an outline was worked out for: the operation, and the caves' version.
pub type Aimed = (Value, u64);

impl Default for Hands {
    fn default() -> Hands {
        Hands {
            tip: Tip::default(),
            size: 1,
            fills: false,
            as_blocks: true,
            stamp: Stamp::default(),
            drag: None,
            corners: None,
            shown: None,
        }
    }
}

impl Hands {
    /// How far the brush reaches, feet.
    pub fn radius(&self) -> f64 {
        f64::from(self.size) * VOXEL_FT
    }

    /// Takes the next size up, or down.
    pub fn resize(&mut self, by: i32) {
        let at = SIZES.iter().position(|s| *s == self.size).unwrap_or(0) as i32;
        self.size = SIZES[(at + by).clamp(0, SIZES.len() as i32 - 1) as usize];
    }

    /// The operation a touch of `tool` at `hit` is, as part of `drag`, or one starting there.
    pub fn op(&self, tool: Tool, hit: &CaveHit, way: Place, drag: Option<&Drag>) -> Value {
        let work = if self.fills { "fill" } else { "carve" };
        let of = |block: [i64; 3]| block.map(|v| v as f64 + VOXEL_FT / 2.0);
        let net = &hit.net;
        let radius = self.radius();
        match tool {
            Tool::Blocks => self.block(hit, self.fills),
            Tool::SmoothRock => {
                json!({"op": "caveBrush", "net": net, "work": "smooth", "at": of(hit.rock), "radius": radius})
            }
            Tool::FlattenRock => {
                let starting = Drag::new(hit, way);
                let drag = drag.unwrap_or(&starting);
                let face = if drag.floors { "floor" } else { "ceiling" };
                json!({"op": "caveBrush", "net": net, "work": "flatten", "at": hit.at, "radius": radius,
                    "level": drag.level, "face": face})
            }
            Tool::Stamp => self.stamp.op(hit, way),
            _ => {
                let shape = match self.tip {
                    Tip::Sphere => "sphere",
                    Tip::Cylinder => "cylinder",
                    Tip::Cube | Tip::Box => "box",
                };
                json!({"op": "caveBrush", "net": net, "work": work, "shape": shape, "at": hit.at,
                    "radius": radius})
            }
        }
    }

    /// The operation that takes out the block of rock at `hit`, or puts one against it.
    pub fn block(&self, hit: &CaveHit, fills: bool) -> Value {
        let (work, block) = if fills {
            ("fill", hit.air)
        } else {
            ("carve", hit.rock)
        };
        let at = block.map(|v| v as f64 + VOXEL_FT / 2.0);
        json!({"op": "caveBrush", "net": hit.net, "work": work, "shape": "block", "at": at})
    }

    /// The operation that works the box marked, once it has both its ends.
    pub fn box_op(&self) -> Option<Value> {
        let corners = self.corners.as_ref()?;
        let [low, high] = corners.span()?;
        let at: Place = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        let size: Place = std::array::from_fn(|k| high[k] - low[k]);
        let work = if self.fills { "fill" } else { "carve" };
        Some(
            json!({"op": "caveBrush", "net": corners.net, "work": work, "shape": "box", "at": at, "size": size}),
        )
    }
}

/// Lines round the blocks that would be opened, and those that would be filled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outlines {
    pub opened: Vec<[Place; 2]>,
    pub filled: Vec<[Place; 2]>,
}

impl From<&Preview> for Outlines {
    fn from(p: &Preview) -> Outlines {
        Outlines {
            opened: edges(&p.opened),
            filled: edges(&p.filled),
        }
    }
}

/// The edges of the shape `blocks`, by their low corners, make together.
fn edges(blocks: &[[i32; 3]]) -> Vec<[Place; 2]> {
    let full: HashSet<[i32; 3]> = blocks.iter().copied().collect();
    let mut out = Vec::new();
    // An edge is there where the four blocks round it aren't all full or empty, nor two side by
    // side, as they'd be on a flat face.
    let mut seen = HashMap::new();
    for block in blocks {
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for (du, dv) in [(0, 0), (4, 0), (0, 4), (4, 4)] {
                let mut at = *block;
                (at[u], at[v]) = (at[u] + du, at[v] + dv);
                if seen.insert((axis, at), ()).is_some() {
                    continue;
                }
                let round = [(-4, -4), (0, -4), (0, 0), (-4, 0)].map(|(du, dv)| {
                    let mut b = at;
                    (b[u], b[v]) = (b[u] + du, b[v] + dv);
                    full.contains(&b)
                });
                let turns = (0..4).filter(|&k| round[k] != round[(k + 1) % 4]).count();
                let count = round.iter().filter(|f| **f).count();
                if count % 2 == 1 || turns == 4 {
                    let mut to = at;
                    to[axis] += 4;
                    out.push([at, to].map(|p| p.map(f64::from)));
                }
            }
        }
    }
    out
}

/// A closed ring `radius` ft round `at`, square to axis `axis`.
pub fn ring(at: Place, radius: f64, axis: usize) -> Vec<Place> {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let point = |i: u32| {
        let (s, c) = (f64::from(i) / 32.0 * std::f64::consts::TAU).sin_cos();
        let mut p = at;
        (p[u], p[v]) = (p[u] + c * radius, p[v] + s * radius);
        p
    };
    (0..=32).map(point).collect()
}

/// The lines of the box from `low` to `high`.
pub fn box_lines([low, high]: [Place; 2]) -> Vec<Vec<Place>> {
    let corner = |n: usize| std::array::from_fn(|k| if n >> k & 1 == 1 { high[k] } else { low[k] });
    (0..8)
        .flat_map(|n| (0..3).map(move |k| (n, n | 1 << k)))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| vec![corner(a), corner(b)])
        .collect()
}

/// The lines a brush of tip `tip`, reaching `r` ft round `at`, is shown by.
pub fn tip_lines(tip: Tip, at: Place, r: f64) -> Vec<Vec<Place>> {
    let up = |by: f64| [at[0], at[1] + by, at[2]];
    match tip {
        Tip::Sphere => (0..3).map(|axis| ring(at, r, axis)).collect(),
        Tip::Cylinder => {
            let mut out = vec![ring(up(-r), r, 1), ring(up(r), r, 1)];
            let sides = out[0].iter().zip(&out[1]).step_by(8).take(4);
            let sides: Vec<_> = sides.map(|(a, b)| vec![*a, *b]).collect();
            out.extend(sides);
            out
        }
        Tip::Cube | Tip::Box => box_lines([at.map(|v| v - r), at.map(|v| v + r)]),
    }
}

/// The square of the face aimed at `hit`.
pub fn face_lines(hit: &CaveHit) -> Vec<Place> {
    let axis = (0..3).find(|&k| hit.out[k] != 0).unwrap_or(1);
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let corner = |(du, dv): (i64, i64)| {
        let mut p = hit.rock;
        p[axis] += if hit.out[axis] > 0 { 4 } else { 0 };
        (p[u], p[v]) = (p[u] + du, p[v] + dv);
        p.map(|v| v as f64)
    };
    [(0, 0), (4, 0), (4, 4), (0, 4), (0, 0)].map(corner).to_vec()
}

/// A height on the blocks' grid.
fn snap(y: f64) -> f64 {
    (y / VOXEL_FT).round() * VOXEL_FT
}
