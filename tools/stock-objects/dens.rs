//! What lives in a beast's or a savage band's den: candles stuck about, a crude totem, gnawed
//! scraps, hide bedding and a hide shelter, a nest of eggs. Each keeps its old size and how it
//! blocks.

use crate::furniture::yawed;
use crate::kit::*;
use crate::remains::bone;
use serde_json::json;
use std::f64::consts::TAU;

pub fn build() -> Vec<Made> {
    vec![
        candle_cluster().see_through(),
        candle_on_rock().see_through(),
        crude_totem(),
        gnawed_scraps().walk_through().see_through(),
        hide_bedding().walk_through().see_through(),
        hide_shelter(),
        nest().see_through(),
    ]
}

/// A tallow candle `h` tall at `[x, z]` on `y`: its wax, drips down its side, a wick.
fn tallow(h: f64, [x, z]: [f64; 2], y: f64) -> Vec<Piece> {
    vec![
        post(0.35, h, [x, y + h / 2., z], Paint::Bone).tapered(0.9),
        sphere([0.4, 0.14, 0.4], [x, y + h - 0.05, z], Paint::Bone),
        cuboid([0.12, h * 0.45, 0.12], [x + 0.15, y + h * 0.72, z], Paint::Bone),
        post(0.1, 0.12, [x, y + h + 0.04, z], Paint::Char),
    ]
}

/// Four tallow candles stuck in a puddle of their own wax.
fn candle_cluster() -> Made {
    let mut pieces = vec![
        post(1.6, 0.1, [0., 0.05, 0.], Paint::Bone),
        sphere([1.1, 0.2, 0.9], [0.1, 0.1, 0.], Paint::Bone),
    ];
    for (h, x, z) in [(1.2, 0., 0.), (0.8, 0.5, 0.3), (0.6, -0.4, 0.4), (1., 0.2, -0.5)] {
        pieces.extend(tallow(h, [x, z], 0.));
    }
    pieces.push(flame(
        [1.18, 1.1, 1.18],
        [0., 1.2, -0.1],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &CANDLE_CLUSTER,
    ));
    made("candle cluster", pieces)
        .first(&[Paint::Bone, Paint::Char])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0.1, 1.1, 0.05]}))
}

/// A candle stuck on a boulder in a spill of wax, moss staining the floor at the rock's foot.
fn candle_on_rock() -> Made {
    let mut pieces = vec![
        dodecahedron([2.6, 2., 2.2], [0., 0.8, 0.], Paint::Rock)
            .turned([20., 0., 0.])
            .wearing(Material::Rock, 1.5),
        sphere([2.8, 0.1, 2.], [0.3, 0., 0.5], Paint::Moss).mark(),
        sphere([0.9, 0.2, 0.8], [0., 1.72, 0.], Paint::Bone),
        cuboid([0.14, 0.5, 0.2], [0.42, 1.5, 0.1], Paint::Bone).turned([0., 0., -25.]),
    ];
    pieces.extend(tallow(0.9, [0., 0.], 1.7));
    pieces.push(flame(
        [0.28, 0.5, 0.28],
        [0., 2.9, 0.],
        "#ffc23a",
        4,
        0.03,
        1.6,
        &CANDLE_ON_ROCK,
    ));
    made("candle on rock", pieces)
        .first(&[Paint::Bone, Paint::Rock, Paint::Moss])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0, 2.8, 0]}))
}

/// A crude totem: a bark post daubed with red rings, a crossbar hung with skulls, a horned beast
/// skull on top, feathers and rags tied on.
fn crude_totem() -> Made {
    let mut pieces = vec![
        post(1., 7., [0., 3.5, 0.], Paint::Bark)
            .tapered(0.85)
            .wearing(Material::Grain, 2.),
        post(1.2, 0.5, [0., 0.25, 0.], Paint::Bark),
        post(1.04, 0.4, [0., 3., 0.], Paint::Red),
        post(1.0, 0.4, [0., 4.2, 0.], Paint::Red),
        cuboid([0.5, 0.15, 0.1], [0., 3.6, 0.47], Paint::Red).turned([0., 0., 45.]),
        cuboid([0.5, 0.15, 0.1], [0., 3.6, 0.47], Paint::Red).turned([0., 0., -45.]),
        cuboid([3.2, 0.4, 0.4], [0., 5.5, 0.], Paint::DarkWood),
        post(0.5, 0.5, [0., 5.5, 0.], Paint::Rope).turned([0., 0., 90.]),
        sphere([1.2, 1.3, 1.3], [0., 7.55, 0.], Paint::Bone),
        cuboid([0.8, 0.4, 0.5], [0., 7.1, 0.55], Paint::Bone),
        sphere([0.3, 0.3, 0.12], [-0.25, 7.6, 0.6], Paint::Char),
        sphere([0.3, 0.3, 0.12], [0.25, 7.6, 0.6], Paint::Char),
        cone([0.3, 1.4, 0.3], [0.55, 8.4, 0.], Paint::Antler).turned([0., 0., -25.]),
        cone([0.3, 1.4, 0.3], [-0.55, 8.4, 0.], Paint::Antler).turned([0., 0., 25.]),
    ];
    for side in [-1., 1.] {
        pieces.push(post(0.1, 0.4, [side * 1.5, 5.6, 0.], Paint::Rope));
        pieces.push(sphere([0.7, 0.8, 0.8], [side * 1.5, 5.0, 0.], Paint::Bone));
        pieces.push(sphere(
            [0.18, 0.2, 0.1],
            [side * 1.5 - 0.15, 5.05, 0.38],
            Paint::Char,
        ));
        pieces.push(sphere(
            [0.18, 0.2, 0.1],
            [side * 1.5 + 0.15, 5.05, 0.38],
            Paint::Char,
        ));
        pieces.push(
            cuboid([0.3, 1.1, 0.1], [side * 1.0, 4.9, 0.22], Paint::Fabric).turned([0., 0., side * 6.]),
        );
        pieces.push(
            cone([0.18, 0.9, 0.1], [side * 0.6, 4.95, 0.26], Paint::Cloth).turned([
                0.,
                0.,
                180. + side * 15.,
            ]),
        );
    }
    made("crude totem", pieces).first(&[Paint::Bark, Paint::Bone, Paint::Red])
}

/// Bones gnawed clean and scraps of meat on them, dropped about.
fn gnawed_scraps() -> Made {
    let mut pieces = bone(1.8, 0.25, [0., 0.15, 0.], 30.);
    pieces.extend(bone(1.4, 0.2, [0.8, 0.12, 0.6], 110.));
    pieces.extend([
        sphere([0.7, 0.55, 0.8], [-0.7, 0.28, 0.5], Paint::Bone),
        sphere([0.2, 0.2, 0.12], [-0.85, 0.35, 0.86], Paint::Char),
        sphere([0.9, 0.4, 0.7], [0.5, 0.2, -0.7], Paint::Meat),
        sphere([0.6, 0.25, 0.4], [0.6, 0.3, -0.7], Paint::Blood),
        sphere([0.5, 0.3, 0.4], [-0.4, 0.15, -0.6], Paint::Meat),
    ]);
    made("gnawed scraps", pieces).first(&[Paint::Bone, Paint::Meat, Paint::Blood])
}

/// Hides heaped for a bed: two pelts with their fur up, a rolled one for a pillow.
fn hide_bedding() -> Made {
    let pieces = vec![
        cuboid([5., 0.3, 3.4], [0., 0.15, 0.], Paint::Leather).turned([8., 0., 0.]),
        sphere([5.2, 0.3, 3.6], [0., 0.22, 0.], Paint::Leather).turned([8., 0., 0.]),
        sphere([4.2, 0.3, 3.1], [0.4, 0.42, 0.2], Paint::Fur)
            .turned([-12., 0., 0.])
            .wearing(Material::Thatch, 0.4),
        cuboid([0.8, 0.12, 0.6], [2.4, 0.42, 1.1], Paint::Fur).turned([-30., 0., 0.]),
        zrod(0.7, 1.3, [-1.6, 0.75, 0.], Paint::Fur).wearing(Material::Thatch, 0.4),
        zrod(0.74, 0.12, [-1.6, 0.75, 0.4], Paint::Rope),
        zrod(0.74, 0.12, [-1.6, 0.75, -0.4], Paint::Rope),
    ];
    made("hide bedding", pieces).first(&[Paint::Leather, Paint::Fur, Paint::Rope])
}

/// A shelter of hides stitched over poles: a cone with a red band, the poles crossing out of
/// the smoke hole, a flap rolled up over its door.
fn hide_shelter() -> Made {
    let mut pieces = vec![
        cone([7., 6., 7.], [0., 3., 0.], Paint::Leather).wearing(Material::Burlap, 1.5),
        post(6.1, 0.4, [0., 0.9, 0.], Paint::Red).tapered(0.95),
        cuboid([1.5, 2.3, 1.4], [0., 1.15, 2.9], Paint::Char).hole(),
        rod(0.4, 1.8, [0., 2.35, 2.2], Paint::Fur, 0., 0.),
    ];
    for k in 0..6 {
        let a = k as f64 * 60. + 15.;
        let [x, z] = yawed([0.25, 0.], a);
        pieces.push(post(0.2, 2.2, [x, 6.5, z], Paint::PaleWood).turned([a, 0., 20.]));
    }
    let stitches: Vec<_> = (0..3)
        .map(|k| {
            let a = k as f64 * TAU / 3. + 0.5;
            tube(vec![
                [a.cos() * 3.3, 0.3, a.sin() * 3.3, 0.06],
                [a.cos() * 1.9, 2.8, a.sin() * 1.9, 0.06],
                [a.cos() * 0.6, 5.0, a.sin() * 0.6, 0.06],
            ])
        })
        .collect();
    pieces.push(tubes(&stitches, Paint::Rope, Section::POLE));
    made("hide shelter", pieces).first(&[Paint::Leather, Paint::PaleWood, Paint::Red])
}

/// A nest of woven sticks round a hollow lined with down, three speckled eggs in it.
fn nest() -> Made {
    let weave: Vec<_> = (0..6)
        .map(|k| {
            let a0 = k as f64 * 1.1;
            tube(
                (0..=12)
                    .map(|i| {
                        let a = a0 + i as f64 * TAU / 10.;
                        let r = 1.55 + (i as f64 * 1.7 + k as f64).sin() * 0.15;
                        [
                            a.cos() * r,
                            0.25 + (k % 3) as f64 * 0.18 + (a * 2.).sin() * 0.06,
                            a.sin() * r,
                            0.1,
                        ]
                    })
                    .collect(),
            )
        })
        .collect();
    let mut pieces = vec![
        post(3., 0.4, [0., 0.2, 0.], Paint::Bark).tapered(1.1),
        tubes(&weave, Paint::Bark, Section::POLE),
        post(2.4, 0.1, [0., 0.42, 0.], Paint::Fur),
    ];
    for k in 0..4 {
        let a = k as f64 * 45. + 10.;
        pieces.push(rod(
            0.18,
            3.6,
            [0., 0.5, 0.],
            Paint::Weathered,
            a,
            (k as f64 * 2.3).sin() * 6.,
        ));
    }
    for (at, roll) in [
        ([0., 0.6, 0.], 0.),
        ([0.5, 0.55, 0.3], 20.),
        ([-0.4, 0.55, 0.4], -20.),
    ] {
        pieces.push(sphere([0.6, 0.8, 0.6], at, Paint::Shell).turned([0., 0., roll]));
    }
    pieces.push(sphere([0.12, 0.1, 0.1], [0.12, 0.75, 0.29], Paint::Bark));
    pieces.push(sphere([0.12, 0.1, 0.1], [0.66, 0.68, 0.58], Paint::Bark));
    made("nest", pieces).first(&[Paint::Bark, Paint::Shell, Paint::Fur])
}
const CANDLE_CLUSTER: [&str; 12] = [
    "AAgAgAgBAMgAgCgBAOgAgDgBAHgAgEgBAEgAgFgBAA",
    "AAgAgAgBAJgAgBgBAKgAgCgBAFgAgDgBADgAgEgBAA",
    "AAgAgAgBAIgAgBgBAJgAgCgBAFgAgDgBADgAgEgBAA",
    "AAgFf8gEAMgFf-gEAOgFf_gEAHgFgAgEAEgFgBgEAA",
    "AAgFf8gEAJgFf9gEAKgFf-gEAFgFf_gEADgFgAgEAA",
    "AAgFf8gFAIgFf9gEAJgFf-gEAFgFf_gEADgFgAgEAA",
    "AAf8f6gFAMf8f8gFAOf8f9gFAHf8f-gFAEf8f_gFAA",
    "AAf8f6gFAJf8f7gFAKf8f8gFAFf8f9gFADf8f-gFAA",
    "AAf8f6gFAIf8f7gFAJf8f8gFAFf8f9gFADf8f-gFAA",
    "AAgCf-f8AMgCgAf8AOgCgBf8AHgCgCf8AEgCgDf8AA",
    "AAgBf-f8AJgCf_f8AKgCgAf8AFgCgBf8ADgCgCf8AA",
    "AAgCf-f8AIgCf_f8AJgCgAf8AFgCgBf8ADgCgCf8AA",
];
const CANDLE_ON_ROCK: [&str; 3] = [
    "AAgAf9gAAMgAf_gAAOgAgAgAAHgAgBgAAEgAgCgAAA",
    "AAgAf9gAAJgAf-gAAKgAf_gAAFgAgAgAADgAgBgAAA",
    "AAgAf9gAAIgAf-gAAJgAf_gAAFgAgAgAADgAgBgAAA",
];
