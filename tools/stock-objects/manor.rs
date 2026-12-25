//! What makes a manor haunted and a keep gothic: suits of armour on stands, furniture left under
//! dust sheets, a bookcase fallen on its face, slashed portraits, cobwebs in the corners and over
//! the doors, a low glowing haze, candelabras burning cold, a pipe organ, a confessional,
//! gargoyles, a chandelier smashed on the floor, a chair knocked over and a carved newel post.
//! Then the small things left behind: dead flowers, a broken mirror, candlesticks knocked over,
//! a dusty tea set, scattered cards, a cracked doll, a stopped clock and a wilted wreath.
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
    all.extend(small());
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

/// The manor's small dressing: things left where they fell, scatter, corner webs and a wreath.
fn small() -> Vec<Made> {
    let scatter = |m: Made| m.walk_through().low_blocking().with("lie", json!(true));
    let hand = |m: Made| m.walk_through().see_through();
    let mut all = vec![];
    for m in set(NAME, "dead flowers in a vase", 2, dead_flowers) {
        all.push(
            hand(m.first(&[Paint::Blue, Paint::Plum]))
                .tagged(&["flowers", "vase", "dead", "manor", "haunted"]),
        );
    }
    for m in set(NAME, "mirror shards", 2, mirror_shards) {
        all.push(
            scatter(m.first(&[Paint::Glass, Paint::Gold]))
                .see_through()
                .tagged(&["mirror", "glass", "shards", "scatter", "manor", "haunted"]),
        );
    }
    let webs: [&[&'static str]; 2] = [
        &["cobweb", "web", "dust", "corner", "ceiling", "manor", "haunted"],
        &["cobweb", "web", "dust", "corner", "manor", "haunted"],
    ];
    for (m, tags) in set(NAME, "corner cobwebs", 2, |_, k| corner_cobweb(k))
        .into_iter()
        .zip(webs)
    {
        all.push(
            m.first(&[Paint::Silk, Paint::Cloth])
                .walk_through()
                .see_through()
                .tagged(tags),
        );
    }
    for m in set(NAME, "toppled candlesticks", 2, |_, k| toppled_candlesticks(k)) {
        all.push(
            m.first(&[Paint::Bronze, Paint::Cloth])
                .walk_through()
                .low_blocking()
                .see_through()
                .tagged(&["candlestick", "candle", "wax", "manor", "haunted"]),
        );
    }
    all.push(
        hand(tea_set().first(&[Paint::Worn, Paint::Blue]))
            .tagged(&["tea set", "teapot", "china", "dust", "manor", "haunted"]),
    );
    all.push(
        scatter(fallen_frame().first(&[Paint::Gold, Paint::Teal, Paint::Plum]))
            .tagged(&["frame", "painting", "debris", "manor", "haunted"]),
    );
    all.push(
        scatter(curtain_scrap().first(&[Paint::Plum, Paint::Gold]))
            .tagged(&["curtain", "velvet", "cloth", "scatter", "manor", "haunted"]),
    );
    all.push(
        scatter(playing_cards().first(&[Paint::Plum, Paint::Red, Paint::Gold]))
            .see_through()
            .tagged(&["cards", "game", "scatter", "manor", "haunted"]),
    );
    all.push(
        hand(music_box().first(&[Paint::RedWood, Paint::Gold, Paint::Plum])).tagged(&[
            "music box",
            "box",
            "toy",
            "manor",
            "haunted",
        ]),
    );
    all.push(hand(cracked_doll().first(&[Paint::Plum, Paint::Cloth])).tagged(&[
        "doll",
        "toy",
        "porcelain",
        "manor",
        "haunted",
    ]));
    all.push(
        scatter(broken_china().first(&[Paint::Blue]))
            .see_through()
            .tagged(&["china", "plate", "shards", "scatter", "manor", "haunted"]),
    );
    all.push(
        scatter(spilled_wine().first(&[Paint::Glass]))
            .see_through()
            .tagged(&["wine", "glass", "spill", "scatter", "manor", "haunted"]),
    );
    all.push(
        hand(letter_bundle().first(&[Paint::Plum, Paint::Red]))
            .tagged(&["letters", "paper", "ribbon", "manor", "haunted"]),
    );
    all.push(
        hand(mantel_clock().first(&[Paint::DarkWood, Paint::Gold]))
            .tagged(&["clock", "mantel", "time", "manor", "haunted"]),
    );
    all.push(
        scatter(gnawed_cushion().first(&[Paint::Plum, Paint::Cloth, Paint::Gold]))
            .tagged(&["cushion", "velvet", "gnawed", "scatter", "manor", "haunted"]),
    );
    all.push(
        wilted_wreath()
            .first(&[Paint::Plum])
            .walk_through()
            .see_through()
            .tagged(&["wreath", "wall", "dead", "manor", "haunted"]),
    );
    all
}

/// Gilt gone dull and brown.
const OLD_GILT: Paint = Paint::Fixed("#9a7a30");
/// Brass gone dark with tarnish.
const TARNISH: Paint = Paint::Fixed("#6e5a2e");
/// Grey dust lying thick.
const DUST: Paint = Paint::Fixed("#a8a298");
/// Wax gone yellow with age.
const OLD_WAX: Paint = Paint::Fixed("#e0d4ae");
/// Old porcelain, a little yellowed.
const CHINA: Paint = Paint::Fixed("#e6e0d2");
/// A mirror's bright silvered glass.
const MIRROR: Paint = Paint::Fixed("#d4e2ea");
/// The dark silvering on a mirror's back.
const BACKING: Paint = Paint::Fixed("#5e6268");
/// Dead stems and leaves, dried brown.
const DRY: Paint = Paint::Fixed("#8a6a3a");
/// The darker browns of dead leaves.
const DRY_DARK: Paint = Paint::Fixed("#5e4228");
/// A dead rose's faded petals.
const PETAL: Paint = Paint::Fixed("#9a5a5a");
/// Velvet faded where the sun fell on it.
const FADED_PLUM: Paint = Paint::Fixed("#6a4058");
/// Old letter paper, yellowed.
const PAPER: Paint = Paint::Fixed("#d8c8a0");
/// The darker paper of an older letter.
const OLD_PAPER: Paint = Paint::Fixed("#bca878");
/// Ink, and the dark marks on cards.
const INK: Paint = Paint::Fixed("#2e2830");
/// Red wine, still wet.
const WINE: Paint = Paint::Fixed("#5a1428");
/// Wine dried dark at a spill's edge.
const DRIED_WINE: Paint = Paint::Fixed("#3a1a20");
/// Tea long dried in a cup.
const TEA: Paint = Paint::Fixed("#5a3a20");
/// A playing card's yellowed face.
const CARD: Paint = Paint::Fixed("#ddd0b0");

/// A spot `d` feet from the middle, `deg` degrees round.
fn round_at(d: f64, deg: f64) -> [f64; 2] {
    let a = deg.to_radians();
    [a.cos() * d, a.sin() * d]
}

/// Where `n` bits of a spill lie: thick round its middle and thinning out to `r` from it, the
/// thin edge pushed out toward +x by `pull`.
fn spill(s: &mut Steady, n: usize, r: f64, pull: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|_| {
            let d = r * s.next(0., 1.).powf(1.5);
            let [x, z] = round_at(d, s.next(0., 360.));
            [x + pull * d, z * 0.85]
        })
        .collect()
}

/// Where `n` bits of a trail lie: thick round a core near -x and thinning out toward +x, `long`
/// from end to end and `wide` across its core.
fn trail(s: &mut Steady, n: usize, long: f64, wide: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|_| {
            let t = s.next(0., 1.).powf(1.7);
            [-long * 0.3 + t * long, s.next(-0.5, 0.5) * wide * (1. - t * 0.6)]
        })
        .collect()
}

/// Pieces moved along the floor by `[dx, dz]`.
fn moved(pieces: Vec<Piece>, [dx, dz]: [f64; 2]) -> Vec<Piece> {
    pieces
        .into_iter()
        .map(|mut p| {
            p.at[0] += dx;
            p.at[2] += dz;
            p
        })
        .collect()
}

/// A flat broken bit lying on the floor, `w` across, a wedge or a triangle.
fn shard(s: &mut Steady, w: f64, [x, z]: [f64; 2], paint: Paint, wedgy: bool) -> Piece {
    let d = (w * s.next(0.5, 0.8)).max(0.1);
    let turn = [s.next(0., 360.), s.next(-8., 8.), s.next(-8., 8.)];
    let at = [x, 0.05, z];
    let bit = if wedgy {
        wedge([w, 0.1, d], at, paint)
    } else {
        pyramid([w, 0.1, d], at, paint)
    };
    bit.turned(turn)
}

/// Flowers left in their vase till they died, a glazed blue vase with a tarnished gilt band. The
/// first stands up, its stems dried brown and bowed, the heads hanging, one snapped and hanging
/// down the side, dust on the vase's shoulder and petals fallen round its foot. The second has
/// been knocked over, its stems spilled out along +x, its water long dried to a stain, a chip
/// out of its lip and petals blown away beyond.
fn dead_flowers(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut stems = vec![];
    let mut heads = vec![];
    if k == 1 {
        pieces.extend([
            sphere([0.46, 0.5, 0.46], [0., 0.26, 0.], Paint::Blue),
            post(0.2, 0.26, [0., 0.6, 0.], Paint::Blue).tapered(1.5),
            post(0.32, 0.1, [0., 0.76, 0.], Paint::Blue),
            post(0.48, 0.1, [0., 0.28, 0.], OLD_GILT),
            dome([0.34, 0.1, 0.34], [0., 0.47, 0.], DUST),
        ]);
        for i in 0..6 {
            let [x, z] = round_at(s.next(0.22, 0.4), i as f64 * 60. + s.next(-15., 15.));
            let rise = s.next(1.05, 1.3);
            let droop = if i == 4 { 0.6 } else { s.next(0.1, 0.3) };
            let head = [x * 1.1, rise - droop, z * 1.1];
            stems.push(tube(vec![
                [x * 0.1, 0.72, z * 0.1, 0.03],
                [x * 0.4, rise, z * 0.4, 0.028],
                [x * 0.85, rise - 0.02, z * 0.85, 0.026],
                [head[0], head[1] + 0.07, head[2], 0.024],
            ]));
            heads.push(head);
        }
        stems.push(tube(vec![
            [0.08, 0.76, 0., 0.028],
            [0.17, 0.72, 0.05, 0.026],
            [0.26, 0.45, 0.08, 0.024],
        ]));
        heads.push([0.27, 0.38, 0.09]);
        for i in 0..5 {
            let [x, z] = round_at(s.next(0.3, 0.6), i as f64 * 72. + s.next(-20., 20.));
            pieces.push(sphere([0.12, 0.1, 0.1], [x, 0.03, z], PETAL).turned([s.next(0., 360.), 0., 0.]));
        }
    } else {
        pieces.extend([
            sphere([0.5, 0.42, 0.44], [0., 0.21, 0.], Paint::Blue),
            rod(0.2, 0.26, [0.34, 0.2, 0.], Paint::Blue, 0., 0.),
            rod(0.32, 0.1, [0.5, 0.2, 0.], Paint::Blue, 0., 0.),
            rod(0.46, 0.1, [-0.02, 0.21, 0.], OLD_GILT, 0., 0.),
            sphere([0.16, 0.16, 0.16], [0.53, 0.3, 0.08], Paint::Blue).hole(),
            dome([1.1, 0.1, 0.6], [0.85, 0.0, 0.05], DRY_DARK),
        ]);
        for i in 0..6 {
            let z = -0.4 + i as f64 * 0.16 + s.next(-0.05, 0.05);
            let x = s.next(1.0, 1.6);
            let head = [x, 0.08, z];
            stems.push(tube(vec![
                [0.5, 0.2, z * 0.1, 0.03],
                [0.5 + (x - 0.5) * 0.45, 0.1, z * 0.6, 0.03],
                [x - 0.08, 0.06, z, 0.028],
            ]));
            heads.push(head);
        }
        for _ in 0..6 {
            let [x, z] = [s.next(1.5, 2.4), s.next(-0.7, 0.7)];
            pieces.push(sphere([0.12, 0.1, 0.1], [x, 0.03, z], PETAL).turned([s.next(0., 360.), 0., 0.]));
        }
    }
    pieces.push(tubes(&stems, DRY, Section::POLE));
    for (i, at) in heads.into_iter().enumerate() {
        let paint = [Paint::Plum, PETAL, DRY_DARK][i % 3];
        pieces.push(sphere([0.16, 0.13, 0.16], at, paint).turned([0., 0., 30.]));
    }
    pieces
}

/// The shards of a mirror that fell, bright silvered glass and a few lying face down showing
/// their dark backs, with a broken strip of its gilt frame and a flake of gilt. A small heap
/// under where it fell, and a long trail kicked out across the floor.
fn mirror_shards(s: &mut Steady, k: usize) -> Vec<Piece> {
    let spots = if k == 1 {
        spill(s, 11, 0.9, 0.)
    } else {
        trail(s, 17, 3.2, 1.1)
    };
    let (fx, fz, yaw) = if k == 1 {
        (0.6, -0.6, 25.)
    } else {
        (-0.9, 0.5, -40.)
    };
    let mut pieces = vec![
        cuboid([1.1, 0.14, 0.2], [fx, 0.07, fz], OLD_GILT).turned([yaw, 0., 0.]),
        pyramid([0.18, 0.1, 0.14], [fx + 0.3, 0.05, fz + 0.35], Paint::Gold),
    ];
    for (i, at) in spots.into_iter().enumerate() {
        let paint = match i % 5 {
            0 | 3 => MIRROR,
            2 => BACKING,
            _ => Paint::Glass,
        };
        let w = if i == 0 { 0.7 } else { s.next(0.14, 0.42) };
        pieces.push(shard(s, w, at, paint, i % 2 == 0));
    }
    pieces
}

/// A tuft of grey dust caught on a web, kept off walls at x = 0 and z = 0 and between heights
/// `lo` and `hi`.
fn tuft([x, y, z]: [f64; 3], d: f64, [lo, hi]: [f64; 2], paint: Paint) -> Piece {
    let h = d * 0.8;
    sphere(
        [d, h, d],
        [x.max(d / 2.), y.clamp(lo + h / 2., hi - h / 2.), z.max(d / 2.)],
        paint,
    )
}

/// A small old cobweb in a corner, its two walls at x = 0 and z = 0 and the web reaching out
/// into +x and +z. The first is up under the ceiling, hanging down from its origin there: a fan of
/// spokes and threads about 1.5 ft deep, dust caught grey at its anchors, a fly wrapped in it and
/// a broken strand dangling with a clot of dust. The second is down at the floor: a low web over
/// the skirting, dust drifted along both wall bases and rolled into balls, and a dead spider on
/// its back with its legs curled.
fn corner_cobweb(k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        let hub = [0.25, -0.3, 0.25];
        let anchors = [
            [0.04, -1.5, 0.7],
            [0.04, -0.9, 1.3],
            [0.04, -0.3, 1.7],
            [0.8, -0.05, 1.4],
            [1.4, -0.05, 0.8],
            [1.7, -0.3, 0.04],
            [1.3, -0.9, 0.04],
            [0.7, -1.5, 0.04],
        ];
        let spokes = anchors
            .iter()
            .map(|&a| {
                let m = lerp(hub, a, 0.5);
                vec![hub, [m[0], m[1] - 0.08, m[2]], a]
            })
            .collect();
        let rings = [0.35, 0.65, 0.92]
            .into_iter()
            .map(|f| {
                anchors
                    .iter()
                    .map(|&a| {
                        let p = lerp(hub, a, f);
                        [p[0], p[1] - 0.12 * f, p[2]]
                    })
                    .collect()
            })
            .collect();
        let from = lerp(hub, anchors[3], 0.7);
        let old = vec![
            vec![
                from,
                [from[0] + 0.05, from[1] - 0.5, from[2]],
                [from[0], from[1] - 1.1, from[2] + 0.05],
            ],
            vec![anchors[1], lerp(anchors[1], anchors[6], 0.5), anchors[6]]
                .into_iter()
                .enumerate()
                .map(|(i, [x, y, z])| [x.max(0.05), y - if i == 1 { 0.5 } else { 0. }, z.max(0.05)])
                .collect(),
        ];
        pieces.extend([
            strands(spokes, 0.035, Paint::Silk),
            strands(rings, 0.03, Paint::Silk),
            strands(old, 0.035, DUST),
            tuft(hub, 0.22, [-9., -0.02], Paint::Cloth),
            tuft(anchors[0], 0.16, [-9., -0.02], DUST),
            tuft(anchors[4], 0.18, [-9., -0.02], DUST),
            tuft(anchors[7], 0.16, [-9., -0.02], DUST),
            sphere([0.14, 0.2, 0.14], [from[0], from[1] - 1.18, from[2] + 0.05], DUST),
        ]);
        let fly = lerp(hub, anchors[2], 0.55);
        pieces.push(sphere(
            [0.14, 0.18, 0.14],
            [fly[0], fly[1] - 0.12, fly[2]],
            Paint::Silk,
        ));
    } else {
        let hub = [0.35, 0.3, 0.35];
        let anchors = [
            [0.04, 1.2, 0.5],
            [0.04, 0.6, 1.1],
            [0.04, 0.1, 1.3],
            [0.9, 0.04, 0.9],
            [1.3, 0.1, 0.04],
            [1.1, 0.6, 0.04],
            [0.5, 1.2, 0.04],
        ];
        let spokes = anchors.iter().map(|&a| vec![hub, lerp(hub, a, 0.5), a]).collect();
        let rings = [0.45, 0.85]
            .into_iter()
            .map(|f| {
                anchors
                    .iter()
                    .map(|&a| {
                        let p = lerp(hub, a, f);
                        [p[0], (p[1] - 0.08).max(0.05), p[2]]
                    })
                    .collect()
            })
            .collect();
        pieces.extend([
            dome([2.2, 0.2, 0.42], [1.1, 0.0, 0.21], DUST),
            dome([0.42, 0.2, 2.0], [0.21, 0.0, 1.0], DUST),
            dome([0.7, 0.26, 0.7], [0.35, 0.0, 0.35], DUST),
            strands(spokes, 0.03, Paint::Silk),
            strands(rings, 0.03, Paint::Silk),
        ]);
        for (at, d) in [
            ([0.6, 0.1, 0.2], 0.3),
            ([1.6, 0.08, 0.25], 0.22),
            ([0.2, 0.08, 1.5], 0.24),
            ([1.0, 0.07, 0.6], 0.16),
            ([0.5, 0.07, 1.0], 0.18),
        ] {
            pieces.push(tuft(at, d, [0., 9.], Paint::Cloth));
        }
        let body = [0.95, 0.07, 0.75];
        pieces.push(sphere([0.2, 0.13, 0.24], body, INK));
        let legs: Vec<Tube> = (0..8)
            .map(|i| {
                let a = i as f64 * 45. + 22.;
                let [dx, dz] = round_at(0.12, a);
                let [ex, ez] = round_at(0.2, a);
                tube(vec![
                    [body[0] + dx, body[1] + 0.03, body[2] + dz, 0.025],
                    [body[0] + ex, body[1] + 0.12, body[2] + ez, 0.022],
                    [body[0] + ex * 0.7, body[1] + 0.17, body[2] + ez * 0.7, 0.02],
                ])
            })
            .collect();
        pieces.push(tubes(&legs, INK, Section::POLE));
    }
    pieces
}

/// A brass candlestick lying on its side along +x, its foot at the origin: a round foot, a
/// stepped dome, a stem with a dark tarnished knop, a drip pan and a cup.
fn lying_stick() -> Vec<Piece> {
    let y = 0.17;
    vec![
        rod(0.36, 0.1, [0.05, y, 0.], Paint::Bronze, 0., 0.),
        rod(0.24, 0.12, [0.15, y, 0.], Paint::Bronze, 0., 0.),
        rod(0.11, 0.55, [0.48, y, 0.], Paint::Bronze, 0., 0.),
        sphere([0.16, 0.18, 0.18], [0.45, y, 0.], TARNISH),
        rod(0.3, 0.1, [0.78, y, 0.], Paint::Bronze, 0., 0.),
        rod(0.18, 0.14, [0.88, y, 0.], Paint::Bronze, 0., 0.),
    ]
}

/// Brass candlesticks knocked over and their candles gone out long ago. The first lies on its
/// side, its candle snapped off and rolled away, a stub left in its cup and yellowed wax spilled
/// and spattered out from it. The second stands, its candle guttered down to a stub, wax run down
/// its stem and pooled round its foot, beside another lying fallen with its candle still in it.
fn toppled_candlesticks(k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.extend(lying_stick());
        pieces.extend([
            rod(0.16, 0.12, [0.98, 0.17, 0.], OLD_WAX, 0., 0.),
            rod(0.16, 0.5, [1.3, 0.08, 0.5], Paint::Cloth, 35., 0.),
            sphere([0.1, 0.1, 0.1], [1.1, 0.09, 0.66], Paint::Char),
            dome([0.62, 0.1, 0.46], [1.05, 0.0, 0.05], OLD_WAX),
            sphere([0.18, 0.1, 0.14], [1.45, 0.02, -0.15], OLD_WAX),
            sphere([0.12, 0.1, 0.12], [1.62, 0.02, -0.05], Paint::Cloth),
            sphere([0.14, 0.1, 0.12], [1.3, 0.02, -0.35], OLD_WAX),
            sphere([0.1, 0.12, 0.1], [0.82, 0.04, 0.12], OLD_WAX),
        ]);
    } else {
        pieces.extend([
            post(0.42, 0.1, [0., 0.05, 0.], Paint::Bronze),
            post(0.28, 0.12, [0., 0.16, 0.], Paint::Bronze).tapered(0.6),
            post(0.11, 0.56, [0., 0.5, 0.], Paint::Bronze),
            sphere([0.18, 0.16, 0.18], [0., 0.45, 0.], TARNISH),
            post(0.3, 0.1, [0., 0.8, 0.], Paint::Bronze),
            post(0.18, 0.12, [0., 0.88, 0.], Paint::Bronze),
            post(0.16, 0.14, [0., 1.0, 0.], OLD_WAX),
            post(0.1, 0.1, [0., 1.1, 0.], Paint::Char),
            dome([0.9, 0.1, 0.7], [0.12, 0.0, 0.1], OLD_WAX),
            sphere([0.1, 0.16, 0.1], [0.13, 0.72, 0.05], Paint::Cloth),
            sphere([0.1, 0.12, 0.1], [-0.1, 0.73, -0.1], OLD_WAX),
            tubes(
                &[
                    tube(vec![
                        [0.13, 0.84, 0.04, 0.035],
                        [0.07, 0.6, 0.02, 0.03],
                        [0.07, 0.3, 0.03, 0.03],
                        [0.15, 0.12, 0.05, 0.035],
                    ]),
                    tube(vec![
                        [-0.08, 0.84, -0.1, 0.03],
                        [-0.06, 0.62, -0.04, 0.03],
                        [-0.06, 0.4, -0.05, 0.028],
                    ]),
                ],
                OLD_WAX,
                Section::POLE,
            ),
        ]);
        let mut fallen = lying_stick();
        fallen.push(rod(0.16, 0.42, [1.15, 0.17, 0.], Paint::Cloth, 0., 0.));
        fallen.push(sphere([0.1, 0.1, 0.1], [1.38, 0.17, 0.], Paint::Char));
        pieces.extend(moved(spun(fallen, 200.), [0.35, 0.7]));
    }
    pieces
}

/// A tea set left out on a tarnished silver tray, grey with dust: a china teapot with a blue band,
/// a cup still on its saucer with the tea dried brown in it, another knocked over on its side
/// beside a stain, an empty saucer, a sugar bowl and a spoon, and a web strung from the pot's lid
/// to the cup.
fn tea_set() -> Made {
    let (px, pz) = (-0.35, -0.1);
    let (cx, cz) = (0.38, 0.25);
    let rim: Vec<[f64; 4]> = [
        [-0.82, -0.55],
        [0.82, -0.55],
        [0.82, 0.55],
        [-0.82, 0.55],
        [-0.82, -0.55],
    ]
    .into_iter()
    .map(|[x, z]| [x, 0.12, z, 0.05])
    .collect();
    let pieces = vec![
        cuboid([1.7, 0.1, 1.15], [0., 0.05, 0.], Paint::Worn),
        tubes(&[tube(rim)], Paint::Worn, Section::POLE),
        dome([0.4, 0.1, 0.3], [0.5, 0.1, -0.35], TEA),
        sphere([0.5, 0.42, 0.46], [px, 0.31, pz], CHINA),
        post(0.52, 0.1, [px, 0.3, pz], Paint::Blue),
        post(0.24, 0.1, [px, 0.53, pz], CHINA),
        sphere([0.1, 0.1, 0.1], [px, 0.6, pz], Paint::Blue),
        dome([0.38, 0.1, 0.34], [px, 0.48, pz], DUST),
        tubes(
            &[tube(vec![
                [px + 0.18, 0.28, pz, 0.06],
                [px + 0.32, 0.36, pz, 0.045],
                [px + 0.4, 0.48, pz, 0.035],
            ])],
            CHINA,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [px - 0.2, 0.42, pz, 0.05],
                [px - 0.36, 0.4, pz, 0.05],
                [px - 0.36, 0.24, pz, 0.05],
                [px - 0.2, 0.2, pz, 0.05],
            ])],
            CHINA,
            Section::POLE,
        ),
        post(0.34, 0.1, [cx, 0.15, cz], CHINA),
        post(0.2, 0.18, [cx, 0.29, cz], CHINA).tapered(1.2),
        post(0.18, 0.1, [cx, 0.34, cz], TEA),
        sphere([0.1, 0.12, 0.1], [cx + 0.14, 0.3, cz], CHINA),
        rod(0.2, 0.18, [0.42, 0.2, -0.3], CHINA, 30., 0.),
        sphere([0.12, 0.12, 0.12], [0.5, 0.26, -0.36], CHINA).hole(),
        post(0.34, 0.1, [0.0, 0.15, -0.35], CHINA),
        sphere([0.24, 0.2, 0.24], [-0.05, 0.2, 0.32], CHINA),
        post(0.2, 0.1, [-0.05, 0.29, 0.32], Paint::Blue),
        cuboid([0.32, 0.1, 0.1], [0.12, 0.14, 0.38], Paint::Worn).turned([-20., 0., 0.]),
        dome([0.3, 0.1, 0.22], [0.62, 0.1, 0.3], TARNISH),
        dome([0.26, 0.1, 0.2], [-0.62, 0.1, 0.38], TARNISH),
        strands(
            vec![vec![[px, 0.62, pz], [0.05, 0.5, 0.1], [cx + 0.18, 0.32, cz]]],
            0.02,
            Paint::Silk,
        ),
    ];
    made("dusty tea set", pieces)
}

/// A picture fallen from its nail and lying face up, about 2 by 3 ft: a dull gilt frame, one of
/// its corners split open and a chip of it lying off, a faded sitter in plum against teal, the
/// glass that covered it broken in shards over it and round it, and the bent nail it fell from.
fn fallen_frame() -> Made {
    let (w, h, t) = (2.2, 2.8, 0.28);
    let (sx, sz) = (w / 2. - t / 2., h / 2. - t / 2.);
    let mut s = Steady::named("manor/fallen frame");
    let mut pieces = vec![
        cuboid([w, 0.16, t], [0., 0.08, -sz], OLD_GILT),
        cuboid([w - 0.2, 0.16, t], [-0.1, 0.08, sz], OLD_GILT),
        cuboid([t, 0.16, h - 2. * t], [-sx, 0.08, 0.], OLD_GILT),
        cuboid([t, 0.16, h - 2. * t], [sx + 0.05, 0.08, -0.05], OLD_GILT).turned([4., 0., 0.]),
        cuboid(
            [w - 2. * t + 0.05, 0.1, h - 2. * t + 0.05],
            [0., 0.05, 0.],
            Paint::Teal,
        ),
        dome([0.9, 0.12, 0.9], [0., 0.08, 0.45], Paint::Plum),
        sphere([0.4, 0.12, 0.48], [0., 0.1, -0.25], SKIN),
        dome([0.44, 0.12, 0.3], [0., 0.1, -0.48], HAIR),
        pyramid([0.32, 0.12, 0.22], [1.35, 0.06, 1.55], OLD_GILT).turned([30., 0., 0.]),
        cuboid([0.1, 0.1, 0.3], [-1.5, 0.05, -1.3], Paint::Iron).turned([40., 0., 0.]),
        cuboid([0.12, 0.14, 0.14], [0., 0.14, sz], Paint::Gold),
        cuboid([0.12, 0.14, 0.14], [0., 0.14, -sz], Paint::Gold),
    ];
    for (i, at) in [
        [0.3, 0.2],
        [-0.4, -0.5],
        [0.5, -0.8],
        [1.4, 0.3],
        [-1.4, 0.8],
        [0.9, 1.6],
        [-0.2, 1.7],
    ]
    .into_iter()
    .enumerate()
    {
        let w = s.next(0.18, 0.4);
        let mut bit = shard(&mut s, w, at, [MIRROR, Paint::Glass][i % 2], i % 2 == 0);
        if at[0].abs() < 0.8 && at[1].abs() < 1.1 {
            bit.at[1] = 0.13;
        }
        pieces.push(bit);
    }
    made("fallen frame", pieces)
}

/// A scrap of velvet curtain torn down and left crumpled on the floor, about 3 ft long: heavy
/// folds of plum, the top faded where the sun lay on it, ragged at its torn end, a dull gold
/// fringe down one edge with a tassel, and two curtain rings still on it.
fn curtain_scrap() -> Made {
    let fold = |z: f64, lift: f64, seed: f64| {
        let x0 = -1.4 + wob(seed) * 0.3;
        let long = 2.1 + wob(seed + 5.) * 0.5;
        let slant = wob(seed + 2.) * 0.35;
        tube(
            (0..6)
                .map(|i| {
                    let f = i as f64 / 5.;
                    let y = 0.11 + lift * (0.5 + 0.5 * wob(seed + i as f64)) * (PI * f).sin();
                    let r = 0.11 - 0.03 * (f - 0.5).abs();
                    [
                        x0 + long * f,
                        y,
                        z + slant * f + wob(seed + i as f64 * 3.) * 0.08,
                        r,
                    ]
                })
                .collect(),
        )
    };
    let mut pieces = vec![
        tubes(
            &[fold(-0.45, 0.08, 1.), fold(-0.05, 0.12, 7.), fold(0.35, 0.1, 13.)],
            Paint::Plum,
            Section::POLE,
        ),
        tubes(
            &[fold(-0.25, 0.12, 4.), fold(0.15, 0.1, 10.)],
            FADED_PLUM,
            Section::POLE,
        ),
        sphere([2.9, 0.16, 1.3], [-0.05, 0.05, -0.05], Paint::Plum).turned([4., 0., 0.]),
        dome([0.9, 0.3, 0.8], [-0.7, 0.08, 0.0], Paint::Plum),
        dome([0.7, 0.26, 0.6], [0.4, 0.08, 0.1], FADED_PLUM),
        tubes(
            &[tube(vec![
                [-1.3, 0.08, 0.6, 0.05],
                [-0.6, 0.12, 0.62, 0.05],
                [0.1, 0.07, 0.56, 0.05],
                [0.8, 0.1, 0.6, 0.05],
                [1.2, 0.06, 0.5, 0.05],
            ])],
            OLD_GILT,
            Section::POLE,
        ),
        sphere([0.14, 0.14, 0.14], [1.35, 0.07, 0.7], OLD_GILT),
        cone([0.16, 0.22, 0.16], [1.5, 0.08, 0.78], Paint::Gold).turned([45., 0., 80.]),
    ];
    for (i, z) in [-0.5, -0.1, 0.3].into_iter().enumerate() {
        pieces.push(wedge([0.3, 0.1, 0.2], [1.55, 0.05, z], FADED_PLUM).turned([
            i as f64 * 50. - 50.,
            0.,
            0.,
        ]));
    }
    let hoop = |x: f64, z: f64| {
        tube(
            (0..=10)
                .map(|i| {
                    let [dx, dz] = round_at(0.14, i as f64 * 36.);
                    [x + dx, 0.06, z + dz, 0.05]
                })
                .collect(),
        )
    };
    pieces.push(tubes(
        &[hoop(-1.45, -0.4), hoop(-1.5, 0.15)],
        Paint::Bronze,
        Section::POLE,
    ));
    made("torn curtain scrap", pieces)
}

/// Playing cards dropped and scattered from a game that stopped: what's left of the deck in a
/// little stack, a top card face down on it, and cards spread out from it thinning away along
/// +x, some face up showing red or black marks, some face down showing plum backs, two coins
/// that were the stake.
fn playing_cards() -> Made {
    let mut s = Steady::named("manor/scattered playing cards");
    let mut pieces = vec![
        cuboid([0.24, 0.16, 0.32], [-0.8, 0.08, 0.], CARD).turned([20., 0., 0.]),
        cuboid([0.24, 0.1, 0.32], [-0.79, 0.17, 0.02], Paint::Plum).turned([32., 0., 0.]),
        post(0.12, 0.1, [-0.45, 0.05, 0.35], Paint::Gold),
        post(0.12, 0.1, [0.6, 0.05, -0.4], OLD_GILT).turned([0., 20., 0.]),
    ];
    for (i, [x, z]) in trail(&mut s, 18, 2.8, 1.3).into_iter().enumerate() {
        let yaw = s.next(0., 360.);
        let y = 0.05 + (i % 4) as f64 * 0.012;
        let down = i % 3 == 0;
        let tilt = if i % 7 == 3 { 12. } else { 0. };
        pieces.push(
            cuboid(
                [0.22, 0.1, 0.31],
                [x, y + tilt * 0.004, z],
                if down { Paint::Plum } else { CARD },
            )
            .turned([yaw, tilt, 0.]),
        );
        if !down && i % 2 == 1 && pieces.len() < 31 {
            let pip = if i % 4 == 1 { Paint::Red } else { INK };
            pieces.push(cuboid([0.1, 0.1, 0.1], [x, y + 0.02, z], pip).turned([yaw, 0., 0.]));
        }
    }
    made("scattered playing cards", pieces)
}

/// A music box of red wood with a gilt inlay, about 8 in long, its lid wrenched open past
/// upright on a broken hinge and hanging askew, a little mirror inside it. In the box its brass
/// cylinder and comb lie on plum velvet; its dancer has snapped off her spindle and lies beside
/// it, and its winding key still sticks out of its side.
fn music_box() -> Made {
    let lid = pitched(
        vec![
            cuboid([0.62, 0.1, 0.42], [0., 0.39, 0.], Paint::RedWood).turned([0., 0., 6.]),
            cuboid([0.42, 0.1, 0.28], [0., 0.33, 0.], MIRROR).turned([0., 0., 6.]),
            cuboid([0.5, 0.1, 0.1], [0., 0.43, 0.], Paint::Gold).turned([0., 0., 6.]),
        ],
        -105.,
        [0.34, -0.21],
    );
    let mut pieces = vec![
        cuboid([0.62, 0.3, 0.42], [0., 0.19, 0.], Paint::RedWood),
        cuboid([0.52, 0.24, 0.32], [0., 0.27, 0.], Paint::Plum).hole(),
        cuboid([0.5, 0.1, 0.1], [0., 0.2, 0.2], Paint::Gold),
        cuboid([0.5, 0.1, 0.3], [0., 0.12, 0.], Paint::Plum),
        rod(0.12, 0.3, [-0.06, 0.22, -0.05], Paint::Gold, 0., 0.),
        cuboid([0.3, 0.1, 0.12], [-0.06, 0.2, 0.08], Paint::Worn),
        post(0.1, 0.12, [0.18, 0.23, 0.05], Paint::Gold),
        sphere([0.14, 0.12, 0.12], [0.3, 0.3, 0.2], Paint::RedWood).hole(),
        rod(0.1, 0.12, [-0.36, 0.2, 0.], Paint::Gold, 0., 0.),
        cuboid([0.1, 0.16, 0.2], [-0.44, 0.2, 0.], Paint::Gold),
        rod(0.1, 0.2, [0.52, 0.05, 0.25], CHINA, 30., 0.),
        cone([0.2, 0.14, 0.2], [0.42, 0.08, 0.2], PETAL).turned([30., 0., 90.]),
        sphere([0.1, 0.1, 0.1], [0.66, 0.06, 0.33], CHINA),
    ];
    for [x, z] in [[0.26, 0.16], [-0.26, 0.16], [0.26, -0.16], [-0.26, -0.16]] {
        pieces.push(sphere([0.1, 0.1, 0.1], [x, 0.04, z], OLD_GILT));
    }
    pieces.extend(lid);
    made("music box", pieces)
}

/// A porcelain doll about a foot tall, sitting slumped with its legs out toward +z and its head
/// lolled to one side: a faded plum dress with a lace hem and collar, dark ringlets, a crack run
/// down its face from the crown, one eye left and the other broken out, the chip lying by its
/// boot, one arm in its lap and the other fallen limp.
fn cracked_doll() -> Made {
    let (hx, hy, hz) = (0.07, 0.77, -0.02);
    let pieces = vec![
        dome([0.7, 0.34, 0.62], [0., 0.17, 0.], Paint::Plum),
        post(0.74, 0.1, [0., 0.04, 0.], Paint::Cloth),
        cuboid([0.3, 0.3, 0.2], [0.01, 0.42, -0.04], Paint::Plum).turned([0., 0., -8.]),
        post(0.3, 0.1, [0.03, 0.6, -0.04], Paint::Cloth),
        sphere([0.15, 0.14, 0.15], [-0.16, 0.53, -0.04], FADED_PLUM),
        sphere([0.15, 0.14, 0.15], [0.2, 0.55, -0.04], FADED_PLUM),
        sphere([0.3, 0.32, 0.3], [hx, hy, hz], CHINA).turned([0., 0., -18.]),
        dome([0.34, 0.2, 0.34], [hx + 0.03, hy + 0.06, hz - 0.03], HAIR).turned([0., 0., -18.]),
        sphere([0.1, 0.22, 0.1], [hx - 0.16, hy - 0.06, hz - 0.02], HAIR),
        sphere([0.1, 0.22, 0.1], [hx + 0.16, hy - 0.1, hz - 0.04], HAIR),
        sphere([0.1, 0.1, 0.1], [hx - 0.06, hy + 0.01, hz + 0.12], INK),
        sphere([0.12, 0.12, 0.12], [hx + 0.07, hy, hz + 0.13], INK).hole(),
        tubes(
            &[tube(vec![
                [hx + 0.06, hy + 0.15, hz + 0.06, 0.016],
                [hx + 0.01, hy + 0.07, hz + 0.13, 0.016],
                [hx + 0.04, hy - 0.02, hz + 0.15, 0.016],
                [hx - 0.04, hy - 0.08, hz + 0.13, 0.016],
            ])],
            INK,
            Section::POLE,
        ),
        tubes(
            &[
                tube(vec![
                    [-0.16, 0.53, -0.04, 0.045],
                    [-0.2, 0.32, 0.08, 0.042],
                    [-0.05, 0.3, 0.22, 0.04],
                ]),
                tube(vec![
                    [0.2, 0.55, -0.04, 0.045],
                    [0.3, 0.32, 0.0, 0.042],
                    [0.36, 0.08, 0.05, 0.04],
                ]),
            ],
            CHINA,
            Section::POLE,
        ),
        zrod(0.1, 0.28, [-0.09, 0.06, 0.4], Paint::Cloth),
        zrod(0.1, 0.28, [0.1, 0.06, 0.38], Paint::Cloth),
        cuboid([0.12, 0.13, 0.15], [-0.09, 0.07, 0.58], Paint::Stitching),
        cuboid([0.12, 0.13, 0.15], [0.1, 0.07, 0.56], Paint::Stitching).turned([10., 0., 30.]),
        pyramid([0.12, 0.1, 0.1], [0.28, 0.05, 0.62], CHINA).turned([40., 0., 0.]),
        dome([0.3, 0.1, 0.2], [0.04, 0.6, -0.1], DUST),
    ];
    made("cracked doll", pieces)
}

/// A china plate and cup smashed on the floor: half the plate lying whole with its blue rim,
/// shards of the rest thick where it hit and thrown out toward +x, the cup on its side with a bite
/// out of its lip and its handle snapped off and lying apart.
fn broken_china() -> Made {
    let mut s = Steady::named("manor/broken china");
    let plate = [-0.45, -0.1];
    let rim: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let [dx, dz] = round_at(0.27, i as f64 * 22.5);
            [plate[0] + dx, 0.08, plate[1] + dz, 0.05]
        })
        .collect();
    let mut pieces = vec![
        post(0.64, 0.1, [plate[0], 0.05, plate[1]], CHINA),
        tubes(&[tube(rim)], Paint::Blue, Section::POLE),
        cuboid([0.4, 0.3, 0.8], [plate[0] + 0.2, 0.05, plate[1]], CHINA).hole(),
        rod(0.22, 0.2, [0.75, 0.11, 0.45], CHINA, 40., 0.),
        sphere([0.12, 0.12, 0.12], [0.84, 0.2, 0.37], CHINA).hole(),
        tubes(
            &[tube(vec![
                [1.15, 0.05, 0.2, 0.04],
                [1.24, 0.17, 0.25, 0.04],
                [1.3, 0.06, 0.32, 0.04],
            ])],
            CHINA,
            Section::POLE,
        ),
    ];
    for (i, [x, z]) in spill(&mut s, 15, 1.0, 0.5).into_iter().enumerate() {
        let at = [x + 0.15, z];
        let w = s.next(0.12, 0.32);
        let paint = if i % 3 == 0 { Paint::Blue } else { CHINA };
        pieces.push(shard(&mut s, w, at, paint, i % 2 == 1));
    }
    made("broken china", pieces)
}

/// A wine glass knocked over, lying on its side, a drop still on its lip and its wine spilled
/// out in a pool toward +x, still wet in the middle and dried dark round the edge, drops flicked
/// further out.
fn spilled_wine() -> Made {
    let mut pieces = vec![
        rod(0.26, 0.1, [-0.3, 0.13, 0.], Paint::Glass, 0., 0.),
        rod(0.1, 0.26, [-0.13, 0.13, 0.], Paint::Glass, 0., 0.),
        sphere([0.3, 0.26, 0.26], [0.12, 0.13, 0.], Paint::Glass),
        sphere([0.12, 0.12, 0.1], [0.27, 0.06, 0.03], WINE),
        dome([1.25, 0.1, 0.85], [0.8, -0.01, 0.1], DRIED_WINE),
        dome([1.1, 0.1, 0.72], [0.78, 0.0, 0.1], WINE),
        dome([0.6, 0.1, 0.42], [1.35, 0.0, -0.22], WINE),
    ];
    for (i, [x, z]) in [[1.75, 0.1], [1.95, -0.25], [2.2, 0.0], [1.6, 0.55]]
        .into_iter()
        .enumerate()
    {
        let d = 0.18 - i as f64 * 0.02;
        pieces.push(sphere(
            [d, 0.1, (d * 0.8).max(0.1)],
            [x, 0.02, z],
            if i == 3 { DRIED_WINE } else { WINE },
        ));
    }
    made("spilled wine glass", pieces)
}

/// A bundle of old letters tied in a faded ribbon with a bow, a pressed rose on top, and one
/// letter pulled out and opened beside it, its lines of ink faded, its red wax seal broken in two.
fn letter_bundle() -> Made {
    let mut pieces = vec![];
    for i in 0..5 {
        let paint = if i % 2 == 0 { PAPER } else { OLD_PAPER };
        pieces.push(
            cuboid(
                [0.5, 0.1, 0.34],
                [wob(i as f64) * 0.03, 0.05 + i as f64 * 0.06, 0.],
                paint,
            )
            .turned([wob(i as f64 + 9.) * 6., 0., 0.]),
        );
    }
    let top = 0.32;
    pieces.extend([
        cuboid([0.56, 0.1, 0.1], [0.01, top, 0.02], Paint::Plum),
        cuboid([0.1, 0.1, 0.4], [0.02, top, 0.01], Paint::Plum),
        cuboid([0.1, 0.26, 0.1], [-0.27, top / 2., 0.02], Paint::Plum),
        cuboid([0.1, 0.26, 0.1], [0.28, top / 2., 0.02], Paint::Plum),
        cuboid([0.1, 0.26, 0.1], [0.02, top / 2., 0.19], Paint::Plum),
        sphere([0.16, 0.1, 0.12], [-0.06, 0.38, 0.02], FADED_PLUM).turned([20., 0., 0.]),
        sphere([0.16, 0.1, 0.12], [0.1, 0.38, 0.02], FADED_PLUM).turned([-20., 0., 0.]),
        wedge([0.2, 0.1, 0.1], [-0.02, 0.37, 0.14], FADED_PLUM).turned([70., 0., 0.]),
        sphere([0.12, 0.1, 0.12], [0.16, 0.39, -0.1], PETAL),
        tubes(
            &[tube(vec![
                [0.16, 0.36, -0.1, 0.025],
                [0.06, 0.45, -0.06, 0.025],
                [-0.12, 0.35, -0.02, 0.025],
            ])],
            DRY_DARK,
            Section::POLE,
        ),
        cuboid([0.5, 0.1, 0.36], [0.62, 0.05, 0.3], PAPER),
        cuboid([0.5, 0.1, 0.36], [0.5, 0.07, 0.68], OLD_PAPER).turned([35., 6., 0.]),
        cuboid([0.34, 0.1, 0.1], [0.6, 0.07, 0.22], INK),
        cuboid([0.26, 0.1, 0.1], [0.56, 0.07, 0.36], INK),
        cuboid([0.1, 0.1, 0.12], [0.92, 0.05, 0.12], Paint::Red).turned([10., 0., 0.]),
        cuboid([0.1, 0.1, 0.12], [1.02, 0.05, 0.05], Paint::Red).turned([50., 0., 0.]),
    ]);
    made("letter bundle", pieces)
}

/// A bracket clock for a mantel, about 16 in tall, its front toward +z, stopped: a dark wood case
/// on gilt bun feet, an arched top with a finial, a cream face in a gilt bezel with its hands fixed
/// at twenty past eight, the glass over it cracked across, its pendulum still behind a little
/// window, dust thick on its top and a strand of web down its side.
fn mantel_clock() -> Made {
    let face = [0., 0.62, 0.23];
    let hand = |long: f64, clock_deg: f64| {
        let a = clock_deg.to_radians();
        tube(vec![
            [face[0], face[1], face[2] + 0.05, 0.035],
            [
                face[0] + a.sin() * long,
                face[1] + a.cos() * long,
                face[2] + 0.14,
                0.025,
            ],
        ])
    };
    let bezel: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let [dx, dy] = round_at(0.26, i as f64 * 22.5);
            [face[0] + dx, face[1] + dy, face[2] + 0.06, 0.05]
        })
        .collect();
    let mut pieces = vec![
        cuboid([0.95, 0.1, 0.52], [0., 0.15, 0.], Paint::DarkWood),
        cuboid([0.85, 0.7, 0.44], [0., 0.55, 0.], Paint::DarkWood),
        zrod(0.8, 0.44, [0., 0.9, 0.], Paint::DarkWood),
        post(0.2, 0.1, [0., 1.32, 0.], OLD_GILT),
        sphere([0.14, 0.16, 0.14], [0., 1.4, 0.], Paint::Gold),
        wheel(0.5, 0.1, [face[0], face[1], face[2]], CHINA),
        tubes(&[tube(bezel)], Paint::Gold, Section::POLE),
        tubes(
            &[hand(0.14, 250.), hand(0.21, 120.)],
            Paint::Stitching,
            Section::POLE,
        ),
        sphere(
            [0.1, 0.1, 0.1],
            [face[0], face[1], face[2] + 0.1],
            Paint::Stitching,
        ),
        tubes(
            &[tube(vec![
                [face[0] - 0.18, face[1] + 0.14, face[2] + 0.06, 0.025],
                [face[0] - 0.02, face[1] + 0.02, face[2] + 0.14, 0.025],
                [face[0] + 0.16, face[1] - 0.12, face[2] + 0.07, 0.025],
            ])],
            Paint::Glass,
            Section::POLE,
        ),
        cuboid([0.3, 0.16, 0.1], [0., 0.29, 0.21], Paint::Glass),
        wheel(0.12, 0.1, [0., 0.28, 0.24], OLD_GILT),
        dome([0.6, 0.12, 0.36], [0., 1.24, 0.], DUST),
        dome([0.7, 0.1, 0.4], [0., 0.2, 0.], DUST),
        strands(
            vec![vec![[0.05, 1.4, 0.05], [0.42, 1.0, 0.18], [0.46, 0.35, 0.2]]],
            0.02,
            Paint::Silk,
        ),
    ];
    for [x, z] in [[0.38, 0.18], [-0.38, 0.18], [0.38, -0.18], [-0.38, -0.18]] {
        pieces.push(sphere([0.12, 0.1, 0.12], [x, 0.05, z], OLD_GILT));
    }
    made("stopped mantel clock", pieces)
}

/// A plum velvet cushion fallen to the floor and gnawed open at one corner, its pale stuffing
/// pulled out in tufts thinning away along +x, droppings round it, shreds of velvet, a dull gold
/// piping and tassels, one tassel chewed off and lying apart.
fn gnawed_cushion() -> Made {
    let piping: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let [x, z] = round_at(0.62, i as f64 * 22.5);
            [x, 0.19, z, 0.05]
        })
        .collect();
    let mut pieces = vec![
        sphere([1.3, 0.38, 1.3], [0., 0.19, 0.], Paint::Plum),
        dome([0.9, 0.1, 0.85], [-0.1, 0.3, -0.1], FADED_PLUM),
        tubes(&[tube(piping)], OLD_GILT, Section::POLE),
        sphere([0.5, 0.44, 0.44], [0.55, 0.24, 0.3], Paint::Cloth).hole(),
    ];
    for deg in [135., 225., 315.] {
        let [x, z] = round_at(0.66, deg);
        pieces.push(sphere([0.12, 0.12, 0.12], [x, 0.19, z], Paint::Gold));
        let [tx, tz] = round_at(0.76, deg);
        pieces.push(cone([0.14, 0.18, 0.14], [tx, 0.12, tz], OLD_GILT).turned([-deg, 0., 60.]));
    }
    pieces.push(sphere([0.12, 0.12, 0.12], [1.25, 0.06, 0.75], Paint::Gold));
    pieces.push(cone([0.14, 0.18, 0.14], [1.38, 0.06, 0.8], OLD_GILT).turned([30., 0., 90.]));
    for (i, (x, z, d)) in [
        (0.55, 0.3, 0.32),
        (0.85, 0.42, 0.26),
        (1.05, 0.3, 0.2),
        (1.3, 0.48, 0.16),
        (1.55, 0.25, 0.14),
        (0.7, 0.62, 0.18),
    ]
    .into_iter()
    .enumerate()
    {
        let paint = if i % 3 == 2 { DUST } else { Paint::Cloth };
        pieces.push(sphere(
            [d, (d * 0.7).max(0.1), d],
            [x, (d * 0.35).max(0.05), z],
            paint,
        ));
    }
    for [x, z] in [[0.95, -0.1], [1.15, 0.05], [-0.7, 0.65], [1.4, -0.25], [0.3, 0.8]] {
        pieces.push(sphere([0.1, 0.1, 0.1], [x, 0.04, z], INK));
    }
    pieces.push(wedge([0.24, 0.1, 0.16], [0.95, 0.05, 0.75], Paint::Plum).turned([30., 0., 0.]));
    pieces.push(wedge([0.2, 0.1, 0.14], [1.6, 0.05, 0.6], FADED_PLUM).turned([110., 0., 0.]));
    made("gnawed cushion", pieces)
}

/// A wreath hung on a wall at x = 0 and facing +x, its middle 5 ft up, left till it died: a ring
/// of dried brown leaves sagging on its nail, a few faded green ones still among them, shrivelled
/// berries, a faded plum bow at its foot with its tails drooping, and leaves fallen from it to the
/// floor below.
fn wilted_wreath() -> Made {
    let (y0, r) = (5.0, 0.7);
    let at = |deg: f64, out: f64| {
        let [dz, dy] = round_at(r, deg);
        let sag = if dy < 0. { dy * 0.15 } else { 0. };
        [out, y0 + dy + sag, dz]
    };
    let ring: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let [x, y, z] = at(i as f64 * 22.5, 0.16);
            [x, y, z, 0.12]
        })
        .collect();
    let mut pieces = vec![
        rod(0.1, 0.2, [0.1, y0 + r + 0.15, 0.], Paint::Iron, 0., 0.),
        tubes(&[tube(ring)], DRY_DARK, Section::POLE),
    ];
    for i in 0..12 {
        let deg = i as f64 * 30. + wob(i as f64) * 8.;
        let paint = match i % 4 {
            1 => DRY_DARK,
            3 if i < 8 => Paint::Fixed("#6a7040"),
            _ => DRY,
        };
        pieces.push(sphere([0.26, 0.36, 0.3], at(deg, 0.3), paint).turned([
            0.,
            deg,
            20. + wob(i as f64 + 3.) * 15.,
        ]));
    }
    for deg in [70., 160., 20.] {
        pieces.push(sphere(
            [0.12, 0.12, 0.12],
            at(deg + 12., 0.46),
            Paint::Fixed("#5a1a20"),
        ));
    }
    let foot = at(270., 0.3);
    pieces.extend([
        sphere(
            [0.12, 0.18, 0.26],
            [foot[0], foot[1], foot[2] - 0.16],
            Paint::Plum,
        ),
        sphere(
            [0.12, 0.18, 0.26],
            [foot[0], foot[1], foot[2] + 0.16],
            Paint::Plum,
        ),
        sphere([0.14, 0.14, 0.14], foot, FADED_PLUM),
        tubes(
            &[
                tube(vec![
                    [foot[0], foot[1], foot[2] - 0.04, 0.05],
                    [foot[0] + 0.02, foot[1] - 0.45, foot[2] - 0.15, 0.05],
                    [foot[0], foot[1] - 0.75, foot[2] - 0.12, 0.04],
                ]),
                tube(vec![
                    [foot[0], foot[1], foot[2] + 0.04, 0.05],
                    [foot[0] + 0.02, foot[1] - 0.35, foot[2] + 0.14, 0.05],
                    [foot[0], foot[1] - 0.6, foot[2] + 0.2, 0.04],
                ]),
            ],
            FADED_PLUM,
            Section::plank(3.),
        ),
    ]);
    for (i, [x, z]) in [[0.25, -0.3], [0.5, 0.15], [0.8, -0.1], [0.35, 0.5], [1.0, 0.35]]
        .into_iter()
        .enumerate()
    {
        pieces.push(
            sphere([0.18, 0.1, 0.12], [x, 0.03, z], [DRY, DRY_DARK][i % 2]).turned([i as f64 * 70., 0., 0.]),
        );
    }
    made("wilted wreath", pieces)
}
