//! Cave stamps: pieces put into a carved network where they're placed, adding rock to its air or
//! cutting air from its rock, after the old editor's `caveStamps.js`. Each is laid out in its own
//! feet from where it's put, u across, y up and v the way it faces. Fills go first, so what opens
//! cuts back through them.
use crate::{
    cave_ops::Point,
    cave_shapes::{Piece, Place, Shape, ledge},
};
use serde_json::Value;

/// A kind of stamp: its name, what it makes, for the window and `--help`, and its size when none is
/// given, [width, height, depth] in feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kind {
    pub name: &'static str,
    pub title: &'static str,
    pub size: [f64; 3],
}
const fn kind(name: &'static str, size: [f64; 3], title: &'static str) -> Kind {
    Kind { name, title, size }
}

/// The smallest and largest a stamp's sides may be, feet.
pub const SIZE_FT: [f64; 2] = [2., 200.];

pub const KINDS: [Kind; 14] = [
    kind(
        "ledge",
        [24., 6., 12.],
        "a shelf of rock jutting from a wall, its top where it's put, out the way it faces",
    ),
    kind(
        "alcove",
        [16., 10., 12.],
        "a niche cut into a wall, its mouth's floor where it's put, in the way it faces",
    ),
    kind(
        "pillar",
        [10., 40., 10.],
        "a column of rock from the floor where it's put up to the roof",
    ),
    kind(
        "stepDown",
        [24., 4., 24.],
        "the floor dropped by its height, where it's put and on the way it faces",
    ),
    kind(
        "squeeze",
        [6., 8., 8.],
        "a wall of rock across a passage, with a gap its size through it, the gap's floor where it's put",
    ),
    kind(
        "overhang",
        [24., 8., 12.],
        "a lip of rock out from a wall over the floor, its underside where it's put, out the way it faces",
    ),
    kind(
        "switchback",
        [32., 16., 40.],
        "a ramp climbing its height in legs turning back and forth, as many as its width holds, as deep as it needs, from its foot where it's put the way it faces",
    ),
    kind(
        "spiral",
        [40., 32., 40.],
        "a ramp spiralling up round a column of rock, as tall as it's made, its middle where it's put",
    ),
    kind(
        "arch",
        [32., 24., 8.],
        "an arch or natural bridge of rock across a passage or cavern, its opening's floor where it's put",
    ),
    kind(
        "sinkhole",
        [16., 24., 16.],
        "a hole down through the floor where it's put, as deep as it's tall",
    ),
    kind(
        "shelf",
        [32., 16., 24.],
        "the floor ending in an undercut lip where it's put, and dropping by its height on the way it faces",
    ),
    kind(
        "niche",
        [16., 12., 12.],
        "a square-cut niche into a wall, for tools or a shrine, its mouth's floor where it's put, in the way it faces",
    ),
    kind(
        "squarePillar",
        [12., 40., 12.],
        "a square pillar of rock left standing from the floor where it's put up to the roof",
    ),
    kind(
        "cutStair",
        [16., 16., 36.],
        "a square-cut flight of steps climbing its height the way it faces, 4 ft each, from its foot where it's put: solid under each step, open over it. It bakes into a ramp, so it has to be at least as deep as it's high for a character to climb it",
    ),
];

const SLAB_PAST: f64 = 24.; // how far past a squeeze's gap its wall reaches, round and over
// How far past a wall of rock an opening through it reaches: filling takes every column it touches
// and opening only those whose middles it covers, so a voxel more.
const THROUGH: f64 = 6.;
const GRADE: f64 = 0.45; // how steeply a ramp climbs
const LEG: f64 = 14.; // how far apart a switchback's legs are, and how wide each is
const STEP_UP: f64 = 4.; // a cut stair's step: a voxel, the least a cave holds, baked into a ramp
const STAIR_HEAD: f64 = 14.; // the room over each
const SIDE: f64 = 6.; // how thick an arch's sides and top are

fn block(at: Point, half: Point) -> Piece {
    Piece::new(Shape::Box(half), at)
}
fn dome(at: Point, radii: Point) -> Piece {
    Piece::new(Shape::Dome { radii, pitch: 0. }, at)
}
fn column(y: f64, radius: f64, half: f64) -> Piece {
    Piece::new(Shape::Cylinder { radius, half }, [0., y, 0.])
}

/// What a stamp of `kind` and size `[w, h, d]` fills and opens, in its own feet.
fn pieces(kind: &str, [w, h, d]: [f64; 3]) -> (Vec<Piece>, Vec<Piece>) {
    let half = [w / 2., h / 2., d / 2.];
    let round = w.min(d) / 2.;
    match kind {
        "ledge" => (vec![block([0., -h / 2., d / 2.], half)], vec![]),
        "alcove" => (vec![], vec![dome([0., 0., d / 2.], [w / 2., h, d / 2. + 2.])]),
        "pillar" => (vec![column(h / 2. - 2., round, h / 2. + 2.)], vec![]),
        "stepDown" => (
            vec![],
            vec![block([0., -h / 2. + 0.5, d / 2.], [w / 2., h / 2. + 0.5, d / 2.])],
        ),
        "squeeze" => {
            let tall = (h + SLAB_PAST) / 2.;
            (
                vec![block(
                    [0., tall - 2., 0.],
                    [w / 2. + SLAB_PAST, tall + 2., d / 2.],
                )],
                vec![block([0., h / 2., 0.], [w / 2., h / 2., d / 2. + THROUGH])],
            )
        }
        "overhang" => (vec![block([0., h / 2., d / 2.], half)], vec![]),
        "switchback" => {
            let legs = ((w - 4.) / LEG).floor().max(1.);
            let turn = if legs > 1. { LEG } else { 0. };
            let run = (h / GRADE / legs - turn).max(16.);
            let (width, depth) = (legs * LEG + 4., run + 4.);
            let points: Vec<_> = (0..legs as usize)
                .flat_map(|k| {
                    let u = -width / 2. + 2. + LEG / 2. + k as f64 * LEG;
                    let ends = [[u, 2.], [u, run + 2.]];
                    if k % 2 == 0 { ends } else { [ends[1], ends[0]] }
                })
                .collect();
            (
                vec![block([0., h / 2., depth / 2.], [width / 2., h / 2., depth / 2.])],
                ledge(&points, 0., h, LEG / 2. - 1.),
            )
        }
        "spiral" => {
            // its trench runs out past its rim, so the ramp's open to the air round it
            let r = (round - 4.).max(8.);
            let turns = (h / GRADE / 4.).floor() as usize;
            let points: Vec<_> = (0..=turns.max(1))
                .map(|k| {
                    let (s, c) = (k as f64 * 4. / r).sin_cos();
                    [r * c, r * s]
                })
                .collect();
            (
                vec![column(h / 2., round, h / 2.)],
                ledge(&points, 0., h, LEG / 2.),
            )
        }
        "arch" => (
            vec![block([0., h / 2., 0.], half)],
            vec![dome(
                [0.; 3],
                [(w / 2. - SIDE).max(4.), (h - SIDE).max(6.), d / 2. + THROUGH],
            )],
        ),
        "sinkhole" => (vec![], vec![column(-h / 2. + 1., round, h / 2. + 1.)]),
        "shelf" => (
            vec![],
            vec![
                block([0., -h / 2., d / 2.], [w / 2., h / 2. + 0.5, d / 2.]),
                // the undercut, under the lip
                block([0., -h / 2. - 2., -3.], [w / 2., (h / 2. - 2.).max(1.), 3.]),
            ],
        ),
        "niche" => (
            vec![],
            vec![block([0., h / 2., d / 2.], [w / 2., h / 2., d / 2. + 2.])],
        ),
        "squarePillar" => (
            vec![block([0., h / 2. - 2., 0.], [w / 2., h / 2. + 2., d / 2.])],
            vec![],
        ),
        "cutStair" => {
            let steps = (h / STEP_UP).round().max(1.);
            let tread = d / steps;
            (0..steps as usize)
                .map(|k| {
                    let top = (k + 1) as f64 * h / steps;
                    let v = (k as f64 + 0.5) * tread;
                    (
                        block([0., top / 2. - 1., v], [w / 2., top / 2. + 1., tread / 2.]),
                        block(
                            [0., top + STAIR_HEAD / 2. + 0.5, v],
                            [w / 2., STAIR_HEAD / 2. + 0.5, tread / 2. + 0.5],
                        ),
                    )
                })
                .unzip()
        }
        _ => unreachable!("a stamp is read with one of KINDS"),
    }
}

/// A stamp to put.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stamp {
    kind: Kind,
    size: [f64; 3],
    place: Place,
}

impl Stamp {
    /// The stamp `op` gives: `kind`, `at`, and optionally `size`, `yaw` and `mirror`.
    pub(crate) fn read(op: &Value) -> Result<Stamp, String> {
        let kind = op["kind"]
            .as_str()
            .and_then(|k| KINDS.iter().find(|kind| kind.name == k))
            .ok_or_else(|| format!("give kind, one of {}", KINDS.map(|k| k.name).join(", ")))?;
        let point = |v: &Value| serde_json::from_value::<[f64; 3]>(v.clone()).ok();
        let at = point(&op["at"])
            .filter(|p| p.iter().all(|v| v.abs() < 1e7))
            .ok_or("give at, [x, y, z] in feet")?;
        let size = match op.get("size") {
            None => kind.size,
            Some(v) => point(v)
                .filter(|s| s.iter().all(|v| (SIZE_FT[0]..=SIZE_FT[1]).contains(v)))
                .ok_or("give size, [width, height, depth], each 2 to 200 ft")?,
        };
        if kind.name == "cutStair" && size[2] < size[1] {
            return Err(format!(
                "a cut stair {} ft high has to be at least as deep for a character to climb it: give it a depth of {} ft or more",
                size[1], size[1]
            ));
        }
        let yaw = match op.get("yaw") {
            None => 0.,
            Some(v) => v.as_f64().ok_or("give yaw in degrees")?,
        };
        let mirror = match op.get("mirror") {
            None => false,
            Some(v) => v.as_bool().ok_or("give mirror, true or false")?,
        };
        Ok(Stamp {
            kind: *kind,
            size,
            place: Place { at, yaw, mirror },
        })
    }
    pub(crate) fn kind(&self) -> &'static str {
        self.kind.name
    }
    pub(crate) fn size(&self) -> [f64; 3] {
        self.size
    }
    /// What it fills with rock, then what it opens as air, in the Land's feet.
    pub(crate) fn carve(&self) -> (Vec<Piece>, Vec<Piece>) {
        let (fills, opens) = pieces(self.kind.name, self.size);
        let put = |p: Vec<Piece>| p.into_iter().map(|p| self.place.put(p)).collect();
        (put(fills), put(opens))
    }
}
