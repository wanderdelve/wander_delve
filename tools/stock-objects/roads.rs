//! Things by a road: a broken cart, a cobble patch, a dry stone wall, edge, ford and stepping
//! stones, a hitching rail, a milestone, a waymark post, a stone lantern and a wayside shrine.
//! Each keeps its old size and how it blocks.

use crate::kit::*;
use crate::street::{crate_box, spoked_wheel};
use serde_json::json;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const STONE: Paint = Paint::Fixed("#8c8a84");
const MOSS: Paint = Paint::Fixed("#5f7f3a");
const COBBLE: Paint = Paint::Fixed("#7a766e");
const WET: Paint = Paint::Fixed("#5a5650");
const TIMBER: Paint = Paint::Fixed("#7a5e40");
const DARK: Paint = Paint::Fixed("#4e3a28");
const CRATES: Paint = Paint::Fixed("#9a7a50");
const RINGS: Paint = Paint::Fixed("#4a4c50");
const BAND: Paint = Paint::Fixed("#c8a040");
const ROOF: Paint = Paint::Fixed("#8a5040");
const STATUE: Paint = Paint::Fixed("#e8dcc0");
const NICHE: Paint = Paint::Fixed("#2a2420");
const LIGHT: Paint = Paint::Fixed("#ffd27a");

pub fn build() -> Vec<Made> {
    vec![
        broken_cart(),
        cobble_patch().walk_through().see_through(),
        dry_stone_wall(),
        edge_stone().walk_through().see_through(),
        ford_stones().walk_through().see_through(),
        hitching_post().see_through(),
        milestone(),
        stepping_stones().walk_through().see_through(),
        stone_lantern(),
        waymark_post(),
        wayside_shrine(),
    ]
}

/// A cart wheel lying flat on the ground at `at`: rim, hub and spokes.
fn fallen_wheel([x, y, z]: [f64; 3], d: f64) -> Vec<Piece> {
    let rim = d / 2. - 0.12;
    let ring: Vec<[f64; 4]> = (0..=16)
        .map(|k| {
            let (s, c) = (k as f64 * TAU / 16.).sin_cos();
            [x + c * rim, y, z + s * rim, 0.14]
        })
        .collect();
    let mut pieces = vec![
        tubes(&[tube(ring)], Paint::Wood, Section::POLE),
        post(d * 0.22, 0.45, [x, y + 0.05, z], Paint::Worn),
    ];
    for a in [0., 60., 120.] {
        pieces.push(cuboid([d - 0.3, 0.14, 0.18], [x, y, z], Paint::Wood).turned([a, 0., 0.]));
    }
    pieces
}

/// A broken cart: its planked bed down on one corner where the axle snapped, one wheel still on,
/// the other lying flat in the road, a crate tumbled off with its lid sprung, a cracked board and
/// the shaft dropped in the dirt.
fn broken_cart() -> Made {
    let tilt = [10., 0., -14.];
    let mut pieces = vec![
        cuboid([7., 0.4, 4.], [0., 1.6, 0.], TIMBER)
            .turned(tilt)
            .wearing(Material::Planks, 0.6),
        cuboid([7., 1., 0.2], [0., 2.3, -2.], TIMBER)
            .turned(tilt)
            .wearing(Material::Boards, 0.5),
        cuboid([0.25, 1.2, 0.3], [-3.2, 2.45, -2.05], DARK).turned(tilt),
        cuboid([0.25, 1.2, 0.3], [0., 2.3, -2.05], DARK).turned(tilt),
        cuboid([7.1, 0.3, 0.3], [0., 1.3, 1.7], DARK).turned(tilt),
        Piece::new("cylinder", [0.25, 6., 0.25], [5., 0.4, -1.], DARK).turned([20., 0., 90.]),
        cuboid([1.2, 0.3, 0.3], [3.5, 0.15, 1.5], DARK).turned([40., 0., 0.]),
        cuboid([2.2, 0.12, 0.5], [-4.2, 0.08, -2.2], TIMBER).turned([25., 0., 0.]),
        cuboid([1.3, 0.12, 0.45], [-5.3, 0.08, -1.6], TIMBER).turned([60., 0., 0.]),
    ];
    let mut wheels = spoked_wheel(3.4, 0.3, [1., 1.4, -2.4], false, 8);
    wheels.extend(fallen_wheel([2.5, 0.2, 3.5], 3.4));
    pieces.extend(wheels.into_iter().map(|mut p| {
        if p.paint == Paint::Wood {
            p.paint = TIMBER;
        }
        p
    }));
    pieces.extend(
        crate_box([2., 2., 2.], [-2.6, 1., 2.6], [25., 0., 0.])
            .into_iter()
            .map(|mut p| {
                if p.paint == Paint::LightWood {
                    p.paint = CRATES;
                } else {
                    p.paint = DARK;
                }
                p
            }),
    );
    pieces.push(cuboid([2.1, 0.15, 1.2], [-2.3, 2.15, 3.2], CRATES).turned([25., 0., 18.]));
    made("broken cart", pieces).first(&[TIMBER, DARK, CRATES])
}

/// A cobble patch: a square of setts, a few sunk and dark with wet, moss in the joints at its
/// edges.
fn cobble_patch() -> Made {
    let mut pieces = vec![cuboid([8., 0.2, 8.], [0., 0.1, 0.], COBBLE).wearing(Material::Cobbles, 2.)];
    for [x, z, w] in [[-2.2, 1.4, 1.6], [2.5, -2.0, 1.2], [0.8, 2.8, 0.9]] {
        pieces.push(sphere([w, 0.1, w * 0.7], [x, 0.15, z], WET));
    }
    for [x, z] in [
        [-3.7, -3.0],
        [3.6, 2.4],
        [-1.0, -3.75],
        [3.75, -0.6],
        [-3.75, 2.9],
    ] {
        pieces.push(sphere([0.9, 0.1, 0.6], [x, 0.15, z], MOSS));
    }
    made("cobble patch", pieces).first(&[COBBLE])
}

/// A dry stone wall: rough stone laid without mortar and battered in toward its top, through
/// stones jutting from its face, a row of coping stones set on edge along it, moss on the cope.
fn dry_stone_wall() -> Made {
    let mut pieces = vec![
        cuboid([8., 1.6, 2.], [0., 0.8, 0.], STONE).wearing(Material::Stone, 1.2),
        cuboid([8., 1.45, 1.7], [0., 2.3, 0.], STONE).wearing(Material::Stone, 1.2),
        cuboid([7.9, 0.15, 1.8], [0., 3.03, 0.], Paint::Fixed("#7c7a74")),
    ];
    for x in [-2.6, 0.6, 3.1] {
        pieces.push(
            cuboid([0.6, 0.35, 2.16], [x, 1.55, 0.], Paint::Fixed("#7c7a74")).wearing(Material::Rock, 2.),
        );
    }
    let mut steady = Steady::named("dry stone wall");
    let n = 16;
    for i in 0..n {
        let x = -3.75 + i as f64 * 7.5 / (n - 1) as f64;
        let h = steady.next(0.65, 0.8);
        pieces.push(
            cuboid([0.42, h, 1.5], [x, 3.1 + h / 2., 0.], STONE)
                .turned([0., 0., steady.next(-12., 12.)])
                .wearing(Material::Rock, 2.),
        );
    }
    pieces.push(sphere([2., 0.4, 1.6], [-2., 3.75, 0.], MOSS));
    pieces.push(sphere([1.2, 0.3, 1.2], [2.2, 3.72, 0.1], MOSS));
    made("dry stone wall", pieces).first(&[STONE, MOSS])
}

/// An edge stone: a weathered rock half sunk at the road's edge, moss on its back and a tuft of
/// grass at its foot.
fn edge_stone() -> Made {
    made(
        "edge stone",
        vec![
            dodecahedron([1.3, 0.75, 1.], [0., 0.2, 0.], STONE)
                .turned([20., 0., 0.])
                .wearing(Material::Rock, 2.),
            sphere([0.55, 0.18, 0.45], [0.15, 0.5, 0.08], MOSS),
            cone([0.3, 0.4, 0.3], [-0.55, 0.2, 0.25], Paint::Leaves),
            cone([0.2, 0.3, 0.2], [-0.45, 0.15, 0.4], Paint::Leaves).turned([0., 0., 15.]),
        ],
    )
    .first(&[STONE, MOSS])
}

/// Ford stones: three flat rocks set across a stream, dark with wet at their sides, pebbles
/// between them.
fn ford_stones() -> Made {
    let mut pieces = vec![];
    for (size, at, yaw, paint) in [
        ([1.8, 0.9, 1.4], [0., 0.35, 0.], 15., COBBLE),
        ([1.2, 0.8, 1.1], [1.9, 0.3, 0.8], 70., WET),
        ([1.4, 0.8, 1.], [-1.7, 0.3, -0.6], 130., COBBLE),
    ] {
        pieces.push(
            dodecahedron(size, at, paint)
                .turned([yaw, 0., 0.])
                .wearing(Material::Rock, 2.),
        );
        pieces.push(
            sphere([size[0] * 1.05, 0.25, size[2] * 1.05], [at[0], 0.05, at[2]], WET).turned([yaw, 0., 0.]),
        );
    }
    for [x, z, s] in [
        [0.95, 0.5, 0.35],
        [-0.9, -0.2, 0.3],
        [0.3, -0.8, 0.25],
        [-0.4, 0.75, 0.3],
    ] {
        pieces.push(sphere([s, s * 0.5, s * 0.8], [x, s * 0.15, z], WET));
    }
    made("ford stones", pieces).first(&[COBBLE, WET])
}

/// An iron ring hanging from a staple at `[x, y, z]`.
fn hitching_ring([x, y, z]: [f64; 3]) -> Tube {
    tube(
        (0..=12)
            .map(|k| {
                let (s, c) = (k as f64 * TAU / 12.).sin_cos();
                [x + s * 0.28, y - 0.3 + c * 0.28, z, 0.045]
            })
            .collect(),
    )
}

/// A hitching rail: two round posts with cut caps, a rail pegged through them, iron rings hung
/// on staples, a halter rope tied to one.
fn hitching_post() -> Made {
    let mut pieces = vec![];
    for x in [-3., 3.] {
        pieces.extend([
            post(0.6, 3.75, [x, 1.875, 0.], TIMBER).wearing(Material::Grain, 0.8),
            cone([0.62, 0.25, 0.62], [x, 3.875, 0.], DARK),
            post(0.66, 0.4, [x, 0.2, 0.], DARK),
            zrod(0.14, 0.8, [x, 3.6, 0.], DARK),
        ]);
    }
    pieces.extend([
        rod(0.45, 7., [0., 3.6, 0.], TIMBER, 0., 0.).wearing(Material::Grain, 1.),
        cuboid([0.16, 0.25, 0.16], [-1., 3.33, 0.25], RINGS),
        cuboid([0.16, 0.25, 0.16], [1., 3.33, 0.25], RINGS),
        tubes(
            &[hitching_ring([-1., 3.3, 0.3]), hitching_ring([1., 3.3, 0.3])],
            RINGS,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [1., 2.75, 0.3, 0.06],
                [1.15, 2.4, 0.38, 0.06],
                [1.05, 1.6, 0.4, 0.06],
                [1.2, 1.1, 0.45, 0.05],
            ])],
            Paint::Rope,
            Section::POLE,
        ),
    ]);
    made("hitching post", pieces).first(&[TIMBER, RINGS])
}

/// A milestone: a dressed stone with a rounded head, its place and miles cut in its face, moss
/// on its head and grass at its foot.
fn milestone() -> Made {
    made(
        "milestone",
        vec![
            cuboid([1.8, 2.6, 0.9], [0., 1.3, 0.], STONE)
                .wearing(Material::Stone, 1.5)
                .with(
                    "texts",
                    json!([{"name": "says", "text": "MILLBROOK 2", "ink": "7", "face": "0,0,1", "at": [0.5, 0.5], "size": [1.5, 0.8], "turn": 0}]),
                ),
            Piece::new("cylinder", [1.8, 0.9, 1.8], [0., 2.6, 0.], STONE)
                .turned([90., 0., 90.])
                .wearing(Material::Stone, 1.5),
            cuboid([1.84, 0.12, 0.94], [0., 2.55, 0.], Paint::Fixed("#7c7a74")),
            cuboid([1.84, 0.25, 0.94], [0., 0.12, 0.], Paint::Fixed("#7c7a74")),
            sphere([0.9, 0.25, 0.6], [-0.25, 3.38, 0.], MOSS),
            cone([0.3, 0.45, 0.3], [-0.7, 0.22, 0.3], Paint::Leaves),
            cone([0.25, 0.35, 0.25], [0.75, 0.18, 0.32], Paint::Leaves).turned([0., 0., -12.]),
        ],
    )
    .first(&[STONE])
}

/// Stepping stones: five flat rocks in a wandering line, dark with wet at their sides, moss on
/// the end ones.
fn stepping_stones() -> Made {
    let mut pieces = vec![];
    for (k, ([w, h, d], at, yaw)) in [
        ([2., 0.8, 1.8], [0., 0.2, 0.], 0.),
        ([1.7, 0.8, 1.8], [2.6, 0.2, 0.8], 37.),
        ([2., 0.8, 1.8], [5., 0.2, 0.2], 74.),
        ([1.7, 0.8, 1.8], [-2.6, 0.2, -0.6], 111.),
        ([2., 0.8, 1.8], [-5., 0.2, 0.3], 148.),
    ]
    .into_iter()
    .enumerate()
    {
        pieces.push(
            dodecahedron([w, h, d], at, COBBLE)
                .turned([yaw, 0., 0.])
                .wearing(Material::Rock, 2.),
        );
        pieces.push(sphere([w * 1.05, 0.2, d * 1.05], [at[0], 0.03, at[2]], WET).turned([yaw, 0., 0.]));
        if k == 2 || k == 4 {
            pieces.push(sphere(
                [w * 0.4, 0.15, d * 0.35],
                [at[0] + 0.3, 0.52, at[2]],
                MOSS,
            ));
        }
    }
    made("stepping stones", pieces).first(&[COBBLE])
}

/// A stone lantern: a footing, a round shaft, a platform carrying a firebox open on four sides
/// between corner pillars, a sloped cap with a knob, moss on the cap, a small flame inside.
fn stone_lantern() -> Made {
    let mut pieces = vec![
        cuboid([1.8, 0.6, 1.8], [0., 0.3, 0.], STONE).wearing(Material::Stone, 1.),
        post(1.2, 0.2, [0., 0.7, 0.], Paint::Fixed("#7c7a74")),
        post(0.9, 3., [0., 2.1, 0.], STONE).wearing(Material::Stone, 1.),
        post(1.2, 0.2, [0., 3.5, 0.], Paint::Fixed("#7c7a74")),
        cuboid([1.6, 0.3, 1.6], [0., 3.75, 0.], STONE),
        cuboid([1.2, 0.95, 1.2], [0., 4.38, 0.], STONE),
        cuboid([1.3, 0.75, 0.7], [0., 4.38, 0.], LIGHT).hole(),
        cuboid([0.7, 0.75, 1.3], [0., 4.38, 0.], LIGHT).hole(),
        cuboid([1.5, 0.15, 1.5], [0., 4.93, 0.], STONE),
        pyramid([2., 0.75, 2.], [0., 5.38, 0.], STONE).wearing(Material::Stone, 1.),
        sphere([0.36, 0.3, 0.36], [0., 5.85, 0.], STONE),
        sphere([0.9, 0.2, 0.6], [0.35, 5.3, 0.35], MOSS).turned([45., 0., 0.]),
        flame(
            [0.26, 0.5, 0.26],
            [0., 4.2, 0.],
            "#ffc23a",
            3,
            0.03,
            1.6,
            &STONE_LANTERN,
        ),
    ];
    pieces.push(post(0.3, 0.15, [0., 4.0, 0.], Paint::Worn));
    made("stone lantern", pieces)
        .first(&[STONE, LIGHT])
        .with("light", json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 45, "strength": 1.2, "at": [0, 4.45, 0]}))
}

/// A waymark post: a squared post with a pointed cap, two painted bands round its head and an
/// arrow blazed on its face.
fn waymark_post() -> Made {
    made(
        "waymark post",
        vec![
            post(0.5, 3.35, [0., 1.675, 0.], TIMBER)
                .tapered(0.85)
                .wearing(Material::Grain, 0.6),
            cone([0.48, 0.25, 0.48], [0., 3.475, 0.], DARK),
            post(0.48, 0.3, [0., 3.0, 0.], BAND),
            post(0.48, 0.15, [0., 2.6, 0.], BAND),
            cuboid([0.12, 0.5, 0.1], [0., 2.05, 0.22], Paint::Red),
            pyramid([0.3, 0.22, 0.1], [0., 2.4, 0.22], Paint::Red),
            post(0.54, 0.3, [0., 0.15, 0.], DARK),
        ],
    )
    .first(&[TIMBER, BAND])
}

/// A wayside shrine: a stone cell under a shingled roof with a ridge and bargeboards, a pale
/// figure in its dark niche, a step before it with unlit candles and a few flowers left there.
fn wayside_shrine() -> Made {
    let mut pieces = vec![
        cuboid([3., 3., 2.4], [0., 1.5, 0.], STONE).wearing(Material::Stone, 1.5),
        cuboid([3.1, 0.3, 2.5], [0., 0.15, -0.0], Paint::Fixed("#7c7a74")),
        cuboid([1.8, 1.8, 0.1], [0., 1.9, 1.22], NICHE),
        cuboid([2.1, 0.2, 0.2], [0., 2.9, 1.22], Paint::Fixed("#7c7a74")),
        post(0.6, 1.4, [0., 1.7, 1.6], STATUE).tapered(0.6),
        sphere([0.45, 0.5, 0.45], [0., 2.65, 1.6], STATUE),
        wedge([3.6, 1.2, 1.5], [0., 3.6, -0.75], ROOF)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 0.8),
        wedge([3.6, 1.2, 1.5], [0., 3.6, 0.75], ROOF).wearing(Material::Shingles, 0.8),
        rod(0.2, 3.6, [0., 4.15, 0.], DARK, 0., 0.),
        cuboid([2.2, 1., 1.], [0., 0.5, 1.6], STONE).wearing(Material::Stone, 1.),
    ];
    for (x, h) in [(-0.8, 0.35), (-0.55, 0.25), (0.75, 0.3)] {
        pieces.push(post(0.14, h, [x, 1. + h / 2., 1.75], Paint::Fixed("#f0e8d0")));
    }
    for (x, paint) in [(0.4, Paint::Violet), (0.55, Paint::Berry), (-0.3, Paint::Gold)] {
        pieces.push(sphere([0.2, 0.15, 0.2], [x, 1.08, 1.85], paint));
    }
    made("wayside shrine", pieces).first(&[STONE, ROOF, STATUE, NICHE])
}
const STONE_LANTERN: [&str; 3] = [
    "AAgAf-gAALgAf_gAANgAgAgAAHgAgCgAAEgAgDgAAA",
    "AAgAf-gAAIgAf_gAAKgAgAgAAFgAgBgAADgAgBgAAA",
    "AAgAf-gAAIgAf_gAAJgAgAgAAFgAgAgAADgAgBgAAA",
];
