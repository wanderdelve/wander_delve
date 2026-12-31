//! Halfling dressing: hill doors, round doors set into a turf bank, each with its round windows and
//! a stubby chimney poking up through the turf. Dressing only: nobody goes in.
//!
//! The style is the halfling one in the style lab's culture sheet: the circle, a round green door
//! in a round stone surround, small round windows, a stubby chimney with three pots, turf.
//! A hill door's front is +z, the foot of its door at the origin. Its bank reaches back along -z,
//! so it's placed with its back into a slope, or on flat ground as a mound of its own.

use crate::kit::*;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "halfling";

/// The door, the turf and the stone: a placement's to change.
const DOOR: Paint = Paint::Teal;
const TURF: Paint = Paint::Leaves;
const STONE: Paint = Paint::Stone;
/// The round door's width, feet.
const DOOR_FT: f64 = 6.5;

pub fn build() -> Vec<Made> {
    let mut all: Vec<Made> = set(NAME, "hill door", 3, hill_door)
        .into_iter()
        .map(|m| {
            m.first(&[DOOR, TURF, STONE])
                .tagged(&["halfling", "door", "bank", "dressing"])
        })
        .collect();
    all.push(
        made("halfling chimney", chimney([0., 0.], 3.5))
            .first(&[STONE, Paint::Clay])
            .tagged(&["halfling", "chimney", "roof"]),
    );
    all
}

/// A squat fieldstone chimney stack `high` ft tall from its foot at `[x, z]`, a cap stone on it
/// and three clay pots. It's set into a roof or a bank, its foot hidden in the thatch or turf.
fn chimney([x, z]: [f64; 2], high: f64) -> Vec<Piece> {
    let mut pieces = vec![
        post(2.4, high, [x, high / 2., z], STONE).wearing(Material::Stone, 1.5),
        cuboid([2.9, 0.35, 2.9], [x, high + 0.17, z], STONE),
    ];
    for (dx, dz) in [(-0.5, 0.25), (0.5, 0.3), (0.0, -0.5)] {
        pieces.push(post(0.55, 0.9, [x + dx, high + 0.8, z + dz], Paint::Clay));
    }
    pieces
}

/// A ring of stone `r` round its middle at `at`, standing upright and facing +z.
fn ring_z([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=20)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 20.).sin_cos();
                [x + c * r, y + s * r, z, t]
            })
            .collect(),
    )
}

/// A round window `d` across at `at` on the bank's face: its stone ring, its glass, its cross bar.
fn round_window(d: f64, at: [f64; 3]) -> Vec<Piece> {
    let [x, y, z] = at;
    vec![
        tubes(&[ring_z(at, d / 2. + 0.2, 0.3)], STONE, Section::POLE),
        zrod(d, 0.2, [x, y, z - 0.1], Paint::Shining("#f2d080", 60)),
        cuboid([d, 0.15, 0.12], [x, y, z + 0.05], Paint::DarkWood),
        cuboid([0.15, d, 0.12], [x, y, z + 0.05], Paint::DarkWood),
    ]
}

/// A hill door: a round green door with a brass knob in its middle, in a ring of stone, on a
/// face of earth under a turf bank, k round windows' worth of variety, a chimney with three pots up
/// through the turf, and flat stones before the door.
fn hill_door(s: &mut Steady, k: usize) -> Vec<Piece> {
    let r = DOOR_FT / 2.;
    let mid = [0., r + 0.2, 0.2];
    let wide = [18., 22., 18.][k - 1];
    let deep = [16., 18., 20.][k - 1];
    let high = [9., 10., 9.5][k - 1];
    let mut pieces = vec![
        // The bank: a long low mound behind the face, and the face of earth the door is set in.
        sphere([wide, high * 2., deep], [0., -1., -deep / 2.], TURF),
        cuboid(
            [wide * 0.8, high - 0.5, 1.2],
            [0., (high - 0.5) / 2., -0.6],
            Paint::Soil,
        ),
        sphere([wide * 0.9, 2.2, 3.], [0., high - 0.8, -0.8], TURF),
        // Turf shoulders over the face's ends, so it's dug into the bank, not stood against it.
        sphere([7., high * 1.5, 7.], [-wide * 0.4 - 2., 0., -1.2], TURF),
        sphere([7., high * 1.5, 7.], [wide * 0.4 + 2., 0., -1.2], TURF),
        // The door, its knob in its middle, its surround.
        zrod(DOOR_FT, 0.4, mid, DOOR).wearing(Material::Planks, 1.),
        sphere([0.5, 0.5, 0.4], [0., mid[1], 0.55], Paint::Bronze),
        tubes(&[ring_z(mid, r + 0.35, 0.45)], STONE, Section::POLE),
    ];
    // Windows each side, or one, as this one has them.
    let windows: &[(f64, f64)] = match k {
        1 => &[(4.4, 2.2)],
        2 => &[(-4.8, 2.2), (4.8, 2.2)],
        _ => &[(-4.4, 2.4)],
    };
    for &(x, d) in windows {
        pieces.extend(round_window(d, [x, 4.2, 0.1]));
    }
    // The chimney up through the turf.
    let cx = s.next(-4., 4.);
    pieces.extend(chimney([cx, -deep * 0.45], high + 1.5));
    // Flat stones up to the door.
    for i in 0..3 {
        let z = 1.4 + i as f64 * 1.6;
        pieces.push(
            cuboid([2.2, 0.25, 1.3], [s.next(-0.4, 0.4), 0.1, z], STONE).turned([s.next(-15., 15.), 0., 0.]),
        );
    }
    pieces
}
