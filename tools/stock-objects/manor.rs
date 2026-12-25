//! What makes a manor haunted and a keep gothic: suits of armour on stands, furniture left under
//! dust sheets, a bookcase fallen on its face, slashed portraits, cobwebs in the corners and over
//! the doors, a low glowing haze, candelabras burning cold, a pipe organ, a confessional,
//! gargoyles, a chandelier smashed on the floor, a chair knocked over and a carved newel post.
//!
//! The front of a standing thing faces +z. A wall thing hangs on a wall at x = 0 and reaches out
//! along +x; a corner's cobweb sits between walls at x = 0 and z = 0.

use crate::furniture::{chair, yawed};
use crate::kit::*;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "manor";

/// Skin in a painted portrait.
const SKIN: Paint = Paint::Fixed("#d8b898");
/// A sitter's dark hair.
const HAIR: Paint = Paint::Fixed("#4a3424");
/// Cold flame, pale blue.
const COLD_BLUE: &str = "#9cd4ff";
/// Cold flame, pale green.
const COLD_GREEN: &str = "#a4f0b4";
/// A ghostly haze's pale mist.
const MIST: Paint = Paint::Fixed("#cfe2f0");
/// The brighter motes in a haze.
const WISP: Paint = Paint::Fixed("#eaf6ff");

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "suit of armour", 2, |_, k| suit_of_armour(k)) {
        all.push(
            m.first(&[Paint::Steel, Paint::Worn, Paint::Plum])
                .tagged(&["armour", "statue", "manor", "gothic"]),
        );
    }
    all.push(sheeted_chair().tagged(&["chair", "furniture", "sheet", "manor", "haunted"]));
    for m in set(NAME, "sheeted furniture", 2, |_, k| sheeted_furniture(k)) {
        all.push(m.first(&[Paint::Cloth, Paint::Canvas, Paint::DarkWood]).tagged(&[
            "furniture",
            "sheet",
            "manor",
            "haunted",
        ]));
    }
    all.push(toppled_bookcase().low_blocking().tagged(&[
        "bookcase",
        "books",
        "furniture",
        "manor",
        "haunted",
    ]));
    for m in set(NAME, "slashed portrait", 2, |_, k| slashed_portrait(k)) {
        all.push(
            m.first(&[Paint::Gold, Paint::Bronze, Paint::Teal])
                .walk_through()
                .see_through()
                .tagged(&["portrait", "painting", "wall", "manor", "haunted"]),
        );
    }
    for m in set(NAME, "cobweb drape", 2, |_, k| cobweb_drape(k)) {
        all.push(
            m.first(&[Paint::Silk, Paint::Cloth])
                .walk_through()
                .see_through()
                .tagged(&["cobweb", "web", "manor", "haunted"]),
        );
    }
    all.push(
        ghostly_haze()
            .walk_through()
            .see_through()
            .tagged(&["haze", "mist", "ghost", "manor", "haunted", "light"]),
    );
    for (m, hex) in set(NAME, "cold candelabra", 2, |_, k| cold_candelabra(k))
        .into_iter()
        .zip([COLD_BLUE, COLD_GREEN])
    {
        all.push(
            m.first(&[Paint::Iron, Paint::Worn, Paint::Cloth])
                .with(
                    "light",
                    json!({"color": hex, "motion": "flicker", "radius": 22, "strength": 0.5,
                        "at": [0, 6.5, 0], "also": [[-1.6, 5.9, 0], [1.6, 5.9, 0]]}),
                )
                .see_through()
                .tagged(&["candelabra", "candles", "cold flame", "manor", "haunted", "light"]),
        );
    }
    all.push(pipe_organ().tagged(&["organ", "music", "manor", "gothic", "built-in"]));
    all.push(confessional().tagged(&["confessional", "booth", "manor", "gothic", "sacred"]));
    for m in set(NAME, "gargoyle", 2, |_, k| gargoyle_on_plinth(k)) {
        all.push(
            m.first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
                .tagged(&["gargoyle", "statue", "stone", "manor", "gothic"]),
        );
    }
    all.push(
        fallen_chandelier()
            .low_blocking()
            .tagged(&["chandelier", "debris", "manor", "haunted"]),
    );
    all.push(overturned_chair().low_blocking().see_through().tagged(&[
        "chair",
        "furniture",
        "debris",
        "manor",
        "haunted",
    ]));
    all.push(newel_post().tagged(&["newel", "stair", "manor", "gothic", "built-in"]));
    all
}

fn dome(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, at, paint)
}

/// Pieces turned `yaw` about the up axis through the middle.
fn spun(pieces: Vec<Piece>, yaw: f64) -> Vec<Piece> {
    pieces
        .into_iter()
        .map(|mut p| {
            let [x, z] = yawed([p.at[0], p.at[2]], yaw);
            p.at = [x, p.at[1], z];
            p.turn[0] += yaw;
            p
        })
        .collect()
}

/// Pieces turned only about x, swung `deg` more about the x axis through `(y, z)`, the top
/// toward +z.
fn pitched(pieces: Vec<Piece>, deg: f64, [py, pz]: [f64; 2]) -> Vec<Piece> {
    let (s, c) = deg.to_radians().sin_cos();
    pieces
        .into_iter()
        .map(|mut p| {
            let [y, z] = [p.at[1] - py, p.at[2] - pz];
            p.at = [p.at[0], py + y * c - z * s, pz + y * s + z * c];
            p.turn[1] += deg;
            p
        })
        .collect()
}

/// Stock flame burning cold at each wick: a few small tongues each, `hex` its colour.
fn cold_flame(wicks: &[[f64; 3]], hex: &'static str) -> Piece {
    let mut tongues = vec![];
    for (i, &[x, y, z]) in wicks.iter().enumerate() {
        for k in 0..3 {
            let a = k as f64 / 3. * TAU + i as f64;
            let (dx, dz) = (a.cos() * 0.05, a.sin() * 0.05);
            let h = 0.38 + 0.08 * wob(i as f64 * 3. + k as f64);
            tongues.push(tube(vec![
                [x + dx, y, z + dz, 0.08],
                [x + dx * 0.5, y + h * 0.45, z + dz * 0.5, 0.065],
                [x, y + h, z, 0.03],
            ]));
        }
    }
    let (packed, size, at) = wanderdelve_edit::tube_set(&tongues, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(hex))
        .with("surface", json!("flame"))
        .with("ramp", json!(4))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": 0.04}))
        .with("speed", json!(1.6))
        .with("tubes", json!(packed))
}

/// A suit of plate armour on a stepped stand, about 7 ft to its crest: sabatons, greaves, knee
/// cops, cuisses, a skirt of lames, a breastplate, pauldrons and a visored helm, a plum tabard
/// below its belt. The first holds a halberd upright at its side; the second rests both hands on
/// a sword stood point-down before it.
fn suit_of_armour(k: usize) -> Vec<Piece> {
    let y0 = 0.65;
    let mut pieces = vec![
        cuboid([2.4, 0.35, 2.2], [0., 0.175, 0.], Paint::DarkWood).wearing(Material::Planks, 2.),
        cuboid([1.8, 0.3, 1.5], [0., 0.5, 0.], Paint::RedWood),
    ];
    for x in [-0.35, 0.35] {
        pieces.extend([
            cuboid([0.45, 0.3, 0.9], [x, y0 + 0.15, 0.15], Paint::Steel),
            post(0.5, 1.5, [x, y0 + 1.05, 0.], Paint::Steel).tapered(1.1),
            sphere([0.6, 0.5, 0.62], [x, y0 + 1.85, 0.06], Paint::Worn),
            post(0.62, 1.2, [x * 1.05, y0 + 2.5, 0.], Paint::Steel).tapered(1.1),
        ]);
    }
    pieces.extend([
        post(1.5, 0.8, [0., 3.85, 0.], Paint::Worn).tapered(0.82),
        cuboid([0.8, 1.3, 0.1], [0., 3.55, 0.8], Paint::Plum),
        post(1.36, 0.22, [0., 4.33, 0.], Paint::Worn),
        cuboid([1.5, 1.5, 0.95], [0., 5.15, -0.05], Paint::Steel),
        sphere([1.5, 1.45, 1.2], [0., 5.1, 0.12], Paint::Steel),
        post(0.85, 0.3, [0., 6.0, 0.], Paint::Worn),
    ]);
    for x in [-0.95, 0.95] {
        pieces.push(sphere([0.9, 0.7, 1.0], [x, 5.65, 0.], Paint::Worn));
    }
    // Arms: shoulder, elbow, hand, each side.
    let arms: [[[f64; 3]; 3]; 2] = if k == 1 {
        [
            [[-0.95, 5.4, 0.], [-1.05, 4.4, 0.05], [-1.0, 3.6, 0.2]],
            [[0.95, 5.4, 0.], [1.15, 4.5, 0.3], [1.15, 4.4, 0.75]],
        ]
    } else {
        [
            [[-0.95, 5.4, 0.], [-0.95, 4.45, 0.35], [-0.2, 3.9, 0.9]],
            [[0.95, 5.4, 0.], [0.95, 4.45, 0.35], [0.2, 3.9, 0.9]],
        ]
    };
    pieces.push(tubes(
        &arms
            .iter()
            .map(|a| tube(a.iter().map(|&[x, y, z]| [x, y, z, 0.21]).collect()))
            .collect::<Vec<_>>(),
        Paint::Steel,
        Section::POLE,
    ));
    for a in &arms {
        pieces.push(sphere([0.42, 0.42, 0.42], a[1], Paint::Worn));
        pieces.push(cuboid([0.36, 0.42, 0.36], a[2], Paint::Worn));
    }
    pieces.extend([
        post(0.86, 0.9, [0., 6.6, 0.], Paint::Steel),
        dome([0.86, 0.45, 0.86], [0., 7.275, 0.], Paint::Steel),
        cuboid([0.56, 0.1, 0.12], [0., 6.75, 0.42], Paint::Stitching),
        cuboid([0.16, 0.45, 0.9], [0., 7.55, -0.05], Paint::Plum),
    ]);
    if k == 1 {
        let x = 1.15;
        pieces.extend([
            tubes(
                &[tube(vec![[x, 0.35, 0.75, 0.1], [x, 8.6, 0.75, 0.1]])],
                Paint::DarkWood,
                Section::POLE,
            ),
            cuboid([0.12, 1.1, 0.9], [x, 7.7, 1.25], Paint::Steel),
            pyramid([0.12, 0.6, 0.25], [x, 7.75, 0.3], Paint::Steel).turned([0., -90., 0.]),
            pyramid([0.2, 0.9, 0.2], [x, 9.05, 0.75], Paint::Steel),
        ]);
    } else {
        pieces.extend([
            cuboid([0.3, 2.9, 0.12], [0., 1.85, 1.0], Paint::Steel),
            cuboid([1.2, 0.16, 0.24], [0., 3.4, 0.98], Paint::Worn),
            post(0.16, 0.6, [0., 3.75, 0.98], Paint::Leather),
            sphere([0.26, 0.26, 0.26], [0., 4.15, 0.98], Paint::Worn),
        ]);
    }
    pieces
}

/// Folds of a dust sheet hanging down a face: each a flat strip wavering from `top` to `foot`
/// high, at the given `[x, z]` points, standing out from the face by `out` toward `[dx, dz]`.
fn folds(points: &[[f64; 2]], [top, foot]: [f64; 2], seed: f64) -> Piece {
    let all: Vec<Tube> = points
        .iter()
        .enumerate()
        .map(|(i, &[x, z])| {
            let s = seed + i as f64 * 7.;
            tube(vec![
                [x, top, z, 0.07],
                [x + wob(s) * 0.08, (top + foot) / 2., z + wob(s + 1.) * 0.08, 0.09],
                [x + wob(s + 2.) * 0.12, foot, z + wob(s + 3.) * 0.1, 0.1],
            ])
        })
        .collect();
    tubes(&all, Paint::Canvas, Section::plank(2.6))
}

/// An armchair under a dust sheet, its back at -z: the sheet's skirt over the seat, a lump of
/// cushion, the rounded back and arms showing through, folds down its front and sides, the
/// points of the sheet hanging at the front corners and the dark feet peeping out below.
fn sheeted_chair() -> Made {
    let mut pieces = vec![
        cuboid([2.5, 1.5, 2.4], [0., 1.15, 0.05], Paint::Cloth),
        dome([1.9, 0.4, 1.9], [0., 2.1, 0.15], Paint::Cloth),
        cuboid([2.5, 2.6, 0.72], [0., 2.9, -0.86], Paint::Cloth),
        dome([2.5, 0.5, 0.74], [0., 4.45, -0.86], Paint::Cloth),
    ];
    for x in [-1., 1.] {
        pieces.push(cuboid([0.56, 0.6, 2.3], [x * 1.0, 2.2, 0.05], Paint::Cloth));
        pieces.push(dome([0.6, 0.3, 2.3], [x * 1.0, 2.65, 0.05], Paint::Cloth));
        pieces.push(pyramid([0.5, 0.55, 0.5], [x * 1.18, 0.4, 1.18], Paint::Cloth).turned([45., 180., 0.]));
    }
    pieces.push(folds(
        &[
            [-0.7, 1.29],
            [0.15, 1.29],
            [0.8, 1.29],
            [-1.29, 0.6],
            [-1.29, -0.3],
            [1.29, 0.4],
            [1.29, -0.5],
        ],
        [1.85, 0.42],
        1.,
    ));
    pieces.push(cuboid([2.6, 0.14, 2.5], [0., 0.45, 0.05], Paint::Canvas));
    for p in crate::furniture::legs([2.2, 2.1], 0.4, 0.3, 0.05, Paint::DarkWood) {
        pieces.push(p);
    }
    made("sheeted chair", pieces).first(&[Paint::Cloth, Paint::Canvas, Paint::DarkWood])
}

/// Furniture under dust sheets. The first is a table, the sheet over its top hanging to its
/// knees, a candlestick and a box making lumps on top, the corners in points and the legs below.
/// The second is a long couch, its seat in three lumps, a hump to its back and rolled arms.
fn sheeted_furniture(k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        let (w, d, top) = (5.6, 3.6, 2.85);
        pieces.extend([
            cuboid([w, 0.35, d], [0., top, 0.], Paint::Cloth),
            post(0.5, 1.2, [1.3, top + 0.75, 0.4], Paint::Cloth).tapered(0.7),
            dome([0.6, 0.35, 0.6], [1.3, top + 1.5, 0.4], Paint::Cloth),
            dome([1.5, 0.7, 1.1], [-1.2, top + 0.52, -0.3], Paint::Cloth),
            cuboid([w, 1.7, 0.15], [0., top - 0.95, d / 2. - 0.05], Paint::Cloth),
            cuboid([w, 1.7, 0.15], [0., top - 0.95, -d / 2. + 0.05], Paint::Cloth),
            cuboid([0.15, 1.7, d], [w / 2. - 0.05, top - 0.95, 0.], Paint::Cloth),
            cuboid([0.15, 1.7, d], [-w / 2. + 0.05, top - 0.95, 0.], Paint::Cloth),
        ]);
        for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            pieces.push(
                pyramid([0.8, 0.9, 0.8], [x * w / 2., 0.8, z * d / 2.], Paint::Cloth).turned([45., 180., 0.]),
            );
        }
        pieces.push(folds(
            &[
                [-1.7, d / 2. + 0.1],
                [0.2, d / 2. + 0.1],
                [1.6, d / 2. + 0.1],
                [-0.9, -d / 2. - 0.1],
                [1.0, -d / 2. - 0.1],
                [w / 2. + 0.1, 0.5],
                [-w / 2. - 0.1, -0.6],
            ],
            [2.6, 1.25],
            5.,
        ));
        pieces.extend(crate::furniture::legs(
            [w - 0.9, d - 0.9],
            1.15,
            0.4,
            0.,
            Paint::DarkWood,
        ));
    } else {
        let (w, d) = (7.2, 2.8);
        pieces.extend([
            cuboid([w, 1.5, d], [0., 1.05, 0.05], Paint::Cloth),
            cuboid([w, 2.0, 0.8], [0., 2.6, -1.0], Paint::Cloth),
            dome([w, 0.6, 0.82], [0., 3.9, -1.0], Paint::Cloth),
            dome([3.0, 0.55, 0.84], [0., 4.35, -1.0], Paint::Cloth),
        ]);
        for x in [-2.25, 0., 2.25] {
            pieces.push(dome([2.1, 0.4, 2.0], [x, 2.0, 0.2], Paint::Cloth));
        }
        for x in [-1., 1.] {
            pieces.push(cuboid([0.7, 0.9, d], [x * 3.45, 2.1, 0.05], Paint::Cloth));
            pieces.push(dome([0.85, 0.45, d], [x * 3.45, 2.75, 0.05], Paint::Cloth));
            pieces.push(
                pyramid([0.55, 0.55, 0.55], [x * 3.6, 0.4, 1.45], Paint::Cloth).turned([45., 180., 0.]),
            );
        }
        pieces.push(folds(
            &[
                [-2.6, 1.5],
                [-1.0, 1.5],
                [0.6, 1.5],
                [2.2, 1.5],
                [3.8, 0.7],
                [-3.8, -0.4],
            ],
            [1.85, 0.42],
            9.,
        ));
        pieces.push(cuboid([w + 0.1, 0.14, d + 0.1], [0., 0.45, 0.05], Paint::Canvas));
        for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            pieces.push(sphere(
                [0.4, 0.42, 0.4],
                [x * (w / 2. - 0.4), 0.21, z * (d / 2. - 0.3)],
                Paint::DarkWood,
            ));
        }
    }
    pieces
}

/// Book cloths, as the bookshelves have them.
const CLOTHS: [Paint; 4] = [Paint::Blue, Paint::Leaves, Paint::Red, Paint::Cloth];

/// A tall bookcase fallen flat on its face, its dark back up, its crown and plinth at its ends,
/// and the books it held spilled out round it: lying in drifts, a few sticking out from under
/// it, one lying open and loose pages.
fn toppled_bookcase() -> Made {
    let s = &mut Steady::named("manor/toppled bookcase");
    let (w, l) = (4.4, 8.);
    let mut pieces = vec![
        cuboid([w - 0.2, 0.14, l - 0.2], [0., 1.33, 0.], Paint::DarkWood).wearing(Material::Boards, 2.),
        cuboid([0.25, 1.25, l - 0.3], [-w / 2. + 0.125, 0.63, 0.], Paint::RedWood),
        cuboid([0.25, 1.25, l - 0.3], [w / 2. - 0.125, 0.63, 0.], Paint::RedWood),
        cuboid([w + 0.2, 1.4, 0.3], [0., 0.7, l / 2.], Paint::DarkWood),
        cuboid([w, 1.3, 0.4], [0., 0.65, -l / 2. + 0.1], Paint::DarkWood),
    ];
    // Books under its edges, half out.
    for (i, z) in [-2.4, 0.6, 2.6].into_iter().enumerate() {
        let side = if i % 2 == 0 { 1. } else { -1. };
        pieces.push(
            cuboid(
                [0.9, 0.3, 0.65],
                [side * (w / 2. + 0.25), 0.15, z + s.next(-0.3, 0.3)],
                CLOTHS[i],
            )
            .turned([s.next(-30., 30.), 0., side * 8.]),
        );
    }
    // Drifts of books round its sides and its fallen top.
    let mut placed = 0;
    while placed < 16 {
        let x = s.next(-w / 2. - 2.4, w / 2. + 2.4);
        let z = s.next(-l / 2. - 0.5, l / 2. + 2.6);
        if x.abs() < w / 2. + 0.5 && z < l / 2. + 0.5 {
            continue;
        }
        let thick = s.next(0.25, 0.4);
        let stack = if placed % 5 == 0 { thick } else { 0. };
        pieces.push(
            cuboid(
                [s.next(0.75, 1.0), thick, s.next(0.55, 0.7)],
                [x, thick / 2. + stack, z],
                CLOTHS[(s.next(0., 3.999)) as usize],
            )
            .turned([s.next(0., 180.), 0., 0.]),
        );
        placed += 1;
    }
    // A book lying open, and loose pages.
    pieces.extend([
        cuboid([1.6, 0.1, 1.1], [1.0, 0.05, l / 2. + 1.4], Paint::Red).turned([25., 0., 0.]),
        cuboid([1.45, 0.14, 1.0], [1.0, 0.15, l / 2. + 1.4], Paint::Cloth).turned([25., 0., 0.]),
        cuboid([0.75, 0.1, 0.95], [-1.4, 0.05, l / 2. + 1.1], Paint::Cloth).turned([-40., 0., 0.]),
        cuboid([0.75, 0.1, 0.95], [w / 2. + 1.2, 0.05, -1.2], Paint::Cloth).turned([70., 0., 0.]),
    ]);
    made("toppled bookcase", spun(pieces, 14.)).first(&[Paint::RedWood, Paint::DarkWood, Paint::Blue])
}

/// A portrait in a gilt frame on a wall at x = 0, facing +x: a sitter in a plum coat against a
/// teal ground, rosettes on the frame's corners, the canvas slashed across in three long gashes,
/// flaps of it hanging down from them. The first hangs straight; the second has slipped off one
/// nail and hangs askew from the other corner.
fn slashed_portrait(k: usize) -> Vec<Piece> {
    let (w, h, t, y) = (3.0, 3.8, 0.35, 5.5);
    let (sz, sy) = (w / 2. - t / 2., h / 2. - t / 2.);
    let mut pieces = vec![
        cuboid([0.3, t, w], [0.15, y + sy, 0.], Paint::Gold).wearing(Material::Grain, 1.),
        cuboid([0.3, t, w], [0.15, y - sy, 0.], Paint::Gold).wearing(Material::Grain, 1.),
        cuboid([0.3, h - 2. * t, t], [0.15, y, -sz], Paint::Gold).wearing(Material::Grain, 1.),
        cuboid([0.3, h - 2. * t, t], [0.15, y, sz], Paint::Gold).wearing(Material::Grain, 1.),
        cuboid([0.12, 0.14, w - t], [0.34, y + sy, 0.], Paint::Bronze),
        cuboid([0.12, 0.14, w - t], [0.34, y - sy, 0.], Paint::Bronze),
        cuboid([0.12, h - t, 0.14], [0.34, y, -sz], Paint::Bronze),
        cuboid([0.12, h - t, 0.14], [0.34, y, sz], Paint::Bronze),
        cuboid(
            [0.1, h - 2. * t + 0.05, w - 2. * t + 0.05],
            [0.1, y, 0.],
            Paint::Teal,
        ),
    ];
    for dy in [-sy, sy] {
        for dz in [-sz, sz] {
            pieces.push(sphere([0.2, 0.42, 0.42], [0.36, y + dy, dz], Paint::Gold));
        }
    }
    pieces.extend([
        sphere([0.1, 1.5, 1.7], [0.17, y - 0.95, 0.], Paint::Plum),
        sphere([0.1, 0.25, 0.55], [0.2, y - 0.25, 0.], Paint::Cloth),
        sphere([0.1, 0.55, 0.72], [0.18, y + 0.52, 0.], HAIR),
        sphere([0.1, 0.78, 0.58], [0.21, y + 0.22, 0.], SKIN),
        sphere([0.1, 0.1, 0.1], [0.27, y + 0.3, -0.12], Paint::Stitching),
        sphere([0.1, 0.1, 0.1], [0.27, y + 0.3, 0.12], Paint::Stitching),
    ]);
    // The gashes: where each is, how long, and its slant.
    for (gy, gz, long, slant) in [
        (0.1, 0., 2.5, 55.),
        (-0.45, 0.25, 2.1, -40.),
        (0.6, -0.45, 1.2, 70.),
    ] {
        pieces.push(cuboid([0.1, 0.14, long], [0.24, y + gy, gz], Paint::Stitching).turned([0., slant, 0.]));
    }
    // Flaps of canvas dropped from the gashes.
    for (fy, fz, paint, lean) in [
        (-0.3, 0.3, Paint::Plum, 8.),
        (0.05, -0.35, Paint::Teal, -6.),
        (-0.85, 0.55, Paint::Plum, 12.),
        (0.25, -0.6, Paint::Teal, -10.),
    ] {
        pieces.push(cuboid([0.12, 0.55, 0.38], [0.29, y + fy, fz], paint).turned([0., lean, 0.]));
    }
    if k == 2 {
        let pivot = [y + h / 2. - 0.1, w / 2. - 0.1];
        pieces = pitched(pieces, -15., pivot);
        pieces.push(cuboid(
            [0.5, 0.14, 0.14],
            [0.25, pivot[0] + 0.05, pivot[1]],
            Paint::Iron,
        ));
    }
    pieces
}

/// Strands of web, each a tube of radius `r` through its points.
fn strands(lines: Vec<Vec<[f64; 3]>>, r: f64, paint: Paint) -> Piece {
    let all: Vec<Tube> = lines
        .into_iter()
        .map(|l| tube(l.into_iter().map(|[x, y, z]| [x, y, z, r]).collect()))
        .collect();
    tubes(&all, paint, Section::POLE)
}

fn lerp(a: [f64; 3], b: [f64; 3], f: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * f,
        a[1] + (b[1] - a[1]) * f,
        a[2] + (b[2] - a[2]) * f,
    ]
}

/// Thick old cobwebs. The first fills a corner between walls at x = 0 and z = 0 up under a
/// 10 ft ceiling: a sagging sheet of spokes and threads from its low point in the corner up to a
/// free edge hanging between the walls, tufts at its anchors and tatters dangling. The second
/// hangs across the top of a doorway 8 ft wide and 10 ft high, in the plane z = 0: fans of web
/// thick in its two top corners, threads sagging across under the lintel, ragged strands hanging.
fn cobweb_drape(k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        let (reach, top) = (4.5, 10.);
        let low = [0.1, 5.6, 0.1];
        let (a, b) = ([0.1, top, reach], [reach, top, 0.1]);
        // The free edge, sagging and bellied out from the corner.
        let edge = |u: f64| {
            let p = lerp(a, b, u);
            let bulge = (PI * u).sin();
            [p[0] + bulge * 0.5, p[1] - bulge * 1.5, p[2] + bulge * 0.5]
        };
        let rim: Vec<[f64; 3]> = (0..=8).map(|i| edge(i as f64 / 8.)).collect();
        let frame = vec![
            vec![a, lerp(a, low, 0.5), low],
            vec![b, lerp(b, low, 0.5), low],
            rim.clone(),
        ];
        pieces.push(strands(frame, 0.08, Paint::Silk));
        let mut mesh = vec![];
        for i in 1..8 {
            let tip = edge(i as f64 / 8.);
            let mid = lerp(low, tip, 0.5);
            mesh.push(vec![low, [mid[0], mid[1] - 0.35, mid[2]], tip]);
        }
        for f in [0.3, 0.55, 0.8] {
            let row: Vec<[f64; 3]> = (0..=8)
                .map(|i| {
                    let end = if i == 0 {
                        a
                    } else if i == 8 {
                        b
                    } else {
                        edge(i as f64 / 8.)
                    };
                    let p = lerp(low, end, f);
                    let dip = if i == 0 || i == 8 { 0. } else { 0.25 };
                    [p[0], p[1] - dip, p[2]]
                })
                .collect();
            mesh.push(row);
        }
        pieces.push(strands(mesh, 0.05, Paint::Silk));
        let mut hang = vec![];
        for (i, u) in [0.2, 0.42, 0.6, 0.8].into_iter().enumerate() {
            let p = edge(u);
            let long = 1.2 + wob(i as f64 + 4.).abs() * 1.6;
            hang.push(vec![
                p,
                [p[0] + 0.1, p[1] - long / 2., p[2] + 0.05],
                [p[0] + 0.05, p[1] - long, p[2] + 0.1],
            ]);
        }
        pieces.push(tubes(
            &hang
                .into_iter()
                .map(|l| tube(l.into_iter().map(|[x, y, z]| [x, y, z, 0.06]).collect()))
                .collect::<Vec<_>>(),
            Paint::Cloth,
            Section::plank(3.),
        ));
        for p in [a, b, low] {
            pieces.push(sphere([0.6, 0.5, 0.6], p, Paint::Cloth));
        }
    } else {
        let (half, top) = (4., 10.);
        let mut frame = vec![vec![[-half, top, 0.], [0., top - 0.1, 0.], [half, top, 0.]]];
        let mut mesh = vec![];
        for side in [-1., 1.] {
            let corner = [side * half, top, 0.];
            // A fan of spokes out of the corner, and threads across it.
            let reach = 2.6;
            let spoke = |j: usize, f: f64| {
                let a = (j as f64 / 4.) * PI / 2.;
                [side * (half - a.cos() * reach * f), top - a.sin() * reach * f, 0.]
            };
            frame.push(vec![spoke(0, 1.), spoke(2, 1.05), spoke(4, 1.)]);
            for j in 0..=4 {
                mesh.push(vec![
                    corner,
                    spoke(j, 0.5),
                    spoke(j, if j == 2 { 1.05 } else { 1. }),
                ]);
            }
            for f in [0.35, 0.65] {
                mesh.push((0..=4).map(|j| spoke(j, f)).collect());
            }
            pieces.push(sphere([0.7, 0.6, 0.5], corner, Paint::Cloth));
        }
        // Threads sagging across under the lintel.
        for (j, (y, dip)) in [(9.8, 0.7), (9.4, 1.1), (9.0, 0.8)].into_iter().enumerate() {
            let x0 = half - 1.2 - j as f64 * 0.3;
            mesh.push(
                (0..=8)
                    .map(|i| {
                        let f = i as f64 / 8.;
                        let x = -x0 + 2. * x0 * f;
                        [x, y - dip * (PI * f).sin(), wob(j as f64 * 9. + i as f64) * 0.06]
                    })
                    .collect(),
            );
        }
        pieces.push(strands(frame, 0.08, Paint::Silk));
        pieces.push(strands(mesh, 0.05, Paint::Silk));
        // Ragged strands and tatters hanging down.
        let mut hang = vec![];
        for (i, x) in [-2.7, -1.6, -0.6, 0.4, 1.3, 2.4, 3.1].into_iter().enumerate() {
            let long = 1.0 + wob(i as f64 * 3. + 1.).abs() * 2.2;
            let from = top - 0.1 - (x / half).powi(2) * 0.2;
            hang.push(vec![
                [x, from, 0.],
                [x + wob(i as f64) * 0.15, from - long / 2., 0.05],
                [x + wob(i as f64 + 2.) * 0.2, from - long, 0.],
            ]);
        }
        pieces.push(tubes(
            &hang
                .into_iter()
                .map(|l| tube(l.into_iter().map(|[x, y, z]| [x, y, z, 0.06]).collect()))
                .collect::<Vec<_>>(),
            Paint::Cloth,
            Section::plank(3.),
        ));
    }
    pieces
}

/// A ghostly haze about 12 ft across: slow pale mist drifting low over the floor, glowing a
/// little, and brighter motes wandering through it.
fn ghostly_haze() -> Made {
    let pieces = vec![
        Piece::new("cloud", [12., 3., 12.], [0., 1.5, 0.], MIST)
            .with("puff", json!("soft"))
            .with("count", json!(22))
            .with("cycle", json!(9.))
            .with("motion", json!("wander"))
            .with("sizes", json!([3., 6.]))
            .with("opacity", json!(0.24))
            .with("glow", json!(0.7)),
        Piece::new("cloud", [10., 4., 10.], [0., 2., 0.], WISP)
            .with("puff", json!("mote"))
            .with("count", json!(14))
            .with("cycle", json!(6.))
            .with("motion", json!("wander"))
            .with("sizes", json!([0.18, 0.1]))
            .with("opacity", json!(0.9))
            .with("glow", json!(1.0)),
    ];
    made("ghostly haze", pieces).with(
        "light",
        json!({"color": "#b8d8f0", "motion": "steady", "radius": 24, "strength": 0.5, "at": [0, 1.5, 0]}),
    )
}

/// A tall wrought iron candelabra for the floor, about 7 ft to its flames: three scrolled feet,
/// a stem with knops, four arms curving up in a fan to cups beside a tall middle one, five candles
/// with wax run down them, burning cold: the first pale blue, the second pale green.
fn cold_candelabra(k: usize) -> Vec<Piece> {
    let mut iron = vec![tube(vec![
        [0., 0.6, 0., 0.13],
        [0., 4.0, 0., 0.11],
        [0., 5.9, 0., 0.1],
    ])];
    for i in 0..3 {
        let a = i as f64 / 3. * TAU + 0.5;
        let (c, s) = (a.cos(), a.sin());
        iron.push(tube(vec![
            [0., 0.8, 0., 0.11],
            [c * 0.6, 0.45, s * 0.6, 0.1],
            [c * 1.1, 0.12, s * 1.1, 0.09],
            [c * 1.3, 0.25, s * 1.3, 0.08],
        ]));
    }
    let cups = [[-1.6, 5.4], [-0.8, 5.6], [0., 6.0], [0.8, 5.6], [1.6, 5.4]];
    for &[x, y] in &cups {
        if x == 0. {
            continue;
        }
        iron.push(tube(vec![
            [0., 4.3, 0., 0.08],
            [x * 0.5, 4.2, 0., 0.08],
            [x * 0.95, 4.5, 0., 0.08],
            [x, y - 0.1, 0., 0.08],
        ]));
    }
    let mut pieces = vec![
        tubes(&iron, Paint::Iron, Section::POLE),
        sphere([0.42, 0.42, 0.42], [0., 0.8, 0.], Paint::Worn),
        sphere([0.36, 0.3, 0.36], [0., 2.6, 0.], Paint::Worn),
        post(0.4, 0.25, [0., 4.3, 0.], Paint::Worn),
    ];
    for i in 0..3 {
        let a = i as f64 / 3. * TAU + 0.5;
        pieces.push(sphere(
            [0.24, 0.24, 0.24],
            [a.cos() * 1.3, 0.27, a.sin() * 1.3],
            Paint::Worn,
        ));
    }
    let mut wicks = vec![];
    let mut drips = vec![];
    for (i, &[x, y]) in cups.iter().enumerate() {
        let tall = if x == 0. {
            0.9
        } else {
            0.55 + 0.15 * wob(i as f64 + k as f64)
        };
        pieces.push(post(0.42, 0.14, [x, y, 0.], Paint::Worn));
        pieces.push(post(0.22, tall, [x, y + 0.07 + tall / 2., 0.], Paint::Cloth));
        drips.push(tube(vec![
            [x + 0.1, y + tall, 0.04, 0.06],
            [x + 0.12, y + tall * 0.5, 0.06, 0.06],
            [x + 0.12, y + 0.15, 0.07, 0.07],
        ]));
        wicks.push([x, y + 0.07 + tall, 0.]);
    }
    pieces.push(tubes(&drips, Paint::Cloth, Section::POLE));
    pieces.push(cold_flame(&wicks, if k == 1 { COLD_BLUE } else { COLD_GREEN }));
    pieces
}

/// A church organ about 14 ft tall, built against a wall at -z: a panelled case on a plinth, a
/// rank of tin pipes rising from it in a mitre between two towers with pipes of their own and
/// pointed pinnacles, a gilt band under its cornice; before it a console of two keyboards with a
/// music desk, a pedal board, and the organist's bench.
fn pipe_organ() -> Made {
    let mut pieces = vec![
        cuboid([10., 4.4, 3.4], [0., 2.8, -0.2], Paint::RedWood).wearing(Material::Boards, 2.5),
        cuboid([10.4, 0.6, 3.8], [0., 0.3, -0.2], Paint::DarkWood),
        cuboid([10.6, 0.4, 3.8], [0., 5.2, -0.2], Paint::DarkWood),
        cuboid([10.6, 0.16, 0.12], [0., 4.95, 1.75], Paint::Gold),
    ];
    for x in [-4.1, 4.1] {
        pieces.extend([
            cuboid([1.8, 7.0, 2.8], [x, 8.9, -0.5], Paint::RedWood).wearing(Material::Boards, 2.5),
            cuboid([2.1, 0.35, 3.1], [x, 12.55, -0.5], Paint::DarkWood),
            pyramid([1.7, 1.6, 2.2], [x, 13.5, -0.5], Paint::DarkWood),
            sphere([0.3, 0.3, 0.3], [x, 14.4, -0.5], Paint::Gold),
        ]);
    }
    let mut pipes = vec![];
    let mut mouths = vec![];
    let mut pipe = |x: f64, z: f64, foot: f64, top: f64, r: f64| {
        pipes.push(tube(vec![
            [x, foot, z, 0.08],
            [x, foot + 0.8, z, r],
            [x, top, z, r],
        ]));
        mouths.push(tube(vec![
            [x, foot + 1.0, z + r, 0.06],
            [x, foot + 1.4, z + r, 0.06],
        ]));
    };
    for i in 0..11 {
        let f = (i as f64 - 5.).abs() / 5.;
        pipe(-2.8 + i as f64 * 0.56, 0.4, 5.4, 12.6 - 4. * f, 0.25);
    }
    for x in [-4.1, 4.1] {
        for dx in [-0.55, 0., 0.55] {
            pipe(x + dx, 1.12, 5.6, 11.4 - dx.abs() * 1.5, 0.22);
        }
    }
    pieces.push(tubes(&pipes, Paint::Worn, Section::POLE));
    pieces.push(tubes(&mouths, Paint::Stitching, Section::plank(1.5)));
    // The console.
    for x in [-2.25, 2.25] {
        pieces.push(cuboid([0.3, 3.4, 1.6], [x, 1.7, 2.3], Paint::DarkWood));
    }
    pieces.extend([
        cuboid([4.2, 0.3, 1.5], [0., 2.55, 2.3], Paint::RedWood),
        cuboid([4.1, 0.15, 0.55], [0., 2.78, 2.7], Paint::Bone),
        cuboid([4.1, 0.15, 0.5], [0., 3.08, 2.25], Paint::Bone),
        cuboid([3.9, 0.1, 0.22], [0., 3.2, 2.15], Paint::Stitching),
        cuboid([4.2, 0.35, 0.5], [0., 3.3, 1.75], Paint::RedWood),
        cuboid([3.0, 1.1, 0.15], [0., 4.0, 1.75], Paint::RedWood).turned([0., -12., 0.]),
        cuboid([1.3, 0.75, 0.1], [0., 4.0, 1.85], Paint::Cloth).turned([0., -12., 0.]),
        cuboid([4.0, 0.25, 1.3], [0., 0.13, 3.0], Paint::DarkWood),
        cuboid([4.0, 0.3, 1.2], [0., 1.95, 4.5], Paint::RedWood).wearing(Material::Planks, 2.),
    ]);
    for x in [-1.8, 1.8] {
        pieces.push(cuboid([0.3, 1.8, 1.1], [x, 0.9, 4.5], Paint::DarkWood));
    }
    made("pipe organ", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::Gold])
}

/// A carved wooden confessional, its front at +z: a panelled booth on a plinth under a broad
/// cornice, two pointed doors with ring pulls in dark frames, a grille window between them with a
/// plum curtain behind it, pilasters rising to pinnacles at its corners, a pointed gable over the
/// middle with a cross on it, and a kneeling step along its front.
fn confessional() -> Made {
    let (w, d) = (7.2, 3.6);
    let front = d / 2.;
    let mut pieces = vec![
        cuboid([w, 6.8, d], [0., 3.9, 0.], Paint::RedWood).wearing(Material::Boards, 2.5),
        cuboid([w + 0.4, 0.5, d + 0.4], [0., 0.25, 0.], Paint::DarkWood),
        cuboid([w + 0.6, 0.45, d + 0.6], [0., 7.5, 0.], Paint::DarkWood),
        cuboid([w + 0.4, 0.3, 1.0], [0., 0.15, front + 0.6], Paint::DarkWood),
    ];
    for x in [-2.3, 2.3] {
        pieces.extend([
            cuboid([2.4, 5.6, 0.12], [x, 3.3, front + 0.04], Paint::DarkWood),
            pyramid([2.4, 1.1, 0.12], [x, 6.65, front + 0.04], Paint::DarkWood),
            cuboid([2.0, 5.3, 0.14], [x, 3.25, front + 0.1], Paint::Wood).wearing(Material::Boards, 2.),
            pyramid([2.0, 0.85, 0.14], [x, 6.32, front + 0.1], Paint::Wood),
            sphere(
                [0.28, 0.28, 0.2],
                [x - x.signum() * 0.7, 3.4, front + 0.2],
                Paint::Worn,
            ),
        ]);
    }
    let mut bars = vec![];
    for i in 0..4 {
        let f = -0.45 + i as f64 * 0.3;
        bars.push(tube(vec![
            [f, 4.1, front + 0.12, 0.05],
            [f, 5.3, front + 0.12, 0.05],
        ]));
        bars.push(tube(vec![
            [-0.6, 4.25 + i as f64 * 0.3, front + 0.12, 0.05],
            [0.6, 4.25 + i as f64 * 0.3, front + 0.12, 0.05],
        ]));
    }
    pieces.extend([
        cuboid([1.6, 1.6, 0.12], [0., 4.7, front + 0.03], Paint::DarkWood),
        cuboid([1.2, 1.2, 0.1], [0., 4.7, front + 0.06], Paint::Plum),
        tubes(&bars, Paint::Worn, Section::POLE),
    ]);
    for x in [-3.6, -1.15, 1.15, 3.6] {
        pieces.push(cuboid([0.4, 6.8, 0.36], [x, 3.9, front + 0.12], Paint::DarkWood));
    }
    for x in [-3.6, 3.6] {
        pieces.push(pyramid([0.6, 1.6, 0.6], [x, 8.5, front - 0.1], Paint::DarkWood));
    }
    pieces.extend([
        pyramid([3.0, 1.9, 0.6], [0., 8.65, front - 0.1], Paint::RedWood),
        cuboid([0.18, 0.9, 0.18], [0., 10.0, front - 0.1], Paint::Worn),
        cuboid([0.6, 0.16, 0.18], [0., 10.15, front - 0.1], Paint::Worn),
    ]);
    made("confessional", pieces).first(&[Paint::RedWood, Paint::DarkWood, Paint::Wood])
}

/// How a gargoyle holds its head.
#[derive(Clone, Copy, PartialEq)]
enum Pose {
    /// Leering forward and down with a wide grin.
    Grin,
    /// Thrown back, its jaw open to the sky.
    Howl,
}

/// A crouched winged gargoyle `s` times about 3.5 ft tall, its feet at `base`, facing +z:
/// haunches and a hunched body, forelegs to clawed feet, folded bat wings rising behind with bony
/// edges, a horned head with a brow, a snout and a jaw full of fangs, a tail curled round its feet.
fn gargoyle(base: [f64; 3], s: f64, pose: Pose, body: Paint, trim: Paint, eyes: bool) -> Vec<Piece> {
    let at = |[x, y, z]: [f64; 3]| [base[0] + x * s, base[1] + y * s, base[2] + z * s];
    let sz = |v: [f64; 3]| v.map(|d| (d * s).max(0.1));
    let mut pieces = vec![];
    for x in [-1., 1.] {
        pieces.push(sphere(sz([1.1, 1.2, 1.4]), at([x * 0.55, 0.6, -0.3]), body));
        pieces.push(cuboid(sz([0.45, 0.25, 0.75]), at([x * 0.6, 0.125, 0.25]), body));
        pieces.push(wedge(sz([0.4, 0.2, 0.4]), at([x * 0.4, 0.1, 1.05]), trim));
    }
    pieces.push(sphere(sz([1.3, 1.8, 1.1]), at([0., 1.5, 0.05]), body).turned([0., 25., 0.]));
    let limb = |p: [f64; 3], r: f64| {
        let q = at(p);
        [q[0], q[1], q[2], r * s]
    };
    let mut legs = vec![];
    for x in [-1., 1.] {
        legs.push(tube(vec![
            limb([x * 0.45, 1.95, 0.45], 0.2),
            limb([x * 0.55, 1.1, 0.7], 0.17),
            limb([x * 0.4, 0.15, 0.95], 0.15),
        ]));
    }
    legs.push(tube(vec![
        limb([0., 0.6, -0.95], 0.18),
        limb([0., 0.2, -1.3], 0.14),
        limb([0.5, 0.1, -1.4], 0.1),
        limb([0.85, 0.12, -1.0], 0.07),
    ]));
    pieces.push(tubes(&legs, body, Section::POLE));
    let mut bones = vec![];
    for x in [-1., 1.] {
        pieces
            .push(pyramid(sz([0.2, 2.2, 1.4]), at([x * 0.8, 2.7, -0.6]), body).turned([0., -15., x * -16.]));
        bones.push(tube(vec![
            limb([x * 0.5, 2.0, -0.2], 0.1),
            limb([x * 0.95, 3.5, -0.55], 0.08),
            limb([x * 1.05, 2.6, -1.25], 0.06),
        ]));
    }
    pieces.push(tubes(&bones, trim, Section::POLE));
    // The head: its middle and tilt, then its parts set out from it as it faces.
    let (head, tilt, jaw): ([f64; 3], f64, f64) = match pose {
        Pose::Grin => ([0., 2.45, 0.75], 15., -0.42),
        Pose::Howl => ([0., 2.6, 0.35], -55., -0.55),
    };
    let (sn, cs) = tilt.to_radians().sin_cos();
    let part = |[x, y, z]: [f64; 3]| at([head[0] + x, head[1] + y * cs - z * sn, head[2] + y * sn + z * cs]);
    let t = [0., tilt, 0.];
    pieces.extend([
        dodecahedron(sz([0.95, 0.85, 0.95]), part([0., 0., 0.]), body).turned(t),
        cuboid(sz([0.95, 0.22, 0.3]), part([0., 0.25, 0.38]), trim).turned(t),
        cuboid(sz([0.6, 0.36, 0.5]), part([0., -0.1, 0.55]), body).turned(t),
        cuboid(sz([0.66, 0.12, 0.42]), part([0., -0.32, 0.55]), Paint::Stitching).turned(t),
        cuboid(sz([0.55, 0.2, 0.45]), part([0., jaw, 0.5]), body).turned(t),
    ]);
    for x in [-1., 1.] {
        pieces.push(
            pyramid(sz([0.12, 0.25, 0.12]), part([x * 0.2, -0.32, 0.78]), trim).turned([0., tilt + 180., 0.]),
        );
        pieces.push(
            cone(sz([0.22, 0.7, 0.22]), part([x * 0.32, 0.5, -0.1]), trim).turned([0., tilt - 40., 0.]),
        );
        if eyes {
            pieces.push(
                sphere(
                    sz([0.16, 0.16, 0.1]),
                    part([x * 0.22, 0.08, 0.5]),
                    Paint::Stitching,
                )
                .turned(t),
            );
        }
    }
    pieces
}

/// A gargoyle on a stepped stone plinth with a lighter coping and moss along one edge: the first
/// grinning down at whoever passes, the second with its head thrown back.
fn gargoyle_on_plinth(k: usize) -> Vec<Piece> {
    let mut pieces = vec![
        cuboid([3.0, 1.6, 3.2], [0., 1.4, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([3.4, 0.6, 3.6], [0., 0.3, 0.], Paint::LightStone),
        cuboid([3.3, 0.35, 3.5], [0., 2.375, 0.], Paint::LightStone),
        cuboid([2.2, 0.12, 0.5], [-0.4, 2.6, -1.5], Paint::Moss),
    ];
    let pose = if k == 1 { Pose::Grin } else { Pose::Howl };
    pieces.extend(gargoyle(
        [0., 2.55, 0.],
        1.,
        pose,
        Paint::Stone,
        Paint::LightStone,
        true,
    ));
    pieces
}

/// An iron-and-gold chandelier fallen and smashed on the floor: its hoop bent and broken, lying
/// tilted, the crossed bars buckled to its gold boss, its drop finial snapped off, cups still on
/// the hoop and others thrown clear, candles broken and scattered, its chain fallen in a heap and
/// shards of glass about.
fn fallen_chandelier() -> Made {
    let s = &mut Steady::named("manor/fallen chandelier");
    let r = 3.;
    let ring = |a: f64| {
        let rr = r * (1. + wob(a * 3.) * 0.05);
        [rr * a.cos(), 0.15 + 0.5 * (1. + a.cos()), rr * a.sin()]
    };
    let arc = |from: f64, to: f64| -> Tube {
        tube(
            (0..=12)
                .map(|i| {
                    let a = (from + (to - from) * i as f64 / 12.).to_radians();
                    let [x, y, z] = ring(a);
                    [x, y, z, 0.13]
                })
                .collect(),
        )
    };
    let mut iron = vec![arc(-125., 195.), arc(212., 228.)];
    for b in [10., 70., 130.] {
        let (p, q) = (ring(f64::to_radians(b)), ring(f64::to_radians(b + 180.)));
        let mut line = vec![
            [p[0], p[1], p[2], 0.09],
            [p[0] * 0.5, 0.55, p[2] * 0.5, 0.09],
            [0., 0.45, 0., 0.09],
        ];
        if b != 70. {
            line.extend([[q[0] * 0.5, 0.4, q[2] * 0.5, 0.09], [q[0], q[1], q[2], 0.09]]);
        }
        iron.push(tube(line));
    }
    let mut pieces = vec![
        tubes(&iron, Paint::Iron, Section::POLE),
        sphere([0.8, 0.7, 0.8], [0., 0.45, 0.], Paint::Gold),
        cone([0.4, 0.9, 0.4], [1.0, 0.22, 0.9], Paint::Gold).turned([35., 0., 90.]),
    ];
    for (i, deg) in [-100., -50., 0., 40., 100., 150.].into_iter().enumerate() {
        let [x, y, z] = ring(f64::to_radians(deg));
        pieces.push(post(0.42, 0.16, [x, y + 0.14, z], Paint::Gold));
        if i % 3 == 0 {
            pieces.push(post(0.22, 0.4, [x, y + 0.42, z], Paint::Cloth));
        }
    }
    for i in 0..2 {
        let [x, z] = [
            s.next(-4.5, 4.5),
            s.next(3.4, 4.4) * if i == 0 { 1. } else { -1. },
        ];
        pieces.push(post(0.42, 0.16, [x, 0.21, z], Paint::Gold).turned([s.next(0., 180.), 0., 90.]));
    }
    for _ in 0..4 {
        let a = s.next(0., TAU);
        let d = s.next(1.2, 4.6);
        let long = s.next(0.4, 0.7);
        let yaw = s.next(0., 180.);
        pieces.push(rod(
            0.22,
            long,
            [a.cos() * d, 0.11, a.sin() * d],
            Paint::Cloth,
            yaw,
            0.,
        ));
    }
    // The chain in a heap beside the boss.
    let coil: Vec<[f64; 4]> = (0..=40)
        .map(|t| {
            let a = t as f64 / 10. * TAU;
            let rr = 0.85 - t as f64 * 0.012;
            [
                -0.9 + a.cos() * rr,
                0.12 + t as f64 * 0.012,
                1.3 + a.sin() * rr,
                0.1,
            ]
        })
        .collect();
    pieces.push(tubes(&[tube(coil)], Paint::Worn, Section::POLE));
    for _ in 0..6 {
        let a = s.next(0., TAU);
        let d = s.next(1., 5.);
        pieces.push(
            pyramid([0.25, 0.35, 0.2], [a.cos() * d, 0.1, a.sin() * d], Paint::Glass).turned([
                s.next(0., 360.),
                s.next(60., 90.),
                0.,
            ]),
        );
    }
    made("fallen chandelier", pieces).first(&[Paint::Iron, Paint::Gold, Paint::Cloth])
}

/// A dining chair knocked over onto its side, its back along +x, turned a little askew.
fn overturned_chair() -> Made {
    let m = chair("", 3.5, false);
    let pieces: Vec<Piece> = m
        .pieces
        .into_iter()
        .map(|p| {
            let mut p = p.tipped(-90., [0.75, 0.]);
            p.at[0] -= 1.75;
            p
        })
        .collect();
    made("overturned chair", spun(pieces, 25.)).first(&m.first)
}

/// A carved newel post for the foot of a grand stair, about 6 ft: a stepped plinth, a square
/// shaft with sunk panels between moulded collars, a broad cap, and a bronze gargoyle crouched on
/// top as its finial.
fn newel_post() -> Made {
    let mut pieces = vec![
        cuboid([1.0, 3.6, 1.0], [0., 2.3, 0.], Paint::RedWood).wearing(Material::Grain, 2.),
        cuboid([1.6, 0.5, 1.6], [0., 0.25, 0.], Paint::DarkWood),
        cuboid([1.25, 0.35, 1.25], [0., 0.675, 0.], Paint::DarkWood),
        cuboid([1.3, 0.3, 1.3], [0., 4.25, 0.], Paint::DarkWood),
        cuboid([1.55, 0.35, 1.55], [0., 4.575, 0.], Paint::RedWood),
        cuboid([1.2, 0.25, 1.2], [0., 4.875, 0.], Paint::DarkWood),
    ];
    for (x, z) in [(0.5, 0.), (-0.5, 0.), (0., 0.5), (0., -0.5)] {
        let size = if x == 0. { [0.6, 2.2, 0.1] } else { [0.1, 2.2, 0.6] };
        pieces.push(cuboid(size, [x * 1.02, 2.45, z * 1.02], Paint::DarkWood));
    }
    pieces.extend(gargoyle(
        [0., 5.0, 0.],
        0.38,
        Pose::Grin,
        Paint::Bronze,
        Paint::Gold,
        false,
    ));
    made("grand staircase newel", pieces).first(&[Paint::RedWood, Paint::DarkWood, Paint::Bronze])
}
