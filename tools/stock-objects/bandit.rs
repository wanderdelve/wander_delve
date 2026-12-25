//! A bandits' camp: tents, a lean-to and bedrolls, a fire and a cook spit, a lookout, a
//! barricade, a weapon rack, a loot pile and a wanted poster. Each keeps its old size and how it
//! blocks.

use crate::kit::*;
use crate::sacred::embers;
use crate::street::crate_box;
use serde_json::json;
use std::f64::consts::TAU;

pub fn build() -> Vec<Made> {
    vec![
        bedroll().walk_through().see_through(),
        campfire(),
        cook_spit().see_through(),
        large_tent(),
        lean_to(),
        lookout_post(),
        loot_pile(),
        spiked_barricade(),
        tent(),
        wanted_poster(),
        weapon_rack().see_through(),
    ]
}

/// A ring of `n` stones `r` out round a fire, the ground scorched black round it, and its coals
/// heaped low in its middle, fading into the ground.
fn hearth(n: usize, r: f64) -> Vec<Piece> {
    let mut pieces = vec![
        post(r * 3.2, 0.1, [0., 0., 0.], Paint::Char).mark(),
        sphere([r * 1.1, 0.4, r * 1.1], [0., -0.08, 0.], Paint::Coals).blend(0.08),
    ];
    for k in 0..n {
        let a = k as f64 * TAU / n as f64;
        pieces.push(
            dodecahedron([0.9, 0.55, 0.75], [a.cos() * r, 0.22, a.sin() * r], Paint::Stone).turned([
                k as f64 * 41.,
                0.,
                0.,
            ]),
        );
    }
    pieces.push(sphere([0.8, 0.3, 0.8], [0., 0.2, 0.], Paint::Glow));
    pieces
}

/// A bedroll: a wool blanket spread out, a red bedding roll tied with straps at its head.
fn bedroll() -> Made {
    made(
        "bedroll",
        vec![
            cuboid([2.6, 0.25, 5.5], [0., 0.13, 0.4], Paint::Patch).wearing(Material::Burlap, 0.6),
            cuboid([2.4, 0.1, 2.4], [0.05, 0.28, 1.6], Paint::Fur).turned([4., 0., 0.]),
            rod(1.1, 2.6, [0., 0.55, -2.5], Paint::Fabric, 0., 0.).wearing(Material::Burlap, 0.5),
            rod(1.14, 0.15, [-0.7, 0.55, -2.5], Paint::Leather, 0., 0.),
            rod(1.14, 0.15, [0.7, 0.55, -2.5], Paint::Leather, 0., 0.),
        ],
    )
    .first(&[Paint::Patch, Paint::Fabric])
}

/// A campfire: a ring of stones, logs leaned together over glowing coals, flames and embers.
fn campfire() -> Made {
    let mut pieces = hearth(9, 1.8);
    for (k, at) in [[0., 0.25, 0.], [0., 0.25, 0.], [0., 0.25, 0.]]
        .into_iter()
        .enumerate()
    {
        pieces.push(rod(0.4, 2.6, at, Paint::Bark, k as f64 * 60., 12.).wearing(Material::Grain, 1.));
    }
    for (hex, size, at, ramp, tongues) in [
        ("#c22a08", [1.68, 1.82, 1.63], [0., 1.15, 0.], 3, &CAMPFIRE_0[..]),
        ("#ff8a1e", [1.16, 2.28, 1.06], [0., 1.45, 0.1], 5, &CAMPFIRE_1[..]),
        ("#ffc23a", [0.68, 2.65, 0.68], [0., 1.65, 0.], 4, &CAMPFIRE_2[..]),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.13, 1.845161290322581, tongues));
    }
    pieces.push(embers([1.5, 4.16, 1.5], [0., 3.47, 0.]));
    made("campfire", pieces)
        .first(&[Paint::Stone, Paint::Bark, Paint::Coals])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 45, "strength": 1.4, "at": [0, 1.2, 0]}))
}

/// A cook spit: forked stakes either side of a fire, a spit across them with a joint of meat
/// roasting on it, and a crank at one end.
fn cook_spit() -> Made {
    let mut pieces = hearth(7, 1.55);
    for (k, at) in [[0., 0.23, 0.], [0., 0.23, 0.], [0., 0.23, 0.]]
        .into_iter()
        .enumerate()
    {
        pieces.push(rod(0.36, 2.34, at, Paint::Bark, k as f64 * 60., 10.));
    }
    for x in [-2., 2.] {
        pieces.push(post(0.35, 3.4, [x, 1.7, 0.], Paint::DarkWood).wearing(Material::Grain, 1.));
        pieces.push(cuboid([0.6, 0.22, 0.22], [x - 0.15, 3.5, 0.], Paint::DarkWood).turned([0., 0., 35.]));
        pieces.push(cuboid([0.6, 0.22, 0.22], [x + 0.15, 3.5, 0.], Paint::DarkWood).turned([0., 0., -35.]));
    }
    pieces.extend([
        rod(0.15, 5., [0., 3.4, 0.], Paint::Iron, 0., 0.),
        sphere([2., 1.2, 1.2], [0., 3.4, 0.], Paint::Meat),
        sphere([1.5, 0.9, 0.9], [0.1, 3.45, 0.], Paint::Food),
        rod(0.4, 0.7, [-1.3, 3.4, 0.], Paint::Bone, 0., 0.),
        cuboid([0.12, 0.7, 0.12], [2.5, 3.1, 0.], Paint::Iron),
        rod(0.12, 0.4, [2.6, 2.75, 0.], Paint::Wood, 90., 0.),
    ]);
    for (hex, size, at, ramp, tongues) in [
        (
            "#c22a08",
            [1.46, 1.53, 1.51],
            [0., 0.915, 0.],
            4,
            &COOK_SPIT_0[..],
        ),
        (
            "#ff8a1e",
            [1.06, 1.99, 1.06],
            [0., 1.215, 0.],
            6,
            &COOK_SPIT_1[..],
        ),
        (
            "#ffc23a",
            [0.64, 2.36, 0.64],
            [0., 1.415, 0.],
            5,
            &COOK_SPIT_2[..],
        ),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.11, 1.6606451612903228, tongues));
    }
    made("cook spit", pieces)
        .first(&[Paint::DarkWood, Paint::Meat, Paint::Stone])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 40, "strength": 1.3, "at": [0, 1.1, 0]}))
}

/// A large round tent of patched canvas: its wall and peaked roof, a door flap tied back, a
/// centre pole with a rag flag, guy ropes out to stakes.
fn large_tent() -> Made {
    let mut pieces = vec![
        post(14., 5., [0., 2.5, 0.], Paint::Canvas).wearing(Material::Burlap, 1.5),
        cone([16., 6., 16.], [0., 8., 0.], Paint::Canvas).wearing(Material::Burlap, 1.5),
        post(14.4, 0.4, [0., 5.0, 0.], Paint::Weathered),
        cuboid([3., 4., 0.6], [0., 2., 6.9], Paint::Char).hole(),
        cuboid([1.2, 3.8, 0.2], [2.0, 2.1, 7.1], Paint::Patch).turned([0., 0., 8.]),
        cuboid([2., 1.6, 0.15], [-3.8, 3.2, 6.0], Paint::Patch).turned([-30., 0., 0.]),
        cuboid([1.6, 1.2, 0.15], [5.2, 6.8, 2.6], Paint::Patch).turned([-62., 30., 0.]),
        post(0.4, 1.6, [0., 11.2, 0.], Paint::DarkWood),
        cuboid([1.4, 0.8, 0.1], [0.75, 11.5, 0.], Paint::Fabric).turned([0., 0., -6.]),
    ];
    let mut guys = vec![];
    for k in 0..6 {
        let a = k as f64 * TAU / 6. + 0.5;
        let (s, c) = a.sin_cos();
        guys.push(tube(vec![
            [c * 7.6, 5.2, s * 7.6, 0.05],
            [c * 9.4, 0.1, s * 9.4, 0.05],
        ]));
        pieces.push(post(0.15, 0.6, [c * 9.4, 0.25, s * 9.4], Paint::PaleWood));
    }
    pieces.push(tubes(&guys, Paint::Rope, Section::POLE));
    made("large tent", pieces).first(&[Paint::Canvas, Paint::DarkWood, Paint::Patch])
}

/// A lean-to: a pole frame with a thatched roof sloping to the ground at the back, lashed at its
/// corners, a bed of fern under it.
fn lean_to() -> Made {
    made(
        "lean-to",
        vec![
            post(0.4, 5.5, [-3.5, 2.75, 2.], Paint::Bark).wearing(Material::Grain, 1.),
            post(0.4, 5.5, [3.5, 2.75, 2.], Paint::Bark).wearing(Material::Grain, 1.),
            rod(0.35, 8., [0., 5.4, 2.], Paint::Bark, 0., 0.),
            cuboid([8., 0.4, 7.], [0., 3.1, -0.6], Paint::OldStraw)
                .turned([0., -40., 0.])
                .wearing(Material::Thatch, 1.5),
            zrod(0.25, 7.4, [-3.6, 3.1, -0.6], Paint::Bark).turned([0., 50., 0.]),
            zrod(0.25, 7.4, [3.6, 3.1, -0.6], Paint::Bark).turned([0., 50., 0.]),
            post(0.42, 0.3, [-3.5, 5.0, 2.], Paint::Rope),
            post(0.42, 0.3, [3.5, 5.0, 2.], Paint::Rope),
            sphere([5., 0.3, 3.], [0., 0.1, 0.4], Paint::Leaves),
        ],
    )
    .first(&[Paint::OldStraw, Paint::Bark])
}

/// A lookout post: four tall legs braced across, a planked platform with a boarded rail, a
/// thatched gable roof, a ladder up one side.
fn lookout_post() -> Made {
    let mut pieces = vec![];
    for [x, z] in [[-2., -2.], [2., -2.], [-2., 2.], [2., 2.]] {
        pieces.push(cuboid([0.5, 14., 0.5], [x, 7., z], Paint::Bark).wearing(Material::Grain, 2.));
    }
    pieces.extend([
        cuboid([5.4, 0.4, 5.4], [0., 10., 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([5.4, 1.6, 0.25], [0., 11., -2.5], Paint::Weathered).wearing(Material::Boards, 0.6),
        cuboid([5.4, 1.6, 0.25], [0., 11., 2.5], Paint::Weathered).wearing(Material::Boards, 0.6),
        cuboid([0.25, 1.6, 5.4], [2.5, 11., 0.], Paint::Weathered).wearing(Material::Boards, 0.6),
        cuboid([0.25, 1.6, 5.4], [-2.5, 11., 0.], Paint::Weathered).wearing(Material::Boards, 0.6),
        wedge([5.8, 2., 2.9], [0., 15., -1.45], Paint::OldStraw)
            .turned([180., 0., 0.])
            .wearing(Material::Thatch, 1.5),
        wedge([5.8, 2., 2.9], [0., 15., 1.45], Paint::OldStraw).wearing(Material::Thatch, 1.5),
        tubes(
            &[
                tube(vec![[-2., 1., -2., 0.12], [-2., 9., 2., 0.12]]),
                tube(vec![[-2., 1., 2., 0.12], [-2., 9., -2., 0.12]]),
                tube(vec![[2., 1., -2., 0.12], [2., 9., 2., 0.12]]),
                tube(vec![[2., 1., 2., 0.12], [2., 9., -2., 0.12]]),
                tube(vec![[-2., 1., -2., 0.12], [2., 9., -2., 0.12]]),
                tube(vec![[2., 1., -2., 0.12], [-2., 9., -2., 0.12]]),
            ],
            Paint::DarkWood,
            Section::POLE,
        ),
    ]);
    for y in [1.5, 3., 4.5, 6., 7.5, 9.] {
        pieces.push(cuboid([1.4, 0.2, 0.2], [0., y, 2.6], Paint::Wood));
    }
    pieces.push(cuboid([0.2, 10., 0.2], [-0.7, 5., 2.65], Paint::DarkWood));
    pieces.push(cuboid([0.2, 10., 0.2], [0.7, 5., 2.65], Paint::DarkWood));
    made("lookout post", pieces)
        .first(&[Paint::Bark, Paint::OldStraw, Paint::Wood])
        .with(
            "sightCuts",
            json!([
                {"along": [0, 0, 1], "outline": [[-1.75, -1, 0], [1.75, -1, 0], [1.75, 9.7, 0], [-1.75, 9.7, 0]]},
                {"along": [1, 0, 0], "outline": [[0, -1, -1.75], [0, -1, 1.75], [0, 9.7, 1.75], [0, 9.7, -1.75]]}
            ]),
        )
}

/// A loot pile: a banded chest, a heap of coins with a goblet in it, two tied sacks, a sword
/// thrown down across it.
fn loot_pile() -> Made {
    let mut pieces = vec![
        cuboid([2.6, 1.4, 1.6], [-1.2, 0.7, -0.4], Paint::RedWood)
            .turned([20., 0., 0.])
            .wearing(Material::Boards, 0.5),
        rod(1.6, 2.6, [-1.2, 1.4, -0.4], Paint::RedWood, 20., 0.).wearing(Material::Boards, 0.5),
        cuboid([0.2, 1.45, 1.65], [-2.1, 0.72, -0.07], Paint::Iron).turned([20., 0., 0.]),
        cuboid([0.2, 1.45, 1.65], [-0.3, 0.72, -0.73], Paint::Iron).turned([20., 0., 0.]),
        cuboid([0.4, 0.5, 0.1], [-0.92, 1.05, 0.38], Paint::Gold).turned([20., 0., 0.]),
        sphere([3., 1., 2.4], [1., 0.3, 0.6], Paint::Gold),
        sphere([1.6, 0.8, 1.4], [0.3, 0.5, 1.2], Paint::Gold),
        post(0.6, 0.8, [1.6, 0.9, 0.3], Paint::Gold).tapered(1.5),
        post(0.2, 0.3, [1.6, 0.55, 0.3], Paint::Gold),
        sphere([1.44, 1.8, 1.26], [2.2, 0.9, -1.1], Paint::Canvas)
            .turned([0., 0., -15.])
            .wearing(Material::Burlap, 0.5),
        post(0.45, 0.41, [2.2, 1.84, -1.1], Paint::Canvas).tapered(1.5),
        post(0.5, 0.12, [2.18, 1.7, -1.1], Paint::Rope),
        sphere([1.28, 1.6, 1.12], [-2.6, 0.8, 1.], Paint::Canvas)
            .turned([0., 0., 20.])
            .wearing(Material::Burlap, 0.5),
        post(0.4, 0.36, [-2.6, 1.64, 1.], Paint::Canvas).tapered(1.5),
        post(0.45, 0.12, [-2.62, 1.5, 1.], Paint::Rope),
        cuboid([0.12, 0.15, 2.2], [0.4, 0.55, -1.2], Paint::Steel).turned([30., 0., 15.]),
        cuboid([0.9, 0.12, 0.15], [0.12, 0.42, -0.05], Paint::Iron).turned([30., 0., 15.]),
        rod(0.14, 0.5, [-0.05, 0.38, 0.27], Paint::Leather, 120., 15.),
        sphere([0.3, 0.26, 0.3], [0.6, 0.78, 0.9], Paint::Berry),
    ];
    pieces.extend(crate_box([1.4, 1.2, 1.4], [3., 0.6, 1.3], [-15., 0., 0.]));
    made("loot pile", pieces).first(&[Paint::RedWood, Paint::Gold, Paint::Canvas])
}

/// A spiked barricade: a log on the ground with sharpened stakes crossed through it, lashed at
/// the crossings.
fn spiked_barricade() -> Made {
    let mut pieces = vec![rod(1., 10., [0., 2.2, 0.], Paint::Bark, 0., 0.).wearing(Material::Grain, 1.5)];
    for x in [-4., -2., 0., 2., 4.] {
        for pitch in [45., -45.] {
            pieces.push(
                post(0.4, 6.5, [x, 2.2, 0.], Paint::PaleWood)
                    .turned([0., pitch, 0.])
                    .tapered(0.2)
                    .wearing(Material::Grain, 1.),
            );
        }
        pieces.push(post(1.1, 0.3, [x, 2.2, 0.], Paint::Rope).turned([0., 0., 90.]));
    }
    made("spiked barricade", pieces).first(&[Paint::Bark, Paint::PaleWood])
}

/// A ridge tent of patched canvas on poles and a ridge pole, its door flap open, guy ropes to
/// stakes.
fn tent() -> Made {
    let (half, h, long): (f64, f64, f64) = (3.25, 5., 8.);
    let side = half.hypot(h);
    let lean = (half / h).atan().to_degrees();
    let mut pieces = vec![
        cuboid([long, side, 0.1], [0., h / 2., -half / 2.], Paint::Canvas)
            .turned([0., lean, 0.])
            .wearing(Material::Burlap, 1.),
        cuboid([long, side, 0.1], [0., h / 2., half / 2.], Paint::Canvas)
            .turned([0., -lean, 0.])
            .wearing(Material::Burlap, 1.),
        wedge([0.1, 3., 1.4], [4.02, 1.5, 0.7], Paint::Char),
        wedge([0.1, 3.2, 1.5], [4.3, 1.6, 1.5], Paint::Patch).turned([30., 0., 0.]),
        cuboid([1.6, 1.4, 0.12], [-1.5, 2.8, 1.35], Paint::Patch).turned([0., -lean, 0.]),
        rod(0.25, 8.6, [0., 5., 0.], Paint::DarkWood, 0., 0.),
        post(0.25, 5., [-4.1, 2.5, 0.], Paint::DarkWood),
        post(0.25, 5., [4.1, 2.5, 0.], Paint::DarkWood),
    ];
    let guys: Vec<_> = [-1., 1.]
        .into_iter()
        .map(|s: f64| tube(vec![[s * 4.1, 5., 0., 0.05], [s * 6.3, 0.1, 0., 0.05]]))
        .collect();
    pieces.push(tubes(&guys, Paint::Rope, Section::POLE));
    for s in [-1., 1.] {
        pieces.push(post(0.12, 0.5, [s * 6.3, 0.2, 0.], Paint::PaleWood));
    }
    made("tent", pieces).first(&[Paint::Canvas, Paint::DarkWood, Paint::Char])
}

/// A wanted poster on a plank board between two posts, a nail at each corner and a torn notice
/// below it.
fn wanted_poster() -> Made {
    let mut pieces = vec![
        post(0.4, 6., [-1.4, 3., 0.], Paint::Bark).wearing(Material::Grain, 1.),
        post(0.4, 6., [1.4, 3., 0.], Paint::Bark).wearing(Material::Grain, 1.),
        cuboid([3.6, 2.6, 0.2], [0., 4., 0.], Paint::Weathered).wearing(Material::Boards, 0.5),
        cuboid([1.6, 2., 0.1], [0., 4., 0.13], Paint::Cloth).with(
            "texts",
            json!([{"name": "title", "text": "WANTED", "ink": "7", "face": "0,0,1", "at": [0.5, 0.5], "size": [1.4, 0.35], "turn": 0}]),
        ),
        cuboid([0.9, 0.7, 0.1], [0.9, 3.0, 0.14], Paint::Cloth).turned([0., 0., -8.]),
        cuboid([0.6, 0.1, 0.1], [0., 4.6, 0.2], Paint::Char),
        sphere([0.4, 0.45, 0.1], [0., 4.15, 0.19], Paint::Char),
        cuboid([0.9, 0.1, 0.1], [0., 3.4, 0.2], Paint::Char),
    ];
    for [x, y] in [[-0.7, 4.9], [0.7, 4.9], [-0.7, 3.1], [0.7, 3.1]] {
        pieces.push(sphere([0.1, 0.1, 0.1], [x, y, 0.2], Paint::Iron));
    }
    made("wanted poster", pieces).first(&[Paint::Bark, Paint::Cloth])
}

/// A weapon rack: a frame of posts and rails holding five spears upright in a slotted base, two
/// painted shields leaning at its foot.
fn weapon_rack() -> Made {
    let mut pieces = vec![
        cuboid([0.35, 4.5, 0.35], [-2.5, 2.25, 0.], Paint::DarkWood),
        cuboid([0.35, 4.5, 0.35], [2.5, 2.25, 0.], Paint::DarkWood),
        cuboid([5.4, 0.3, 0.3], [0., 4., 0.], Paint::DarkWood),
        cuboid([5.4, 0.3, 1.2], [0., 0.6, 0.], Paint::DarkWood).wearing(Material::Grain, 1.),
        cuboid([0.3, 0.3, 1.6], [-2.5, 0.15, 0.], Paint::DarkWood),
        cuboid([0.3, 0.3, 1.6], [2.5, 0.15, 0.], Paint::DarkWood),
    ];
    for x in [-1.8, -0.9, 0., 0.9, 1.8] {
        pieces.push(post(0.15, 6., [x, 3.2, -0.1], Paint::Wood).turned([0., -6., 0.]));
        pieces.push(cone([0.3, 0.8, 0.12], [x, 6.6, -0.42], Paint::Steel).turned([0., -6., 0.]));
    }
    for (x, face) in [(-1.3, Paint::Red), (1.3, Paint::Blue)] {
        pieces.push(
            post(2.4, 0.2, [x, 1.6, 1.], face)
                .turned([0., 70., 0.])
                .wearing(Material::Boards, 0.5),
        );
        pieces.push(post(2.5, 0.12, [x, 1.6, 0.97], Paint::Iron).turned([0., 70., 0.]));
        pieces.push(sphere([0.5, 0.5, 0.3], [x, 1.63, 1.12], Paint::Steel).turned([0., 70., 0.]));
    }
    made("weapon rack", pieces).first(&[Paint::DarkWood, Paint::Steel, Paint::Red])
}

const CAMPFIRE_0: [&str; 7] = [
    "AAgGf4gAAagFf6gAAdgFf9gAAZgEf_gAAQgEgBgAAMgDgDf_AHgEgGf_AA",
    "AAgDf4gFAagDf6gFAdgCf9gEAZgCf_gEAQgCgBgDAMgBgDgDAHgBgGgDAA",
    "AAf9f4gFAaf9f7gFAdf-f-gEAZf-gAgEAQf_gDgDAMf_gGgDAHf_gJgDAA",
    "AAf6f4gBAaf7f7gBAdf7f9gBAZf8gAgAAQf8gCgAAMf9gFgAAHf8gHgAAA",
    "AAf7f4f8Aaf8f7f8Adf9f9f9AZf9gAf9AQf9gDf9AMf-gGf9AHf-gIf9AA",
    "AAgBf4f6AagBf7f7AdgBf-f8AZgBgAf8AQgBgDf9AMgBgGf9AHgCgJf9AA",
    "AAgGf4f-AagFf6f-AdgEf8f-AZgEf_f_AQgDgBf_AMgDgDf_AHgDgFf_AA",
];
const CAMPFIRE_1: [&str; 5] = [
    "AAgDf1gAAZgDf4gAAcgDf7gAAYgCf_gAAPgCgCgAALgCgFgAAHgDgIgAAA",
    "AAgAf1gCAZgAf4gCAcgAf8gCAYgAf_gBAPgAgDgBALgAgGgCAHgAgJgCAA",
    "AAf9f1gAAZf9f4gAAcf-f7gAAYf-f_gAAPf-gCgAALf-gFgAAHf-gIgBAA",
    "AAf-f1f9AZf-f5f9Acf-f8f9AYf-gAf9APf-gEf9ALf-gIf9AHf-gLf9AA",
    "AAgDf1f9AZgCf4f9AcgCf7f9AYgCf-f9APgCgBf-ALgCgFf9AHgCgIf9AA",
];
const CAMPFIRE_2: [&str; 3] = [
    "AAgBfzgBAVgBf3gAAYgBf8gAAVgBgAgAANgBgEgBAKgBgJgBAGgCgNgBAA",
    "AAf_fzgBAVf_f3gBAYf_f6gBAVf_f-gBANf_gCgBAKf_gGgBAGf-gJgBAA",
    "AAgAfzf_AVgAf3f_AYgAf8f_AVgAgAf_ANf_gEf_AKf_gIf_AGf_gNf-AA",
];
const COOK_SPIT_0: [&str; 7] = [
    "AAgFf6gAAXgFf8gAAagEf_gAAXgEgBgAAOgDgDgAALgDgGgAAHgDgIgAAA",
    "AAgBf6gFAXgBf8gFAagBf_gEAXgBgBgDAOgBgDgDALgBgGgDAHgBgIgDAA",
    "AAf9f6gEAXf9f8gEAaf9f_gDAXf-gBgDAOf-gDgCALf-gGgCAHf-gIgCAA",
    "AAf7f6gBAXf8f8gCAaf8f-gCAXf9gAgCAOf9gCgCALf9gEgCAHf9gGgCAA",
    "AAf7f6f-AXf8f8f-Aaf8f_f-AXf9gBf-AOf9gEf-ALf9gGf-AHf9gIf-AA",
    "AAgAf6f7AXgAf8f7AagAf-f8AXgAgBf8AOf_gDf9ALf_gFf9AHf_gHf9AA",
    "AAgFf6f9AXgEf8f-AagEf-f-AXgDgAf-AOgDgCf_ALgDgDf_AHgDgFf_AA",
];
const COOK_SPIT_1: [&str; 5] = [
    "AAgDf3gAAWgDf6gAAZgCf9gAAWgCgBgAAOgCgEgAAKgCgHgAAGgDgKgAAA",
    "AAgAf3gDAWgAf6gDAZgAf9gCAWgAf_gCAOgAgCgCAKgAgFgCAGgAgIgDAA",
    "AAf9f3gCAWf-f6gCAZf-f9gBAWf-gAgBAOf-gDgBAKf-gGgBAGf-gJgCAA",
    "AAf-f3f-AWf-f6f-AZf-f9f_AWf-f_f_AOf-gCf_AKf-gFf_AGf-gIf_AA",
    "AAgCf3f9AWgBf6f-AZgBf9f-AWgBgAf-AOgBgDf-AKgBgHf-AGgBgKf-AA",
];
const COOK_SPIT_2: [&str; 3] = [
    "AAgBf1gBATgBf4gAAWgBf8gAATgBf_gAAMgBgDgAAJgBgGgAAFgCgKgBAA",
    "AAf_f1gBATf_f5gBAWf_f9gBATf_gAgBAMf_gEgBAJf_gIgBAFf-gMgBAA",
    "AAgAf1f_ATgAf4f_AWgAf8f_ATgAf_f_AMgAgDf_AJf_gGf_AFf_gKf-AA",
];
