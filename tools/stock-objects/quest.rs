//! Things a quest turns on: an altar with candles, a lectern with a scroll, a notice board, an orb
//! on a pedestal, an ornate chest, a rune stone and a flagged supply pile. Each keeps its old size
//! and how it blocks.

use crate::kit::*;
use crate::street::crate_box;
use serde_json::json;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const STONE: Paint = Paint::Fixed("#8a8680");
const COPING: Paint = Paint::Fixed("#77736d");
const CLOTH: Paint = Paint::Fixed("#8a2a2a");
const WAX: Paint = Paint::Fixed("#efe6c8");
const GLOW: Paint = Paint::Shining("#ffe08a", 85);
const DARK: Paint = Paint::Fixed("#4e3a28");
const SCROLL: Paint = Paint::Fixed("#e8dcb8");
const TIMBER: Paint = Paint::Fixed("#7a5e40");
const ROOF: Paint = Paint::Fixed("#8a5040");
const BLUE: Paint = Paint::Shining("#7ad8ff", 75);
const GOLD: Paint = Paint::Fixed("#e0b040");
const CHEST: Paint = Paint::Fixed("#6a2a2a");
const RUNE_STONE: Paint = Paint::Fixed("#6e6a64");
const CRATES: Paint = Paint::Fixed("#9a7a50");
const SACKS: Paint = Paint::Fixed("#b8a47c");
const MARKER: Paint = Paint::Fixed("#e8c040");

pub fn build() -> Vec<Made> {
    vec![
        altar(),
        lectern_with_scroll().see_through(),
        notice_board(),
        orb_on_pedestal(),
        ornate_chest(),
        rune_stone(),
        supply_pile(),
    ]
}

/// A level ring `r` round at `at`.
fn hoop([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=16)
            .map(|k| {
                let (s, c) = (k as f64 * TAU / 16.).sin_cos();
                [x + c * r, y, z + s * r, t]
            })
            .collect(),
    )
}

/// An altar: a stepped plinth of dressed stone under a moulded top, a red runner down its front
/// with a gold border, three candles burning on it with wax run down them.
fn altar() -> Made {
    let mut pieces = vec![
        cuboid([6., 0.6, 3.6], [0., 0.3, 0.], STONE).wearing(Material::Stone, 1.5),
        cuboid([5.4, 0.2, 3.], [0., 0.7, 0.], COPING),
        cuboid([5., 2.6, 2.6], [0., 2.0, 0.], STONE).wearing(Material::Stone, 1.5),
        cuboid([5.3, 0.2, 2.9], [0., 3.35, 0.], COPING),
        cuboid([5.2, 0.1, 1.4], [0., 3.5, 0.], CLOTH).wearing(Material::Burlap, 0.6),
        cuboid([1.4, 2.2, 0.1], [0., 2.45, 1.36], CLOTH).wearing(Material::Burlap, 0.6),
        cuboid([1.2, 0.12, 0.1], [0., 1.45, 1.42], GOLD),
        cuboid([0.12, 1.9, 0.1], [-0.6, 2.4, 1.42], GOLD),
        cuboid([0.12, 1.9, 0.1], [0.6, 2.4, 1.42], GOLD),
        cuboid([0.4, 0.4, 0.1], [0., 2.6, 1.43], GOLD).turned([0., 0., 45.]),
    ];
    for ([x, z], h) in [([-2., 0.6], 1.), ([2., 0.6], 1.), ([-1.6, -0.6], 0.7)] {
        let foot = 3.45;
        pieces.extend([
            post(0.5, 0.1, [x, foot - 0.03, z], GOLD),
            post(0.3, h, [x, foot + h / 2., z], WAX),
            sphere([0.12, 0.25, 0.12], [x + 0.12, foot + h * 0.75, z + 0.05], WAX),
            cone([0.15, 0.35, 0.15], [x, foot + h + 0.2, z], GLOW),
        ]);
    }
    made("altar", pieces).first(&[STONE, CLOTH, WAX, GLOW])
}

/// A lectern: a turned post on a stepped foot carrying a sloped reading desk with a lip, a scroll
/// unrolled on it, its rolled end at the top.
fn lectern_with_scroll() -> Made {
    made(
        "lectern with scroll",
        vec![
            cuboid([1.6, 0.3, 1.4], [0., 0.15, 0.], DARK).wearing(Material::Grain, 0.6),
            cuboid([1.1, 0.2, 1.0], [0., 0.4, 0.], DARK),
            post(0.6, 3.2, [0., 2.0, 0.], DARK).wearing(Material::Grain, 0.6),
            post(0.75, 0.25, [0., 1.2, 0.], DARK),
            post(0.75, 0.25, [0., 3.3, 0.], DARK),
            cuboid([2., 0.2, 1.6], [0., 3.8, 0.], DARK)
                .turned([0., -25., 0.])
                .wearing(Material::Grain, 0.8),
            cuboid([2., 0.15, 0.12], [0., 3.6, 0.66], DARK).turned([0., -25., 0.]),
            cuboid([1.4, 0.1, 1.1], [0., 3.95, 0.1], SCROLL).turned([0., -25., 0.]),
            rod(0.3, 1.6, [0., 4.05, -0.5], SCROLL, 0., 0.),
            rod(0.14, 1.9, [0., 4.05, -0.5], DARK, 0., 0.),
            cuboid([0.8, 0.1, 0.1], [0., 3.98, 0.15], Paint::Fixed("#5a4a38")).turned([0., -25., 0.]),
        ],
    )
    .first(&[DARK, SCROLL])
}

/// A notice board: two posts carrying a planked board under a shingled roof with a ridge, its
/// title on a header plank, notices pinned up at angles, one torn and one curling.
fn notice_board() -> Made {
    let mut pieces = vec![
        post(0.5, 8., [-2.6, 4., 0.], TIMBER).wearing(Material::Grain, 1.),
        post(0.5, 8., [2.6, 4., 0.], TIMBER).wearing(Material::Grain, 1.),
        cuboid([5., 3.6, 0.3], [0., 4.6, 0.], TIMBER).wearing(Material::Boards, 0.6),
        cuboid([5.2, 0.2, 0.42], [0., 2.75, 0.], DARK),
        cuboid([5.2, 0.2, 0.42], [0., 6.45, 0.], DARK),
        cuboid([4.6, 0.6, 0.1], [0., 6.05, 0.18], TIMBER).with(
            "texts",
            json!([{"name": "title", "text": "NOTICES", "ink": "1", "face": "0,0,1", "at": [0.5, 0.5], "size": [3, 0.45], "turn": 0}]),
        ),
        cuboid([1.2, 1.5, 0.1], [-1.4, 4.4, 0.18], SCROLL).turned([0., 0., 4.]),
        cuboid([1.1, 1.3, 0.1], [0.1, 4.2, 0.18], SCROLL).turned([0., 0., -6.]),
        cuboid([1.2, 1.4, 0.1], [1.5, 4.5, 0.18], SCROLL).turned([0., 0., 3.]),
        cuboid([0.7, 0.8, 0.1], [0.9, 3.35, 0.19], Paint::Fixed("#d8c8a0")).turned([0., 0., 12.]),
        wedge([6., 1., 0.8], [0., 8.5, -0.4], ROOF)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 0.8),
        wedge([6., 1., 0.8], [0., 8.5, 0.4], ROOF).wearing(Material::Shingles, 0.8),
        cuboid([6.1, 0.12, 0.2], [0., 8.05, 0.78], DARK),
        cuboid([6.1, 0.12, 0.2], [0., 8.05, -0.78], DARK),
    ];
    for [x, y] in [[-1.4, 5.05], [0.1, 4.75], [1.5, 5.1], [0.9, 3.7]] {
        pieces.push(sphere([0.12, 0.12, 0.12], [x, y, 0.2], Paint::Red));
    }
    for (x, ys) in [(-1.4, [4.2, 3.9]), (0.1, [3.9, 3.7])] {
        for y in ys {
            pieces.push(cuboid([0.8, 0.1, 0.1], [x, y, 0.2], Paint::Fixed("#6a5a48")));
        }
    }
    made("notice board", pieces).first(&[TIMBER, SCROLL, ROOF])
}

/// An orb on a pedestal: a stepped foot, a tapered column with moulded bands, a gold cup on claws
/// holding a glowing orb with a brighter heart.
fn orb_on_pedestal() -> Made {
    let claws: Vec<_> = (0..4)
        .map(|k| {
            let a = k as f64 * TAU / 4. + 0.4;
            let at = |r: f64, y: f64, t: f64| [a.cos() * r, y, a.sin() * r, t];
            tube(vec![
                at(0.7, 3.45, 0.08),
                at(0.75, 3.75, 0.07),
                at(0.55, 4.05, 0.05),
            ])
        })
        .collect();
    made(
        "orb on pedestal",
        vec![
            cuboid([2.4, 0.6, 2.4], [0., 0.3, 0.], STONE).wearing(Material::Stone, 1.),
            cuboid([1.9, 0.2, 1.9], [0., 0.7, 0.], COPING),
            post(1.2, 2.6, [0., 1.9, 0.], STONE)
                .tapered(0.8)
                .wearing(Material::Stone, 1.),
            post(1.35, 0.2, [0., 1.0, 0.], COPING),
            post(1.15, 0.2, [0., 3.1, 0.], COPING),
            post(1.6, 0.3, [0., 3.35, 0.], GOLD),
            tubes(&[hoop([0., 3.5, 0.], 0.72, 0.07)], GOLD, Section::POLE),
            tubes(&claws, GOLD, Section::POLE),
            sphere([1.4, 1.4, 1.4], [0., 4.15, 0.], BLUE),
            sphere([0.6, 0.6, 0.6], [0., 4.2, 0.], Paint::Fixed("#e8faff")),
        ],
    )
    .first(&[STONE, BLUE, GOLD])
}

/// An ornate chest: a planked body under a rounded lid, gold banding over the lid and down the
/// sides, gold corner pieces, studs along the bands, a lock plate with a keyhole, ring handles.
fn ornate_chest() -> Made {
    let mut pieces = vec![
        cuboid([3.2, 1.8, 2.], [0., 0.9, 0.], CHEST).wearing(Material::Grain, 0.6),
        Piece::new("cylinder", [2., 3.2, 2.], [0., 1.8, 0.], CHEST)
            .turned([0., 0., 90.])
            .wearing(Material::Grain, 0.6),
        cuboid([3.3, 0.2, 2.1], [0., 0.1, 0.], GOLD),
        cuboid([3.24, 0.15, 2.04], [0., 1.75, 0.], GOLD),
        cuboid([0.25, 1.85, 2.05], [-1.1, 0.9, 0.], GOLD),
        cuboid([0.25, 1.85, 2.05], [1.1, 0.9, 0.], GOLD),
        Piece::new("cylinder", [2.06, 0.25, 2.06], [-1.1, 1.8, 0.], GOLD).turned([0., 0., 90.]),
        Piece::new("cylinder", [2.06, 0.25, 2.06], [1.1, 1.8, 0.], GOLD).turned([0., 0., 90.]),
        cuboid([0.6, 0.7, 0.15], [0., 1.6, 1.05], GOLD),
        cuboid([0.12, 0.25, 0.1], [0., 1.52, 1.08], Paint::Fixed("#2a1a10")),
        sphere([0.14, 0.14, 0.1], [0., 1.68, 1.07], Paint::Fixed("#2a1a10")),
    ];
    for x in [-1.62, 1.62] {
        pieces.push(tubes(
            &[tube(
                (0..=8)
                    .map(|k| {
                        let a = k as f64 * TAU / 8.;
                        [x, 1.15 + a.cos() * 0.2, a.sin() * 0.2, 0.045]
                    })
                    .collect(),
            )],
            GOLD,
            Section::POLE,
        ));
    }
    for x in [-1.1, 1.1] {
        for y in [0.45, 1.25] {
            pieces.push(sphere([0.12, 0.12, 0.1], [x, y, 1.03], Paint::Fixed("#f0d070")));
        }
    }
    made("ornate chest", pieces).first(&[CHEST, GOLD])
}

/// A rune stone: a tall standing stone leaning a little, its top broken to a slope, runes cut
/// down its face and glowing, a line cut beside them, lichen and moss low on it.
fn rune_stone() -> Made {
    made(
        "rune stone",
        vec![
            cuboid([3., 8., 1.6], [0., 4., 0.], RUNE_STONE)
                .turned([0., 0., 3.])
                .wearing(Material::Rock, 2.),
            wedge([3., 1.2, 1.6], [0.2, 8.5, 0.], RUNE_STONE)
                .turned([90., 0., 0.])
                .wearing(Material::Rock, 2.),
            cuboid([0.6, 0.5, 0.1], [-0.05, 2., 0.81], BLUE),
            cuboid([1., 0.5, 0.1], [0.32, 3.4, 0.81], BLUE),
            cuboid([0.6, 0.5, 0.1], [0.09, 4.8, 0.81], BLUE),
            cuboid([1., 0.5, 0.1], [0.46, 6.2, 0.81], BLUE),
            cuboid([0.2, 3.6, 0.1], [-0.8, 4., 0.81], BLUE),
            cuboid([0.12, 0.5, 0.1], [0.32, 3.4, 0.84], RUNE_STONE).turned([0., 0., 30.]),
            cuboid([0.12, 0.5, 0.1], [0.46, 6.2, 0.84], RUNE_STONE).turned([0., 0., -30.]),
            cuboid([0.1, 0.4, 0.1], [-0.05, 2., 0.84], RUNE_STONE),
            cuboid([0.1, 0.4, 0.1], [0.09, 4.8, 0.84], RUNE_STONE).turned([0., 0., 45.]),
            dodecahedron([3.4, 0.6, 1.7], [0., 0.2, 0.], Paint::Fixed("#5e5a54")).wearing(Material::Rock, 2.),
            sphere([1.4, 0.8, 0.3], [-0.6, 0.9, 0.7], Paint::Moss),
            sphere([0.9, 0.5, 0.3], [1.0, 1.4, -0.7], Paint::Moss),
        ],
    )
    .first(&[RUNE_STONE, BLUE])
}

/// A tied sack slumped at `at`, `s` its size, leaning `lean`.
fn sack(at: [f64; 3], s: f64, lean: f64) -> Vec<Piece> {
    let [x, y, z] = at;
    vec![
        sphere([1.6 * s, 2. * s, 1.4 * s], [x, y, z], SACKS)
            .turned([0., 0., lean])
            .wearing(Material::Burlap, 0.5),
        post(0.5 * s, 0.45 * s, [x, y + 1.05 * s, z], SACKS).tapered(0.6),
        post(0.45 * s, 0.12, [x, y + 0.85 * s, z], Paint::Rope),
    ]
}

/// A supply pile: two crates and three tied sacks heaped together, a coil of rope on a crate, a
/// pole lashed to the crates flying a yellow pennant to mark it.
fn supply_pile() -> Made {
    let mut pieces = vec![];
    for (size, at, turn) in [
        ([2.4, 2.4, 2.4], [-1.4, 1.2, -0.4], [10., 0., 0.]),
        ([2.2, 2.2, 2.2], [1.2, 1.1, -0.6], [-5., 0., 0.]),
    ] {
        pieces.extend(crate_box(size, at, turn).into_iter().map(|mut p| {
            p.paint = if p.paint == Paint::LightWood { CRATES } else { DARK };
            p
        }));
    }
    pieces.extend(sack([0., 1., 1.4], 1., 0.));
    pieces.extend(sack([1.8, 0.9, 1.2], 0.9, -15.));
    pieces.extend(sack([-1.6, 0.9, 1.5], 0.9, 15.));
    pieces.extend([
        post(0.2, 5., [-1.4, 4.9, -0.4], DARK).wearing(Material::Grain, 0.4),
        sphere([0.3, 0.3, 0.3], [-1.4, 7.5, -0.4], MARKER),
        wedge([1.6, 1., 0.1], [-0.6, 6.9, -0.4], MARKER)
            .turned([0., 0., -90.])
            .wearing(Material::Burlap, 0.6),
        tubes(
            &[
                hoop([1.2, 2.3, -0.6], 0.5, 0.1),
                hoop([1.2, 2.45, -0.6], 0.38, 0.1),
            ],
            Paint::Rope,
            Section::POLE,
        ),
        post(0.3, 0.5, [-1.4, 2.6, -0.4], Paint::Rope),
    ]);
    made("supply pile", pieces).first(&[CRATES, DARK, SACKS, MARKER])
}
