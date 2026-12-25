//! Lands: the plants, rock, ice and snow, bog and sand that mark a land's climate, and the huts,
//! ovens and wrecks of the people who live there. Each keeps its old height and how it blocks.

use crate::furniture::aimed;
use crate::harbour::ring;
use crate::kit::*;
use crate::street::spoked_wheel;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "lands";

const ICE: Paint = Paint::Fixed("#a8d0e8");
const FROST: Paint = Paint::Fixed("#d8ecf8");
const SNOW: Paint = Paint::Fixed("#e8eef4");
const SHADE: Paint = Paint::Fixed("#c8d6e4");
const CACTUS: Paint = Paint::Fixed("#4a7a48");
const RIB: Paint = Paint::Fixed("#3a6438");
const BLOOM: Paint = Paint::Fixed("#d85060");
const SANDSTONE: Paint = Paint::Fixed("#b88858");
const PALE_SAND: Paint = Paint::Fixed("#c99a66");
const BAND: Paint = Paint::Fixed("#8a5f3e");
const SAND: Paint = Paint::Fixed("#c9b285");
const ADOBE: Paint = Paint::Fixed("#b89468");
const SOOT: Paint = Paint::Fixed("#2a2622");
const AGAVE: Paint = Paint::Fixed("#6a9a80");
const BOG: Paint = Paint::Fixed("#6a7a38");
const SCUM: Paint = Paint::Fixed("#8a9a58");
const LICHEN: Paint = Paint::Fixed("#8a9468");
const MUD: Paint = Paint::Fixed("#4a4030");
/// Mud dried pale where it's soaked into the ground round a mound.
const DRY_MUD: Paint = Paint::Fixed("#6a5c46");
/// Ground darkened where water has soaked into it.
/// Dark, still bog water.
const BOG_WATER: Paint = Paint::Fixed("#48542a");
const DAMP: Paint = Paint::Fixed("#5a4632");
/// How far a cypress knee's foot sinks below the ground, feet.
const SUNK: f64 = 0.15;
const ROT: Paint = Paint::Fixed("#3e3224");
const FUNGUS: Paint = Paint::Fixed("#c8b088");
const TWIGS: Paint = Paint::Fixed("#7a6a50");
const DRY: Paint = Paint::Fixed("#a89868");
const HIDE: Paint = Paint::Fixed("#9a846a");
const DARK_HIDE: Paint = Paint::Fixed("#7a6650");
const REEDS: Paint = Paint::Fixed("#8a7c50");
const MARSH_GLOW: Paint = Paint::Shining("#b8e070", 80);
const EARTH: Paint = Paint::Fixed("#a86a40");
const BLEACHED: Paint = Paint::Fixed("#b8aa88");
const NEEDLES: Paint = Paint::Fixed("#3a5a44");
const PAD: Paint = Paint::Fixed("#3f7a3a");
const VEIN: Paint = Paint::Fixed("#2f5e2c");
const PETAL: Paint = Paint::Fixed("#e8a0c0");
const PALE_PETAL: Paint = Paint::Fixed("#f4d8e4");
const FIGURE: Paint = Paint::Fixed("#7a8a98");
const DEEP: Paint = Paint::Fixed("#1a3040");
const KNEE: Paint = Paint::Fixed("#5a4634");
const COLUMN: Paint = Paint::Fixed("#b8a070");
const FLUTE: Paint = Paint::Fixed("#9a8458");
const PALM: Paint = Paint::Fixed("#8a6a44");
const SCAR: Paint = Paint::Fixed("#6e5236");
const COAL: Paint = Paint::Fixed("#22221f");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        adobe_oven(),
        flagged(desert_skull(), "sv"),
        flagged(frozen_pond_patch(), "swv"),
        frozen_statue(),
        flagged(giant_lily(), "swv"),
        half_buried_pillar(),
        hide_yurt(),
        flagged(ice_fishing_hole(), "sw"),
        flagged(oasis_palm_sapling(), "slv"),
        reed_hut(),
        flagged(sled(), "s"),
        snowman(),
        flagged(wagon_wheel(), "sw"),
        sunken_cart(),
        flagged(swamp_lantern(), "s"),
        flagged(termite_mound(), "v"),
    ];
    let sets = [
        (set(NAME, "agave", 3, |r, k| agave(r, AGAVES[k - 1])), "sv"),
        (
            set(NAME, "barrel cactus", 4, |_, k| barrel_cactus(BARRELS[k - 1])),
            "v",
        ),
        (
            set(NAME, "bog bubbles", 3, |r, k| bog_bubbles(r, BUBBLES[k - 1])),
            "swv",
        ),
        (set(NAME, "clay water jars", 3, |_, k| clay_jars(JARS[k - 1])), ""),
        (
            set(NAME, "cypress knees", 4, |_, k| cypress_knees(KNEES[k - 1])),
            "v",
        ),
        (
            set(NAME, "dead bush", 5, |r, k| dead_bush(r, BUSHES[k - 1])),
            "swv",
        ),
        (
            set(NAME, "hanging moss", 4, |r, k| hanging_moss(r, MOSSES[k - 1])),
            "swv",
        ),
        (
            set(NAME, "ice chunks", 4, |r, k| ice_chunks(r, CHUNKS[k - 1])),
            "v",
        ),
        (
            set(NAME, "ice spikes", 5, |r, k| ice_spikes(r, SPIKES[k - 1])),
            "v",
        ),
        (set(NAME, "icicles", 4, |_, k| icicles(ICICLES[k - 1])), "swv"),
        (
            set(NAME, "prickly pear", 3, |_, k| prickly_pear(PADS[k - 1])),
            "v",
        ),
        (
            set(NAME, "rotten stump", 4, |r, k| rotten_stump(r, STUMPS[k - 1][0])),
            "v",
        ),
        (
            set(NAME, "saguaro cactus", 5, |_, k| saguaro(SAGUAROS[k - 1])),
            "v",
        ),
        (
            set(NAME, "sandstone hoodoo", 4, |r, k| hoodoo(r, HOODOOS[k - 1])),
            "v",
        ),
        (set(NAME, "snowdrift", 5, |_, k| snowdrift(DRIFTS[k - 1])), "sv"),
        (set(NAME, "snowy firs", 4, |_, k| snowy_fir(FIRS[k - 1])), "lv"),
        (
            set(NAME, "snowy rocks", 4, |_, k| snowy_rocks(SNOWY_ROCKS[k - 1])),
            "v",
        ),
        (
            set(NAME, "swamp mound", 4, |r, k| swamp_mound(r, MOUNDS[k - 1][0])),
            "sv",
        ),
        (
            set(NAME, "tumbleweed", 3, |r, k| tumbleweed(r, TUMBLEWEEDS[k - 1])),
            "swv",
        ),
    ];
    for (made, flags) in sets {
        all.extend(made.into_iter().map(|m| flagged(m, flags)));
    }
    all
}

/// `m` with the old flags its letters name: s doesn't block sight, w is walked through, l blocks
/// only low down, v varies in size and colour.
fn flagged(mut m: Made, flags: &str) -> Made {
    for f in flags.chars() {
        m = match f {
            's' => m.see_through(),
            'w' => m.walk_through(),
            'l' => m.low_blocking(),
            _ => m.varying([0.9, 1.1], 0.1),
        };
    }
    m
}

/// A tube from `from` setting out `rise` radians above level toward bearing `a` radians, bending
/// up `curl` radians over its `long` length, `r0` thick at its root and thin at its tip.
fn blade(from: [f64; 3], a: f64, long: f64, rise: f64, curl: f64, r0: f64) -> Tube {
    let n = 6;
    let step = long / n as f64;
    let mut p = from;
    let mut points = vec![];
    for k in 0..=n {
        let t = k as f64 / n as f64;
        points.push([p[0], p[1], p[2], r0 * (1. - t) + 0.02]);
        let e = rise + curl * t;
        p = [
            p[0] + a.cos() * e.cos() * step,
            p[1] + e.sin() * step,
            p[2] + a.sin() * e.cos() * step,
        ];
    }
    tube(points)
}

/// Scales tubes' heights so the highest reaches `h`.
fn fit(all: &mut [Tube], h: f64) {
    let top = all
        .iter()
        .flat_map(|t| t.points.iter())
        .map(|p| p[1] + p[3])
        .fold(0., f64::max);
    for t in all.iter_mut() {
        for p in t.points.iter_mut() {
            p[1] *= h / top;
        }
    }
}

/// A `kind` of piece `size` big, its foot `out` from the middle at height `y` on bearing `a`
/// degrees, its top leaning `lean` degrees outward.
fn leaning(
    kind: fn([f64; 3], [f64; 3], Paint) -> Piece,
    size: [f64; 3],
    [out, y]: [f64; 2],
    a: f64,
    lean: f64,
    paint: Paint,
) -> Piece {
    let (s, c) = a.to_radians().sin_cos();
    let l = lean.to_radians();
    let mid = out + size[1] / 2. * l.sin();
    aimed(
        kind(size, [c * mid, y + size[1] / 2. * l.cos(), s * mid], paint),
        a,
        -lean,
    )
}

/// Where `[x, z]` lands `r` out at bearing `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let (s, c) = a.to_radians().sin_cos();
    [c * r, s * r]
}

/// An adobe oven: a mud dome on a plinth, its arched mouth sooted above and glowing with coals,
/// a smoke hole at its crown, split logs stacked by it and a peel leaning on it.
fn adobe_oven() -> Made {
    let face = |x: f64, y: f64| 2.5 * (1. - (x / 2.5).powi(2) - ((y - 1.4) / 2.).powi(2)).max(0.).sqrt();
    let lip: Vec<[f64; 4]> = (0..=12)
        .map(|i| {
            let a = PI * i as f64 / 12.;
            let (x, y) = if i == 0 || i == 12 {
                (a.cos() * 0.9, 0.82)
            } else {
                (a.cos() * 0.9, 1.65 + a.sin() * 0.9)
            };
            [x, y, face(x, y) + 0.02, 0.12]
        })
        .collect();
    made(
        "adobe oven",
        vec![
            post(5.4, 0.8, [0., 0.4, 0.], ADOBE).tapered(0.95),
            sphere([5., 4., 5.], [0., 1.4, 0.], ADOBE),
            cuboid([1.6, 0.85, 1.4], [0., 1.25, 2.1], ADOBE).hole(),
            zrod(1.6, 1.4, [0., 1.67, 2.1], ADOBE).hole(),
            cuboid([1.6, 1.2, 0.1], [0., 1.9, 1.35], SOOT),
            // The coals glowing at the back of its mouth.
            cuboid([1.6, 0.6, 0.1], [0., 1.0, 1.35], Paint::Coals),
            tubes(&[tube(lip)], Paint::Fixed("#a8845a"), Section::POLE),
            sphere(
                [1.1, 0.6, 0.3],
                [0., 2.65, face(0., 2.65) - 0.08],
                Paint::Fixed("#8a7458"),
            ),
            post(0.7, 0.25, [0.2, 3.28, -0.2], SOOT),
            rod(0.35, 1.6, [-2.2, 0.18, 2.6], Paint::Wood, 80., 0.).wearing(Material::Grain, 0.6),
            rod(0.35, 1.6, [-1.8, 0.18, 2.7], Paint::Wood, 75., 0.).wearing(Material::Grain, 0.6),
            rod(0.35, 1.6, [-2.0, 0.48, 2.65], Paint::PaleWood, 78., 0.),
        ],
    )
    .first(&[ADOBE, SOOT])
}

/// An agave: a rosette of thick pointed leaves, the outer ones low and spreading, the inner ones
/// rising round a spike, each tipped with a dark spine, an old leaf dried on the ground.
fn agave(r: &mut Steady, h: f64) -> Vec<Piece> {
    let mut leaves = vec![];
    let mut spines = vec![];
    for (n, long, rise, out) in [
        (10, [1.9, 2.3], [0.3, 0.6], 0.25),
        (6, [2.0, 2.5], [0.85, 1.05], 0.12),
        (3, [2.4, 2.7], [1.25, 1.4], 0.),
    ] {
        let turn = r.next(0., TAU);
        for i in 0..n {
            let a = turn + i as f64 * TAU / n as f64 + r.next(-0.12, 0.12);
            let from = [a.cos() * out, 0.2, a.sin() * out];
            leaves.push(blade(
                from,
                a,
                r.next(long[0], long[1]),
                r.next(rise[0], rise[1]),
                0.15,
                0.26,
            ));
        }
    }
    fit(&mut leaves, h);
    for leaf in &leaves {
        let n = leaf.points.len();
        spines.push(tube(
            leaf.points[n - 2..]
                .iter()
                .map(|p| [p[0], p[1], p[2], 0.04])
                .collect(),
        ));
    }
    let a = r.next(0., TAU);
    vec![
        tubes(&leaves, AGAVE, Section::POLE),
        tubes(&spines, Paint::Fixed("#4a3a28"), Section::POLE),
        tubes(
            &[blade(
                [a.cos() * 0.4, 0.12, a.sin() * 0.4],
                a,
                1.8,
                -0.02,
                0.1,
                0.18,
            )],
            DRY,
            Section::POLE,
        ),
    ]
}

/// Barrel cacti: ribbed round bodies, each crowned with a flower and a yellow heart.
fn barrel_cactus(rows: &[[f64; 5]]) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut ribs = vec![];
    for &[d, h, x, y, z] in rows {
        pieces.push(sphere([d, h, d], [x, y, z], CACTUS));
        for i in 0..12 {
            let a = i as f64 * TAU / 12.;
            ribs.push(tube(
                (0..=7)
                    .map(|k| {
                        let phi = -0.6 + k as f64 * 2.0 / 7.;
                        let (s, c) = phi.sin_cos();
                        [
                            x + a.cos() * c * d / 2.,
                            y + s * h / 2.,
                            z + a.sin() * c * d / 2.,
                            0.05,
                        ]
                    })
                    .collect(),
            ));
        }
        pieces.push(sphere([d * 0.32, d * 0.15, d * 0.32], [x, y + h / 2., z], BLOOM));
        pieces.push(sphere(
            [d * 0.12, d * 0.1, d * 0.12],
            [x, y + h / 2. + 0.05, z],
            Paint::Gold,
        ));
    }
    pieces.push(tubes(&ribs, RIB, Section::POLE));
    pieces
}

/// Bubbles rising through a patch of bog: a scummed slick of bog water lying on the ground and
/// fading into it, bubbles breaking its surface, ripples ringing two of them.
fn bog_bubbles(r: &mut Steady, h: f64) -> Vec<Piece> {
    let mut pieces = vec![sphere([4.8, 0.1, 4.3], [0., 0., 0.], BOG_WATER).mark()];
    for _ in 0..3 {
        let [x, z] = round(r.next(0.6, 1.4), r.next(0., 360.));
        pieces.push(sphere([r.next(0.9, 1.4), 0.1, r.next(0.6, 1.0)], [x, 0., z], SCUM).mark());
    }
    let mut ripples = vec![];
    for k in 0..7 {
        let s = if k == 0 {
            (h - 0.08) / 0.35
        } else {
            r.next(0.18, 0.4)
        };
        let [x, z] = round(if k == 0 { 0.2 } else { r.next(0.4, 1.5) }, r.next(0., 360.));
        pieces.push(sphere([s, s * 0.7, s], [x, 0.08, z], Paint::Fixed("#a8b878")));
        if k < 2 {
            ripples.push(ring([x, 0.03, z], s * 0.85, 0.05, false));
            ripples.push(ring([x, 0.03, z], s * 1.3, 0.05, false));
        }
    }
    pieces.push(tubes(&ripples, SCUM, Section::POLE));
    pieces
}

/// Clay water jars: round-bellied jars with a dark band at the shoulder, a necked mouth and a
/// rolled lip, water showing in each, damp darkening the ground round their feet.
fn clay_jars(rows: &[[f64; 5]]) -> Vec<Piece> {
    let mut pieces = vec![sphere([4., 0.1, 3.6], [0., 0., 0.], DAMP).mark()];
    for (k, &[d, h, x, y, z]) in rows.iter().enumerate() {
        let clay = if k % 2 == 0 {
            Paint::Clay
        } else {
            Paint::Fixed("#a86a44")
        };
        let neck = y + h * 0.42;
        let top = y + h * 0.66;
        pieces.extend([
            sphere([d, h, d], [x, y, z], clay),
            post(d * 1.02, 0.15, [x, y + h * 0.08, z], Paint::RoofRed),
            post(d * 0.42, top - neck, [x, (neck + top) / 2., z], clay).tapered(0.85),
            post(d * 0.48, 0.1, [x, top, z], clay),
        ]);
        if k == 0 {
            pieces.push(post(d * 0.3, 0.1, [x, top + 0.01, z], Paint::Water));
        }
    }
    pieces
}

/// Cypress knees: knobbed woody spurs rising from a bog's mud, roots running between them,
/// still water pooled round their feet. The mud and water stain the ground, and each knee's foot
/// sinks into a little heap of mud fading into it.
fn cypress_knees(rows: &[[f64; 4]]) -> Vec<Piece> {
    let mut pieces = vec![
        sphere([5.2, 0.1, 4.6], [-0.4, 0., 0.], MUD).mark(),
        post(2.4, 0.1, [0.4, 0., -0.6], Paint::Water).mark(),
    ];
    let mut roots = vec![];
    for (k, &[d, h, x, z]) in rows.iter().enumerate() {
        pieces.push(
            post(d, h * 0.86 + SUNK, [x, (h * 0.86 - SUNK) / 2., z], KNEE)
                .tapered(0.42)
                .wearing(Material::Grain, 0.8),
        );
        pieces.push(sphere([d * 1.5, 0.6, d * 1.5], [x, -0.1, z], MUD).blend(0.2));
        pieces.push(sphere([d * 0.4, h * 0.28, d * 0.4], [x, h * 0.86, z], KNEE));
        if let Some(&[_, _, nx, nz]) = rows.get(k + 1) {
            roots.push(tube(vec![
                [x, 0.1, z, 0.13],
                [(x + nx) / 2., 0.3, (z + nz) / 2., 0.11],
                [nx, 0.1, nz, 0.13],
            ]));
        }
    }
    pieces.push(tubes(&roots, KNEE, Section::POLE));
    pieces
}

/// A dead bush: bare grey stems fanning from a stub, forking into twigs.
fn dead_bush(r: &mut Steady, h: f64) -> Vec<Piece> {
    let mut twigs = vec![];
    let n = 6 + r.next(0., 3.) as usize;
    let turn = r.next(0., TAU);
    for i in 0..n {
        let a = turn + i as f64 * TAU / n as f64 + r.next(-0.3, 0.3);
        let stem = blade(
            [a.cos() * 0.08, 0.1, a.sin() * 0.08],
            a,
            r.next(1.9, 3.0),
            r.next(0.9, 1.3),
            -0.35,
            0.06,
        );
        for at in [2, 4] {
            let p = stem.points[at];
            let b = a + r.next(-0.9, 0.9);
            twigs.push(blade(
                [p[0], p[1], p[2]],
                b,
                r.next(0.5, 0.9),
                r.next(0.5, 1.1),
                0.2,
                0.03,
            ));
        }
        twigs.push(stem);
    }
    fit(&mut twigs, h);
    vec![
        tubes(&twigs, TWIGS, Section::POLE),
        post(0.4, 0.3, [0., 0.15, 0.], Paint::Bark).tapered(0.6),
    ]
}

/// A bleached cattle skull on the sand: a long face with dark sockets and nostrils, its horns
/// sweeping out and up, sand drifted against its back and strewn round it.
fn desert_skull() -> Made {
    let horns: Vec<_> = [-1., 1.]
        .into_iter()
        .map(|s: f64| {
            tube(vec![
                [s * 0.45, 0.65, -0.4, 0.15],
                [s * 0.95, 0.75, -0.45, 0.13],
                [s * 1.4, 0.98, -0.4, 0.1],
                [s * 1.66, 1.28, -0.3, 0.06],
                [s * 1.7, 1.41, -0.24, 0.03],
            ])
        })
        .collect();
    made(
        "desert skull",
        vec![
            sphere([1.2, 0.85, 1.1], [0., 0.42, -0.35], Paint::Bone),
            sphere([0.8, 0.6, 1.6], [0., 0.32, 0.45], Paint::Bone),
            sphere([0.34, 0.3, 0.2], [-0.33, 0.55, 0.08], SOOT),
            sphere([0.34, 0.3, 0.2], [0.33, 0.55, 0.08], SOOT),
            sphere([0.16, 0.14, 0.2], [-0.12, 0.42, 1.2], SOOT),
            sphere([0.16, 0.14, 0.2], [0.12, 0.42, 1.2], SOOT),
            tubes(&horns, Paint::Antler, Section::POLE),
            sphere([2.8, 0.1, 1.9], [0.2, 0., -0.6], SAND).mark(),
            sphere([1.8, 0.6, 1.0], [0.3, -0.12, -0.8], SAND).blend(0.15),
        ],
    )
    .first(&[Paint::Bone, SOOT])
}

/// A frozen pond: a sheet of ice with pale frost and dark cracks across it, in a rim of snow
/// heaped in lumps at its edge.
fn frozen_pond_patch() -> Made {
    let mut pieces = vec![
        sphere([9., 0.2, 7.], [0., 0.02, 0.], SNOW),
        post(7., 0.1, [0., 0.12, 0.], ICE),
        sphere([2.2, 0.1, 1.4], [-1.4, 0.13, 0.8], FROST),
        sphere([1.6, 0.1, 1.1], [1.6, 0.13, -1.1], FROST),
    ];
    for a in [20., 75., 140., 200., 250., 310.] {
        let [x, z] = round(3.5, a);
        pieces.push(sphere([1.4, 0.3, 0.9], [x, 0.02, z], SNOW).turned([-a, 0., 0.]));
    }
    let cracks = [
        vec![
            [-2.4, 0.13, -0.6, 0.025],
            [-1.2, 0.17, -0.2, 0.025],
            [0., 0.13, 0.3, 0.025],
            [1.3, 0.17, 0.1, 0.025],
            [2.6, 0.13, 0.7, 0.025],
        ],
        vec![
            [0., 0.13, 0.3, 0.025],
            [0.3, 0.17, 1.4, 0.025],
            [0.1, 0.13, 2.5, 0.025],
        ],
        vec![[-1.2, 0.17, -0.2, 0.025], [-1.6, 0.13, -1.5, 0.025]],
    ];
    pieces.push(tubes(&cracks.map(tube), Paint::Fixed("#6a98b8"), Section::POLE));
    made("frozen pond patch", pieces).first(&[ICE, SNOW])
}

/// A frozen warrior: a figure caught in a column of ice to the chest, head bowed and sword arm
/// raised clear, frost on both, ice splintered round them in shards.
fn frozen_statue() -> Made {
    let mut pieces = vec![
        sphere([4.2, 1.2, 3.8], [0., 0., 0.], SNOW),
        post(3., 4.6, [0., 2.3, 0.], ICE).tapered(0.85),
        sphere([2.7, 2.6, 2.5], [0., 4.7, 0.], ICE),
        sphere([1.4, 1.1, 0.9], [0., 5.75, 0.25], FIGURE),
        sphere([0.85, 0.95, 0.85], [0., 6.45, 0.35], FIGURE),
        sphere([0.9, 0.4, 0.9], [0., 6.8, 0.32], FROST),
        sphere([0.6, 0.35, 0.3], [0., 6.3, 0.75], Paint::Fixed("#5a6a78")),
        tubes(
            &[tube(vec![
                [0.55, 5.9, 0.25, 0.22],
                [0.85, 6.6, 0.35, 0.2],
                [0.95, 7.25, 0.4, 0.18],
            ])],
            FIGURE,
            Section::POLE,
        ),
        sphere([0.42, 0.42, 0.42], [0.95, 7.3, 0.4], FROST),
        cuboid([0.7, 0.12, 0.16], [0.95, 7.5, 0.4], Paint::Worn),
        tubes(
            &[tube(vec![
                [0.95, 7.5, 0.4, 0.09],
                [0.96, 8.1, 0.41, 0.07],
                [0.97, 8.35, 0.42, 0.02],
            ])],
            Paint::Steel,
            Section::POLE,
        ),
    ];
    for (a, long, out, lean, paint) in [
        (20., 5.2, 1.0, 12., ICE),
        (100., 6.0, 1.1, 8., FROST),
        (170., 4.6, 1.2, 16., ICE),
        (235., 6.6, 0.9, 6., ICE),
        (300., 4.0, 1.2, 20., FROST),
        (60., 3.2, 1.5, 24., ICE),
    ] {
        pieces.push(leaning(cone, [0.9, long, 0.9], [out, 0.], a, lean, paint));
    }
    for (x, l) in [(0.75, 0.5), (1.1, 0.35)] {
        pieces.push(cone([0.14, l, 0.14], [x, 6.6 - l / 2., 0.42], FROST).turned([0., 0., 180.]));
    }
    made("frozen statue", pieces).first(&[ICE, FIGURE])
}

/// A giant water lily: a broad pad with an upturned rim split at its notch and veins out from
/// its middle, a small pad beside it, a flower of pale outer petals round pink ones.
fn giant_lily() -> Made {
    let mut lines = vec![tube(
        (0..=24)
            .map(|i| {
                let a = 0.14 + i as f64 * (TAU - 0.28) / 24.;
                [a.cos() * 2.92, 0.2, a.sin() * 2.92, 0.07]
            })
            .collect(),
    )];
    for i in 1..8 {
        let a = i as f64 * TAU / 8.;
        lines.push(tube(vec![
            [a.cos() * 0.4, 0.15, a.sin() * 0.4, 0.035],
            [a.cos() * 2.8, 0.15, a.sin() * 2.8, 0.03],
        ]));
    }
    let mut pieces = vec![
        post(5.9, 0.1, [0., 0.1, 0.], PAD),
        cuboid([2.6, 0.5, 0.22], [1.8, 0.1, 0.], PAD).hole(),
        tubes(&lines, VEIN, Section::POLE),
        post(2.2, 0.1, [2.8, 0.06, -2.2], PAD),
        sphere([0.7, 0.5, 0.7], [0., 0.35, 0.], Paint::Leaves),
    ];
    for i in 0..8 {
        let a = i as f64 * 45.;
        pieces.push(leaning(sphere, [0.16, 1.1, 0.5], [0.2, 0.3], a, 48., PALE_PETAL));
    }
    for i in 0..6 {
        let a = 22.5 + i as f64 * 60.;
        pieces.push(leaning(sphere, [0.16, 1.15, 0.42], [0.1, 0.38], a, 18., PETAL));
    }
    pieces.push(sphere([0.4, 0.3, 0.4], [0., 0.85, 0.], Paint::Gold));
    made("giant lily", pieces).first(&[PAD, PETAL])
}

/// Swings `[x, y]` `deg` degrees about `[px, py]`, as `tipped` swings a piece.
fn swing(p: [f64; 4], deg: f64, [px, py]: [f64; 2]) -> [f64; 4] {
    let (s, c) = deg.to_radians().sin_cos();
    let [x, y] = [p[0] - px, p[1] - py];
    [px + x * c - y * s, py + x * s + y * c, p[2], p[3]]
}

/// A fallen column half sunk in the sand: fluted drums lying askew down its length, its capital
/// raised clear at the top end, sand drifted over its foot and along its sides, a broken piece
/// by it.
fn half_buried_pillar() -> Made {
    let (foot, tip) = ([-5.8, -0.5], -70.);
    let mut pieces = vec![];
    let mut y = foot[1];
    for (k, long) in [2.3, 2.2, 2.4, 2.1, 2.0].into_iter().enumerate() {
        let d = 3. - k as f64 * 0.03;
        let step = [0.04, -0.03, 0.05, -0.02, 0.03][k];
        pieces.push(post(d, long - 0.08, [foot[0] + step, y + long / 2., step], COLUMN).tipped(tip, foot));
        y += long;
    }
    pieces.push(
        post(3.3, 0.5, [foot[0], y + 0.25, 0.], COLUMN)
            .tapered(1.15)
            .tipped(tip, foot),
    );
    pieces.push(cuboid([3.8, 0.6, 3.8], [foot[0], y + 0.8, 0.], COLUMN).tipped(tip, foot));
    let flutes: Vec<_> = (0..12)
        .map(|i| {
            let (s, c) = (i as f64 * TAU / 12.).sin_cos();
            tube(
                [foot[1] + 0.3, y - 0.2]
                    .map(|fy| swing([foot[0] + c * 1.47, fy, s * 1.47, 0.08], tip, foot))
                    .to_vec(),
            )
        })
        .collect();
    pieces.push(tubes(&flutes, FLUTE, Section::POLE));
    pieces.extend([
        sphere([6.5, 2.6, 5.], [-3.6, 0.1, 0.], SAND),
        sphere([5., 1.1, 1.6], [0.2, 0.2, 1.7], SAND),
        sphere([4., 0.9, 1.4], [0.6, 0.15, -1.7], SAND),
        sphere([2.6, 0.7, 2.6], [5.0, 0.1, 0.4], SAND),
        dodecahedron([1.5, 1.0, 1.3], [2.6, 0.4, 2.0], COLUMN).turned([30., 0., 0.]),
        dodecahedron([0.7, 0.5, 0.6], [-1.4, 0.2, -2.1], COLUMN),
    ]);
    made("half-buried pillar", pieces).first(&[COLUMN, SAND])
}

/// Moss hanging from a branch: a crooked bough with a broken twig, beards of grey and green moss
/// trailing from it in uneven lengths.
fn hanging_moss(r: &mut Steady, h: f64) -> Vec<Piece> {
    let bough = tube(vec![
        [-2.3, h - 0.6, -0.1, 0.24],
        [-1.2, h - 0.35, 0.05, 0.22],
        [0., h - 0.3, -0.05, 0.2],
        [1.1, h - 0.4, 0.1, 0.17],
        [2.2, h - 0.25, 0., 0.13],
    ]);
    let twig = tube(vec![
        [0.6, h - 0.35, 0., 0.08],
        [0.9, h - 0.9, 0.3, 0.05],
        [1.0, h - 1.3, 0.35, 0.03],
    ]);
    let mut grey = vec![];
    let mut green = vec![];
    let n = 9 + r.next(0., 3.) as usize;
    for i in 0..n {
        let x = -1.9 + i as f64 * 3.8 / (n - 1) as f64 + r.next(-0.1, 0.1);
        let top = h - 0.5 + 0.05 * x;
        let long = r.next(2.4, 6.0);
        let steps = (long / 0.6) as usize;
        let seed = r.next(0., 9.);
        let strand = tube(
            (0..=steps)
                .map(|k| {
                    let t = k as f64 / steps as f64;
                    let sway = (t * 5. + seed).sin() * 0.14;
                    [
                        x + sway,
                        top - t * long,
                        sway * 0.6,
                        0.14 * (1. - t) + 0.04 + 0.03 * (k % 2) as f64,
                    ]
                })
                .collect(),
        );
        if i % 2 == 0 {
            grey.push(strand);
        } else {
            green.push(strand);
        }
    }
    vec![
        tubes(&[bough, twig], Paint::Bark, Section::POLE),
        tubes(&grey, LICHEN, Section::POLE),
        tubes(&green, BOG, Section::POLE),
        sphere([0.6, 0.35, 0.5], [-1.0, h - 0.55, 0.05], BOG),
        sphere([0.5, 0.3, 0.45], [0.9, h - 0.6, 0.1], LICHEN),
    ]
}

/// A hide yurt: a round wall of stitched hides bound by ropes, a conical hide roof with ropes
/// down it weighted by stones at the eaves, a crown ring at its peak with the smoke flap folded
/// back, a painted wooden door under a rolled felt.
fn hide_yurt() -> Made {
    let mut ropes = vec![
        ring([0., 1.2, 0.], 6.55, 0.07, false),
        ring([0., 3.9, 0.], 6.55, 0.07, false),
    ];
    let mut pieces = vec![
        post(13., 5., [0., 2.5, 0.], HIDE),
        cone([13.6, 5., 13.6], [0., 7.5, 0.], DARK_HIDE),
        post(1.4, 0.8, [0., 9.6, 0.], Paint::DarkWood),
        cuboid([1.6, 0.12, 1.3], [-1.6, 9.0, 0.], HIDE).turned([0., 0., 36.]),
        cuboid([0.25, 4., 0.3], [-0.95, 2., 6.55], Paint::RedWood),
        cuboid([0.25, 4., 0.3], [0.95, 2., 6.55], Paint::RedWood),
        cuboid([2.2, 0.3, 0.3], [0., 4.1, 6.55], Paint::RedWood),
        cuboid([1.65, 3.8, 0.15], [0., 1.9, 6.5], Paint::Red),
        cuboid([0.9, 0.9, 0.17], [0., 2.4, 6.52], Paint::Gold),
        rod(0.45, 2.0, [0., 4.5, 6.6], Paint::Fur, 0., 0.),
    ];
    for (a, w) in [(40., 2.4), (130., 2.0), (215., 2.6), (300., 1.8)] {
        let [x, z] = round(6.52, a);
        pieces.push(sphere([w, 1.8, 0.3], [x, 2.7, z], Paint::Fixed("#8a7458")).turned([-(a + 90.), 0., 0.]));
    }
    for i in 0..8 {
        let a = 22.5 + i as f64 * 45.;
        let [x0, z0] = round(0.75, a);
        let [x1, z1] = round(6.85, a);
        let mut line = vec![[x0, 9.78, z0, 0.06], [x1, 5.05, z1, 0.06]];
        if i % 2 == 1 {
            line.push([x1 * 1.01, 4.1, z1 * 1.01, 0.05]);
            pieces.push(dodecahedron(
                [0.55, 0.5, 0.55],
                [x1 * 1.01, 3.85, z1 * 1.01],
                Paint::Rock,
            ));
        }
        ropes.push(tube(line));
    }
    pieces.push(tubes(&ropes, Paint::Rope, Section::POLE));
    made("hide yurt", pieces).first(&[HIDE, Paint::DarkWood])
}

/// Ice chunks: blocks of broken ice frosted pale on top, snow drifted between them.
fn ice_chunks(r: &mut Steady, rows: &[[f64; 9]]) -> Vec<Piece> {
    let mut pieces = vec![];
    for &[sx, sy, sz, x, y, z, yaw, tilt, roll] in rows {
        let turn = [yaw, tilt, roll];
        pieces.push(cuboid([sx, sy, sz], [x, y, z], ICE).turned(turn));
        pieces.push(cuboid([sx * 0.86, 0.14, sz * 0.86], [x, y + sy / 2. - 0.02, z], FROST).turned(turn));
    }
    for _ in 0..3 {
        let [x, z] = round(r.next(0.3, 1.6), r.next(0., 360.));
        pieces.push(sphere(
            [r.next(1.2, 2.0), 0.4, r.next(0.8, 1.4)],
            [x, 0., z],
            SNOW,
        ));
    }
    pieces
}

/// A hole cut in the ice for fishing: dark water in a ragged ring of broken ice, the snow shovelled
/// back, a rod propped in a forked stick with its line down the hole, a bucket with a catch.
fn ice_fishing_hole() -> Made {
    let mut pieces = vec![
        sphere([5.4, 0.22, 4.8], [0., 0., 0.], FROST),
        post(1.6, 0.1, [0., 0.1, 0.], DEEP),
        sphere([1.6, 0.45, 0.7], [-1.6, 0.02, -1.0], SNOW).turned([30., 0., 0.]),
        sphere([1.2, 0.35, 0.6], [0.4, 0.02, -1.7], SNOW),
        tubes(
            &[
                tube(vec![
                    [2.4, 0.15, 0.6, 0.06],
                    [1.3, 1.6, 0.32, 0.05],
                    [0.25, 2.93, 0.05, 0.02],
                ]),
                tube(vec![[1.55, 0., 0.42, 0.05], [1.55, 1.15, 0.38, 0.045]]),
                tube(vec![[1.55, 1.15, 0.38, 0.04], [1.43, 1.45, 0.32, 0.03]]),
                tube(vec![[1.55, 1.15, 0.38, 0.04], [1.67, 1.45, 0.44, 0.03]]),
            ],
            Paint::Wood,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![[0.25, 2.93, 0.05, 0.015], [0.1, 0.08, -0.05, 0.015]])],
            Paint::Silk,
            Section::POLE,
        ),
        post(0.7, 0.6, [-1.6, 0.35, 1.0], Paint::Weathered).wearing(Material::Boards, 0.25),
        tubes(
            &[ring([-1.6, 0.5, 1.0], 0.36, 0.05, false)],
            Paint::Iron,
            Section::POLE,
        ),
        cone([0.3, 0.3, 0.1], [-1.55, 0.78, 1.0], Paint::Fish),
        sphere([0.9, 0.18, 0.28], [-0.8, 0.12, 1.5], Paint::Fish).turned([30., 0., 0.]),
    ];
    for i in 0..7 {
        let a = i as f64 * 51.;
        let [x, z] = round(0.95, a);
        pieces.push(cuboid([0.5, 0.22, 0.35], [x, 0.14, z], ICE).turned([-a, 0., (i % 3) as f64 * 8. - 8.]));
    }
    made("ice fishing hole", pieces).first(&[DEEP, SNOW, Paint::Wood])
}

/// Ice spikes: a tall spire of ice with a pale ridge up it, lesser spikes jutting round its foot,
/// rubble and snow heaped about them.
fn ice_spikes(r: &mut Steady, rows: &[[f64; 9]]) -> Vec<Piece> {
    let [d, long, ..] = rows[0];
    let mut pieces = vec![
        cone([d, long, d], [0., long / 2., 0.], ICE),
        cone(
            [d * 0.45, long * 0.8, d * 0.45],
            [d * 0.16, long * 0.4, d * 0.12],
            FROST,
        ),
        sphere([d * 2.2, 0.9, d * 2.], [0., 0., 0.], SNOW),
    ];
    for &[d, long, x, y, z, yaw, tilt, roll, pale] in &rows[1..] {
        let paint = if pale > 0.5 { FROST } else { ICE };
        pieces.push(
            post(d, long, [x, y, z], paint)
                .tapered(0.1)
                .turned([yaw, tilt, roll]),
        );
    }
    for _ in 0..4 {
        let [x, z] = round(r.next(1.2, 2.2), r.next(0., 360.));
        let s = r.next(0.4, 0.8);
        pieces.push(cuboid([s, s * 0.6, s * 0.8], [x, s * 0.2, z], ICE).turned([
            r.next(0., 90.),
            r.next(-15., 15.),
            r.next(-15., 15.),
        ]));
    }
    pieces
}

/// Icicles hanging from a snowy eave: a lip of snow over a band of clear ice, icicles of uneven
/// length rippled near the top, drops at the longest ones' tips.
fn icicles(rows: &[[f64; 4]]) -> Vec<Piece> {
    let mut pieces = vec![
        sphere([5.4, 0.36, 1.2], [0., 9.12, 0.], SNOW),
        cuboid([5., 0.2, 0.7], [0., 8.96, 0.], ICE),
    ];
    let mut longest: Vec<_> = rows.iter().collect();
    longest.sort_by(|a, b| b[1].total_cmp(&a[1]));
    for &[d, long, x, z] in rows {
        pieces.push(cone([d, long, d], [x, 9. - long / 2., z], ICE).turned([0., 0., 180.]));
        pieces.push(sphere(
            [d * 1.15, d * 0.6, d * 1.15],
            [x, 9. - long * 0.25, z],
            FROST,
        ));
    }
    for &&[_, long, x, z] in longest.iter().take(3) {
        pieces.push(sphere(
            [0.1, 0.14, 0.1],
            [x, 9. - long - 0.05, z],
            Paint::ClearWater,
        ));
    }
    pieces
}

/// An oasis palm sapling: a slim trunk curving up, ringed with old leaf scars, a crown of
/// arching fronds that rise and droop, two young spears unfolding at its heart.
fn oasis_palm_sapling() -> Made {
    let spine = [
        [0., 0., 0., 0.3],
        [0.05, 2., 0., 0.27],
        [0.18, 4., 0., 0.24],
        [0.38, 6., 0., 0.21],
        [0.55, 7.6, 0., 0.19],
    ];
    let mut scars = vec![];
    for k in 1..12 {
        let y = k as f64 * 0.62;
        let x = 0.55 * (y / 7.6).powi(2);
        scars.push(ring([x, y, 0.], 0.27 - 0.08 * y / 7.6, 0.05, false));
    }
    let crown = [0.55, 7.65];
    let mut pieces = vec![
        tubes(&[tube(spine.to_vec())], PALM, Section::POLE),
        tubes(&scars, SCAR, Section::POLE),
        sphere([0.6, 0.7, 0.6], [crown[0], crown[1], 0.], Paint::Fixed("#6a7a3a")),
        sphere([1.8, 0.4, 1.4], [0., 0., 0.], SAND),
    ];
    let mut ribs = vec![];
    for i in 0..7 {
        let a = i as f64 * 360. / 7. + 10.;
        let (s, c) = a.to_radians().sin_cos();
        let at = |r: f64, y: f64| [crown[0] + c * r, y, s * r];
        let [x0, y0, z0] = at(0.95, 8.0);
        let [x1, y1, z1] = at(2.55, 7.55);
        pieces.push(sphere([1.9, 0.1, 0.9], [x0, y0, z0], Paint::Leaves).turned([-a, 0., 20.]));
        pieces.push(sphere([1.9, 0.1, 0.8], [x1, y1, z1], Paint::Leaves).turned([-a, 0., -35.]));
        ribs.push(tube(
            [(0.1, 7.75), (0.9, 8.2), (1.7, 8.15), (2.6, 7.6), (3.3, 6.95)]
                .map(|(r, y)| {
                    let [x, y, z] = at(r, y);
                    [x, y, z, 0.05]
                })
                .to_vec(),
        ));
    }
    pieces.push(tubes(&ribs, Paint::Fixed("#4a6a2a"), Section::POLE));
    for (lean, a) in [(8., 0.), (14., 140.)] {
        let p = leaning(cone, [0.2, 0.9, 0.2], [0., 7.6], a, lean, Paint::PaleLeaves);
        pieces.push(Piece {
            at: [p.at[0] + crown[0], p.at[1], p.at[2]],
            ..p
        });
    }
    made("oasis palm sapling", pieces).first(&[PALM, Paint::Leaves])
}

/// A prickly pear: flat oval pads growing out of one another from a woody foot, red fruit on
/// the upright ones, a fallen pad rooting by it.
fn prickly_pear(rows: &[[f64; 8]]) -> Vec<Piece> {
    let mut pieces = vec![
        post(0.45, 0.5, [0., 0.25, 0.], Paint::Bark).tapered(0.7),
        sphere([1.0, 0.25, 0.8], [1.0, 0.1, 0.9], CACTUS).turned([30., 0., 0.]),
    ];
    let mut fruit = 0;
    for &[w, h, x, y, z, yaw, tilt, roll] in rows {
        pieces.push(sphere([w, h, 0.28], [x, y, z], CACTUS).turned([yaw, tilt, roll]));
        if fruit < 4 && tilt.abs() < 10. && roll.abs() < 10. {
            pieces.push(sphere(
                [0.26, 0.34, 0.26],
                [x, y + h / 2. + 0.06, z],
                Paint::Berry,
            ));
            fruit += 1;
        }
    }
    pieces
}

/// A reed hut on stilts: braced posts carrying a plank floor, walls of bound reeds with bundles
/// at the corners and a dark doorway under a rolled mat, a ladder up to it, a thatched cone of a
/// roof tied off at its peak.
fn reed_hut() -> Made {
    let mut pieces = vec![];
    for [x, z] in [[-3.4, -3.4], [3.4, -3.4], [-3.4, 3.4], [3.4, 3.4]] {
        pieces.push(post(0.5, 4., [x, 2., z], Paint::DarkWood).wearing(Material::Grain, 1.));
        pieces.push(post(0.7, 4.2, [x * 1.03, 5.4, z * 1.03], Paint::Fixed("#6a5e3a")));
    }
    let mut bands = vec![];
    for y in [4.3, 6.6] {
        bands.push(tube(
            [[-3.6, -3.6], [3.6, -3.6], [3.6, 3.6], [-3.6, 3.6], [-3.6, -3.6]]
                .map(|[x, z]| [x, y, z, 0.08])
                .to_vec(),
        ));
    }
    bands.push(ring([0., 11.55, 0.], 0.92, 0.1, false));
    let braces = [
        [-3.4, -3.4, 3.4, -3.4],
        [-3.4, 3.4, -3.4, -3.4],
        [3.4, -3.4, 3.4, 3.4],
    ]
    .iter()
    .flat_map(|&[x0, z0, x1, z1]| {
        [
            tube(vec![[x0, 0.4, z0, 0.1], [x1, 2.9, z1, 0.1]]),
            tube(vec![[x1, 0.4, z1, 0.1], [x0, 2.9, z0, 0.1]]),
        ]
    })
    .collect::<Vec<_>>();
    let mut ladder = vec![
        tube(vec![[-0.55, 0., 5.3, 0.08], [-0.55, 3.3, 4.05, 0.08]]),
        tube(vec![[0.55, 0., 5.3, 0.08], [0.55, 3.3, 4.05, 0.08]]),
    ];
    for k in 1..5 {
        let t = k as f64 / 5.;
        ladder.push(tube(vec![
            [-0.55, 3.3 * t, 5.3 - 1.25 * t, 0.06],
            [0.55, 3.3 * t, 5.3 - 1.25 * t, 0.06],
        ]));
    }
    pieces.extend([
        cuboid([8., 0.3, 8.], [0., 3.15, 0.], Paint::Weathered).wearing(Material::Planks, 1.2),
        cuboid([7., 4.2, 7.], [0., 5.4, 0.], REEDS).wearing(Material::Thatch, 0.5),
        cuboid([1.6, 2.8, 0.6], [0., 4.71, 3.5], REEDS).hole(),
        cuboid([1.6, 2.8, 0.1], [0., 4.71, 3.15], Paint::Char),
        rod(0.4, 1.9, [0., 6.3, 3.62], Paint::OldStraw, 0., 0.),
        cone([11., 5., 11.], [0., 9.9, 0.], Paint::Straw).wearing(Material::Thatch, 0.8),
        sphere([1.0, 0.7, 1.0], [0., 11.85, 0.], Paint::OldStraw),
        tubes(&bands, Paint::Fixed("#5a4e2e"), Section::POLE),
        tubes(&braces, Paint::DarkWood, Section::POLE),
        tubes(&ladder, Paint::Weathered, Section::POLE),
    ]);
    made("reed hut", pieces).first(&[REEDS, Paint::DarkWood])
}

/// A rotten stump: a split, crumbling trunk with a jagged top round a hollow, moss on its rim and
/// its foot, shelf fungus up one side, roots gripping the ground.
fn rotten_stump(r: &mut Steady, [d, h]: [f64; 2]) -> Vec<Piece> {
    let body = h * 0.82;
    let mut pieces = vec![
        post(d, body, [0., body / 2., 0.], ROT)
            .tapered(0.85)
            .wearing(Material::Grain, 1.),
        post(d * 0.6, 0.1, [0., body + 0.01, 0.], Paint::Char),
        sphere([d * 0.5, 0.3, d * 0.45], [0., body, d * 0.3], BOG),
        sphere([d * 0.7, 0.45, d * 0.5], [d * 0.35, 0.1, -d * 0.3], BOG),
        sphere(
            [d * 0.3, 0.5, 0.25],
            [-d * 0.42, body * 0.55, d * 0.1],
            Paint::Fixed("#6a5a44"),
        )
        .turned([80., 0., 0.]),
    ];
    for k in 0..5 {
        let a = k as f64 * 72. + r.next(-15., 15.);
        let tall = if k == 0 {
            h - body + 0.05
        } else {
            r.next(0.25, 0.75) * (h - body)
        };
        let [x, z] = round(d * 0.36, a);
        pieces
            .push(cone([d * 0.3, tall, d * 0.22], [x, body - 0.05 + tall / 2., z], ROT).turned([-a, 0., 0.]));
    }
    for (k, y) in [0.35, 0.5, 0.62].into_iter().enumerate() {
        let [x, z] = round(d / 2. * (1. - 0.1 * y), 200. + k as f64 * 14.);
        pieces.push(
            sphere([0.75 - k as f64 * 0.12, 0.15, 0.5], [x, body * y, z], FUNGUS).turned([-200., 0., 0.]),
        );
    }
    let roots: Vec<_> = (0..5)
        .map(|k| {
            let a = (k as f64 * 72. + 36. + r.next(-12., 12.)).to_radians();
            let out = |q: f64, y: f64, t: f64| [a.cos() * q, y, a.sin() * q, t];
            tube(vec![
                out(d * 0.4, 0.6, 0.26),
                out(d * 0.55 + 0.4, 0.25, 0.2),
                out(d * 0.55 + 1.0, -0.05, 0.1),
            ])
        })
        .collect();
    pieces.push(tubes(&roots, ROT, Section::POLE));
    pieces
}

/// A saguaro: a ribbed column with a rounded top crowned in white flowers, its arms elbowing
/// out and turning up.
fn saguaro(rows: &[[f64; 5]]) -> Vec<Piece> {
    let [d, h, ..] = rows[0];
    let body = h - d / 2.;
    let r = d / 2.;
    let mut pieces = vec![
        post(d, body, [0., body / 2., 0.], CACTUS),
        sphere([d, d, d], [0., body, 0.], CACTUS),
    ];
    let ribs: Vec<_> = (0..10)
        .map(|i| {
            let (s, c) = (i as f64 * TAU / 10.).sin_cos();
            let mut points = vec![[c * r, 0.05, s * r, 0.07]];
            for k in 0..=3 {
                let phi = k as f64 * 0.4;
                points.push([c * r * phi.cos(), body + r * phi.sin(), s * r * phi.cos(), 0.07]);
            }
            tube(points)
        })
        .collect();
    pieces.push(tubes(&ribs, RIB, Section::POLE));
    let mut arms = vec![];
    for pair in rows[1..].chunks(2) {
        let (ye, [_, long, xv, yc, _]) = (pair[0][3], pair[1]);
        let top = yc + long / 2. - 0.3;
        arms.push(tube(vec![
            [0., ye, 0., 0.32],
            [xv * 0.6, ye - 0.05, 0., 0.32],
            [xv * 0.93, ye + 0.2, 0., 0.31],
            [xv, ye + 0.65, 0., 0.3],
            [xv, top, 0., 0.29],
        ]));
        pieces.push(sphere([0.58, 0.6, 0.58], [xv, top, 0.], CACTUS));
    }
    pieces.push(tubes(&arms, CACTUS, Section::POLE));
    for a in [30., 150., 270.] {
        let [x, z] = round(r * 0.5, a);
        pieces.push(sphere([0.3, 0.2, 0.3], [x, body + r * 0.85, z], Paint::Cloth));
    }
    pieces
}

/// A sandstone hoodoo: a spire of banded sandstone narrowing to a neck under a hard dark cap
/// rock, ledges where harder bands stand out, fallen blocks at its foot.
fn hoodoo(r: &mut Steady, rows: &[[f64; 5]]) -> Vec<Piece> {
    let d = rows[0][0];
    let [sx, sy, sz, cy, yaw] = rows[4];
    let top = cy - sy / 2. + 0.3;
    let mut pieces = vec![];
    for (a, b, w, taper, paint) in [
        (0., 0.14, 1.35, 0.78, SANDSTONE),
        (0.14, 0.36, 1.05, 0.92, PALE_SAND),
        (0.36, 0.52, 0.95, 0.94, SANDSTONE),
        (0.52, 0.7, 0.88, 0.9, PALE_SAND),
        (0.7, 0.86, 0.8, 0.8, SANDSTONE),
        (0.86, 1., 0.62, 0.85, PALE_SAND),
    ] {
        let [x, z] = round(r.next(0., 0.08) * d, r.next(0., 360.));
        pieces.push(
            post(
                d * w * r.next(0.94, 1.06),
                (b - a) * top,
                [x, (a + b) / 2. * top, z],
                paint,
            )
            .tapered(taper)
            .turned([r.next(0., 45.), 0., r.next(-2., 2.)])
            .wearing(Material::Rock, 6.),
        );
    }
    pieces.extend([
        post(d * 1.04, 0.4, [0., 0.36 * top, 0.], BAND),
        post(d * 0.9, 0.35, [0., 0.7 * top, 0.], BAND),
        dodecahedron([sx, sy, sz], [0., cy, 0.], BAND).turned([yaw, 0., 0.]),
    ]);
    for _ in 0..3 {
        let [x, z] = round(d * 0.75 + r.next(0., 0.5), r.next(0., 360.));
        let s = r.next(0.5, 1.0);
        pieces.push(
            dodecahedron([s, s * 0.7, s * 0.9], [x, s * 0.25, z], SANDSTONE).turned([
                r.next(0., 90.),
                0.,
                0.,
            ]),
        );
    }
    pieces
}

/// A sled: a slatted bed on posts over two runners that curl up at the front, iron-shod
/// underneath, rails along its sides, a fur folded on it and a tow rope trailing.
fn sled() -> Made {
    let runner = |z: f64| {
        tube(
            [
                [-2.8, 0.1],
                [1.8, 0.1],
                [2.6, 0.2],
                [3.0, 0.55],
                [2.9, 0.95],
                [2.6, 1.0],
            ]
            .map(|[x, y]| [x, y, z, 0.1])
            .to_vec(),
        )
    };
    let shoe = |z: f64| {
        tube(
            [[-2.8, 0.03], [1.8, 0.03], [2.6, 0.13], [2.95, 0.45]]
                .map(|[x, y]| [x, y, z, 0.05])
                .to_vec(),
        )
    };
    let mut pieces = vec![
        cuboid([5., 0.2, 2.6], [0., 1.0, 0.], Paint::Wood).wearing(Material::Planks, 0.5),
        tubes(&[runner(-1.2), runner(1.2)], Paint::Wood, Section::POLE),
        tubes(&[shoe(-1.2), shoe(1.2)], Paint::Iron, Section::POLE),
        tubes(
            &[-1.25, 1.25].map(|z| tube(vec![[-2.5, 1.18, z, 0.06], [2.3, 1.18, z, 0.06]])),
            Paint::DarkWood,
            Section::POLE,
        ),
        tubes(
            &[
                tube(vec![
                    [2.7, 0.95, -1.2, 0.04],
                    [3.5, 0.4, 0., 0.04],
                    [4.2, 0.05, 0.3, 0.04],
                ]),
                tube(vec![[2.7, 0.95, 1.2, 0.04], [3.5, 0.4, 0., 0.04]]),
            ],
            Paint::Rope,
            Section::POLE,
        ),
        sphere([1.7, 0.2, 1.6], [-1.3, 1.1, 0.], Paint::Fur),
    ];
    for x in [-2.0, 0., 2.0] {
        for z in [-1.2, 1.2] {
            pieces.push(cuboid([0.16, 0.85, 0.16], [x, 0.5, z], Paint::DarkWood));
        }
    }
    made("sled", pieces).first(&[Paint::Wood, Paint::Iron])
}

/// A snowdrift: a long mound of snow with a lump on its lee side, its shaded skirt bluer, small
/// wind-cut ripples along its flank.
fn snowdrift(rows: &[[f64; 7]]) -> Vec<Piece> {
    let [sx, sy, sz, .., yaw] = rows[0];
    let [lx, ly, lz, x, _, z, _] = rows[1];
    let (s, c) = yaw.to_radians().sin_cos();
    vec![
        sphere([sx * 1.06, sy * 0.45, sz * 1.04], [s * 0.2, 0., c * 0.2], SHADE).turned([yaw, 0., 0.]),
        sphere([sx, sy, sz], [0., 0., 0.], SNOW).turned([yaw, 0., 0.]),
        sphere([lx, ly, lz], [x, 0., z], SNOW),
        sphere(
            [sx * 0.3, sy * 0.35, sz * 0.12],
            [c * sx * 0.2, sy * 0.25, -s * sx * 0.2],
            SNOW,
        )
        .turned([yaw, 0., 0.]),
        sphere(
            [sx * 0.25, sy * 0.3, sz * 0.1],
            [-c * sx * 0.15, sy * 0.25, s * sx * 0.15 + 0.4],
            SNOW,
        )
        .turned([yaw, 0., 0.]),
    ]
}

/// A snowman: three rolled balls on trampled snow, coal eyes, smile and buttons, a carrot
/// nose, stick arms with twig fingers, a red scarf with its end hanging, a banded hat.
fn snowman() -> Made {
    let head = |x: f64, y: f64| {
        0.8 * (1. - (x / 0.8).powi(2) - ((y - 5.2) / 0.75).powi(2))
            .max(0.)
            .sqrt()
            + 0.02
    };
    let body = |y: f64| 1.15 * (1. - ((y - 3.6) / 1.1).powi(2)).max(0.).sqrt() + 0.02;
    let mut pieces = vec![
        sphere([3.8, 0.4, 3.8], [0., 0., 0.], SHADE),
        sphere([3.2, 3., 3.2], [0., 1.4, 0.], SNOW),
        sphere([2.3, 2.2, 2.3], [0., 3.6, 0.], SNOW),
        sphere([1.6, 1.5, 1.6], [0., 5.2, 0.], SNOW),
        tubes(
            &[tube(vec![[0., 5.2, 0.7, 0.1], [0.02, 5.16, 1.5, 0.02]])],
            Paint::Gourd,
            Section::POLE,
        ),
        post(1.4, 0.1, [0., 5.85, 0.], COAL),
        post(0.9, 0.8, [0., 6.25, 0.], COAL),
        post(0.93, 0.16, [0., 6.0, 0.], Paint::Red),
    ];
    for x in [-0.3, 0.3] {
        pieces.push(sphere([0.16, 0.16, 0.12], [x, 5.5, head(x, 5.5)], COAL));
    }
    for k in 0..5 {
        let x = -0.3 + k as f64 * 0.15;
        let y = 4.92 + 0.12 * (x / 0.3).powi(2);
        pieces.push(sphere([0.1, 0.1, 0.1], [x, y, head(x, y)], COAL));
    }
    for y in [3.2, 3.6, 4.0] {
        pieces.push(sphere([0.2, 0.2, 0.12], [0., y, body(y)], COAL));
    }
    let arms: Vec<_> = [-1., 1.]
        .into_iter()
        .flat_map(|s: f64| {
            [
                tube(vec![
                    [s * 1.0, 3.9, 0., 0.07],
                    [s * 1.7, 4.3, 0.05, 0.06],
                    [s * 2.3, 4.75, 0.1, 0.04],
                ]),
                tube(vec![[s * 2.0, 4.55, 0.08, 0.035], [s * 2.25, 4.5, 0.3, 0.02]]),
                tube(vec![[s * 2.2, 4.65, 0.1, 0.03], [s * 2.35, 5.0, 0.05, 0.02]]),
            ]
        })
        .collect();
    pieces.push(tubes(&arms, Paint::Bark, Section::POLE));
    pieces.push(tubes(
        &[
            ring([0., 4.5, 0.], 0.82, 0.17, false),
            tube(vec![
                [0.45, 4.45, 0.72, 0.15],
                [0.55, 4.0, 0.95, 0.13],
                [0.6, 3.6, 1.05, 0.12],
            ]),
        ],
        Paint::Fabric,
        Section::POLE,
    ));
    made("snowman", pieces).first(&[SNOW, Paint::Gourd, COAL])
}

/// A snowy fir: a trunk under tiers of dark needles, snow lying thick on each tier's top with
/// the green showing under its edge, snow drifted at its foot.
fn snowy_fir(rows: &[[f64; 4]]) -> Vec<Piece> {
    let trunk = rows[0][1];
    let d0 = rows[1][0];
    let h = rows[5][2] + rows[5][1] / 2.;
    let mut pieces = vec![
        post(0.7, trunk, [0., trunk / 2., 0.], Paint::Bark).wearing(Material::Grain, 1.),
        sphere([d0 * 0.8, 0.5, d0 * 0.8], [0., 0., 0.], SNOW),
    ];
    let low = trunk * 0.8;
    let last = 0.34 * d0;
    for i in 0..4 {
        let f = i as f64 / 3.;
        let w = d0 * (1. - 0.55 * f);
        let tall = w * 0.75;
        let base = low + (h - last - low) * f;
        pieces.push(cone([w, tall, w], [0., base + tall / 2., 0.], NEEDLES));
        pieces.push(cone(
            [w * 0.66, tall * 0.64, w * 0.66],
            [0., base + tall * 0.68 + 0.06, 0.],
            SNOW,
        ));
    }
    pieces
}

/// Snowy rocks: a faceted boulder capped with snow, a smaller stone beside it, snow banked at
/// its foot.
fn snowy_rocks(rows: &[[f64; 5]]) -> Vec<Piece> {
    let [sx, sy, sz, y, yaw] = rows[0];
    let [cx, cy, cz, top, cyaw] = rows[1];
    vec![
        dodecahedron([sx, sy, sz], [0., y, 0.], Paint::Rock)
            .turned([yaw, 0., 0.])
            .wearing(Material::Rock, 2.),
        sphere([cx, cy, cz], [0., top, 0.], SNOW).turned([cyaw, 0., 0.]),
        dodecahedron(
            [sx * 0.42, sy * 0.38, sz * 0.42],
            [sx * 0.6, sy * 0.14, sz * 0.25],
            Paint::Rock,
        )
        .turned([yaw + 40., 0., 0.]),
        sphere([sx * 0.4, 0.18, sz * 0.38], [sx * 0.6, sy * 0.3, sz * 0.25], SNOW),
        sphere([sx * 0.9, 0.5, sz * 0.5], [-sx * 0.2, 0., -sz * 0.4], SNOW),
    ]
}

/// A sun-bleached wagon wheel lying in the sand: a cracked rim with a gap in it and a scrap of
/// its iron tyre, spokes from a bored hub, two of them gone and one snapped, sand drifted over
/// one side.
fn wagon_wheel() -> Made {
    let rim = tube(
        (0..=22)
            .map(|i| {
                let a = 0.45 + i as f64 * (TAU - 0.7) / 22.;
                [a.cos() * 1.9, 0.17 + 0.05 * a.cos(), a.sin() * 1.9, 0.13]
            })
            .collect(),
    );
    let tyre = tube(
        (0..=6)
            .map(|i| {
                let a = 2.0 + i as f64 * 0.25;
                [a.cos() * 2.0, 0.15 + 0.05 * a.cos(), a.sin() * 2.0, 0.05]
            })
            .collect(),
    );
    let mut spokes = vec![];
    for i in 0..8 {
        let a = i as f64 * TAU / 8.;
        let long = match i {
            0 | 5 => continue,
            3 => 1.0,
            _ => 1.85,
        };
        spokes.push(tube(vec![
            [a.cos() * 0.35, 0.17, a.sin() * 0.35, 0.08],
            [
                a.cos() * long,
                0.17 + 0.05 * a.cos() * long / 1.9,
                a.sin() * long,
                0.07,
            ],
        ]));
    }
    made(
        "sun-bleached wagon wheel",
        vec![
            tubes(&[rim], BLEACHED, Section::POLE),
            tubes(&spokes, BLEACHED, Section::POLE),
            tubes(&[tyre], Paint::Rusty, Section::POLE),
            post(0.8, 0.3, [0., 0.16, 0.], BLEACHED).wearing(Material::Grain, 0.4),
            post(0.3, 0.1, [0., 0.28, 0.], Paint::Char),
            sphere([1.8, 0.35, 1.1], [1.3, 0., -1.4], SAND).turned([45., 0., 0.]),
            sphere([1.0, 0.25, 0.7], [-1.6, 0., 1.0], SAND),
        ],
    )
    .first(&[BLEACHED])
}

/// A cart sunk in a bog: its tilted bed of planks going under, one wheel up and the other sunk
/// to its hub, the shafts dipping into the mud, a puddle and reeds about it.
fn sunken_cart() -> Made {
    let mut pieces = vec![
        sphere([8., 1.2, 5.4], [-0.6, 0., 0.], MUD),
        post(2.2, 0.1, [2.8, 0.33, -0.4], Paint::Water),
        cuboid([6., 0.4, 3.], [0., 1., 0.], Paint::Weathered)
            .turned([0., 8., -14.])
            .wearing(Material::Planks, 1.2),
        cuboid([6., 1., 0.2], [0., 1.4, -1.5], Paint::Weathered)
            .turned([0., 0., -14.])
            .wearing(Material::Boards, 0.5),
        cuboid([0.2, 0.9, 3.], [-2.9, 2.1, 0.], Paint::Weathered).turned([0., 0., -14.]),
        cuboid([1.6, 0.15, 0.5], [-3.6, 0.6, 2.1], Paint::Weathered).turned([25., 0., 6.]),
        tubes(
            &[-0.9, 0.9].map(|z| {
                tube(vec![
                    [-2.6, 1.7, z, 0.09],
                    [-3.8, 1.0, z * 1.1, 0.08],
                    [-4.5, 0.4, z * 1.2, 0.07],
                ])
            }),
            Paint::DarkWood,
            Section::POLE,
        ),
    ];
    pieces.extend(spoked_wheel(3., 0.25, [1.7, 1.2, 1.7], false, 6));
    pieces.extend(spoked_wheel(3., 0.25, [1.5, 0.25, -1.7], false, 6));
    let reeds: Vec<_> = [[3.4, -2.2], [-3.4, -2.0], [3.6, 2.2]]
        .iter()
        .flat_map(|&[x, z]| {
            (0..4).map(move |k| {
                tube(vec![
                    [x + k as f64 * 0.1, 0.1, z, 0.05],
                    [x + k as f64 * 0.25 - 0.3, 1.6 - k as f64 * 0.2, z + 0.1, 0.02],
                ])
            })
        })
        .collect();
    pieces.push(tubes(&reeds, BOG, Section::POLE));
    made("sunken cart", pieces).first(&[Paint::Weathered, MUD])
}

/// A swamp lantern: a crooked post with an arm out, a glass globe of marsh light hung from it in
/// iron straps under a cap, moss trailing from the arm.
fn swamp_lantern() -> Made {
    let strap = |turned: bool| {
        tube(
            (0..=12)
                .map(|i| {
                    let (s, c) = (i as f64 * TAU / 12.).sin_cos();
                    let (dx, dz) = if turned { (0., s * 0.33) } else { (s * 0.33, 0.) };
                    [1.5 + dx, 5. + c * 0.43, dz, 0.035]
                })
                .collect(),
        )
    };
    made(
        "swamp lantern",
        vec![
            tubes(
                &[
                    tube(vec![
                        [0., 0., 0., 0.2],
                        [0.05, 1.5, 0.05, 0.17],
                        [-0.15, 3., 0., 0.16],
                        [-0.25, 4.5, -0.05, 0.15],
                        [-0.3, 5.9, 0., 0.14],
                    ]),
                    tube(vec![
                        [-0.3, 5.75, 0., 0.09],
                        [0.5, 6.0, 0., 0.08],
                        [1.2, 5.95, 0., 0.07],
                        [1.6, 5.8, 0., 0.06],
                    ]),
                ],
                Paint::Fixed("#3e3224"),
                Section::POLE,
            ),
            tubes(
                &[tube(vec![[1.45, 5.82, 0., 0.03], [1.55, 5.48, 0.05, 0.03]])],
                Paint::Iron,
                Section::POLE,
            ),
            sphere([0.6, 0.8, 0.6], [1.5, 5., 0.], MARSH_GLOW),
            tubes(&[strap(false), strap(true)], Paint::Iron, Section::POLE),
            cone([0.45, 0.25, 0.45], [1.5, 5.48, 0.], Paint::Iron),
            cone([0.2, 0.2, 0.2], [1.5, 4.5, 0.], Paint::Iron).turned([0., 0., 180.]),
            tubes(
                &[
                    tube(vec![
                        [0.3, 5.9, 0., 0.07],
                        [0.32, 5.3, 0.05, 0.05],
                        [0.28, 4.7, 0., 0.03],
                    ]),
                    tube(vec![
                        [0.9, 5.93, 0., 0.06],
                        [0.95, 5.4, -0.05, 0.04],
                        [0.9, 5.0, 0., 0.03],
                    ]),
                ],
                LICHEN,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Fixed("#3e3224"), MARSH_GLOW])
    .with(
        "light",
        json!({"color": "#b8e070", "motion": "pulse", "radius": 30, "strength": 0.9, "at": [1.5, 5, 0]}),
    )
}

/// A swamp mound: a low hump of wet mud capped with bog moss, moss creeping down its sides, paler
/// dried mud soaking the ground round it, a puddle at its foot and a tuft of sedge. The hump's middle is sunk
/// so its sides meet the ground shallow, and its foot fades into the ground, with no rim.
fn swamp_mound(r: &mut Steady, [sx, sy, sz]: [f64; 3]) -> Vec<Piece> {
    let a = r.next(0., 360.);
    let [px, pz] = round(sx * 0.62, a);
    // The hump: an oval sunk a little, so it stands about as high as its size says and its steep
    // foot fades into the ground. How high its top is over (x, z).
    let (middle, half) = (-sy * 0.17, sy * 0.7);
    let top = |x: f64, z: f64| {
        let r = (x / (sx / 2.)).powi(2) + (z / (sz / 2.)).powi(2);
        middle + half * (1. - r).max(0.).sqrt()
    };
    let foot = [-px * 0.6, -pz * 0.6];
    let tuft_y = top(foot[0], foot[1]) - 0.05;
    let tuft: Vec<_> = (0..5)
        .map(|k| {
            let b = (k as f64 * 72.).to_radians();
            tube(vec![
                [foot[0], tuft_y, foot[1], 0.04],
                [
                    foot[0] + b.cos() * 0.3,
                    tuft_y + 0.5,
                    foot[1] + b.sin() * 0.3,
                    0.015,
                ],
            ])
        })
        .collect();
    let side = [sx * 0.2, sz * 0.25];
    vec![
        post(sx * 1.6, 0.1, [0., 0., 0.], DRY_MUD).mark(),
        sphere([sx, half * 2., sz], [0., middle, 0.], MUD).blend(0.35),
        sphere([sx * 0.6, 0.3, sz * 0.55], [0., top(0., 0.) - 0.08, 0.], BOG),
        sphere(
            [sx * 0.35, 0.3, sz * 0.25],
            [side[0], top(side[0], side[1]) - 0.06, side[1]],
            BOG,
        ),
        post(sx * 0.36, 0.1, [px, 0., pz], Paint::Water).mark(),
        tubes(&tuft, Paint::Moss, Section::POLE),
    ]
}

/// A termite mound: a tall fluted spire of baked earth with lesser spires fused to it, a lumpy
/// skirt at its foot, dark vents in its sides.
fn termite_mound() -> Made {
    let mut pieces = vec![
        post(3.6, 7.3, [0., 3.65, 0.], EARTH).tapered(0.3),
        sphere([1.2, 1.4, 1.2], [0., 7.3, 0.], EARTH),
        sphere([4.8, 1.2, 4.4], [0., 0.1, 0.], EARTH),
        sphere([2., 1., 1.6], [1.6, 0.3, -1.3], EARTH),
    ];
    for (d, h, x, z) in [
        (2.2, 4.8, 1.2, 0.6),
        (1.5, 3.0, -1.2, 0.8),
        (1.2, 2.2, -0.6, -1.3),
    ] {
        pieces.push(post(d, h, [x, h / 2., z], EARTH).tapered(0.3));
        pieces.push(sphere([d * 0.36, d * 0.45, d * 0.36], [x, h, z], EARTH));
    }
    let flutes: Vec<_> = (0..7)
        .map(|i| {
            let (s, c) = (i as f64 * TAU / 7. + 0.3).sin_cos();
            tube(
                (0..=4)
                    .map(|k| {
                        let y = 0.5 + k as f64 * 1.6;
                        let r = 1.8 * (1. - 0.7 * y / 7.3) * 0.95;
                        [c * r, y, s * r, 0.22 - 0.025 * k as f64]
                    })
                    .collect(),
            )
        })
        .collect();
    pieces.push(tubes(&flutes, Paint::Fixed("#9a5e36"), Section::POLE));
    for (y, a) in [(1.2, 200.), (2.6, 60.), (4.2, 300.)] {
        let [x, z] = round(1.8 * (1. - 0.7 * y / 7.3), a);
        pieces.push(sphere([0.35, 0.3, 0.35], [x, y, z], SOOT));
    }
    made("termite mound", pieces).first(&[EARTH])
}

/// A tumbleweed: a loose ball of dry twigs looped every way, denser and darker at its heart.
fn tumbleweed(r: &mut Steady, h: f64) -> Vec<Piece> {
    let mut outer = vec![];
    let mut inner = vec![];
    for k in 0..16 {
        let (yaw, pitch) = (r.next(0., TAU), r.next(-1.4, 1.4));
        let n = [pitch.cos() * yaw.cos(), pitch.sin(), pitch.cos() * yaw.sin()];
        let u = {
            let u = [n[1], -n[0], 0.];
            let l = (u[0] * u[0] + u[1] * u[1]).sqrt().max(1e-6);
            [u[0] / l, u[1] / l, 0.]
        };
        let v = [
            n[1] * u[2] - n[2] * u[1],
            n[2] * u[0] - n[0] * u[2],
            n[0] * u[1] - n[1] * u[0],
        ];
        let small = k >= 11;
        let size = if small { 0.5 } else { r.next(0.85, 1.0) };
        let (start, sweep) = (r.next(0., TAU), r.next(3.5, TAU));
        let seed = r.next(0., 9.);
        let points = (0..=12)
            .map(|i| {
                let t = start + sweep * i as f64 / 12.;
                let q = size * (1. + 0.08 * (t * 3. + seed).sin()) * h / 2.;
                let (s, c) = t.sin_cos();
                [
                    (u[0] * c + v[0] * s) * q,
                    h / 2. + (u[1] * c + v[1] * s) * q,
                    (u[2] * c + v[2] * s) * q,
                    if small { 0.05 } else { 0.035 },
                ]
            })
            .collect();
        if small {
            inner.push(tube(points));
        } else {
            outer.push(tube(points));
        }
    }
    vec![
        tubes(&outer, DRY, Section::POLE),
        tubes(&inner, TWIGS, Section::POLE),
    ]
}
const BARRELS: [&[[f64; 5]]; 4] = [
    &[
        [1.17, 1.28, -0.11, 0.53, -1.11],
        [1.05, 1.15, 0.07, 0.47, -1.15],
        [1.0, 1.1, 0.79, 0.45, -0.53],
    ],
    &[
        [1.78, 1.96, -0.45, 0.8, 0.37],
        [1.68, 1.85, 0.77, 0.76, 0.79],
        [1.7, 1.86, -0.48, 0.76, -0.57],
    ],
    &[[1.25, 1.38, -0.26, 0.56, -1.01]],
    &[[1.44, 1.58, 0.09, 0.65, -0.42]],
];
const JARS: [&[[f64; 5]]; 3] = [
    &[
        [2.04, 2.45, -0.57, 1.23, 0.09],
        [2.09, 2.5, 0.46, 1.25, -0.15],
        [1.75, 2.1, -0.81, 1.05, 0.49],
    ],
    &[
        [1.69, 2.03, 0.01, 1.01, 0.46],
        [2.2, 2.64, 0.75, 1.32, 0.46],
        [1.71, 2.05, 0.23, 1.03, 0.47],
        [2.07, 2.49, 0.63, 1.24, 0.3],
    ],
    &[
        [1.29, 1.55, 0.48, 0.77, -0.28],
        [1.53, 1.83, -0.31, 0.92, -0.56],
        [2.1, 2.51, -0.45, 1.26, -0.31],
    ],
];
const KNEES: [&[[f64; 4]]; 4] = [
    &[
        [1.01, 1.47, -0.99, 0.7],
        [1.07, 1.93, -0.82, 0.19],
        [1.17, 1.14, 1.14, 0.2],
        [0.71, 1.86, -1.42, -0.42],
        [0.94, 1.56, -1.09, -1.31],
        [1.11, 1.57, -1.36, 0.8],
        [1.04, 2.31, -1.76, -0.14],
    ],
    &[
        [1.17, 1.56, 0.18, 1.32],
        [0.65, 1.14, 0.22, 0.41],
        [0.9, 2.83, -0.9, -0.69],
        [0.69, 2.85, 0.37, 0.29],
    ],
    &[
        [0.7, 1.62, -0.38, -0.2],
        [1.01, 1.11, 0.34, -0.99],
        [0.89, 2.58, -1.57, -0.17],
        [1.13, 2.23, 0.5, -0.79],
        [0.73, 2.61, 0.69, 0.18],
        [0.95, 2.21, -1.66, -0.59],
    ],
    &[
        [1.09, 1.29, -0.35, 0.45],
        [0.84, 1.55, 1.18, 1.0],
        [0.8, 2.88, -0.49, 0.04],
        [0.93, 1.67, -0.7, 0.07],
        [0.69, 1.32, 0.16, 1.52],
    ],
];
const CHUNKS: [&[[f64; 9]]; 4] = [
    &[
        [1.82, 1.71, 1.82, 1.76, 0.55, -0.71, 54.62, 1.57, 0.89],
        [1.82, 1.21, 1.82, -0.52, 0.55, 1.74, 22.28, -18.95, -0.67],
        [1.64, 0.82, 1.64, -0.6, 0.49, -1.69, 89.83, 12.2, 0.54],
        [0.85, 0.7, 0.85, 1.35, 0.25, -0.25, 8.66, -6.23, -14.0],
        [1.0, 0.61, 1.0, 0.23, 0.3, 1.83, 9.29, -17.46, -5.08],
        [1.08, 0.55, 1.08, -0.64, 0.32, -1.06, 49.83, -19.25, 9.41],
    ],
    &[
        [0.87, 0.53, 0.87, -0.9, 0.26, -1.42, 14.38, -3.27, 7.86],
        [1.78, 0.96, 1.78, -0.24, 0.54, -1.56, 43.75, -13.02, 8.28],
        [1.31, 0.74, 1.31, -0.76, 0.39, -1.77, 63.31, 12.16, -15.26],
        [1.32, 0.77, 1.32, 0.79, 0.4, 0.97, 78.06, 11.22, -3.4],
    ],
    &[
        [1.5, 1.24, 1.5, 0.33, 0.45, 1.24, 80.84, -2.62, -12.05],
        [1.43, 0.73, 1.43, 0.35, 0.43, -0.66, 72.35, 15.33, -15.72],
        [1.67, 1.02, 1.67, -1.46, 0.5, 1.02, 20.23, -13.68, -1.91],
        [1.41, 1.2, 1.41, 1.25, 0.42, 0.95, 49.93, 14.39, 0.69],
        [0.82, 0.68, 0.82, 0.73, 0.25, -1.09, 31.63, -18.07, 10.85],
    ],
    &[
        [1.32, 0.68, 1.32, 0.46, 0.4, -0.88, 8.52, -18.38, 17.48],
        [1.38, 1.16, 1.38, -1.92, 0.41, -0.03, 54.6, 7.95, 10.01],
        [1.62, 1.43, 1.62, 0.54, 0.48, -1.43, 32.07, -9.33, -0.37],
        [1.48, 1.42, 1.48, 0.66, 0.45, 1.73, 53.62, 16.47, 2.78],
        [1.52, 1.47, 1.52, 0.42, 0.46, 0.78, 80.55, -13.82, 16.84],
    ],
];
const SPIKES: [&[[f64; 9]]; 5] = [
    &[
        [2.21, 10.86, 0.0, 5.43, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.96, 2.76, -0.4, 1.4, 1.33, 46.42, 0.0, 20.16, 0.0],
        [0.75, 2.73, -1.55, 1.4, 1.23, 225.24, 0.0, 22.76, 1.0],
        [1.19, 5.56, 1.47, 1.4, 0.94, 91.31, 0.0, 4.14, 0.0],
        [0.81, 4.04, -0.62, 1.4, 1.21, 145.46, 0.0, 14.07, 1.0],
    ],
    &[
        [3.02, 11.05, 0.0, 5.53, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.89, 2.33, -1.12, 1.4, -0.15, 238.01, 0.0, 5.07, 0.0],
        [1.05, 3.07, -1.31, 1.4, -0.63, 277.19, 0.0, 12.4, 1.0],
        [1.12, 4.58, -0.55, 1.4, -0.88, 263.35, 0.0, 11.04, 0.0],
        [0.71, 4.03, 1.51, 1.4, -0.97, 124.59, 0.0, 15.88, 1.0],
        [0.71, 4.4, 1.01, 1.4, 1.25, 149.61, 0.0, 20.12, 0.0],
    ],
    &[
        [3.24, 7.2, 0.0, 3.6, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.71, 4.47, -1.04, 1.4, 1.39, 150.37, 0.0, 16.41, 0.0],
        [0.68, 4.46, -0.94, 1.4, 0.45, 141.87, 0.0, 8.08, 1.0],
        [1.15, 3.4, 1.19, 1.4, 0.08, 342.69, 0.0, 22.57, 0.0],
        [0.93, 4.37, 0.28, 1.4, 0.3, 132.86, 0.0, 12.63, 1.0],
        [0.97, 2.1, 0.61, 1.4, -0.46, 44.04, 0.0, 10.64, 0.0],
    ],
    &[
        [2.14, 6.99, 0.0, 3.5, 0.0, 0.0, 0.0, 0.0, 0.0],
        [1.27, 2.33, 1.74, 1.4, -0.1, 232.5, 0.0, 23.46, 0.0],
        [0.82, 4.36, 0.45, 1.4, 0.72, 324.08, 0.0, 6.54, 1.0],
        [1.07, 2.69, -0.97, 1.4, 1.43, 250.25, 0.0, 4.91, 0.0],
        [0.72, 4.62, -1.08, 1.4, -0.64, 127.38, 0.0, 13.81, 1.0],
    ],
    &[
        [2.56, 7.22, 0.0, 3.61, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.78, 4.21, 0.39, 1.4, -1.13, 19.19, 0.0, 10.25, 0.0],
        [1.08, 4.06, 1.27, 1.4, -0.13, 100.17, 0.0, 17.5, 1.0],
    ],
];
const PADS: [&[[f64; 8]]; 3] = [
    &[
        [1.01, 1.73, 0.71, 1.7, 0.15, 13.44, 15.0, -8.46],
        [1.03, 1.65, -0.01, 0.75, -0.65, 144.96, -9.65, 14.89],
        [1.27, 1.97, -0.36, 1.34, -0.31, 37.47, -17.14, -28.33],
        [1.59, 1.49, -0.58, 1.48, 0.57, 112.76, 0.11, 1.78],
        [1.18, 1.79, -0.49, 1.97, 0.24, 10.18, -7.98, 28.39],
        [1.61, 1.82, 0.38, 1.66, 0.7, 86.42, 9.31, 26.18],
        [1.7, 1.74, 0.44, 1.85, -0.52, 163.6, -3.74, 1.08],
    ],
    &[
        [1.27, 1.49, 0.02, 1.19, -0.73, 46.97, 4.57, -26.38],
        [1.35, 1.99, -0.09, 1.68, 0.51, 53.5, 5.11, 17.8],
        [1.07, 1.47, 0.0, 2.02, 0.16, 111.49, -4.94, 24.09],
        [1.56, 1.75, -0.16, 1.13, -0.07, 91.1, 8.42, 3.99],
        [1.15, 1.82, 0.49, 0.98, 0.62, 126.08, -15.74, 27.28],
        [1.41, 1.62, 0.86, 0.96, 0.15, 132.22, 9.65, 29.84],
        [1.18, 1.71, -0.15, 1.02, 0.36, 51.83, 3.82, -16.77],
    ],
    &[
        [1.15, 1.79, -0.21, 1.42, -0.81, 28.6, 4.02, 7.16],
        [1.33, 1.91, -0.35, 2.18, 0.26, 173.47, -0.31, -0.99],
        [1.01, 1.33, 0.71, 1.12, -0.39, 151.84, -11.52, 18.41],
        [1.54, 1.41, 0.56, 1.25, -0.7, 124.9, 12.38, 4.82],
        [1.6, 1.47, -0.48, 0.91, 0.63, 57.15, 18.33, -8.17],
        [1.37, 1.91, 0.54, 1.76, -0.2, 149.68, -10.17, -8.54],
    ],
];
const DRIFTS: [&[[f64; 7]]; 5] = [
    &[
        [7.7, 0.96, 5.29, 0.0, 0.0, 0.0, 102.05],
        [2.16, 0.97, 2.19, -0.72, 0.0, 0.16, 0.0],
    ],
    &[
        [5.19, 1.85, 4.78, 0.0, 0.0, 0.0, 177.27],
        [2.43, 1.2, 2.99, -1.19, 0.0, -0.93, 0.0],
    ],
    &[
        [4.45, 1.92, 4.96, 0.0, 0.0, 0.0, 124.5],
        [2.08, 0.99, 2.7, 0.27, 0.0, -1.19, 0.0],
    ],
    &[
        [4.3, 1.64, 3.13, 0.0, 0.0, 0.0, 160.25],
        [2.13, 0.64, 2.44, 0.83, 0.0, 1.23, 0.0],
    ],
    &[
        [6.77, 0.96, 5.57, 0.0, 0.0, 0.0, 161.07],
        [2.24, 0.86, 2.8, -1.01, 0.0, -1.06, 0.0],
    ],
];
const SNOWY_ROCKS: [&[[f64; 5]]; 4] = [
    &[[2.52, 2.02, 2.27, 0.76, 44.37], [2.17, 0.71, 2.02, 1.57, 141.83]],
    &[[3.58, 2.86, 3.22, 1.07, 73.3], [3.08, 1.0, 2.86, 2.22, 163.04]],
    &[[2.54, 2.04, 2.29, 0.76, 75.15], [2.19, 0.71, 2.04, 1.58, 14.26]],
    &[[2.52, 2.01, 2.27, 0.76, 87.78], [2.17, 0.7, 2.01, 1.56, 62.42]],
];
const MOUNDS: [&[[f64; 3]]; 4] = [
    &[[6.19, 1.61, 4.97]],
    &[[4.05, 1.11, 4.52]],
    &[[4.96, 1.14, 5.05]],
    &[[4.9, 0.81, 5.82]],
];
const SAGUAROS: [&[[f64; 5]]; 5] = [
    &[
        [1.35, 11.49, 0.0, 5.74, 0.0],
        [0.6, 1.8, -0.9, 6.32, 90.0],
        [0.6, 2.53, -1.8, 7.58, 0.0],
    ],
    &[
        [1.24, 12.64, 0.0, 6.32, 0.0],
        [0.6, 2.0, 1.0, 5.69, 90.0],
        [0.6, 3.79, 2.0, 7.58, 0.0],
    ],
    &[
        [1.7, 11.12, 0.0, 5.56, 0.0],
        [0.6, 2.0, 1.0, 5.0, 90.0],
        [0.6, 3.34, 2.0, 6.67, 0.0],
        [0.6, 1.8, -0.9, 6.12, 90.0],
        [0.6, 2.45, -1.8, 7.34, 0.0],
    ],
    &[
        [1.35, 13.18, 0.0, 6.59, 0.0],
        [0.6, 2.0, 1.0, 5.93, 90.0],
        [0.6, 3.95, 2.0, 7.91, 0.0],
    ],
    &[
        [1.55, 10.84, 0.0, 5.42, 0.0],
        [0.6, 2.0, 1.0, 4.88, 90.0],
        [0.6, 3.25, 2.0, 6.5, 0.0],
        [0.6, 1.8, -0.9, 5.96, 90.0],
        [0.6, 2.38, -1.8, 7.16, 0.0],
    ],
];
const HOODOOS: [&[[f64; 5]]; 4] = [
    &[
        [2.84, 15.21, 2.84, 7.6, 0.0],
        [2.46, 0.5, 2.46, 4.05, 0.0],
        [2.98, 0.5, 2.98, 8.62, 0.0],
        [2.86, 0.5, 2.86, 12.42, 0.0],
        [4.34, 2.11, 4.55, 15.61, 28.77],
    ],
    &[
        [3.1, 9.13, 3.1, 4.57, 0.0],
        [2.85, 0.5, 2.85, 2.53, 0.0],
        [2.41, 0.5, 2.41, 5.27, 0.0],
        [2.7, 0.5, 2.7, 7.56, 0.0],
        [3.77, 1.54, 4.37, 9.53, 49.97],
    ],
    &[
        [2.63, 11.71, 2.63, 5.86, 0.0],
        [2.81, 0.5, 2.81, 3.18, 0.0],
        [2.95, 0.5, 2.95, 6.69, 0.0],
        [2.7, 0.5, 2.7, 9.62, 0.0],
        [3.88, 1.62, 4.83, 12.11, 129.71],
    ],
    &[
        [3.22, 14.55, 3.22, 7.27, 0.0],
        [2.9, 0.5, 2.9, 3.89, 0.0],
        [2.23, 0.5, 2.23, 8.25, 0.0],
        [2.45, 0.5, 2.45, 11.89, 0.0],
        [3.54, 1.45, 3.83, 14.95, 47.68],
    ],
];
const FIRS: [&[[f64; 4]]; 4] = [
    &[
        [0.7, 3.02, 1.51, 2.0],
        [5.63, 4.22, 3.92, 0.0],
        [5.03, 2.01, 4.83, 1.0],
        [4.02, 4.02, 6.03, 0.0],
        [3.22, 2.01, 7.04, 1.0],
        [2.41, 3.02, 8.35, 1.0],
    ],
    &[
        [0.7, 3.28, 1.64, 2.0],
        [6.12, 4.59, 4.26, 0.0],
        [5.46, 2.19, 5.24, 1.0],
        [4.37, 4.37, 6.55, 0.0],
        [3.5, 2.19, 7.65, 1.0],
        [2.62, 3.28, 9.07, 1.0],
    ],
    &[
        [0.7, 4.35, 2.17, 2.0],
        [8.12, 6.09, 5.65, 0.0],
        [7.25, 2.9, 6.96, 1.0],
        [5.8, 5.8, 8.7, 0.0],
        [4.64, 2.9, 10.15, 1.0],
        [3.48, 4.35, 12.03, 1.0],
    ],
    &[
        [0.7, 3.82, 1.91, 2.0],
        [7.13, 5.35, 4.97, 0.0],
        [6.37, 2.55, 6.12, 1.0],
        [5.1, 5.1, 7.64, 0.0],
        [4.08, 2.55, 8.92, 1.0],
        [3.06, 3.82, 10.57, 1.0],
    ],
];
const STUMPS: [&[[f64; 2]]; 4] = [&[[2.8, 2.44]], &[[3.1, 3.31]], &[[2.82, 2.23]], &[[2.69, 1.83]]];
const ICICLES: [&[[f64; 4]]; 4] = [
    &[
        [0.46, 2.81, -2.2, -0.19],
        [0.38, 2.95, -1.7, 0.05],
        [0.37, 2.92, -1.2, -0.14],
        [0.46, 1.85, -0.7, 0.04],
        [0.36, 1.4, -0.2, 0.0],
        [0.48, 3.81, 0.3, -0.15],
        [0.35, 2.54, 0.8, -0.05],
        [0.45, 2.79, 1.3, -0.1],
        [0.45, 2.04, 1.8, -0.16],
    ],
    &[
        [0.47, 2.61, -2.2, -0.03],
        [0.43, 1.32, -1.7, 0.0],
        [0.43, 2.04, -1.2, -0.04],
        [0.43, 1.32, -0.7, -0.1],
        [0.35, 3.37, -0.2, -0.16],
        [0.33, 2.6, 0.3, -0.03],
        [0.34, 1.62, 0.8, -0.06],
        [0.4, 3.51, 1.3, 0.06],
    ],
    &[
        [0.3, 1.75, -2.2, 0.01],
        [0.38, 3.64, -1.7, -0.0],
        [0.28, 2.81, -1.2, 0.05],
        [0.26, 2.49, -0.7, -0.14],
        [0.35, 1.64, -0.2, 0.1],
        [0.35, 1.47, 0.3, -0.1],
        [0.39, 2.77, 0.8, 0.12],
        [0.47, 1.13, 1.3, -0.16],
        [0.43, 1.57, 1.8, 0.07],
    ],
    &[
        [0.41, 2.03, -2.2, 0.16],
        [0.43, 3.63, -1.7, -0.14],
        [0.48, 3.21, -1.2, 0.07],
        [0.27, 1.47, -0.7, -0.08],
        [0.41, 2.69, -0.2, 0.18],
        [0.32, 2.79, 0.3, 0.14],
        [0.4, 3.97, 0.8, 0.07],
    ],
];
const AGAVES: [f64; 3] = [2.82, 2.94, 2.93];
const BUSHES: [f64; 5] = [2.77, 2.68, 2.94, 2.71, 2.7];
const TUMBLEWEEDS: [f64; 3] = [2.26, 2.07, 2.09];
const MOSSES: [f64; 4] = [10.94, 11.57, 11.49, 10.74];
const BUBBLES: [f64; 3] = [0.25, 0.26, 0.24];
