//! A fishing shore: boats afloat, beached and turned over, crab pots and fish crates, racks for
//! fish and nets, a mooring post, an anchor and a harbour lamp. Each keeps its old size and how
//! it blocks.

use crate::harbour::{coil, gunwale, keg, ring, strakes};
use crate::kit::*;
use crate::street::crate_box;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

pub fn build() -> Vec<Made> {
    vec![
        anchor(),
        beached_boat(),
        crab_pot(),
        fish_crates(),
        fish_drying_rack().see_through(),
        harbour_lamp().see_through(),
        mooring_post(),
        net_rack().see_through(),
        rowboat(),
        upturned_boat(),
    ]
}

/// A fish hanging by its tail from `[x, y, z]`, `long` long: its body, tail and a fin.
fn hung_fish([x, y, z]: [f64; 3], long: f64) -> Vec<Piece> {
    vec![
        cone([0.4, 0.4, 0.12], [x, y - 0.15, z], Paint::Fish),
        sphere([0.5, long, 0.25], [x, y - 0.3 - long / 2., z], Paint::Fish),
        sphere(
            [0.3, long * 0.5, 0.26],
            [x + 0.1, y - 0.3 - long / 2., z],
            Paint::Ash,
        ),
    ]
}

/// An iron anchor standing on its crown: shank, a stock across its head, curved arms with
/// flukes, a ring at the top.
fn anchor() -> Made {
    let arm = |side: f64| {
        tube(
            (0..=8)
                .map(|i| {
                    let a = PI + side * (i as f64 / 8. * 1.0 + 0.05);
                    [-a.sin() * 1.9, 2.3 + a.cos() * 1.9, 0., 0.2]
                })
                .collect(),
        )
    };
    let fluke =
        |side: f64| cone([0.9, 1.0, 0.25], [side * 1.6, 1.45, 0.], Paint::Iron).turned([0., 0., -side * 35.]);
    made(
        "anchor",
        vec![
            post(0.4, 5.2, [0., 2.9, 0.], Paint::Iron).tapered(0.8),
            tubes(&[arm(-1.), arm(1.)], Paint::Iron, Section::POLE),
            fluke(-1.),
            fluke(1.),
            sphere([0.6, 0.45, 0.45], [0., 0.32, 0.], Paint::Iron),
            zrod(0.3, 3., [0., 5.2, 0.], Paint::Iron),
            sphere([0.4, 0.4, 0.4], [0., 5.2, 1.5], Paint::Iron),
            sphere([0.4, 0.4, 0.4], [0., 5.2, -1.5], Paint::Iron),
            tubes(
                &[ring([0., 5.8, 0.], 0.38, 0.08, true)],
                Paint::Rusty,
                Section::POLE,
            ),
            sphere([0.5, 0.3, 0.5], [0.7, 0.1, 0.4], Paint::Moss),
        ],
    )
    .first(&[Paint::Iron, Paint::Rusty])
}

/// Turns `[x, y, z]` round x by `roll` degrees, then round y by `yaw`, and lowers it by `sink`.
fn rolled([x, y, z]: [f64; 3], roll: f64, yaw: f64, sink: f64) -> [f64; 3] {
    let (rs, rc) = roll.to_radians().sin_cos();
    let [y, z] = [y * rc - z * rs, y * rs + z * rc];
    let (ys, yc) = yaw.to_radians().sin_cos();
    [x * yc + z * ys, y - sink, -x * ys + z * yc]
}

/// A boat run up the beach and heeled over on its side, sunk in the sand, its mast stump
/// leaning with it.
fn beached_boat() -> Made {
    let (roll, yaw, sink) = (20., 0., 0.55);
    let lean = |tubes: Vec<Tube>| -> Vec<Tube> {
        tubes
            .into_iter()
            .map(|t| {
                tube(
                    t.points
                        .into_iter()
                        .map(|[x, y, z, r]| {
                            let [x, y, z] = rolled([x, y, z], roll, yaw, sink);
                            [x, y, z, r]
                        })
                        .collect(),
                )
            })
            .collect()
    };
    let hull = [16., 6., 3.2, 0.7];
    let mast = lean(vec![tube(vec![[0.5, 0.6, 0., 0.25], [0.5, 6.3, 0., 0.2]])]);
    let thwart = |x: f64| {
        let [x, y, z] = rolled([x, 2.5, 0.], roll, yaw, sink);
        cuboid([0.7, 0.14, 5.0], [x, y, z], Paint::Wood).turned([0., roll, 0.])
    };
    made(
        "beached boat",
        vec![
            tubes(
                &lean(strakes(16., 6., 3.2, 0.7, 6, 0.35, false)),
                Paint::Weathered,
                Section::POLE,
            ),
            tubes(&lean(gunwale(hull, 0.35, 0.42)), Paint::Red, Section::POLE),
            tubes(&mast, Paint::DarkWood, Section::POLE),
            thwart(-3.),
            thwart(2.8),
            sphere([12., 0.4, 4.], [0., 0.9, 0.3], Paint::DarkWood).turned([0., roll, 0.]),
            sphere([18., 1.2, 9.], [0., -0.1, 0.4], Paint::WetStone),
            sphere([1.2, 0.3, 0.9], [5.4, 0.45, -3.4], Paint::Leaves),
        ],
    )
    .first(&[Paint::Weathered, Paint::Red, Paint::WetStone])
}

/// A crab pot lying on its side: netted hoops on a plank frame with runners, a rope coiled by it.
fn crab_pot() -> Made {
    let hoops: Vec<Tube> = [-1.3, -0.45, 0.45, 1.3]
        .into_iter()
        .map(|x| {
            tube(
                (0..=16)
                    .map(|i| {
                        let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                        [x, 1. + s * 0.98, c * 0.98, 0.07]
                    })
                    .collect(),
            )
        })
        .collect();
    let slats: Vec<Tube> = (0..6)
        .map(|k| {
            let (s, c) = (k as f64 * TAU / 6.).sin_cos();
            tube(vec![
                [-1.4, 1. + s * 0.98, c * 0.98, 0.05],
                [1.4, 1. + s * 0.98, c * 0.98, 0.05],
            ])
        })
        .collect();
    let mut r = Steady::named("coast/crab pot");
    made(
        "crab pot",
        vec![
            rod(1.9, 2.8, [0., 1., 0.], Paint::Ash, 0., 0.).wearing(Material::Burlap, 0.3),
            tubes(&hoops, Paint::DarkWood, Section::POLE),
            tubes(&slats, Paint::DarkWood, Section::POLE),
            cone([0.9, 0.7, 0.9], [1.25, 1., 0.], Paint::Char).turned([0., 0., 90.]),
            cuboid([3.1, 0.15, 0.15], [0., 2.02, 0.], Paint::DarkWood),
            cuboid([0.15, 0.15, 2.2], [-1.3, 0.1, 0.], Paint::DarkWood),
            cuboid([0.15, 0.15, 2.2], [1.3, 0.1, 0.], Paint::DarkWood),
            coil(&mut r, 2, 0.8, 0.07, [1.3, 0., 1.4]),
        ],
    )
    .first(&[Paint::Ash, Paint::DarkWood, Paint::Rope])
}

/// Fish crates: two crates side by side, one of them heaped with fish, a third set crooked on
/// top.
fn fish_crates() -> Made {
    let mut pieces = crate_box([2.4, 2.4, 2.4], [-1.3, 1.2, 0.], [0., 0., 0.]);
    pieces.extend(crate_box([2.4, 2.4, 2.4], [1.3, 1.2, 0.2], [6., 0., 0.]));
    pieces.extend(crate_box([2., 2., 2.], [0., 3.4, 0.], [-10., 0., 0.]));
    for (k, x) in [-2., -1.55, -1.1, -0.65].into_iter().enumerate() {
        let yaw = 20. + k as f64 * 15.;
        pieces.push(
            sphere([0.5, 0.3, 1.6], [x, 2.47, 0.1 - k as f64 * 0.1], Paint::Fish).turned([yaw, 0., 0.]),
        );
        pieces.push(cone([0.35, 0.35, 0.1], [x - 0.25, 2.47, 0.9], Paint::Fish).turned([yaw, 90., 0.]));
    }
    pieces.push(sphere([1.6, 0.25, 1.6], [-1.3, 2.42, 0.], Paint::Cloth));
    made("fish crates", pieces).first(&[Paint::LightWood, Paint::DarkWood, Paint::Fish])
}

/// A fish drying rack: splayed legs at each end, a pole across, fish hung from it by twine.
fn fish_drying_rack() -> Made {
    let mut pieces = vec![];
    for x in [-3., 3.] {
        pieces.push(cuboid([0.3, 6., 0.3], [x, 2.8, -0.9], Paint::Bark).turned([0., -18., 0.]));
        pieces.push(cuboid([0.3, 6., 0.3], [x, 2.8, 0.9], Paint::Bark).turned([0., 18., 0.]));
        pieces.push(post(0.35, 0.3, [x, 5.5, 0.], Paint::Rope).turned([0., 0., 90.]));
    }
    pieces.push(rod(0.25, 7.2, [0., 5.5, 0.], Paint::Bark, 0., 0.).wearing(Material::Grain, 1.));
    for (k, x) in [-2.4, -1.2, 0., 1.2, 2.4].into_iter().enumerate() {
        let long = if k % 2 == 0 { 1.6 } else { 1.3 };
        pieces.push(post(0.1, 0.7, [x, 5.05, 0.], Paint::Rope));
        pieces.extend(hung_fish([x, 4.7, 0.], long));
    }
    made("fish drying rack", pieces).first(&[Paint::Bark, Paint::Fish, Paint::Rope])
}

/// A harbour lamp: a block plinth, a tall iron post with a collar, a caged lantern on a tray
/// under a pyramid cap, its flame lit at night.
fn harbour_lamp() -> Made {
    let mut pieces = vec![
        cuboid([2., 3., 2.], [0., 1.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        cuboid([2.2, 0.3, 2.2], [0., 3.05, 0.], Paint::LightStone).wearing(Material::Stone, 1.),
        post(0.4, 9., [0., 7.5, 0.], Paint::Iron),
        post(0.7, 0.4, [0., 3.4, 0.], Paint::Iron).tapered(0.6),
        post(0.55, 0.25, [0., 8., 0.], Paint::Worn),
        cuboid([1.6, 0.25, 1.6], [0., 11.6, 0.], Paint::Iron),
        cuboid([1.2, 1.6, 1.2], [0., 12.55, 0.], Paint::Shining("#f0d890", 85)),
        cuboid([1.6, 0.2, 1.6], [0., 13.45, 0.], Paint::Iron),
        pyramid([2., 1., 2.], [0., 14., 0.], Paint::Iron),
        sphere([0.25, 0.25, 0.25], [0., 14.5, 0.], Paint::Worn),
        flame(
            [0.32, 0.66, 0.32],
            [0., 12.1, 0.],
            "#ffc23a",
            4,
            0.03,
            1.6,
            &HARBOUR_LAMP,
        ),
    ];
    for [x, z] in [[0.65, 0.65], [0.65, -0.65], [-0.65, 0.65], [-0.65, -0.65]] {
        pieces.push(post(0.12, 1.8, [x, 12.6, z], Paint::Iron));
    }
    made("harbour lamp", pieces)
        .first(&[Paint::Iron, Paint::Shining("#f0d890", 85), Paint::Stone])
        .with("light", json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 45, "strength": 1.2, "at": [0, 12.6, 0]}))
}

/// A mooring post: a tarred pile wrapped twice in rope, a line running off it to a coil on the
/// ground.
fn mooring_post() -> Made {
    let mut r = Steady::named("coast/mooring post");
    made(
        "mooring post",
        vec![
            post(1.3, 3.8, [0., 1.9, 0.], Paint::DarkWood)
                .tapered(0.9)
                .wearing(Material::Grain, 1.),
            sphere([1.2, 0.4, 1.2], [0., 3.8, 0.], Paint::DarkWood),
            coil(&mut r, 3, 1.55, 0.16, [0., 2.4, 0.]),
            tubes(
                &[tube(vec![
                    [0.7, 2.5, 0.1, 0.13],
                    [0.85, 1.4, 0.3, 0.13],
                    [0.95, 0.5, 0.7, 0.13],
                ])],
                Paint::Rope,
                Section::POLE,
            ),
            coil(&mut r, 2, 1.5, 0.12, [0.9, 0., 0.9]),
            post(1.35, 0.3, [0., 0.4, 0.], Paint::Moss),
        ],
    )
    .first(&[Paint::DarkWood, Paint::Rope])
}

/// A net rack: two posts and a pole, a net hung to dry in a mesh of cords with corks along its
/// foot, the rest of it heaped below.
fn net_rack() -> Made {
    let mut mesh = vec![];
    for k in 0..9 {
        let x = -3.6 + k as f64 * 0.9;
        mesh.push(tube(vec![
            [x, 5.7, 0., 0.04],
            [x + 0.2, 3.6, 0.05, 0.04],
            [x + 0.1, 1.6, 0., 0.04],
        ]));
    }
    for k in 0..5 {
        let y = 1.8 + k as f64 * 0.9;
        mesh.push(tube(vec![
            [-3.7, y, 0., 0.04],
            [0., y - 0.2, 0.08, 0.04],
            [3.7, y, 0., 0.04],
        ]));
    }
    let mut pieces = vec![
        post(0.4, 6., [-4., 3., 0.], Paint::Bark).wearing(Material::Grain, 1.5),
        post(0.4, 6., [4., 3., 0.], Paint::Bark).wearing(Material::Grain, 1.5),
        rod(0.3, 8.6, [0., 5.8, 0.], Paint::Bark, 0., 0.),
        tubes(&mesh, Paint::Ash, Section::POLE),
        sphere([7., 1.2, 0.8], [0., 1.0, 0.], Paint::Ash).wearing(Material::Burlap, 0.4),
        sphere([3., 0.8, 1.4], [1.6, 0.4, 0.4], Paint::Ash).wearing(Material::Burlap, 0.4),
    ];
    for x in [-3., -1.5, 0., 1.5, 3.] {
        pieces.push(sphere([0.3, 0.3, 0.3], [x, 1.6, 0.05], Paint::Gourd));
    }
    made("net rack", pieces).first(&[Paint::Ash, Paint::Bark, Paint::Gourd])
}

/// A rowboat: a clinker hull with a painted gunwale, floorboards and thwarts, its oars shipped.
fn rowboat() -> Made {
    let hull = [12., 4.6, 2., 0.55];
    made(
        "rowboat",
        vec![
            tubes(
                &strakes(12., 4.6, 2., 0.55, 5, 0.3, false),
                Paint::Weathered,
                Section::POLE,
            ),
            tubes(&gunwale(hull, 0.3, 0.32), Paint::Teal, Section::POLE),
            sphere([8.6, 0.25, 2.6], [0., 0.6, 0.], Paint::DarkWood),
            cuboid([0.8, 0.16, 4.2], [1.2, 1.75, 0.], Paint::Wood),
            cuboid([0.8, 0.16, 3.8], [-2.2, 1.75, 0.], Paint::Wood),
            cuboid([2., 0.16, 3.], [-4.3, 1.85, 0.], Paint::Wood),
            rod(0.2, 7., [0.5, 2.2, 1.7], Paint::LightWood, -8., -4.),
            rod(0.2, 7., [0.5, 2.2, -1.7], Paint::LightWood, 8., -4.),
            cuboid([1.8, 0.1, 0.55], [3.8, 1.95, 2.25], Paint::LightWood).turned([-8., 0., -4.]),
            cuboid([1.8, 0.1, 0.55], [3.8, 1.95, -2.25], Paint::LightWood).turned([8., 0., -4.]),
        ],
    )
    .first(&[Paint::Weathered, Paint::Wood, Paint::Teal])
}

/// A boat turned over on blocks, its keel up, a keg of tar beside it.
fn upturned_boat() -> Made {
    let mut pieces = vec![
        tubes(
            &strakes(12., 4.6, 2., 0.5, 5, 2.82, true),
            Paint::DarkWood,
            Section::POLE,
        ),
        cuboid([0.6, 0.6, 0.6], [-4., 0.3, 0.], Paint::Stone).wearing(Material::Stone, 0.6),
        cuboid([0.6, 0.6, 0.6], [4., 0.3, 0.], Paint::Stone).wearing(Material::Stone, 0.6),
    ];
    pieces.extend(keg([5.2, 0., 2.6], 1.6));
    pieces.push(post(1.7, 0.1, [5.2, 1.62, 2.6], Paint::Char));
    made("upturned boat", pieces).first(&[Paint::DarkWood, Paint::Stone])
}

const HARBOUR_LAMP: [&str; 3] = [
    "AAgAf9gAANgAf-gAAQgAgAgAAIgAgBgAAFgAgDgAAA",
    "AAgAf9gAAKgAf-gAAMgAf_gAAGgAgAgAAEgAgBgAAA",
    "AAgAf9gBAJgAf-gAALgAf_gAAGgAgAgAAEgAgBgAAA",
];
