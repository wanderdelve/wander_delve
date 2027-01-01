//! What dresses an iron foundry, a forge hall deep under a mountain, a war-machine works or a
//! slave mine: a smelter furnace, a crucible hung pouring from its gantry, standing crucibles,
//! ingot moulds, a channel of molten metal, slag heaps and a slag tip, a chain hoist, great gears sunk in the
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
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "foundry";

/// Where crust sits in the palette of an object that puts molten and crust first.
const CRUST_AT: u32 = 1;

const SMOKE: Paint = Paint::Fixed("#6e6862");
const STEAM: Paint = Paint::Fixed("#e6e2d8");
const FIRE: &str = "#ff8a2a";
const HEAT: &str = "#ffa040";
const SOOT: Paint = Paint::Fixed("#46403a");
const CLINKER: Paint = Paint::Fixed("#2e2a28");
const RUST: Paint = Paint::Fixed("#7a4a2e");
const FILINGS: Paint = Paint::Fixed("#3e3c3c");
const OLD_LEATHER: Paint = Paint::Fixed("#5a3a24");
const RAG: Paint = Paint::Fixed("#5a544e");
const FADED_RED: Paint = Paint::Fixed("#7a3a2e");
const SAND: Paint = Paint::Fixed("#4e443a");
const DIAL: Paint = Paint::Fixed("#d4caae");
const WET: Paint = Paint::Fixed("#383c40");
const DROP: Paint = Paint::Fixed("#a8c4cc");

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
    for (k, m) in set(NAME, "slag tip", 2, slag_tip).into_iter().enumerate() {
        let w = SLAG_TIP_FT[k];
        all.push(
            hot(
                m,
                Paint::Basalt,
                w * 1.4,
                1.0,
                [w * 0.25, w * 0.22, 0.],
                "flicker",
            )
            .tagged(&["slag", "heap", "tip", "foundry", "mine", "light"]),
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
    all.extend(small());
    all
}

/// The small things: scatter, hand tools, edge strips and wall fittings.
fn small() -> Vec<Made> {
    let mut all = vec![];
    let scatter = |m: Made, first: &[Paint], tags: &[&'static str]| {
        m.first(first)
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(tags)
    };
    for m in set(NAME, "slag splatter", 3, slag_splatter) {
        all.push(scatter(
            m,
            &[Paint::Crust, Paint::Basalt, Paint::Rusty],
            &["slag", "splatter", "foundry", "scatter"],
        ));
    }
    for m in set(NAME, "rivets and bolts", 2, rivets_and_bolts) {
        all.push(scatter(
            m,
            &[Paint::Rusty, Paint::Worn, Paint::Steel],
            &["rivets", "bolts", "iron", "foundry", "scatter"],
        ));
    }
    for m in set(NAME, "iron filings", 2, iron_filings) {
        all.push(scatter(
            m,
            &[FILINGS, Paint::Steel],
            &["filings", "shavings", "iron", "foundry", "forge", "scatter"],
        ));
    }
    for m in set(NAME, "coal scatter", 2, coal_scatter) {
        all.push(scatter(
            m,
            &[Paint::Slate, Paint::Ore, Paint::Char],
            &["coal", "fuel", "foundry", "forge", "scatter"],
        ));
    }
    for m in set(NAME, "floor chain coil", 2, chain_coil) {
        all.push(scatter(
            m,
            &[Paint::Rusty, Paint::Worn],
            &["chain", "coil", "iron", "foundry", "scatter"],
        ));
    }
    for m in set(NAME, "rusted plates", 2, rusted_plates) {
        all.push(
            m.first(&[Paint::Rusty, Paint::Worn])
                .tagged(&["plates", "iron", "rust", "foundry", "wall"]),
        );
    }
    let on_wall = |m: Made, tags: &[&'static str]| m.walk_through().see_through().tagged(tags);
    all.push(on_wall(
        tongs_and_ladle(),
        &["tongs", "ladle", "hook", "tools", "foundry", "forge", "wall"],
    ));
    all.push(scatter(
        dropped_hammer_and_tongs(),
        &[Paint::Iron, Paint::Wood, Paint::Worn],
        &["hammer", "tongs", "tools", "foundry", "forge", "scatter"],
    ));
    all.push(
        quench_bucket()
            .low_blocking()
            .tagged(&["bucket", "quench", "water", "steam", "foundry", "forge"]),
    );
    all.push(
        broken_mould()
            .low_blocking()
            .tagged(&["mould", "casting", "sand", "broken", "foundry"]),
    );
    all.push(scatter(
        soot_rag_and_gloves(),
        &[Paint::Leather, RAG],
        &["gloves", "rag", "soot", "foundry", "forge", "scatter"],
    ));
    all.push(on_wall(
        valve_and_gauge(),
        &["valve", "gauge", "pipe", "foundry", "machine", "wall"],
    ));
    all.push(on_wall(
        dripping_pipe(),
        &["pipe", "drip", "water", "puddle", "foundry", "wall"],
    ));
    all.push(scatter(
        lunch_pail(),
        &[Paint::Worn, Paint::Rusty, Paint::Food],
        &["lunch pail", "pail", "food", "worker", "foundry", "scatter"],
    ));
    all.push(
        hot(glowing_slag(), Paint::Basalt, 8., 0.6, [0., 0.6, 0.], "steady")
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["slag", "glowing", "hot", "foundry", "scatter", "light"]),
    );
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

/// A slag heap: dark clinker dumped in a low mound, sunk a little so its foot fades into the
/// floor over a sooty stain of grit round it, lumps of it tumbled about, a few still glowing; 1
/// is 4 ft across, 2 is 8 ft.
fn slag_heap(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [4., 8.][k - 1];
    let mut pieces = vec![
        sphere([w * 1.5, 0.1, w * 1.3], [0., 0., 0.], SOOT).mark(),
        sphere([w, w * 0.5, w * 0.85], [0., -w * 0.05, 0.], Paint::Basalt)
            .wearing(Material::Rock, 2.)
            .blend(0.35),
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

/// How far across each slag tip is at its foot.
const SLAG_TIP_FT: [f64; 2] = [22., 32.];

/// A slag tip: a great cone of slag dumped at its angle of repose, as high as half its width
/// less a little, built of lumpy domes stacked off true and crusted with broken clinker, black
/// and glassy on its fresh +x face, weathered rusty brown on the far one. Fresh slag glows in a
/// pool at its top and runs down the fresh face in three streams, spreading in pools at its
/// foot, steam and embers rising off them. Tumbled lumps lie
/// round its foot on a sooty stain. 1 is 22 ft across, 2 is 32 ft.
fn slag_tip(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = SLAG_TIP_FT[k - 1];
    let (r, h) = (w / 2., w * 0.36);
    // Each dome's middle [x, z], the height of its floor, and its size.
    let tiers: Vec<([f64; 2], f64, [f64; 3])> = vec![
        ([0., 0.], 0., [w, h * 0.5, w * 0.92]),
        ([-w * 0.03, w * 0.02], h * 0.3, [w * 0.68, h * 0.5, w * 0.64]),
        ([-w * 0.05, -w * 0.01], h * 0.6, [w * 0.4, h * 0.36, w * 0.38]),
        ([-w * 0.06, 0.], h * 0.86, [w * 0.18, h * 0.16, w * 0.18]),
    ];
    // The height of the tip's face over a point, the highest of its domes there.
    let face = |x: f64, z: f64| {
        tiers
            .iter()
            .map(|&([cx, cz], floor, [sx, sy, sz])| {
                let (u, v) = ((x - cx) / (sx / 2.), (z - cz) / (sz / 2.));
                let d = 1. - u * u - v * v;
                if d > 0. { floor + sy * d.sqrt() } else { 0. }
            })
            .fold(0., f64::max)
    };
    let mut pieces = vec![sphere([w * 1.25, 0.1, w * 1.15], [0., 0., 0.], SOOT).mark()];
    for (i, &([x, z], floor, size)) in tiers.iter().enumerate() {
        let dome =
            Piece::new("dome", size, [x, floor + size[1] / 2., z], CLINKER).wearing(Material::Rock, 3.);
        pieces.push(if i == 0 { dome.blend(0.4) } else { dome });
    }
    // Broken clinker crusting the face: glassy black on the fresh side, rusty on the far one.
    let scale = w / 22.;
    for i in 0..12 {
        let a = i as f64 * 137.5 + s.next(-15., 15.);
        let [x, z] = round(r * s.next(0.2, 0.9), a);
        let c = s.next(1.8, 3.4) * scale;
        let fresh = x > r * 0.15;
        let paint = match (fresh, i % 4) {
            (true, 0) => Paint::Crust,
            (true, _) => Paint::Obsidian,
            (false, 0) => Paint::Basalt,
            (false, _) => RUST,
        };
        let y = face(x, z) - c * 0.2;
        pieces.push(
            Piece::new(
                "icosahedron",
                [c, c * 0.6, c * s.next(0.8, 1.1)],
                [x, y, z],
                paint,
            )
            .turned([s.next(0., 360.), s.next(-25., 25.), 0.]),
        );
    }
    // Fresh slag in a pool at the top, running down the fresh face in three streams.
    let top = face(-w * 0.06, 0.);
    pieces.push(molten_patch(w * 0.05, [-w * 0.06, top - 0.1, 0.]));
    let mut strips = vec![];
    for j in 0..3 {
        let a0 = (j as f64 - 1.) * 28. + s.next(-6., 6.);
        let points: Vec<[f64; 4]> = (0..=10)
            .map(|n| {
                let f = n as f64 / 10.;
                let a = a0 + wob(j as f64 * 3. + f * 4.) * 10. * f;
                let [x, z] = round(r * (0.1 + f * 0.98), a);
                [x, face(x, z) + 0.15, z, (0.9 + f * 1.6) * scale]
            })
            .collect();
        let [ex, _, ez, _] = *points.last().unwrap();
        pieces.push(molten_patch(1.6 * scale, [ex * 1.04, 0.12, ez * 1.04]));
        strips.push(points);
    }
    pieces.push(molten_run([w * 1.1, h * 1.2, w * 1.1], [0., 0., 0.], strips, 0.6));
    // Lumps tumbled down round its foot, a few still glowing where the streams end.
    for i in 0..6 {
        let a = i as f64 * 60. + s.next(-20., 20.);
        let [x, z] = round(r * s.next(0.95, 1.2), a);
        let c = s.next(1.0, 2.6) * scale;
        let paint = if x > r * 0.5 && i % 2 == 0 {
            Paint::Molten
        } else if x > 0. {
            Paint::Basalt
        } else {
            RUST
        };
        pieces.push(dodecahedron([c, c * 0.7, c], [x, c * 0.25, z], paint).turned([
            s.next(0., 360.),
            s.next(-20., 20.),
            0.,
        ]));
    }
    pieces.extend([
        embers([r, h * 0.6, r], [r * 0.5, h * 0.5, 0.], 8 + k as u32 * 4),
        plume(
            [3. * scale, h * 0.8, 3. * scale],
            [-w * 0.06, top + h * 0.4, 0.],
            STEAM,
            [1.5, 5.],
            0.3,
        ),
        plume(
            [4. * scale, h * 0.5, 6. * scale],
            [r * 0.9, h * 0.3, 0.],
            SMOKE,
            [2., 6.],
            0.25,
        ),
    ]);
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

/// A spot in a clump `[rx, rz]` across: thick at its core, a third of the way in from -x, and
/// thinning out in a tail to +x.
fn clump(s: &mut Steady, [rx, rz]: [f64; 2]) -> [f64; 2] {
    let u = s.next(0., 1.).powf(1.7);
    let (sn, c) = s.next(0., TAU).sin_cos();
    let stretch = if c > 0. { 1.4 } else { 0.6 };
    [-rx * 0.3 + c * u * rx * stretch, sn * u * rz]
}

/// The yaw that turns a piece's x toward `[dx, dz]`.
fn yaw_to([dx, dz]: [f64; 2]) -> f64 {
    (-dz).atan2(dx).to_degrees()
}

/// `[lx, lz]` in a frame turned `yaw` degrees, as a piece turned that much has it.
fn spun([lx, lz]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [lx * c + lz * s, -lx * s + lz * c]
}

/// A curl of shaving at `[x, z]` lying along `yaw`: `turns` loops `rr` round, `long` long.
fn curl([x, z]: [f64; 2], yaw: f64, rr: f64, long: f64, turns: f64) -> Tube {
    let n = (turns * 8.).round() as usize;
    let (s, c) = yaw.to_radians().sin_cos();
    let (d, across) = ([c, -s], [s, c]);
    tube(
        (0..=n)
            .map(|j| {
                let f = j as f64 / n as f64;
                let along = (f - 0.5) * long;
                let (sa, ca) = (f * turns * TAU).sin_cos();
                [
                    x + d[0] * along + across[0] * ca * rr,
                    rr + 0.02 + sa * rr,
                    z + d[1] * along + across[1] * ca * rr,
                    0.018,
                ]
            })
            .collect(),
    )
}

/// Slag splattered on the floor where a pour slopped over: dribs and teardrops of it gone hard,
/// pointing away from where it fell, a few rusting, on a sooty stain fading into the floor; 1
/// small, 2 and 3 wider and thicker.
fn slag_splatter(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [8, 12, 16][k - 1];
    let reach = [1.2, 1.8, 2.4][k - 1];
    let mut pieces = vec![sphere([reach * 1.1, 0.1, reach * 0.75], [-reach * 0.3, 0., 0.], SOOT).mark()];
    for i in 0..n {
        let [x, z] = clump(s, [reach, reach * 0.6]);
        let near = (1. - ((x + reach * 0.3).hypot(z) / reach)).max(0.);
        let c = (s.next(0.14, 0.3) * (0.6 + near * 0.8)).max(0.1);
        let paint = match i % 5 {
            0 => Paint::Rusty,
            1 | 3 => Paint::Basalt,
            _ => Paint::Crust,
        };
        pieces.push(
            sphere([c * 1.6, s.next(0.1, 0.16), c], [x, 0., z], paint).turned([
                yaw_to([x + reach * 0.3, z]),
                0.,
                0.,
            ]),
        );
    }
    pieces
}

/// Rivets and bolts spilt on the floor: 1 a rusty tray of rivets knocked so they spray off one
/// side, 2 rusty bolts and nuts beside a bent bracket they came out of, a few still bright.
fn rivets_and_bolts(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut shanks = vec![];
    if k == 1 {
        pieces.extend([
            cuboid([0.6, 0.12, 0.4], [-0.45, 0.06, 0.], Paint::Rusty).turned([12., 0., 0.]),
            cuboid([0.5, 0.1, 0.3], [-0.45, 0.11, 0.], Paint::Rusty)
                .turned([12., 0., 0.])
                .hole(),
            sphere([0.42, 0.12, 0.26], [-0.45, 0.09, 0.], Paint::Worn).turned([12., 0., 0.]),
        ]);
        for i in 0..14 {
            let [x, z] = clump(s, [1.1, 0.6]);
            let x = x.abs() * 0.9;
            let paint = if i % 4 == 0 { Paint::Worn } else { Paint::Rusty };
            pieces.push(sphere([0.12, 0.1, 0.12], [x, 0.05, z], paint));
            let [dx, dz] = spun([0.16, 0.], s.next(0., 360.));
            shanks.push(tube(vec![[x, 0.08, z, 0.03], [x + dx, 0.03, z + dz, 0.03]]));
        }
        pieces.push(tubes(&shanks, Paint::Rusty, Section::POLE));
    } else {
        pieces.extend([
            cuboid([0.7, 0.1, 0.25], [-0.5, 0.05, -0.1], Paint::Rusty).turned([25., 0., 0.]),
            cuboid([0.1, 0.35, 0.25], [-0.82, 0.17, 0.05], Paint::Rusty).turned([25., 0., -12.]),
        ]);
        for i in 0..8 {
            let [x, z] = clump(s, [1., 0.6]);
            let yaw = s.next(0., 360.);
            let paint = if i % 3 == 0 { Paint::Steel } else { Paint::Rusty };
            pieces.push(cuboid([0.13, 0.1, 0.13], [x, 0.065, z], paint).turned([yaw, 0., 0.]));
            let [dx, dz] = spun([0.35, 0.], yaw);
            shanks.push(tube(vec![[x, 0.07, z, 0.035], [x + dx, 0.035, z + dz, 0.035]]));
        }
        pieces.push(tubes(&shanks, Paint::Worn, Section::POLE));
        for _ in 0..6 {
            let [x, z] = clump(s, [1.2, 0.7]);
            pieces.push(
                post(0.14, 0.1, [x + 0.2, 0.05, z], Paint::Rusty)
                    .with("sides", json!(6))
                    .turned([s.next(0., 60.), 0., 0.]),
            );
        }
    }
    pieces
}

/// Iron filings and shavings where metal was filed and turned: 1 a dark heap with lesser heaps
/// round it and curls of shaving, bright and rusting; 2 a long swept drift of them, a worn file
/// left at its end.
fn iron_filings(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let (heaps, curls) = if k == 1 { (4, 8) } else { (4, 12) };
    for i in 0..heaps {
        let (at, size) = if k == 1 {
            let [x, z] = if i == 0 { [-0.2, 0.] } else { clump(s, [0.9, 0.6]) };
            let w = if i == 0 { 0.9 } else { s.next(0.25, 0.45) };
            ([x, 0., z], [w, 0.16, w * 0.8])
        } else {
            let x = -1.2 + i as f64 * 0.65;
            let w = 0.9 - i as f64 * 0.15;
            ([x, 0., s.next(-0.1, 0.1)], [w, 0.14, w * 0.45])
        };
        pieces.push(sphere(size, at, FILINGS).turned([s.next(-15., 15.), 0., 0.]));
    }
    let mut bright = vec![];
    let mut rusty = vec![];
    for i in 0..curls {
        let [x, z] = if k == 1 {
            clump(s, [1.1, 0.7])
        } else {
            [s.next(-1.4, 1.2), s.next(-0.35, 0.35)]
        };
        let c = curl(
            [x, z],
            s.next(0., 360.),
            s.next(0.05, 0.09),
            s.next(0.15, 0.35),
            s.next(1.5, 3.),
        );
        if i % 3 == 0 { rusty.push(c) } else { bright.push(c) }
    }
    pieces.push(tubes(&bright, Paint::Steel, Section::POLE));
    pieces.push(tubes(&rusty, RUST, Section::POLE));
    if k == 2 {
        pieces.extend([
            cuboid([0.8, 0.1, 0.12], [1.2, 0.05, 0.45], Paint::Steel).turned([20., 0., 0.]),
            tubes(
                &[tube(vec![[1.58, 0.06, 0.31, 0.05], [1.9, 0.07, 0.2, 0.06]])],
                Paint::DarkWood,
                Section::POLE,
            ),
        ]);
    }
    pieces
}

/// Coal spilt off a shovel: lumps thick at one end and thinning out, small ones and big, on a
/// smear of black dust staining the floor; 2 is wider, with a second smear where it was trodden.
fn coal_scatter(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [10, 16][k - 1];
    let reach = [1., 1.6][k - 1];
    let mut pieces = vec![sphere([reach * 1.3, 0.1, reach * 0.8], [-reach * 0.3, 0., 0.], SOOT).mark()];
    if k == 2 {
        pieces.push(
            sphere([1.2, 0.1, 0.5], [1.3, 0., 0.45], SOOT)
                .turned([-30., 0., 0.])
                .mark(),
        );
    }
    for i in 0..n {
        let [x, z] = clump(s, [reach, reach * 0.6]);
        let near = (1. - ((x + reach * 0.3).hypot(z) / reach)).max(0.);
        let c = (s.next(0.15, 0.32) * (0.7 + near * 0.6)).max(0.15);
        let paint = [Paint::Slate, Paint::Ore, Paint::Char][i % 3];
        pieces.push(
            dodecahedron([c, c * 0.7, c * 0.9], [x, c * 0.25, z], paint).turned([
                s.next(0., 360.),
                s.next(-20., 20.),
                0.,
            ]),
        );
    }
    pieces
}

/// Links of chain laid along `path` ([x, y, z] points, close enough to follow), each `long`
/// long, flat and standing in turn.
fn laid_links(path: &[[f64; 3]], long: f64, t: f64) -> Vec<Tube> {
    let step = long * 0.8;
    let mut links = vec![];
    let mut gone = 0.;
    let mut next = step / 2.;
    for w in path.windows(2) {
        let [a, b] = [w[0], w[1]];
        let seg = (b[0] - a[0]).hypot(b[2] - a[2]);
        while next <= gone + seg {
            let f = (next - gone) / seg;
            let c = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * f);
            let d = [(b[0] - a[0]) / seg, (b[2] - a[2]) / seg];
            let r = long / 2.;
            let flat = links.len().is_multiple_of(2);
            links.push(tube(
                (0..=10)
                    .map(|j| {
                        let (sn, cs) = (j as f64 * TAU / 10.).sin_cos();
                        if flat {
                            [
                                c[0] + d[0] * cs * r - d[1] * sn * r * 0.55,
                                c[1] + t,
                                c[2] + d[1] * cs * r + d[0] * sn * r * 0.55,
                                t,
                            ]
                        } else {
                            [
                                c[0] + d[0] * cs * r,
                                c[1] + t + r * 0.55 + sn * r * 0.55,
                                c[2] + d[1] * cs * r,
                                t,
                            ]
                        }
                    })
                    .collect(),
            ));
            next += step;
        }
        gone += seg;
    }
    links
}

/// A chain left coiled on the floor: 1 a loose rusted coil of two turns with its end trailing
/// off, on its own rust stain; 2 a tighter heap of three turns, oiled from use, a hook at its end.
fn chain_coil(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut path = vec![];
    let (turns, r0, r1, lift) = if k == 1 {
        (1.75, 0.9, 0.45, 0.)
    } else {
        (3., 0.55, 0.45, 0.07)
    };
    let tail = if k == 1 { 2.3 } else { 1.6 };
    path.push([tail, 0., s.next(-0.3, 0.3)]);
    let n = (turns * 24.) as usize;
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let a = f * turns * TAU;
        let r = r0 + (r1 - r0) * f;
        path.push([a.cos() * r, f * turns * lift, a.sin() * r]);
    }
    let links = laid_links(&path, 0.35, 0.035);
    let mut pieces = vec![];
    if k == 1 {
        pieces.push(sphere([1.5, 0.1, 1.2], [0.1, 0., 0.], RUST));
        pieces.push(tubes(&links, Paint::Rusty, Section::POLE));
    } else {
        let end = path[path.len() - 1];
        pieces.push(tubes(&links, Paint::Worn, Section::POLE));
        pieces.push(tubes(
            &[tube(vec![
                [path[0][0], 0.06, path[0][2], 0.05],
                [path[0][0] + 0.35, 0.06, path[0][2], 0.06],
                [path[0][0] + 0.5, 0.07, path[0][2] + 0.15, 0.05],
                [path[0][0] + 0.4, 0.07, path[0][2] + 0.3, 0.04],
            ])],
            Paint::Rusty,
            Section::POLE,
        ));
        pieces.push(sphere([0.5, 0.1, 0.4], [end[0], 0., end[2]], SOOT));
    }
    pieces
}

/// A point on a plate leaning back against a wall at -z: `u` along it, `v` up it from its foot,
/// `out` off its face, its foot at `foot` z, leaning `lean` degrees from upright.
fn on_plate(foot: f64, lean: f64, [u, v, out]: [f64; 3]) -> [f64; 3] {
    let (s, c) = lean.to_radians().sin_cos();
    [u, v * c + out * s, foot - v * s + out * c]
}

/// Rusted iron plates leaning against a wall, their backs to -z: 1 two, 2 three of falling
/// size, each streaked with rust, a row of rivets left along its top and holes punched along its
/// foot, rust flaked off onto the floor in front.
fn rusted_plates(s: &mut Steady, k: usize) -> Vec<Piece> {
    let plates: &[(f64, f64, f64, f64)] = if k == 1 {
        &[(2.2, 2.8, -0.5, 12.), (1.6, 2.0, 0.7, 20.)]
    } else {
        &[(2.6, 3.0, -0.8, 10.), (2.0, 2.4, 0.5, 15.), (1.4, 1.6, 1.4, 24.)]
    };
    let mut pieces = vec![];
    for (i, &(w, h, x, lean)) in plates.iter().enumerate() {
        let top = 0.07 + i as f64 * 0.22;
        let foot = top + h * lean.to_radians().sin();
        let at = |p: [f64; 3]| {
            let [u, y, z] = on_plate(foot, lean, p);
            [x + u, y, z]
        };
        let turn = [0., -lean, 0.];
        pieces.push(cuboid([w, h, 0.1], at([0., h / 2., 0.]), Paint::Rusty).turned(turn));
        for j in 0..2 {
            let u = s.next(-w * 0.35, w * 0.35);
            let long = s.next(0.3, 0.6) * h;
            pieces.push(
                cuboid(
                    [s.next(0.12, 0.28), long, 0.1],
                    at([u, h - long / 2. - 0.1 - j as f64 * 0.2, 0.04]),
                    RUST,
                )
                .turned(turn),
            );
        }
        let rivets: Vec<_> = (0..5)
            .map(|j| {
                let u = (j as f64 / 4. - 0.5) * (w - 0.3);
                let a = at([u, h - 0.15, 0.04]);
                let b = at([u, h - 0.15, 0.1]);
                tube(vec![[a[0], a[1], a[2], 0.05], [b[0], b[1], b[2], 0.04]])
            })
            .collect();
        pieces.push(tubes(&rivets, Paint::Worn, Section::POLE));
        pieces.push(
            post(0.18, 0.3, at([w * 0.3, 0.25, 0.]), Paint::Rusty)
                .turned([0., 90. - lean, 0.])
                .hole(),
        );
    }
    for _ in 0..[4, 5][k - 1] {
        let x = s.next(-1.2, 1.6);
        let z = s.next(0.8, 1.5);
        pieces.push(
            sphere([s.next(0.12, 0.25), 0.1, s.next(0.1, 0.18)], [x, 0.02, z], RUST).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]),
        );
    }
    pieces
}

/// Tongs and a ladle hung on wall hooks, their backs to -z: an iron rail bolted to the wall over
/// a smudge of soot, long tongs hung by their bows from one hook, a ladle from the other, its
/// bowl crusted with slag gone hard, a drib of it run over the lip.
fn tongs_and_ladle() -> Made {
    let hook = |x: f64| {
        tube(vec![
            [x, 4.6, 0.2, 0.045],
            [x, 4.52, 0.45, 0.045],
            [x, 4.68, 0.56, 0.035],
        ])
    };
    let pivot = [-0.5, 3.0, 0.48];
    let arm = |side: f64| {
        tube(vec![
            [-0.5 + side * 0.06, 4.55, 0.47, 0.04],
            [-0.5 + side * 0.1, 4.2, 0.48, 0.045],
            [pivot[0] - side * 0.02, pivot[1], pivot[2], 0.05],
            [-0.5 - side * 0.09, 2.7, 0.48, 0.05],
            [-0.5 - side * 0.04, 2.5, 0.48, 0.04],
        ])
    };
    let pieces = vec![
        sphere([1.3, 2.0, 0.1], [0., 3.7, 0.05], SOOT),
        cuboid([2., 0.25, 0.12], [0., 4.7, 0.16], Paint::Rusty),
        sphere([0.12, 0.12, 0.1], [-0.85, 4.7, 0.24], Paint::Worn),
        sphere([0.12, 0.12, 0.1], [0.85, 4.7, 0.24], Paint::Worn),
        tubes(&[hook(-0.5), hook(0.5)], Paint::Rusty, Section::POLE),
        tubes(&[arm(1.), arm(-1.)], Paint::Iron, Section::POLE),
        sphere([0.12, 0.12, 0.14], pivot, Paint::Worn),
        sphere([0.18, 0.15, 0.14], [-0.5, 2.55, 0.48], Paint::Crust),
        // The ladle: a ring over the hook, its handle down to the bowl hung below.
        tubes(
            &[tube(vec![
                [0.5, 4.62, 0.38, 0.04],
                [0.5, 4.5, 0.48, 0.045],
                [0.52, 3.6, 0.42, 0.05],
                [0.55, 3.0, 0.4, 0.05],
            ])],
            Paint::Iron,
            Section::POLE,
        ),
        post(0.62, 0.35, [0.6, 2.78, 0.48], Paint::Rusty).tapered(1.35),
        post(0.55, 0.3, [0.6, 2.9, 0.48], Paint::Rusty).hole(),
        post(0.62, 0.12, [0.6, 2.82, 0.48], Paint::Crust),
        tubes(
            &[tube(vec![
                [0.95, 2.95, 0.5, 0.05],
                [0.98, 2.8, 0.52, 0.04],
                [0.94, 2.62, 0.52, 0.035],
            ])],
            Paint::Crust,
            Section::POLE,
        ),
    ];
    made("tongs and ladle on a hook", pieces).first(&[Paint::Rusty, Paint::Iron, Paint::Crust])
}

/// A hammer and tongs dropped on the floor mid-job: a hand hammer with a leather-wrapped grip
/// and a face mushroomed from use, the tongs lying open across from it still gripping a cooled
/// bar, flakes of scale knocked off round it.
fn dropped_hammer_and_tongs() -> Made {
    let mut s = Steady::named("foundry/dropped hammer and tongs");
    let pivot = [0.2, 0.05, 0.65];
    let mut pieces = vec![
        tubes(
            &[tube(vec![[-0.7, 0.06, 0.1, 0.05], [0.38, 0.07, 0., 0.055]])],
            Paint::Wood,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![[-0.72, 0.06, 0.1, 0.062], [-0.35, 0.065, 0.07, 0.062]])],
            OLD_LEATHER,
            Section::POLE,
        ),
        cuboid([0.2, 0.2, 0.46], [0.44, 0.1, 0.], Paint::Iron).turned([5., 0., 0.]),
        zrod(0.24, 0.1, [0.45, 0.12, 0.27], Paint::Worn),
        tubes(
            &[
                tube(vec![
                    [-0.8, 0.04, 0.95, 0.04],
                    [pivot[0], pivot[1], pivot[2], 0.05],
                    [0.5, 0.05, 0.56, 0.05],
                ]),
                tube(vec![
                    [-0.75, 0.04, 0.4, 0.04],
                    [pivot[0], pivot[1], pivot[2], 0.05],
                    [0.5, 0.05, 0.72, 0.05],
                ]),
            ],
            Paint::Iron,
            Section::POLE,
        ),
        sphere([0.12, 0.12, 0.12], [pivot[0], 0.07, pivot[2]], Paint::Worn),
        cuboid([0.7, 0.12, 0.12], [0.75, 0.06, 0.64], Paint::Crust).turned([-4., 0., 0.]),
    ];
    for _ in 0..5 {
        let x = s.next(0.6, 1.3);
        let z = s.next(0.35, 1.0);
        pieces.push(sphere([s.next(0.1, 0.16), 0.1, 0.1], [x, 0.02, z], SOOT).turned([
            s.next(0., 360.),
            0.,
            0.,
        ]));
    }
    made("dropped hammer and tongs", pieces)
}

/// A sooty quench bucket: a stave bucket blackened round its foot, two rusty bands, dark water
/// inside with a bar left standing in it, still steaming, its handle dropped to one side, water
/// slopped on the floor by it.
fn quench_bucket() -> Made {
    let water = |radius: f64, at: [f64; 3]| {
        Piece::new(
            "flowingSurface",
            [radius * 2., 0.1, radius * 2.],
            at,
            Paint::Water,
        )
        .with("surface", json!("water"))
        .with("patch", json!({"radius": radius, "out": 0.05, "swirl": 0.05}))
    };
    let pieces = vec![
        post(1.1, 1.1, [0., 0.55, 0.], Paint::DarkWood)
            .tapered(1.12)
            .wearing(Material::Planks, 0.6),
        post(1.13, 0.5, [0., 0.25, 0.], SOOT).tapered(1.06),
        post(1.18, 0.12, [0., 0.3, 0.], Paint::Rusty),
        post(1.27, 0.12, [0., 0.95, 0.], Paint::Rusty),
        post(0.98, 1.0, [0., 0.65, 0.], Paint::DarkWood).hole(),
        water(0.47, [0., 0.92, 0.]),
        tubes(
            &[tube(vec![[0.1, 0.5, 0.1, 0.05], [0.5, 1.42, -0.2, 0.05]])],
            Paint::Iron,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [-0.6, 1.0, 0., 0.03],
                [-0.42, 1.04, 0.45, 0.03],
                [0., 1.07, 0.64, 0.03],
                [0.42, 1.04, 0.45, 0.03],
                [0.6, 1.0, 0., 0.03],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        cuboid([0.1, 0.2, 0.12], [-0.62, 0.98, 0.], Paint::Rusty),
        cuboid([0.1, 0.2, 0.12], [0.62, 0.98, 0.], Paint::Rusty),
        sphere([1.3, 0.1, 0.9], [0.8, 0., 0.5], WET).turned([25., 0., 0.]),
        water(0.4, [0.85, 0.06, 0.5]),
        plume([0.8, 1.2, 0.8], [0., 1.6, 0.], STEAM, [0.2, 0.8], 0.3),
    ];
    made("sooty quench bucket", pieces).first(&[Paint::DarkWood, Paint::Rusty, Paint::Worn])
}

/// A broken mould: the bottom half of a sand mould in its wooden box, the hollow of a wheel
/// pressed in its sand and a channel run to it, the top half tipped off and split in two beside
/// it, the cast wheel lying where it was knocked out with its sprue still on, sand spilt about.
fn broken_mould() -> Made {
    let mut s = Steady::named("foundry/broken mould");
    let mut pieces = vec![
        cuboid([1.6, 0.5, 1.2], [0., 0.25, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([1.45, 0.1, 1.05], [0., 0.47, 0.], SAND),
        post(0.7, 0.2, [0.05, 0.5, 0.], SAND).hole(),
        cuboid([0.5, 0.14, 0.14], [0.55, 0.5, 0.], SAND).hole(),
        cuboid([0.75, 0.45, 1.2], [1.35, 0.38, 0.2], Paint::Wood)
            .turned([8., 0., 78.])
            .wearing(Material::Boards, 1.),
        cuboid([0.7, 0.45, 1.1], [1.75, 0.24, -0.6], Paint::Wood)
            .turned([-25., 12., 85.])
            .wearing(Material::Boards, 1.),
        cuboid([0.1, 0.38, 1.0], [1.58, 0.38, 0.2], SAND).turned([8., 0., 78.]),
        post(0.7, 0.15, [-1.1, 0.075, 0.6], Paint::Rusty).turned([0., 0., 4.]),
        post(0.25, 0.16, [-1.1, 0.1, 0.6], Paint::Crust),
        rod(0.14, 0.35, [-0.62, 0.07, 0.75], Paint::Crust, -20., 0.),
        dodecahedron([0.18, 0.12, 0.15], [-1.45, 0.06, 0.95], Paint::Crust),
    ];
    for (i, (x, z, w)) in [(0.95, 0.65, 0.9), (-0.7, -0.5, 0.6), (0.4, 1.0, 0.5)]
        .into_iter()
        .enumerate()
    {
        pieces.push(sphere([w, 0.14, w * 0.6], [x, 0., z], SAND).turned([i as f64 * 50., 0., 0.]));
    }
    for _ in 0..5 {
        let c = s.next(0.15, 0.22);
        pieces.push(dodecahedron(
            [c, c * 0.7, c],
            [s.next(-0.9, 1.4), c * 0.25, s.next(-0.9, 1.1)],
            SAND,
        ));
    }
    made("broken mould", pieces).first(&[Paint::Wood, SAND, Paint::Rusty])
}

/// A glove at `[x, z]` turned `yaw`: a palm and fingers, a gauntlet cuff, the fingers curled up
/// when it was pulled off hot.
fn glove([x, z]: [f64; 2], yaw: f64, curled: bool) -> Vec<Piece> {
    let p = |lx: f64, y: f64, lz: f64, r: f64| {
        let [dx, dz] = spun([lx, lz], yaw);
        [x + dx, y, z + dz, r]
    };
    let fingers: Vec<_> = [-0.1, -0.035, 0.035, 0.1]
        .iter()
        .enumerate()
        .map(|(i, &lz)| {
            let reach = 0.22 + [0., 0.03, 0.02, -0.03][i];
            if curled {
                tube(vec![
                    p(0.15, 0.06, lz, 0.04),
                    p(0.15 + reach * 0.6, 0.12, lz, 0.035),
                    p(0.15 + reach * 0.5, 0.22, lz, 0.03),
                ])
            } else {
                tube(vec![
                    p(0.15, 0.05, lz, 0.045),
                    p(0.15 + reach, 0.07, lz * 1.3, 0.035),
                ])
            }
        })
        .chain([tube(vec![p(0.02, 0.05, 0.14, 0.05), p(0.15, 0.07, 0.28, 0.035)])])
        .collect();
    let [cx, cz] = spun([-0.3, 0.], yaw);
    vec![
        sphere([0.38, 0.12, 0.3], [x, 0.06, z], Paint::Leather).turned([yaw, 0., 0.]),
        tubes(&fingers, OLD_LEATHER, Section::POLE),
        rod(0.3, 0.34, [x + cx, 0.14, z + cz], Paint::Leather, yaw, 0.).tapered(1.25),
    ]
}

/// A forge hand's cast-offs on the floor: a pair of leather gauntlets, one lying flat and one
/// curled as it was pulled off, scorched dark at the fingers, beside a soot-black rag balled up
/// on a smudge of soot.
fn soot_rag_and_gloves() -> Made {
    let mut pieces = glove([-0.4, 0.2], 20., false);
    pieces.extend(glove([0.15, -0.3], 150., true));
    pieces.extend([
        sphere([1.0, 0.1, 0.7], [0.6, 0., 0.35], SOOT),
        dodecahedron([0.45, 0.22, 0.4], [0.6, 0.1, 0.35], RAG).turned([30., 10., 0.]),
        dodecahedron([0.35, 0.2, 0.3], [0.8, 0.1, 0.45], RAG).turned([75., -8., 5.]),
        cuboid([0.3, 0.1, 0.22], [0.9, 0.05, 0.15], RAG).turned([-20., 0., 6.]),
        cuboid([0.25, 0.1, 0.3], [0.4, 0.04, 0.55], SOOT).turned([40., 0., 0.]),
    ]);
    made("soot rag and gloves", pieces)
}

/// A valve and a gauge on a wall, their backs to -z: an iron pipe down the wall into the floor,
/// strapped to it, a valve on it with a wheel whose red paint has worn off its spokes, a pressure
/// gauge on a branch with its needle stuck past the red, rust run down the wall below them.
fn valve_and_gauge() -> Made {
    let spokes: Vec<_> = [0., 90.]
        .iter()
        .map(|&a| {
            let [dx, dy] = round(0.42, a);
            tube(vec![[-dx, 3.6 - dy, 1.15, 0.05], [dx, 3.6 + dy, 1.15, 0.05]])
        })
        .collect();
    let rim = tube(
        (0..=16)
            .map(|i| {
                let [dx, dy] = round(0.45, i as f64 * 22.5);
                [dx, 3.6 + dy, 1.15, 0.05]
            })
            .collect(),
    );
    let [rx, ry] = round(0.17, 40.);
    let [nx, ny] = round(0.19, -25.);
    let pieces = vec![
        tubes(
            &[tube(vec![
                [0., 0., 0.3, 0.2],
                [0., 6.0, 0.3, 0.2],
                [0., 6.4, 0.15, 0.2],
                [0., 6.5, 0., 0.2],
            ])],
            Paint::Rusty,
            Section::POLE,
        ),
        cuboid([0.55, 0.15, 0.5], [0., 1.6, 0.25], Paint::Worn),
        cuboid([0.55, 0.15, 0.5], [0., 5.4, 0.25], Paint::Worn),
        cuboid([0.55, 0.6, 0.55], [0., 3.6, 0.35], Paint::Rusty),
        zrod(0.3, 0.35, [0., 3.6, 0.75], Paint::Worn),
        zrod(0.1, 0.3, [0., 3.6, 1.0], Paint::Steel),
        tubes(&[rim], FADED_RED, Section::POLE),
        tubes(&spokes, Paint::Worn, Section::POLE),
        tubes(
            &[tube(vec![[0.15, 4.8, 0.3, 0.06], [0.75, 4.8, 0.3, 0.06]])],
            Paint::Worn,
            Section::POLE,
        ),
        zrod(0.6, 0.15, [0.75, 4.8, 0.4], Paint::Bronze),
        zrod(0.48, 0.1, [0.75, 4.8, 0.45], DIAL),
        cuboid([0.14, 0.1, 0.1], [0.75 + rx, 4.8 + ry, 0.47], FADED_RED).turned([0., 0., 40. - 90.]),
        tubes(
            &[tube(vec![
                [0.75, 4.8, 0.5, 0.025],
                [0.75 + nx, 4.8 + ny, 0.56, 0.025],
            ])],
            Paint::Iron,
            Section::POLE,
        ),
        sphere([0.1, 0.1, 0.1], [0.75, 4.8, 0.53], Paint::Iron),
        cuboid([0.18, 2.4, 0.1], [0.24, 2.1, 0.05], RUST),
        cuboid([0.12, 1.2, 0.1], [0.68, 3.95, 0.05], RUST),
        sphere([0.7, 0.1, 0.45], [0.25, 0., 0.4], RUST),
    ];
    made("valve and gauge on a wall", pieces).first(&[Paint::Rusty, Paint::Worn, Paint::Bronze])
}

/// A dripping pipe, its back to -z: an iron pipe out of the wall and bent down, burst at its
/// coupling, a drop hanging off it and more falling into a rippling puddle on a dark wet stain,
/// the wall under its flange streaked with wet and rust.
fn dripping_pipe() -> Made {
    let pieces = vec![
        tubes(
            &[tube(vec![
                [0., 5.3, 0., 0.18],
                [0., 5.3, 0.55, 0.18],
                [0., 5.15, 0.78, 0.18],
                [0., 4.6, 0.8, 0.18],
            ])],
            Paint::Rusty,
            Section::POLE,
        ),
        zrod(0.6, 0.12, [0., 5.3, 0.06], Paint::Worn),
        post(0.44, 0.15, [0., 4.62, 0.8], Paint::Iron),
        sphere([0.12, 0.18, 0.12], [0., 4.45, 0.8], DROP),
        Piece::new("cloud", [0.2, 4.2, 0.2], [0., 2.3, 0.8], DROP)
            .with("puff", json!("mote"))
            .with("count", json!(3))
            .with("cycle", json!(0.9))
            .with("motion", json!("fall"))
            .with("sizes", json!([0.1, 0.08]))
            .with("opacity", json!(0.8)),
        sphere([0.5, 3.6, 0.1], [0.05, 3.4, 0.05], WET),
        cuboid([0.2, 2.0, 0.1], [0.15, 4.1, 0.06], RUST),
        sphere([2.0, 0.1, 1.6], [0., 0., 0.85], WET),
        sphere([1.1, 0.12, 0.8], [0.15, 0., 0.8], RUST),
        Piece::new("flowingSurface", [1.6, 0.1, 1.6], [0., 0.07, 0.85], Paint::Water)
            .with("surface", json!("water"))
            .with("patch", json!({"radius": 0.8, "out": 0.3, "swirl": 0.})),
    ];
    made("dripping pipe", pieces).first(&[Paint::Rusty, Paint::Worn, Paint::Water])
}

/// A worker's lunch pail left on the floor: a dented tin pail with a dingy cloth spilling out
/// of it, its lid off beside it and its handle dropped back, a heel of bread half eaten, an
/// apple core gone brown, and a tin cup knocked over in its own spill, crumbs about.
fn lunch_pail() -> Made {
    let cloth = Paint::Fixed("#b4a88a");
    let mut pieces = vec![
        post(0.6, 0.55, [0., 0.275, 0.], Paint::Worn)
            .tapered(0.92)
            .turned([0., 3., 2.]),
        sphere([0.22, 0.22, 0.15], [-0.18, 0.25, 0.28], Paint::Worn).hole(),
        post(0.64, 0.1, [0., 0.52, 0.], Paint::Rusty),
        post(0.52, 0.45, [0., 0.58, 0.], Paint::Worn).hole(),
        sphere([0.5, 0.2, 0.45], [0.05, 0.53, 0.05], cloth),
        cuboid([0.25, 0.25, 0.1], [0.32, 0.45, 0.05], cloth).turned([90., 0., 15.]),
        post(0.62, 0.1, [0.6, 0.06, -0.35], Paint::Worn).turned([0., 6., 0.]),
        post(0.12, 0.1, [0.6, 0.14, -0.35], Paint::Rusty),
        tubes(
            &[tube(vec![
                [-0.31, 0.5, 0., 0.022],
                [-0.22, 0.6, -0.25, 0.022],
                [0., 0.64, -0.33, 0.022],
                [0.22, 0.6, -0.25, 0.022],
                [0.31, 0.5, 0., 0.022],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        sphere([0.4, 0.22, 0.28], [0.6, 0.11, 0.35], Paint::Food).turned([30., 0., 0.]),
        cuboid([0.1, 0.17, 0.24], [0.78, 0.09, 0.25], Paint::Fixed("#d8c49a")).turned([30., 0., 0.]),
        post(0.1, 0.16, [0.2, 0.08, 0.55], Paint::Fixed("#b89660")),
        sphere([0.14, 0.1, 0.14], [0.2, 0.17, 0.55], Paint::Fixed("#7a2a22")),
        sphere([0.14, 0.1, 0.14], [0.2, 0.03, 0.55], Paint::Fixed("#7a2a22")),
        rod(0.25, 0.3, [-0.55, 0.125, 0.4], Paint::Worn, 35., 0.),
        tubes(
            &[tube(vec![
                [-0.55, 0.2, 0.55, 0.02],
                [-0.5, 0.3, 0.6, 0.02],
                [-0.45, 0.2, 0.62, 0.02],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        sphere([0.4, 0.1, 0.25], [-0.72, 0., 0.6], WET).turned([35., 0., 0.]),
    ];
    for (x, z) in [(0.85, 0.5), (0.45, 0.7), (0.95, 0.15)] {
        pieces.push(dodecahedron([0.1, 0.1, 0.1], [x, 0.04, z], Paint::Food));
    }
    made("worker's lunch pail", pieces)
}

/// Lumps of slag still glowing from the last tap, their dark crust split so the hot metal shows
/// through, a few gone cold among them, on a scorch staining the floor, embers lifting off them.
fn glowing_slag() -> Made {
    let mut s = Steady::named("foundry/glowing slag lumps");
    let mut pieces = vec![sphere([2.4, 0.1, 1.5], [-0.3, 0., 0.], Paint::Char).mark()];
    for i in 0..10 {
        // Spread on a sunflower spiral so no two lumps sit in one another, longer to +x.
        let r = 0.3 * (i as f64 + 0.5).sqrt();
        let (sa, ca) = (i as f64 * 2.4 + s.next(-0.2, 0.2)).sin_cos();
        let x = -0.3 + r * ca * if ca > 0. { 1.4 } else { 0.8 };
        let z = r * sa * 0.75;
        let c = s.next(0.3, 0.5);
        let at = [x, c * 0.15, z];
        let turn = [s.next(0., 360.), s.next(-20., 20.), 0.];
        if i < 7 {
            pieces.push(dodecahedron([c, c * 0.6, c], at, Paint::Crust).turned(turn));
            pieces.push(
                dodecahedron([c * 0.78, c * 0.72, c * 0.78], at, Paint::Molten).turned([
                    turn[0] + 36.,
                    -turn[1],
                    0.,
                ]),
            );
        } else {
            pieces.push(dodecahedron([c, c * 0.7, c], at, Paint::Basalt).turned(turn));
        }
    }
    pieces.push(embers([1.8, 1.5, 1.2], [0., 1., 0.], 5));
    made("glowing slag lumps", pieces)
}
