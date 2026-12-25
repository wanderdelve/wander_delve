//! What dresses an iron foundry, a forge hall deep under a mountain, a war-machine works or a
//! slave mine: a smelter furnace, a crucible hung pouring from its gantry, standing crucibles,
//! ingot moulds, a channel of molten metal, slag heaps, a chain hoist, great gears sunk in the
//! floor, a grate walkway, a quench trough, an ore crusher, a trip hammer, steam pipes, a coke
//! pile and a bellows engine.
//!
//! Every object with molten metal in it puts molten, crust and its body first, in that order, so
//! a placement can turn the metal another colour, and its flowing surfaces name crust by its place.

use crate::arcane::chain;
use crate::kit::*;
use crate::mines::crate_of;
use crate::volcanic::{embers, plume};
use serde_json::{Value, json};
use std::f64::consts::TAU;

const NAME: &str = "foundry";

/// Where crust sits in the palette of an object that puts molten and crust first.
const CRUST_AT: u32 = 1;

const SMOKE: Paint = Paint::Fixed("#6e6862");
const STEAM: Paint = Paint::Fixed("#e6e2d8");
const FIRE: &str = "#ff8a2a";
const HEAT: &str = "#ffa040";

pub fn build() -> Vec<Made> {
    let mut all = vec![
        hot(smelter_furnace(), Paint::Brick, 32., 1.4, [0., 3., 6.], "flicker")
            .tagged(&["furnace", "smelter", "foundry", "forge", "built-in", "light"]),
        hot(
            crucible_on_chains(),
            Paint::Rusty,
            30.,
            1.3,
            [2.5, 4., 0.],
            "flicker",
        )
        .tagged(&["crucible", "gantry", "chains", "foundry", "pour", "light"]),
    ];
    for m in set(NAME, "crucible", 2, crucible) {
        let full = m.name.ends_with('1');
        all.push(if full {
            hot(m, Paint::Rusty, 18., 0.9, [0., 6., 0.], "steady")
                .tagged(&["crucible", "foundry", "molten", "light"])
        } else {
            m.first(&[Paint::Rusty, Paint::Brick, Paint::Crust])
                .tagged(&["crucible", "foundry", "cold"])
        });
    }
    for m in set(NAME, "ingot moulds", 2, ingot_moulds) {
        let fresh = m.name.ends_with('1');
        all.push(if fresh {
            hot(m, Paint::Rusty, 16., 0.8, [0., 1.5, 0.], "steady")
                .low_blocking()
                .tagged(&["moulds", "ingots", "foundry", "molten", "light"])
        } else {
            m.first(&[Paint::Rusty, Paint::Worn, Paint::Steel])
                .low_blocking()
                .tagged(&["moulds", "ingots", "foundry", "cold"])
        });
    }
    all.push(
        hot(molten_channel(), Paint::Rusty, 22., 1., [4., 1., 0.], "steady")
            .repeating([CHANNEL_FT, 0., 0.])
            .low_blocking()
            .tagged(&["molten", "foundry", "channel", "built-in", "light"]),
    );
    for m in set(NAME, "slag heap", 2, slag_heap) {
        all.push(
            hot(m, Paint::Basalt, 10., 0.5, [0., 1., 0.], "steady")
                .walk_through()
                .see_through()
                .tagged(&["slag", "heap", "foundry", "light"]),
        );
    }
    all.push(chain_hoist().tagged(&["hoist", "chain", "crate", "foundry", "mine"]));
    for m in set(NAME, "great gear", 2, great_gear) {
        all.push(
            m.first(&[Paint::Worn, Paint::Stone, Paint::Steel])
                .tagged(&["gear", "machine", "foundry", "built-in"]),
        );
    }
    all.push(
        grate_walkway()
            .repeating([WALK_FT, 0., 0.])
            .see_through()
            .tagged(&["walkway", "grate", "foundry", "floor"]),
    );
    all.push(quench_trough().tagged(&["trough", "quench", "foundry", "forge", "steam"]));
    all.push(ore_crusher().tagged(&["crusher", "stamp mill", "machine", "foundry", "mine"]));
    all.push(trip_hammer().tagged(&["hammer", "machine", "foundry", "forge"]));
    for m in set(NAME, "steam pipes", 2, steam_pipes) {
        all.push(
            m.first(&[Paint::Rusty, Paint::Worn, Paint::Steel])
                .repeating([PIPE_FT, 0., 0.])
                .low_blocking()
                .tagged(&["pipe", "steam", "foundry", "machine"]),
        );
    }
    all.push(
        coke_pile()
            .low_blocking()
            .tagged(&["coke", "coal", "fuel", "foundry", "forge"]),
    );
    all.push(bellows_engine().tagged(&["bellows", "machine", "foundry", "forge", "built-in"]));
    all
}

/// An object with molten metal in it: molten, crust and its body first, and the metal's light.
fn hot(m: Made, body: Paint, radius: f64, strength: f64, at: [f64; 3], motion: &str) -> Made {
    m.first(&[Paint::Molten, Paint::Crust, body])
        .with("light", light(radius, strength, at, motion))
}

fn light(radius: f64, strength: f64, at: [f64; 3], motion: &str) -> Value {
    json!({"color": HEAT, "motion": motion, "radius": radius.min(150.), "strength": strength, "at": at})
}

/// A still pool of molten metal `radius` across, a thin crust skimming its rim, at `at`.
fn molten_patch(radius: f64, at: [f64; 3]) -> Piece {
    Piece::new("flowingSurface", [radius * 2., 0.1, radius * 2.], at, Paint::Molten)
        .with("surface", json!("lava"))
        .with("patch", json!({"radius": radius, "out": 0.1, "swirl": 0.1}))
        .with(
            "over",
            json!({"surface": "crust", "color": CRUST_AT, "cover": 0.06, "edges": 0.5, "slow": 0.3, "sharp": 0.7}),
        )
}

/// Molten metal running along each of `strips` ([x, y, z, width] from the piece's middle `at`),
/// `speed` feet a second; `size` its box.
fn molten_run(size: [f64; 3], at: [f64; 3], strips: Vec<Vec<[f64; 4]>>, speed: f64) -> Piece {
    Piece::new("flowingSurface", size, at, Paint::Molten)
        .with("surface", json!("lava"))
        .with("strips", json!(strips))
        .with("speed", json!(speed))
        .with(
            "over",
            json!({"surface": "crust", "color": CRUST_AT, "edges": 0.3, "slow": 0.4, "fast": 0.0, "sharp": 0.7}),
        )
}

/// A stream of molten metal falling through `points` ([x, y, z, radius]), quickening as it drops.
fn pour(points: Vec<[f64; 4]>) -> Piece {
    let (packed, size, at) = wanderdelve_edit::tube_set(&[tube(points)], None, None);
    Piece::new("flowingSurface", size, at, Paint::Molten)
        .with("surface", json!("lava"))
        .with("speed", json!(4.))
        .with("quicken", json!(2.))
        .with("tubes", json!(packed))
}

/// Flames licking up `h` from a bed `w` across at `[x, y, z]`, in `n` tongues.
fn tongues([x, y, z]: [f64; 3], w: f64, h: f64, n: usize) -> Piece {
    let all: Vec<_> = (0..n)
        .map(|i| {
            let f = if n == 1 {
                0.
            } else {
                i as f64 / (n - 1) as f64 - 0.5
            };
            let k = i as f64 * 7.;
            tube(vec![
                [x + f * w, y, z, 0.35],
                [
                    x + f * w * 0.8 + wob(k) * 0.15,
                    y + h * 0.45,
                    z + wob(k + 2.) * 0.1,
                    0.28,
                ],
                [x + f * w * 0.5, y + h, z, 0.05],
            ])
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&all, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(FIRE))
        .with("surface", json!("flame"))
        .with("dissolve", json!({"end": 0.5, "edges": 0.7}))
        .with("sway", json!({"reach": 0.25, "speed": 2.}))
        .with("speed", json!(4.))
        .with("tubes", json!(packed))
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A smelter furnace: a squat round brick stack on a stepped stone base, banded in iron, its
/// arched mouth to +z glowing with fire and a pool of metal, a tap spout to +x dribbling into a
/// puddle, a stub chimney smoking.
fn smelter_furnace() -> Made {
    let pieces = vec![
        cuboid([11., 1., 11.], [0., 0.5, 0.], Paint::Stone).wearing(Material::Blocks, 3.),
        post(9.6, 9., [0., 5.5, 0.], Paint::Brick)
            .tapered(0.85)
            .wearing(Material::Bricks, 3.),
        post(9.6, 0.7, [0., 2.6, 0.], Paint::Worn),
        post(8.9, 0.7, [0., 7., 0.], Paint::Worn),
        post(8.6, 0.6, [0., 10.3, 0.], Paint::LightStone),
        post(8., 1.6, [0., 11.4, 0.], Paint::Brick)
            .tapered(0.6)
            .wearing(Material::Bricks, 3.),
        post(3., 2., [0., 13.1, 0.], Paint::Brick).wearing(Material::Bricks, 2.),
        post(3.5, 0.45, [0., 14.2, 0.], Paint::Worn),
        // The mouth: a doorway cut in the front, arched over.
        cuboid([3., 2.4, 3.2], [0., 2.7, 4.6], Paint::Coals).hole(),
        zrod(3., 3.2, [0., 3.9, 4.6], Paint::Coals).hole(),
        cuboid([3., 3.6, 0.2], [0., 3.2, 3.2], Paint::Glow),
        molten_patch(1.2, [0., 1.6, 4.]),
        tongues([0., 1.6, 3.6], 2., 2.4, 4),
        cuboid([4., 0.5, 0.7], [0., 5.8, 4.4], Paint::Worn),
        cuboid([0.5, 4.6, 0.7], [-1.85, 3.5, 4.2], Paint::Worn),
        cuboid([0.5, 4.6, 0.7], [1.85, 3.5, 4.2], Paint::Worn),
        // The tap: a spout to +x, a thread of metal off its lip into a puddle on the floor.
        cuboid([2.6, 0.5, 1.], [5.3, 2.3, 0.], Paint::Worn).turned([0., 0., -8.]),
        molten_run(
            [2.2, 0.2, 0.6],
            [5.3, 2.6, 0.],
            vec![vec![[-1., 0.1, 0., 0.45], [1., -0.15, 0., 0.45]]],
            1.,
        ),
        pour(vec![
            [6.4, 2.4, 0., 0.18],
            [6.7, 1.6, 0., 0.14],
            [6.8, 0.3, 0., 0.12],
        ]),
        molten_patch(0.9, [7., 0.12, 0.]),
        embers([3., 4., 2.], [0., 5., 5.5], 10),
        plume([3.5, 12., 3.5], [0., 20., 0.], SMOKE, [1.5, 6.], 0.35),
    ];
    made("smelter furnace", pieces)
}

/// A crucible on chains: an iron gantry of two A-frames and a beam, a yoke under it, the crucible
/// hung by its trunnions on two chains and tipped to +x, its metal pouring into a mould trough.
fn crucible_on_chains() -> Made {
    let leg = |x: f64, z: f64| tube(vec![[x, 0., z * 3., 0.4], [x, 13.6, z * 0.3, 0.35]]);
    let legs: Vec<_> = [-5., 5.]
        .iter()
        .flat_map(|&x| [leg(x, -1.), leg(x, 1.)])
        .collect();
    let braces: Vec<_> = [-5., 5.]
        .iter()
        .map(|&x| tube(vec![[x, 5., -2.0, 0.2], [x, 5., 2.0, 0.2]]))
        .collect();
    let pivot = [0., 8.];
    let tip = -40.;
    let crucible = [
        post(3.2, 3.2, [0., 7.4, 0.], Paint::Rusty).tapered(1.25),
        post(4.2, 0.4, [0., 9.0, 0.], Paint::Worn),
        post(3.6, 0.4, [0., 6.4, 0.], Paint::Worn),
        molten_patch(1.8, [0., 9.1, 0.]),
    ]
    .map(|p| p.tipped(tip, pivot));
    let mut links = vec![];
    for z in [-2.3, 2.3] {
        links.extend(chain([0., 13.1, z], 15, 0.4, 0.06));
    }
    let mut pieces = vec![
        tubes(&legs, Paint::Rusty, Section::plank(1.)),
        tubes(&braces, Paint::Rusty, Section::plank(1.)),
        cuboid([12.4, 0.9, 1.], [0., 14., 0.], Paint::Rusty),
        cuboid([1.5, 1.4, 1.5], [-5., 13.9, 0.], Paint::Worn),
        cuboid([1.5, 1.4, 1.5], [5., 13.9, 0.], Paint::Worn),
        cuboid([0.9, 0.6, 5.4], [0., 13.3, 0.], Paint::Worn),
        tubes(&links, Paint::Worn, Section::POLE),
        zrod(0.5, 5., [0., 8., 0.], Paint::Worn),
    ];
    pieces.extend(crucible);
    for (x, z) in [(-5., -3.), (-5., 3.), (5., -3.), (5., 3.)] {
        pieces.push(cuboid([1.3, 0.3, 1.3], [x, 0.15, z], Paint::Worn));
    }
    // The mould trough, and the metal falling into it off the crucible's lip.
    pieces.extend([
        cuboid([7., 1.1, 2.2], [3., 0.55, 0.], Paint::Rusty),
        cuboid([7.2, 0.25, 2.4], [3., 1.15, 0.], Paint::Worn),
        cuboid([6.6, 0.6, 1.6], [3., 1.1, 0.], Paint::Crust).hole(),
        molten_run(
            [6.4, 0.2, 1.4],
            [3., 0.85, 0.],
            vec![vec![[-3.2, 0., 0., 1.4], [0., 0., 0., 1.4], [3.2, 0., 0., 1.4]]],
            0.6,
        ),
        pour(vec![
            [2.3, 7.4, 0., 0.32],
            [2.7, 6.6, 0., 0.28],
            [2.9, 4.5, 0., 0.24],
            [3., 0.9, 0., 0.22],
        ]),
        embers([3., 4., 2.5], [3., 2.5, 0.], 12),
        plume([3., 8., 3.], [3., 7., 0.], SMOKE, [1., 4.], 0.25),
    ]);
    made("crucible on chains", pieces)
}

/// A standing crucible on a brick plinth with a stone coping: 1 full to its rim with glowing
/// metal, 2 cold, crusted over, a dribble of slag gone hard down its side.
fn crucible(s: &mut Steady, k: usize) -> Vec<Piece> {
    let full = k == 1;
    let (d, h) = if full { (3.2, 3.2) } else { (2.8, 2.8) };
    let base = 1.7;
    let top = base + h;
    let mut pieces = vec![
        post(d, h, [0., base + h / 2., 0.], Paint::Rusty).tapered(1.2),
        cuboid([4.4, 1.4, 4.4], [0., 0.7, 0.], Paint::Brick)
            .turned([s.next(-4., 4.), 0., 0.])
            .wearing(Material::Bricks, 2.),
        cuboid([4.8, 0.3, 4.8], [0., 1.55, 0.], Paint::LightStone),
        post(d * 1.24 + 0.4, 0.4, [0., top, 0.], Paint::Worn),
        post(d * 1.1 + 0.15, 0.45, [0., base + h * 0.4, 0.], Paint::Worn),
    ];
    for x in [-1., 1.] {
        pieces.push(cuboid(
            [0.6, 0.5, 0.7],
            [x * (d * 0.62 + 0.3), top - 0.6, 0.],
            Paint::Worn,
        ));
    }
    if full {
        pieces.push(molten_patch(d * 0.6, [0., top + 0.1, 0.]));
        pieces.push(embers([d, 3., d], [0., top + 1.8, 0.], 8));
        pieces.push(plume([d, 6., d], [0., top + 4., 0.], SMOKE, [0.8, 3.], 0.2));
    } else {
        pieces.push(post(d * 1.15, 0.3, [0., top + 0.05, 0.], Paint::Crust));
        pieces.push(sphere([0.9, 0.5, 0.8], [0.2, top + 0.25, 0.3], Paint::Ash));
        pieces.push(tubes(
            &[tube(vec![
                [d * 0.68, top, 0.4, 0.22],
                [d * 0.7, top - 0.8, 0.5, 0.2],
                [d * 0.62, base + 0.6, 0.6, 0.17],
                [d * 0.9, base - 0.1, 0.7, 0.25],
            ])],
            Paint::Crust,
            Section::POLE,
        ));
        // A brick knocked out of the plinth's corner, lying at its foot.
        pieces.push(cuboid([1., 0.5, 1.], [1.9, 0.9, 1.9], Paint::Crust).hole());
        pieces.push(cuboid([0.9, 0.45, 0.45], [2.8, 0.22, 2.2], Paint::Brick).turned([30., 0., 0.]));
    }
    pieces
}

/// A low iron bed of ingot moulds on squat feet: 1 four moulds of fresh metal still glowing,
/// 2 five cold empty moulds and a criss-crossed stack of bars beside it, tongs across the bed.
fn ingot_moulds(s: &mut Steady, k: usize) -> Vec<Piece> {
    let fresh = k == 1;
    let n = if fresh { 4 } else { 5 };
    let w = n as f64 * 1.5 + 0.6;
    let mut pieces = vec![
        cuboid([w, 0.7, 3.], [0., 0.6, 0.], Paint::Rusty),
        cuboid([w + 0.2, 0.25, 3.2], [0., 1.05, 0.], Paint::Worn),
    ];
    for (x, z) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
        pieces.push(cuboid(
            [0.7, 0.3, 0.7],
            [x * (w / 2. - 0.4), 0.15, z * 1.1],
            Paint::Rusty,
        ));
    }
    let mut strips = vec![];
    for i in 0..n {
        let x = -w / 2. + 1.05 + i as f64 * 1.5;
        let hole = if fresh { Paint::Crust } else { Paint::Rusty };
        pieces.push(cuboid([1.0, 0.4, 2.2], [x, 1.05, 0.], hole).hole());
        strips.push(vec![[x, 0., -1.0, 0.9], [x, 0., 0., 0.9], [x, 0., 1.0, 0.9]]);
    }
    if fresh {
        pieces.push(molten_run([w, 0.2, 2.4], [0., 0.95, 0.], strips, 0.15));
        pieces.push(embers([w * 0.8, 2.5, 2.4], [0., 2., 0.], 8));
    } else {
        // The bars, three courses laid crosswise, beside the bed to +z.
        for (c, count) in [(0, 3), (1, 3), (2, 2)] {
            for j in 0..count {
                let off = (j as f64 - (count - 1) as f64 / 2.) * 0.75;
                let y = 0.2 + c as f64 * 0.4;
                let (size, at) = if c % 2 == 0 {
                    ([1.8, 0.38, 0.6], [off + s.next(-0.05, 0.05), y, 3.])
                } else {
                    ([0.6, 0.38, 1.8], [0., y, 3. + off])
                };
                let paint = if c == 2 { Paint::Steel } else { Paint::Worn };
                pieces.push(cuboid(size, at, paint).turned([s.next(-4., 4.), 0., 0.]));
            }
        }
        pieces.push(tubes(
            &[
                tube(vec![
                    [-2.2, 1.25, -0.8, 0.08],
                    [1.2, 1.25, 0.2, 0.08],
                    [1.6, 1.25, 0.1, 0.1],
                ]),
                tube(vec![
                    [-2.2, 1.35, -0.4, 0.08],
                    [1.2, 1.3, 0.1, 0.08],
                    [1.6, 1.3, 0.3, 0.1],
                ]),
            ],
            Paint::Steel,
            Section::POLE,
        ));
    }
    pieces
}

/// How long each length of a molten channel is.
const CHANNEL_FT: f64 = 8.;

/// A length of molten metal running east in an iron-lined trough: brick kerbs each side, iron
/// walls inside them capped in pale iron, the metal between, a strap across each kerb.
fn molten_channel() -> Made {
    let half = CHANNEL_FT / 2.;
    let mut pieces = vec![];
    for z in [-2.3, 2.3] {
        pieces.push(
            cuboid([CHANNEL_FT, 1., 1.2], [half, 0.5, z], Paint::Brick)
                .wearing(Material::Bricks, 2.)
                .each(),
        );
    }
    for z in [-1.45, 1.45] {
        pieces.push(cuboid([CHANNEL_FT, 1.2, 0.5], [half, 0.6, z], Paint::Rusty).each());
        pieces.push(cuboid([CHANNEL_FT - 0.1, 0.25, 0.8], [half, 1.32, z], Paint::Worn).each());
    }
    for z in [-2.3, 2.3] {
        pieces.push(cuboid([0.6, 1.06, 1.26], [1., 0.5, z], Paint::Worn).each());
    }
    pieces.extend([
        cuboid([CHANNEL_FT, 0.3, 2.4], [half, 0.15, 0.], Paint::Crust).each(),
        molten_run(
            [CHANNEL_FT, 0.2, 2.4],
            [half, 0.85, 0.],
            vec![vec![[-half, 0., 0., 2.4], [0., 0., 0., 2.4], [half, 0., 0., 2.4]]],
            1.,
        )
        .each(),
        embers([CHANNEL_FT, 3., 2.], [half, 2.2, 0.], 6).each(),
    ]);
    made("molten channel", pieces)
}

/// A slag heap: dark clinker dumped in a low mound, lumps of it tumbled about, a few still
/// glowing; 1 is 4 ft across, 2 is 8 ft.
fn slag_heap(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [4., 8.][k - 1];
    let mut pieces = vec![
        sphere([w, w * 0.4, w * 0.85], [0., 0., 0.], Paint::Basalt).wearing(Material::Rock, 2.),
        sphere(
            [w * 0.6, w * 0.3, w * 0.5],
            [w * 0.15, w * 0.12, -w * 0.05],
            Paint::Ore,
        ),
    ];
    for i in 0..(5 + k * 4) {
        let [x, z] = round(s.next(0.2, w * 0.5), i as f64 * 67. + s.next(-20., 20.));
        let c = s.next(0.35, 0.7) * (0.7 + w / 12.);
        let rise = (1. - (x * x + z * z).sqrt() / (w * 0.55)).max(0.) * w * 0.2;
        let paint = if i % 3 == 0 { Paint::Crust } else { Paint::Basalt };
        pieces.push(
            dodecahedron([c, c * 0.7, c], [x, rise + c * 0.2, z], paint).turned([
                s.next(0., 360.),
                s.next(-20., 20.),
                0.,
            ]),
        );
    }
    for i in 0..(1 + k) {
        let [x, z] = round(s.next(0.1, w * 0.3), i as f64 * 140. + s.next(-30., 30.));
        let c = s.next(0.4, 0.6);
        pieces.push(dodecahedron([c, c * 0.7, c], [x, w * 0.16, z], Paint::Molten));
    }
    pieces.push(embers(
        [w * 0.6, 2., w * 0.6],
        [0., w * 0.2 + 1., 0.],
        3 + k as u32 * 2,
    ));
    pieces
}

/// A chain hoist: two timber A-frames joined by a beam at their heads, a pulley block hung from
/// it, the chain running down to a big hook with a slung crate, its hand chain to the floor.
fn chain_hoist() -> Made {
    let mut legs = vec![];
    for (i, z) in [-2.6_f64, 2.6].into_iter().enumerate() {
        for side in [-1., 1.] {
            let k = i as f64 * 3. + side;
            legs.push(tube(vec![
                [side * 3.6, 0., z + wob(k) * 0.1, 0.38],
                [side * 1.8 + wob(k + 1.) * 0.08, 5.6, z, 0.36],
                [side * 0.25, 11.2, z, 0.34],
            ]));
        }
    }
    let braces: Vec<_> = [-2.6, 2.6]
        .iter()
        .map(|&z| tube(wavering([-2.9, 2.4, z], [2.9, 2.4, z], 2, 0.06, 0.24, z)))
        .collect();
    let beam = tube(vec![
        [0., 11.4, -3.4, 0.4],
        [0., 11.45, 0., 0.42],
        [0., 11.4, 3.4, 0.4],
    ]);
    let mut links = chain([0., 9.9, 0.], 9, 0.45, 0.07);
    let hook_y = 9.9 - 9. * 0.36 - 0.1;
    links.push(tube(vec![
        [0., hook_y, 0., 0.12],
        [0., hook_y - 0.7, 0., 0.13],
        [0.25, hook_y - 1.1, 0., 0.13],
        [0.55, hook_y - 0.8, 0., 0.11],
        [0.5, hook_y - 0.5, 0., 0.08],
    ]));
    links.extend(chain([0.75, 10.2, 0.2], 24, 0.4, 0.05));
    let crate_top = hook_y - 2.7;
    let s = 2.6;
    let mut pieces = vec![
        tubes(&legs, Paint::Wood, Section::POLE).wearing(Material::Grain, 3.),
        tubes(&braces, Paint::Wood, Section::POLE).wearing(Material::Grain, 3.),
        tubes(&[beam], Paint::LightWood, Section::POLE).wearing(Material::Grain, 3.),
        cuboid([1., 0.9, 0.9], [0., 11.1, -2.6], Paint::Worn),
        cuboid([1., 0.9, 0.9], [0., 11.1, 2.6], Paint::Worn),
        cuboid([0.3, 1.2, 0.9], [0., 10.6, 0.], Paint::Worn),
        wheel(1.3, 0.45, [0., 10., 0.], Paint::Steel),
        zrod(0.3, 0.9, [0., 10., 0.], Paint::Iron),
        tubes(&links, Paint::Worn, Section::POLE),
        tubes(
            &[
                tube(vec![
                    [-s / 2. + 0.2, crate_top, -s / 2. + 0.2, 0.08],
                    [0.25, hook_y - 1.05, 0., 0.08],
                    [s / 2. - 0.2, crate_top, s / 2. - 0.2, 0.08],
                ]),
                tube(vec![
                    [-s / 2. + 0.2, crate_top, s / 2. - 0.2, 0.08],
                    [0.25, hook_y - 1.05, 0., 0.08],
                    [s / 2. - 0.2, crate_top, -s / 2. + 0.2, 0.08],
                ]),
            ],
            Paint::Rope,
            Section::POLE,
        ),
    ];
    pieces.extend(crate_of(s, [0., crate_top - s, 0.], 8., Paint::Weathered));
    made("chain hoist", pieces).first(&[Paint::Wood, Paint::Worn, Paint::Weathered])
}

/// A great cog wheel stood on edge and sunk to near its axle in a slot in the floor: its web
/// cut through with windows, teeth all round what shows, a bright hub on an axle carried by a
/// stone block each side; 1 is 8 ft across, 2 is 14 ft.
fn great_gear(s: &mut Steady, k: usize) -> Vec<Piece> {
    let d = [8., 14.][k - 1];
    let thick = [1.2, 1.8][k - 1];
    let teeth = [12, 20][k - 1];
    let cy = d * 0.12;
    let r = d / 2.;
    let mut pieces = vec![
        wheel(d, thick, [0., cy, 0.], Paint::Worn),
        wheel(d * 0.3, thick + 0.5, [0., cy, 0.], Paint::Steel),
        zrod(d * 0.1, thick + 3.4, [0., cy, 0.], Paint::Rusty),
    ];
    for a in [45., 90., 135.] {
        let [x, y] = round(r * 0.58, a);
        pieces.push(wheel(d * 0.22, thick + 0.2, [x, cy + y, 0.], Paint::Crust).hole());
    }
    let tooth = [d * 0.09, d * 0.12, thick * 0.9];
    for i in 0..teeth {
        let a = i as f64 / teeth as f64 * 360. + 90. / teeth as f64;
        let [x, y] = round(r + tooth[1] * 0.3, a);
        if cy + y < -0.2 {
            continue;
        }
        pieces.push(cuboid(tooth, [x, cy + y, 0.], Paint::Worn).turned([0., 0., a - 90.]));
    }
    for z in [-1., 1.] {
        let zz = z * (thick / 2. + 0.9);
        let bh = cy + d * 0.08;
        pieces
            .push(cuboid([d * 0.24, bh, 1.4], [0., bh / 2., zz], Paint::Stone).wearing(Material::Blocks, 2.));
        pieces.push(cuboid(
            [d * 0.27, 0.35, 1.6],
            [0., bh + 0.17, zz],
            Paint::LightStone,
        ));
    }
    pieces.push(
        cuboid([d * 0.9, 0.3, thick + 0.9], [0., 0.15, 0.], Paint::Stone).turned([s.next(-1., 1.), 0., 0.]),
    );
    pieces
}

/// How long each length of a grate walkway is.
const WALK_FT: f64 = 8.;

/// A length of walkway running east: pale iron grating over a plate on two iron stringers and a
/// sleeper, railings each side of square posts with pale top rails.
fn grate_walkway() -> Made {
    let half = WALK_FT / 2.;
    let bars: Vec<_> = (0..13)
        .map(|i| {
            let x = 0.3 + i as f64 * (WALK_FT / 13.);
            tube(vec![[x, 1.05, -1.9, 0.09], [x, 1.05, 1.9, 0.09]])
        })
        .collect();
    let mut pieces = vec![];
    for z in [-2.05, 2.05] {
        pieces.push(cuboid([WALK_FT, 0.7, 0.4], [half, 0.65, z], Paint::Rusty).each());
    }
    pieces.extend([
        cuboid([WALK_FT, 0.12, 3.8], [half, 0.9, 0.], Paint::Rusty).each(),
        tubes(&bars, Paint::Worn, Section::plank(1.6)).each(),
        cuboid([0.7, 0.4, 4.6], [half, 0.2, 0.], Paint::Rusty).each(),
    ]);
    for z in [-2.05, 2.05] {
        pieces.push(cuboid([0.35, 3.4, 0.35], [0.2, 2.7, z], Paint::Rusty).each());
        pieces.push(cuboid([0.35, 3.4, 0.35], [WALK_FT + 0.2, 2.7, z], Paint::Rusty).at_end());
        pieces.push(cuboid([WALK_FT + 0.1, 0.25, 0.4], [half + 0.2, 4.4, z], Paint::Worn).each());
        pieces.push(cuboid([WALK_FT, 0.16, 0.16], [half + 0.2, 2.8, z], Paint::Rusty).each());
    }
    made("grate walkway", pieces).first(&[Paint::Rusty, Paint::Worn])
}

/// A quench trough: a long dressed-stone trough with a pale coping, three iron bands round it,
/// dark water inside, steam rising, a pair of tongs resting across one end.
fn quench_trough() -> Made {
    let pieces = vec![
        cuboid([8., 2.2, 3.], [0., 1.1, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([8.3, 0.3, 3.3], [0., 2.3, 0.], Paint::LightStone),
        cuboid([0.55, 2.3, 3.15], [-2.8, 1.15, 0.], Paint::Worn),
        cuboid([0.55, 2.3, 3.15], [0., 1.15, 0.], Paint::Worn),
        cuboid([0.55, 2.3, 3.15], [2.8, 1.15, 0.], Paint::Worn),
        cuboid([7.2, 1.4, 2.2], [0., 2.0, 0.], Paint::Stone).hole(),
        Piece::new("flowingSurface", [7.2, 0.1, 2.2], [0., 1.8, 0.], Paint::Water)
            .with("surface", json!("water"))
            .with(
                "strips",
                json!([[[-3.6, 0., 0., 2.2], [0., 0., 0., 2.2], [3.6, 0., 0., 2.2]]]),
            )
            .with("speed", json!(0.1)),
        cuboid([8.6, 0.3, 3.4], [0., 0.15, 0.], Paint::Stone),
        tubes(
            &[
                tube(vec![
                    [2.4, 2.55, -1.9, 0.09],
                    [3.3, 2.55, 0., 0.09],
                    [4.4, 2.0, 0.6, 0.1],
                ]),
                tube(vec![
                    [2.9, 2.55, -1.9, 0.09],
                    [3.4, 2.6, 0., 0.09],
                    [4.5, 2.1, 0.3, 0.1],
                ]),
            ],
            Paint::Steel,
            Section::POLE,
        ),
        plume([6., 6., 2.], [0., 4.5, 0.], STEAM, [0.8, 3.], 0.35),
    ];
    made("quench trough", pieces).first(&[Paint::Stone, Paint::Worn, Paint::LightStone])
}

/// An ore crusher: a stamp mill's heavy timber frame on sills, three iron stems through two
/// guides with steel shoes over an iron mortar box full of ore, a cam shaft along the top with a
/// cam under each stem and a drive wheel at its end.
fn ore_crusher() -> Made {
    let mut pieces = vec![];
    for z in [-1.5, 1.5] {
        pieces.push(cuboid([9., 0.8, 1.], [0., 0.4, z], Paint::Wood).wearing(Material::Grain, 3.));
        pieces.push(cuboid([9.4, 0.8, 1.], [0., 12.4, z], Paint::Wood).wearing(Material::Grain, 3.));
    }
    for (x, z) in [(-3.8, -1.5), (-3.8, 1.5), (3.8, -1.5), (3.8, 1.5)] {
        pieces.push(
            cuboid([0.9, 11.6, 0.9], [x, 6.4, z], Paint::Wood)
                .turned([0., wob(x + z) * 1.2, wob(x * z) * 1.2])
                .wearing(Material::Grain, 3.),
        );
    }
    for y in [6.2, 9.2] {
        pieces.push(cuboid([8.2, 0.7, 1.2], [0., y, 0.], Paint::LightWood).wearing(Material::Grain, 3.));
    }
    let stems: Vec<_> = [-1.8, 0., 1.8]
        .iter()
        .map(|&x| tube(vec![[x, 3.4, 0., 0.22], [x, 10.6, 0., 0.22]]))
        .collect();
    pieces.push(tubes(&stems, Paint::Worn, Section::POLE));
    for (i, x) in [-1.8, 0., 1.8].into_iter().enumerate() {
        let lift = [0.6, 0., 0.3][i];
        pieces.push(post(1.1, 1.5, [x, 3.3 + lift, 0.], Paint::Steel));
        pieces.push(post(0.8, 0.4, [x, 10.1, 0.], Paint::Worn));
        pieces.push(wedge([0.8, 0.5, 0.7], [x, 10.6, -0.75], Paint::Rusty).turned([0., i as f64 * 40., 0.]));
    }
    pieces.extend([
        rod(0.7, 9.6, [0., 10.9, -0.8], Paint::Rusty, 0., 0.),
        rod(3.6, 0.5, [5.1, 10.9, -0.8], Paint::Worn, 0., 0.),
        rod(1.0, 0.6, [5.1, 10.9, -0.8], Paint::Steel, 0., 0.),
        cuboid([6., 2.2, 2.4], [0., 1.9, 0.], Paint::Rusty),
        cuboid([6.3, 0.3, 2.7], [0., 3.05, 0.], Paint::Worn),
        sphere([5.4, 0.7, 2.], [0., 2.95, 0.], Paint::Ore),
    ]);
    made("ore crusher", pieces).first(&[Paint::Wood, Paint::Worn, Paint::Rusty])
}

/// A trip hammer: a long timber helve banded in iron, pivoted near its tail on a two-post frame,
/// its iron head raised over an anvil on a stone block, a cam drum under its tail to lift it.
fn trip_hammer() -> Made {
    let pivot = [-2., 3.8];
    let tip = 8.;
    let helve = [
        cuboid([11.4, 1., 1.], [0.7, 3.8, 0.], Paint::Wood).wearing(Material::Grain, 3.),
        cuboid([0.6, 1.15, 1.15], [3.8, 3.8, 0.], Paint::Worn),
        cuboid([0.6, 1.15, 1.15], [-3.6, 3.8, 0.], Paint::Worn),
        cuboid([1.5, 1.9, 1.4], [5.2, 3.3, 0.], Paint::Worn),
        cuboid([1.3, 0.3, 1.2], [5.2, 2.2, 0.], Paint::Steel),
    ]
    .map(|p| p.tipped(tip, pivot));
    let mut pieces = vec![];
    for z in [-1.2, 1.2] {
        pieces.push(cuboid([9., 0.7, 0.9], [0., 0.35, z], Paint::Wood).wearing(Material::Grain, 3.));
        pieces.push(
            cuboid([0.9, 4.6, 0.9], [-2., 2.9, z], Paint::Wood)
                .turned([0., 0., wob(z) * 1.5])
                .wearing(Material::Grain, 2.),
        );
        pieces.push(wedge([1.1, 0.5, 1.1], [-2., 5.45, z], Paint::Wood));
        pieces.push(cuboid([0.7, 2.8, 0.7], [-5.6, 1.4, z * 1.1], Paint::Wood));
    }
    pieces.extend(helve);
    pieces.extend([
        zrod(0.45, 3.2, [pivot[0], pivot[1], 0.], Paint::Steel),
        wheel(2.4, 1.2, [-5.6, 2.2, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        zrod(0.4, 3.2, [-5.6, 2.2, 0.], Paint::Worn),
        cuboid([0.5, 0.5, 1.3], [-5.6, 3.5, 0.], Paint::Steel),
        cuboid([0.5, 0.5, 1.3], [-5.6, 0.9, 0.], Paint::Steel),
        cuboid([2.6, 1.3, 2.6], [5.2, 0.65, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([1.9, 0.6, 1.5], [5.2, 1.6, 0.], Paint::Worn),
        cuboid([1.8, 0.15, 1.4], [5.2, 1.97, 0.], Paint::Steel),
    ]);
    made("trip hammer", pieces).first(&[Paint::Wood, Paint::Worn, Paint::Steel])
}

/// How long each length of steam pipe is.
const PIPE_FT: f64 = 8.;

/// A length of thick riveted pipe running east on floor brackets, a flange at each joint: 1 plain,
/// 2 with a valve wheel standing up off it and steam hissing from a leaking joint.
fn steam_pipes(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let y = 2.6;
    let half = PIPE_FT / 2.;
    let mut pieces = vec![
        rod(1.6, PIPE_FT, [half, y, 0.], Paint::Rusty, 0., 0.).each(),
        rod(2.1, 0.4, [0.2, y, 0.], Paint::Worn, 0., 0.).each(),
        rod(2.1, 0.4, [PIPE_FT + 0.2, y, 0.], Paint::Worn, 0., 0.).at_end(),
        cuboid([0.5, y - 0.6, 0.5], [half, (y - 0.6) / 2., 0.], Paint::Rusty).each(),
        cuboid([0.8, 0.5, 1.9], [half, y - 0.7, 0.], Paint::Worn).each(),
        cuboid([1.4, 0.2, 1.4], [half, 0.1, 0.], Paint::Worn).each(),
        tubes(
            &[tube(
                (0..=8)
                    .map(|i| {
                        let a = i as f64 / 8. * TAU / 2.;
                        [half, y - a.cos() * 0.85, a.sin() * 0.85, 0.09]
                    })
                    .collect(),
            )],
            Paint::Worn,
            Section::POLE,
        )
        .each(),
    ];
    for x in [0.2, PIPE_FT + 0.2] {
        let rivets: Vec<_> = (0..6)
            .map(|i| {
                let a = i as f64 / 6. * TAU;
                tube(vec![
                    [x - 0.25, y + a.cos() * 0.85, a.sin() * 0.85, 0.09],
                    [x + 0.25, y + a.cos() * 0.85, a.sin() * 0.85, 0.09],
                ])
            })
            .collect();
        let piece = tubes(&rivets, Paint::Steel, Section::POLE);
        pieces.push(if x < 1. { piece.each() } else { piece.at_end() });
    }
    if k == 2 {
        let vx = half + 2.;
        let spokes: Vec<_> = (0..=12)
            .map(|i| {
                let a = i as f64 / 12. * TAU;
                [vx + a.cos() * 0.8, y + 2.4, a.sin() * 0.8, 0.09]
            })
            .collect();
        pieces.extend([
            cuboid([1.2, 1.2, 1.2], [vx, y + 0.8, 0.], Paint::Worn).each(),
            post(0.25, 1.1, [vx, y + 1.85, 0.], Paint::Steel).each(),
            tubes(
                &[
                    tube(spokes),
                    tube(vec![[vx - 0.8, y + 2.4, 0., 0.06], [vx + 0.8, y + 2.4, 0., 0.06]]),
                    tube(vec![[vx, y + 2.4, -0.8, 0.06], [vx, y + 2.4, 0.8, 0.06]]),
                ],
                Paint::Red,
                Section::POLE,
            )
            .each(),
            Piece::new("cloud", [1.6, 4., 2.], [0.2, y + 1.8, 0.6], STEAM)
                .with("puff", json!("soft"))
                .with("count", json!(10))
                .with("cycle", json!(1.6))
                .with("motion", json!("rise"))
                .with("sizes", json!([0.3, 1.8]))
                .with("opacity", json!(0.5))
                .each(),
        ]);
    }
    pieces
}

/// A coke pile: a heap of coke and coal in a bin of weathered boards open to +z, lumps spilt at
/// its mouth, a shovel stuck in the top.
fn coke_pile() -> Made {
    let mut s = Steady::named("foundry/coke pile");
    let mut pieces = vec![
        sphere([6.4, 3.6, 4.6], [0., 0.6, -0.1], Paint::Ore).wearing(Material::Rock, 1.5),
        cuboid([7.4, 3., 0.4], [0., 1.5, -2.6], Paint::Weathered).wearing(Material::Boards, 2.),
        cuboid([0.4, 3., 5.], [-3.5, 1.5, -0.3], Paint::Weathered).wearing(Material::Boards, 2.),
        cuboid([0.4, 2.4, 5.], [3.5, 1.2, -0.3], Paint::Weathered).wearing(Material::Boards, 2.),
    ];
    for (x, z, h) in [
        (-3.6, -2.7, 3.4),
        (3.6, -2.7, 3.4),
        (-3.6, 2.2, 3.),
        (3.6, 2.2, 2.6),
    ] {
        pieces.push(cuboid([0.7, h, 0.7], [x, h / 2., z], Paint::Wood).turned([
            0.,
            wob(x * z) * 2.,
            wob(x + z) * 2.,
        ]));
        pieces.push(pyramid([0.75, 0.4, 0.75], [x, h + 0.2, z], Paint::Wood));
    }
    for (x, z) in [(-3.6, -2.7), (3.6, -2.7)] {
        pieces.push(cuboid([0.8, 0.3, 0.8], [x, 2.2, z + 0.05], Paint::Worn));
    }
    for i in 0..9 {
        let [x, z] = round(s.next(0.5, 3.), i as f64 * 40. - 160. + s.next(-10., 10.));
        let z = z.abs() * 0.8 + 0.4;
        let c = s.next(0.4, 0.75);
        let rise = (1.6 - (x * x + z * z).sqrt() * 0.4).max(0.);
        let paint = if i % 2 == 0 { Paint::Slate } else { Paint::Ash };
        pieces.push(
            dodecahedron([c, c * 0.7, c], [x, rise + c * 0.25, z], paint).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    pieces.extend([
        tubes(
            &[tube(vec![
                [0.6, 2.2, 0., 0.13],
                [1.0, 4.4, 0.4, 0.12],
                [1.15, 5.4, 0.5, 0.12],
            ])],
            Paint::LightWood,
            Section::POLE,
        )
        .wearing(Material::Grain, 2.),
        cuboid([0.9, 1.1, 0.15], [0.48, 1.9, -0.05], Paint::Worn).turned([0., 0., -10.]),
        cuboid([0.7, 0.18, 0.18], [1.2, 5.5, 0.5], Paint::Worn),
    ]);
    made("coke pile", pieces).first(&[Paint::Ore, Paint::Weathered, Paint::Slate])
}

/// A bellows engine: two big leather bellows side by side on a brick base, their nozzles into
/// the brick wall behind them, worked by a rocking beam on a post, one bellows up as the other
/// is down.
fn bellows_engine() -> Made {
    let mut pieces = vec![
        cuboid([6.5, 2., 8.4], [-1., 1., 0.], Paint::Brick).wearing(Material::Bricks, 2.),
        cuboid([6.8, 0.3, 8.7], [-1., 2.1, 0.], Paint::LightStone),
        cuboid([1.4, 4.2, 8.4], [-3.55, 4.35, 0.], Paint::Brick).wearing(Material::Bricks, 2.),
        cuboid([1.7, 0.35, 8.7], [-3.55, 6.6, 0.], Paint::LightStone),
    ];
    let floor = 2.25;
    let hinge = -2.6;
    let mut fronts = vec![];
    for (z, deg) in [(-2.1_f64, 12.), (2.1, 2.)] {
        let pivot = [hinge, floor + 1.3];
        pieces.push(cuboid([4.6, 0.3, 3.2], [-0.4, floor + 0.15, z], Paint::Wood));
        pieces.push(
            cuboid([4.2, 1.1, 2.9], [-0.5, floor + 0.85, z], Paint::Leather)
                .tipped(deg / 2., [hinge, floor + 0.3]),
        );
        pieces.push(
            cuboid([4.3, 0.15, 3.05], [-0.5, floor + 0.85, z], Paint::LightWood)
                .tipped(deg / 2., [hinge, floor + 0.3]),
        );
        pieces.push(cuboid([4.6, 0.3, 3.2], [-0.4, floor + 1.45, z], Paint::Wood).tipped(deg, pivot));
        pieces.push(rod(0.6, 1.2, [-3.0, floor + 0.7, z], Paint::Worn, 0., 0.).tapered(0.6));
        let (sn, c) = deg.to_radians().sin_cos();
        let dx = 1.5 - hinge;
        fronts.push([hinge + dx * c, floor + 1.6 + dx * sn, z]);
    }
    let beam_x = 1.5;
    let rise = 0.5;
    let rods: Vec<_> = fronts
        .iter()
        .map(|&[x, y, z]| {
            let top = 7.2 - z.signum() * rise * z.abs() / 3.4;
            tube(vec![[x, y, z, 0.1], [beam_x, top, z, 0.1]])
        })
        .collect();
    pieces.extend([
        cuboid([0.9, 5.4, 0.9], [beam_x, floor + 2.7, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        tubes(
            &[tube(vec![
                [beam_x, 7.2 + rise, -3.4, 0.36],
                [beam_x, 7.2 - rise, 3.4, 0.36],
            ])],
            Paint::LightWood,
            Section::plank(1.),
        )
        .wearing(Material::Grain, 2.),
        rod(0.35, 1.4, [beam_x, 7.2, 0.], Paint::Steel, 0., 0.),
        cuboid([0.9, 0.5, 0.6], [beam_x, 7.4, -2.1], Paint::Worn),
        tubes(&rods, Paint::Worn, Section::POLE),
        tubes(
            &[tube(vec![
                [beam_x, 7.2 - rise, 3.4, 0.12],
                [beam_x + 0.3, 7.1 - rise, 5.2, 0.12],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
    ]);
    made("bellows engine", pieces).first(&[Paint::Brick, Paint::Leather, Paint::Wood])
}
