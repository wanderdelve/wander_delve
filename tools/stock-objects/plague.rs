//! What dresses a plague-struck city's cellars, a necropolis, an embalmer's workrooms or a mad
//! surgeon's laboratory: pools of glowing slime in broken flagstones, a slime vat, a plague
//! cauldron over green fire, specimen tanks whole and broken, an operating slab, a body cart,
//! a meat hook rack, an ossuary shelf, a run of burial niches, spirit braziers burning green or
//! pale blue, marked barrels, a gibbet cage of bones and a shrouded pile of the dead. Its small
//! dressing: spilled vials, dead rats, slime dripping from the ceiling, flies, sealed jars, bloody
//! bandages, a surgeon's tray, an apron on a hook, a bucket of offal, a ledger of the dead, a
//! beaked mask, a mortar of herbs, a boarded window marked with a cross and a gravedigger's shovel.
//!
//! Every object with slime in it puts slime and grime first, in that order, so a placement can
//! turn the slime another sickly colour, and its flowing surfaces name grime by its place.

use crate::arcane::chain;
use crate::kit::*;
use crate::remains::skull;
use serde_json::{Value, json};
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "plague";

/// Where grime sits in the palette of an object that puts slime and grime first.
const GRIME_AT: u32 = 1;

const SLIME_LIGHT: &str = "#8cf060";
const GREEN_FIRE: &str = "#62f070";
const BLUE_FIRE: &str = "#a8dcff";
const SICK_SMOKE: Paint = Paint::Fixed("#8a9a6a");
const BUBBLE: Paint = Paint::Fixed("#b8f070");
const FLIES: Paint = Paint::Fixed("#2a2622");
/// A dark shape seen through a specimen tank's liquid.
const SHADOW: Paint = Paint::Fixed("#2a3026");
/// A corpse's sallow skin.
const SALLOW: Paint = Paint::Fixed("#b8b49a");

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for (m, d) in set(NAME, "slime pool", 3, |s, k| slime_pool(s, POOLS[k - 1]))
        .into_iter()
        .zip(POOLS)
    {
        all.push(
            slimy(m)
                .with("light", glow(SLIME_LIGHT, d * 2. + 10., 0.9, [0., 1., 0.]))
                .walk_through()
                .low_blocking()
                .tagged(&["slime", "plague", "pool", "floor", "light"]),
        );
    }
    all.push(
        slimy(slime_vat())
            .with("light", glow(SLIME_LIGHT, 24., 1., [0., 7.5, 0.]))
            .tagged(&["slime", "plague", "vat", "lab", "light"]),
    );
    all.push(
        slimy(plague_cauldron())
            .with("light", flicker(GREEN_FIRE, 26., 1.2, [0., 2.5, 0.]))
            .tagged(&["slime", "plague", "cauldron", "fire", "lab", "light"]),
    );
    for (k, m) in set(NAME, "specimen tank", 2, specimen_tank)
        .into_iter()
        .enumerate()
    {
        let strength = if k == 0 { 1.0 } else { 0.4 };
        all.push(
            slimy(m)
                .with("light", glow(SLIME_LIGHT, 18., strength, [0., 4.5, 0.]))
                .tagged(&["glass", "plague", "tank", "lab", "light"]),
        );
    }
    all.push(operating_slab().tagged(&["table", "plague", "lab", "surgery"]));
    all.push(
        body_cart()
            .with("light", flicker("#ffc070", 16., 0.8, [-3.2, 6.6, 1.9]))
            .tagged(&["cart", "plague", "corpse", "light"]),
    );
    all.push(meat_hook_rack().tagged(&["hooks", "plague", "butcher", "chain"]));
    all.push(ossuary_shelf().tagged(&["bones", "skull", "necropolis", "crypt", "wall", "built-in"]));
    all.push(burial_niches().repeating([0., 0., NICHES_FT]).tagged(&[
        "tomb",
        "necropolis",
        "crypt",
        "wall",
        "corpse",
        "built-in",
    ]));
    for (m, hex) in set(NAME, "spirit brazier", 2, |s, k| spirit_brazier(s, FIRES[k - 1]))
        .into_iter()
        .zip(FIRES)
    {
        all.push(
            m.first(&[Paint::Iron, Paint::Worn, Paint::Coals])
                .with("light", flicker(hex, 30., 1.2, [0., 6.2, 0.]))
                .see_through()
                .tagged(&["brazier", "fire", "spirit", "necropolis", "plague", "light"]),
        );
    }
    for (k, m) in set(NAME, "plague barrels", 2, plague_barrels)
        .into_iter()
        .enumerate()
    {
        all.push(if k == 0 {
            m.first(&[Paint::RedWood, Paint::Worn, Paint::Red])
                .tagged(&["barrel", "plague", "storage"])
        } else {
            slimy(m).tagged(&["barrel", "plague", "storage", "slime"])
        });
    }
    all.push(bone_cage().tagged(&["cage", "bones", "plague", "hanging", "chain"]));
    all.push(shrouded_pile().tagged(&["corpse", "plague", "cloth"]));
    all.extend(small());
    all
}

/// An object with slime in it: slime and grime first.
fn slimy(m: Made) -> Made {
    let mut first = vec![Paint::Slime, Paint::Grime];
    first.extend(
        m.first
            .iter()
            .filter(|p| !matches!(p, Paint::Slime | Paint::Grime)),
    );
    m.first(&first)
}

/// A steady glow.
fn glow(hex: &str, radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": hex, "radius": radius.min(150.), "strength": strength, "at": at})
}

/// A flickering firelight.
fn flicker(hex: &str, radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": hex, "motion": "flicker", "radius": radius.min(150.), "strength": strength, "at": at})
}

/// A still patch of slime `radius` across at `at`, scummed with grime toward its rim.
pub fn slime_patch(radius: f64, at: [f64; 3]) -> Piece {
    Piece::new(
        "flowingSurface",
        [radius * 2., 0.1, radius * 2.],
        at,
        Paint::Slime,
    )
    .with("surface", json!("slime"))
    .with("patch", json!({"radius": radius, "out": 0.04, "swirl": 0.05}))
    .with(
        "over",
        json!({"surface": "crust", "color": GRIME_AT, "cover": 0.1, "edges": 0.55, "slow": 0.2, "sharp": 0.55}),
    )
}

/// Slime running along `points` ([x, y, z, width], from the piece's middle `at`), `speed` feet a
/// second; `size` its box.
pub fn slime_run(size: [f64; 3], at: [f64; 3], points: Vec<[f64; 4]>, speed: f64) -> Piece {
    Piece::new("flowingSurface", size, at, Paint::Slime)
        .with("surface", json!("slime"))
        .with("strips", json!([points]))
        .with("speed", json!(speed))
        .with("quicken", json!(1.5))
        .with(
            "over",
            json!({"surface": "crust", "color": GRIME_AT, "edges": 0.3, "slow": 0.2, "sharp": 0.55}),
        )
}

/// Bubbles rising and bursting off slime, through a box `size` at `at`.
fn bubbles(size: [f64; 3], at: [f64; 3], count: u32) -> Piece {
    Piece::new("cloud", size, at, BUBBLE)
        .with("puff", json!("bubble"))
        .with("count", json!(count))
        .with("cycle", json!(2.5))
        .with("motion", json!("rise"))
        .with("sizes", json!([0.25, 0.45]))
        .with("opacity", json!(0.8))
        .with("glow", json!(0.6))
}

/// Coloured fire: `n` tongues from a ring `r` round at `at`, licking up `h`.
fn fire([x, y, z]: [f64; 3], r: f64, h: f64, n: usize, hex: &'static str) -> Piece {
    let w = (r * 0.7).clamp(0.25, 0.6);
    let tongues: Vec<Tube> = (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * TAU;
            let (c, s) = (a.cos() * r, a.sin() * r);
            let k = i as f64 * 5.;
            tube(vec![
                [x + c, y, z + s, w],
                [x + c * 0.85 + wob(k) * 0.15, y + h * 0.4, z + s * 0.85, w * 0.85],
                [
                    x + c * 0.45,
                    y + h * 0.75,
                    z + s * 0.45 + wob(k + 2.) * 0.15,
                    w * 0.45,
                ],
                [x, y + h, z, 0.05],
            ])
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&tongues, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(hex))
        .with("surface", json!("flame"))
        .with("dissolve", json!({"end": 0.5, "edges": 0.7}))
        .with("sway", json!({"reach": 0.3, "speed": 1.6}))
        .with("speed", json!(4.))
        .with("tubes", json!(packed))
}

/// A ring lying flat, `r` round and `t` thick.
fn ring([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                [x + c * r, y, z + s * r, t]
            })
            .collect(),
    )
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A dome `size`, its flat floor at `foot`.
fn dome(size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, y + size[1] / 2., z], paint)
}

/// The pools: how wide each is across its slime, in feet.
const POOLS: [f64; 3] = [4., 8., 12.];

/// A pool of slime sunk in a floor of flagstones, the slabs round it cracked, tipped and some
/// gone, grime staining the floor between them, bubbles rising off it.
fn slime_pool(s: &mut Steady, d: f64) -> Vec<Piece> {
    let r = d / 2.;
    let mut pieces = vec![
        post(d + 3., 0.1, [0., 0., 0.], Paint::Grime).mark(),
        slime_patch(r + 0.3, [0., 0.06, 0.]),
    ];
    let ring_r = r + 0.9;
    let n = ((TAU * ring_r / 1.9).round() as usize).min(24);
    for i in 0..n {
        if i % 5 == 3 {
            continue;
        }
        let a = i as f64 / n as f64 * 360. + s.next(-5., 5.);
        let out = ring_r + s.next(-0.15, 0.3);
        let [x, z] = round(out, a);
        let long = TAU * ring_r / n as f64 * s.next(0.78, 0.92);
        let tip = if i % 4 == 1 {
            s.next(8., 16.)
        } else {
            s.next(-3., 3.)
        };
        pieces.push(
            cuboid([s.next(1.3, 1.7), 0.32, long], [x, 0.08, z], Paint::Stone)
                .turned([-a, s.next(-3., 3.), tip])
                .wearing(Material::Blocks, 2.),
        );
    }
    pieces.push(bubbles([d * 0.8, 2.5, d * 0.8], [0., 1.4, 0.], 6 + d as u32));
    pieces
}

/// A slime vat: a big banded vat of red wood brimming with slime, a ladder up its side and slime
/// dripping down its front to a puddle.
fn slime_vat() -> Made {
    let (d, h) = (7., 6.);
    let mut pieces = vec![
        post(d, h, [0., h / 2. + 0.3, 0.], Paint::RedWood).wearing(Material::Grain, 2.),
        post(d + 0.4, 0.3, [0., 0.15, 0.], Paint::DarkWood),
        tubes(
            &[ring([0., h + 0.32, 0.], d / 2., 0.18)],
            Paint::LightWood,
            Section::POLE,
        ),
        slime_patch(d / 2. - 0.1, [0., h + 0.35, 0.]),
    ];
    for y in [1.1, 3.3, 5.5] {
        pieces.push(post(d + 0.2, 0.6, [0., y, 0.], Paint::Worn));
    }
    // Over the rim at the front and down the side to the floor.
    let r = d / 2. + 0.12;
    pieces.push(slime_run(
        [1.6, h + 0.6, 2.6],
        [0.6, (h + 0.5) / 2., r + 0.6],
        vec![
            [0., h / 2. + 0.1, -1.0, 0.9],
            [0., h / 2. - 0.1, -0.55, 0.8],
            [0., h / 2. - 2., -0.55, 0.55],
            [0., -h / 2. + 0.5, -0.55, 0.5],
            [0., -h / 2. + 0.05, 0.1, 0.8],
            [0., -h / 2. + 0.02, 1.0, 1.2],
        ],
        0.6,
    ));
    pieces.push(slime_patch(0.9, [0.6, 0.06, r + 1.5]));
    // The ladder, leaning on the vat's west side.
    let rails: Vec<Tube> = [-0.75, 0.75]
        .iter()
        .map(|&z| tube(vec![[-r - 1.3, 0., z, 0.14], [-r - 0.15, h + 1.0, z, 0.14]]))
        .collect();
    pieces.push(tubes(&rails, Paint::Weathered, Section::POLE));
    let rungs: Vec<Tube> = (1..7)
        .map(|i| {
            let f = i as f64 / 7.;
            let x = -r - 1.3 + f * 1.15;
            let y = f * (h + 1.0);
            tube(vec![[x, y, -0.75, 0.09], [x, y, 0.75, 0.09]])
        })
        .collect();
    pieces.push(tubes(&rungs, Paint::PaleWood, Section::POLE));
    pieces.push(bubbles([d * 0.7, 2., d * 0.7], [0., h + 1.3, 0.], 10));
    made("slime vat", pieces).first(&[Paint::Slime, Paint::Grime, Paint::RedWood])
}

/// A plague cauldron: a big cast iron pot on stubby legs over a fire of logs burning green, slime
/// bubbling in it and sick smoke rising off it.
fn plague_cauldron() -> Made {
    let mut pieces = vec![
        sphere([5., 4., 5.], [0., 3.2, 0.], Paint::Rusty),
        post(3.8, 2., [0., 5.2, 0.], Paint::Slime).hole(),
        tubes(&[ring([0., 4.5, 0.], 1.95, 0.16)], Paint::Worn, Section::POLE),
        slime_patch(1.85, [0., 4.25, 0.]),
        post(5.2, 0.15, [0., 0.08, 0.], Paint::Ash),
    ];
    for i in 0..3 {
        let [x, z] = round(1.5, i as f64 * 120. + 30.);
        pieces.push(post(0.5, 1.5, [x, 0.75, z], Paint::Rusty).tapered(0.7));
    }
    for x in [-2.45, 2.45] {
        pieces.push(cuboid([0.4, 0.4, 0.8], [x, 4.1, 0.], Paint::Worn));
    }
    for (i, yaw) in [10., 70., 130.].iter().enumerate() {
        pieces.push(rod(
            0.55,
            3.4,
            [0., 0.4 + i as f64 * 0.15, 0.],
            Paint::Bark,
            *yaw,
            0.,
        ));
    }
    pieces.push(sphere([2., 0.4, 2.], [0., 0.35, 0.], Paint::Coals));
    pieces.push(fire([0., 0.3, 0.], 1.5, 2.6, 7, GREEN_FIRE));
    pieces.push(bubbles([3., 1.6, 3.], [0., 5., 0.], 10));
    pieces.push(crate::volcanic::plume(
        [4., 12., 4.],
        [0., 11., 0.],
        SICK_SMOKE,
        [1.5, 6.],
        0.35,
    ));
    made("plague cauldron", pieces).first(&[Paint::Slime, Paint::Grime, Paint::Rusty])
}

/// A specimen tank: a column of glowing liquid held in a dark iron frame on a stepped stone
/// plinth, capped and piped at its top. The first has a dark curled shape floating in it; the
/// second is broken and drained, jagged glass round its foot and shards on the floor.
fn specimen_tank(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (foot, top, r) = (1.8, 7.8, 1.3);
    let mut pieces = vec![
        post(4.4, 0.8, [0., 0.4, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        post(3.8, 0.6, [0., 1.1, 0.], Paint::LightStone),
        post(3.2, 0.4, [0., foot - 0.2, 0.], Paint::Iron),
        post(3.3, 0.5, [0., top + 0.25, 0.], Paint::Iron),
        post(3.4, 0.15, [0., top + 0.55, 0.], Paint::Worn),
        dome([2.4, 0.9, 2.4], [0., top + 0.6, 0.], Paint::Worn),
        post(0.4, 1.4, [0., top + 2., 0.], Paint::Iron),
        rod(0.35, 1.8, [0.9, top + 2.6, 0.], Paint::Iron, 0., 0.),
    ];
    let bars: Vec<Tube> = (0..4)
        .map(|i| {
            let [x, z] = round(r + 0.12, i as f64 * 90. + 45.);
            tube(vec![[x, foot, z, 0.13], [x, top, z, 0.13]])
        })
        .collect();
    pieces.push(tubes(&bars, Paint::Iron, Section::POLE));
    pieces.push(tubes(
        &[
            ring([0., foot + 1.2, 0.], r + 0.1, 0.1),
            ring([0., top - 1.2, 0.], r + 0.1, 0.1),
        ],
        Paint::Worn,
        Section::POLE,
    ));
    if k == 1 {
        let (packed, size, at) =
            wanderdelve_edit::tube_set(&[tube(vec![[0., foot, 0., r], [0., top, 0., r]])], None, None);
        pieces.push(
            Piece::new("flowingSurface", size, at, Paint::Slime)
                .with("surface", json!("slime"))
                .with("speed", json!(0.3))
                .with("dissolve", json!({"edges": 0.35}))
                .with("tubes", json!(packed)),
        );
        // The shape inside: curled up, its head bowed.
        pieces.push(sphere([1.4, 2.2, 1.1], [0., 4.6, 0.], SHADOW).turned([0., 0., 12.]));
        pieces.push(sphere([0.8, 0.85, 0.8], [0.25, 6.1, 0.1], SHADOW));
        pieces.push(tubes(
            &[
                tube(vec![
                    [0.3, 5.4, 0.4, 0.18],
                    [0.5, 4.5, 0.55, 0.16],
                    [0.2, 3.9, 0.5, 0.14],
                ]),
                tube(vec![
                    [-0.2, 3.7, 0.2, 0.22],
                    [0.2, 3.0, 0.3, 0.2],
                    [-0.1, 2.5, 0.1, 0.16],
                ]),
            ],
            SHADOW,
            Section::POLE,
        ));
        pieces.push(bubbles([1.6, 5., 1.6], [0., 5., 0.], 8));
    } else {
        pieces.push(slime_patch(1.1, [0., foot + 0.05, 0.]));
        for i in 0..7 {
            let a = i as f64 / 7. * 360. + s.next(-15., 15.);
            let [x, z] = round(r - 0.05, a);
            let h = s.next(0.5, 2.2);
            pieces.push(
                pyramid([s.next(0.5, 0.9), h, 0.12], [x, foot + h * 0.4, z], Paint::Glass).turned([
                    -a + 90.,
                    0.,
                    s.next(-8., 8.),
                ]),
            );
        }
        for _ in 0..5 {
            let [x, z] = round(s.next(2.6, 4.), s.next(0., 360.));
            let w = s.next(0.4, 0.8);
            pieces.push(pyramid([w, 0.12, w * 0.7], [x, 0.06, z], Paint::Glass).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]));
        }
        pieces.push(slime_patch(1.4, [2.8, 0.06, 1.2]));
    }
    pieces
}

/// An operating slab: a stone slab on two blocks, leather straps with buckles across it, a sheet
/// stained dark draped over its head, and a tray of tools on a stand beside it.
fn operating_slab() -> Made {
    let mut pieces = vec![
        cuboid([7., 0.7, 3.], [0., 2.75, 0.], Paint::Stone).wearing(Material::Blocks, 3.),
        cuboid([7.2, 0.15, 3.2], [0., 3.15, 0.], Paint::LightStone),
    ];
    for x in [-2.3, 2.3] {
        pieces.push(cuboid([1.6, 2.4, 2.2], [x, 1.2, 0.], Paint::Stone).wearing(Material::Blocks, 2.5));
        pieces.push(cuboid([2.1, 0.35, 2.7], [x, 0.18, 0.], Paint::LightStone));
    }
    for x in [-1.2, 0.6, 2.2] {
        pieces.push(cuboid([0.5, 0.95, 3.3], [x, 2.85, 0.], Paint::Leather));
        pieces.push(cuboid([0.42, 0.3, 0.12], [x, 3.0, 1.68], Paint::Worn));
    }
    pieces.push(sphere([2.4, 0.12, 1.4], [1.2, 3.24, 0.1], Paint::Grime));
    // The sheet over the head end, hanging off it.
    pieces.push(cuboid([2.6, 0.14, 3.3], [-2.25, 3.3, 0.], Paint::Cloth).turned([0., 0., 2.]));
    pieces.push(cuboid([0.14, 1.7, 3.3], [-3.6, 2.5, 0.], Paint::Cloth).turned([0., 0., -6.]));
    pieces.push(sphere([1.3, 0.12, 1.0], [-2.0, 3.38, -0.4], Paint::Blood));
    // The tray of tools on its stand.
    pieces.push(post(1.3, 0.2, [0.8, 0.1, 2.9], Paint::Iron));
    pieces.push(post(0.3, 2.7, [0.8, 1.45, 2.9], Paint::Iron));
    pieces.push(cuboid([2.4, 0.15, 1.3], [0.8, 2.85, 2.9], Paint::Worn));
    pieces.push(cuboid([2.5, 0.2, 0.12], [0.8, 2.97, 3.55], Paint::Worn));
    pieces.push(cuboid([1.0, 0.1, 0.22], [0.3, 2.98, 2.7], Paint::Steel).turned([15., 0., 0.]));
    pieces.push(cuboid([1.2, 0.1, 0.4], [1.2, 2.98, 3.1], Paint::Steel).turned([-10., 0., 0.]));
    pieces.push(cuboid([0.4, 0.14, 0.16], [0.7, 3.0, 3.2], Paint::DarkWood).turned([-10., 0., 0.]));
    pieces.push(post(0.4, 0.6, [1.8, 3.2, 2.7], Paint::Glass));
    pieces.push(post(0.32, 0.3, [1.8, 3.1, 2.7], Paint::Brew));
    // A bucket under the slab.
    pieces.push(post(1.2, 1.1, [0.2, 0.55, -0.4], Paint::Wood).tapered(1.15));
    pieces.push(post(1.15, 0.12, [0.2, 1.06, -0.4], Paint::Blood));
    made("operating slab", pieces).first(&[Paint::Stone, Paint::Cloth, Paint::Leather])
}

/// A body cart: a two-wheeled cart of weathered boards heaped with the dead in their sheets, its
/// shafts down on the ground ahead, a lantern hung on a pole at its back corner.
fn body_cart() -> Made {
    let mut pieces = vec![
        cuboid([6., 0.3, 3.6], [0., 2.1, 0.], Paint::Weathered).wearing(Material::Across, 2.),
        cuboid([6., 1.3, 0.3], [0., 2.85, 1.75], Paint::Weathered).wearing(Material::Boards, 2.),
        cuboid([6., 1.3, 0.3], [0., 2.85, -1.75], Paint::Weathered).wearing(Material::Boards, 2.),
        cuboid([0.3, 1.3, 3.8], [3.0, 2.85, 0.], Paint::PaleWood),
        cuboid([0.3, 1.3, 3.8], [-3.0, 2.85, 0.], Paint::PaleWood),
        zrod(0.3, 4.8, [0., 1.7, 0.], Paint::Worn),
        tubes(
            &[
                tube(vec![
                    [2.5, 1.95, 1.2, 0.17],
                    [5.0, 1.0, 1.2, 0.16],
                    [6.8, 0.2, 1.2, 0.15],
                ]),
                tube(vec![
                    [2.5, 1.95, -1.2, 0.17],
                    [5.0, 1.0, -1.2, 0.16],
                    [6.8, 0.2, -1.2, 0.15],
                ]),
            ],
            Paint::Wood,
            Section::POLE,
        ),
    ];
    for z in [2.2, -2.2] {
        pieces.push(wheel(3.5, 0.3, [0., 1.75, z], Paint::Worn));
        pieces.push(wheel(3.2, 0.45, [0., 1.75, z], Paint::Wood).wearing(Material::Across, 1.5));
        pieces.push(wheel(0.8, 0.6, [0., 1.75, z], Paint::Worn));
    }
    // The dead, in sheets: each a long bundle, feet narrow, shoulders broad, head round.
    let body = |x0: f64, x1: f64, y: f64, z: f64| {
        tube(vec![
            [x0, y, z, 0.25],
            [x0 + (x1 - x0) * 0.3, y + 0.05, z, 0.38],
            [x0 + (x1 - x0) * 0.7, y + 0.1, z + 0.05, 0.48],
            [x0 + (x1 - x0) * 0.86, y + 0.08, z, 0.3],
            [x1, y + 0.08, z, 0.33],
            [x1 + 0.15, y + 0.06, z, 0.1],
        ])
    };
    pieces.push(tubes(
        &[
            body(-2.6, 2.4, 2.6, 0.9),
            body(2.5, -2.4, 2.6, -0.2),
            body(-2.3, 2.6, 2.65, -1.1),
            body(2.2, -2.3, 3.4, 0.4),
            body(-2.4, 2.0, 3.45, -0.6),
        ],
        Paint::Cloth,
        Section::POLE,
    ));
    pieces.push(sphere([1.2, 0.2, 0.8], [0.6, 3.95, 0.4], Paint::Grime));
    pieces.push(sphere([0.8, 0.2, 0.6], [-1.2, 3.95, -0.6], Paint::Blood));
    pieces.push(sphere([0.4, 0.3, 0.6], [-2.85, 2.6, 0.9], SALLOW));
    // The lantern on its pole.
    pieces.push(post(0.25, 6.8, [-3.2, 5.2, 1.9], Paint::Iron));
    pieces.push(cuboid([1.2, 0.15, 0.15], [-2.7, 8.5, 1.9], Paint::Iron));
    pieces.extend(crate::street::lantern([-2.3, 7.7, 1.9]));
    made("body cart", pieces).first(&[Paint::Weathered, Paint::Cloth, Paint::Wood])
}

/// A meat hook rack: two leaning timber posts braced at their feet and a beam across their tops,
/// chains hung from it with iron hooks on their ends, sacks hanging from two of them.
fn meat_hook_rack() -> Made {
    let mut pieces = vec![
        tubes(
            &[
                tube(vec![
                    [-3.6, 0., 0., 0.38],
                    [-3.55, 4., 0.03, 0.36],
                    [-3.5, 7.8, 0., 0.35],
                ]),
                tube(vec![
                    [3.6, 0., 0., 0.38],
                    [3.62, 4., -0.03, 0.36],
                    [3.55, 7.8, 0., 0.35],
                ]),
            ],
            Paint::Weathered,
            Section::POLE,
        )
        .wearing(Material::Grain, 2.),
        tubes(
            &[tube(vec![
                [-4.1, 7.9, 0., 0.32],
                [0., 7.75, 0., 0.32],
                [4.1, 7.9, 0., 0.32],
            ])],
            Paint::Wood,
            Section::plank(1.2),
        )
        .wearing(Material::Grain, 2.),
        tubes(
            &[
                tube(vec![[-3.5, 1.8, 0., 0.16], [-4.6, 0., -1.2, 0.16]]),
                tube(vec![[-3.5, 1.8, 0., 0.16], [-4.6, 0., 1.2, 0.16]]),
                tube(vec![[3.5, 1.8, 0., 0.16], [4.6, 0., -1.2, 0.16]]),
                tube(vec![[3.5, 1.8, 0., 0.16], [4.6, 0., 1.2, 0.16]]),
                tube(vec![[-3.5, 6.6, 0., 0.13], [-2.4, 7.7, 0., 0.13]]),
                tube(vec![[3.5, 6.6, 0., 0.13], [2.4, 7.7, 0., 0.13]]),
            ],
            Paint::PaleWood,
            Section::POLE,
        ),
    ];
    for x in [-3.5, 3.5] {
        pieces.push(pyramid([0.85, 0.5, 0.85], [x, 8.2, 0.], Paint::Weathered));
    }
    let hangs = [(-2.4, 5), (-1.0, 3), (0.5, 6), (1.8, 4), (2.9, 3)];
    let mut links = vec![];
    let mut hooks = vec![];
    for &(x, n) in &hangs {
        links.extend(chain([x, 7.55, 0.], n, 0.5, 0.05));
        let y = 7.55 - n as f64 * 0.4 - 0.15;
        hooks.push(tube(vec![
            [x, y, 0., 0.07],
            [x, y - 0.6, 0., 0.07],
            [x + 0.22, y - 0.85, 0., 0.07],
            [x + 0.42, y - 0.65, 0., 0.06],
            [x + 0.42, y - 0.45, 0., 0.04],
        ]));
    }
    pieces.push(tubes(&links, Paint::Iron, Section::POLE));
    pieces.push(tubes(&hooks, Paint::Worn, Section::POLE));
    // Sacks on the second and fourth hooks, a haunch on the third.
    for &(x, n, h) in &[(-1.0, 3, 1.8), (1.8, 4, 1.6)] {
        let y = 7.55 - n as f64 * 0.4 - 1.0;
        pieces.push(
            sphere([1.4, h, 1.2], [x + 0.25, y - h / 2. + 0.1, 0.], Paint::Cloth)
                .wearing(Material::Burlap, 1.),
        );
        pieces.push(post(0.4, 0.3, [x + 0.25, y + 0.1, 0.], Paint::Rope));
    }
    let y = 7.55 - 6. * 0.4 - 1.0;
    pieces.push(sphere([0.9, 1.6, 0.8], [0.75, y - 0.7, 0.], Paint::Meat).turned([0., 0., 8.]));
    pieces.push(sphere([0.3, 0.5, 0.3], [0.65, y + 0.15, 0.], Paint::Bone));
    made("meat hook rack", pieces).first(&[Paint::Weathered, Paint::Iron, Paint::Cloth])
}

/// An ossuary shelf, set against a wall at x = 0 and standing out along +x: stone shelves with
/// long bones stacked ends out on each, a row of skulls along the top of each stack.
fn ossuary_shelf() -> Made {
    let (deep, wide, tall) = (1.9, 6.4, 7.6);
    let mut pieces = vec![
        cuboid([0.4, tall, wide], [0.2, tall / 2., 0.], Paint::Stone).wearing(Material::Blocks, 3.),
        cuboid(
            [deep + 0.3, 0.4, wide + 0.6],
            [(deep + 0.3) / 2., tall + 0.2, 0.],
            Paint::LightStone,
        ),
    ];
    for z in [-wide / 2., wide / 2.] {
        pieces.push(
            cuboid([deep, tall, 0.5], [deep / 2., tall / 2., z], Paint::Stone).wearing(Material::Blocks, 3.),
        );
    }
    let shelves = [0.0, 2.45, 4.9];
    for &y in &shelves {
        pieces.push(cuboid(
            [deep + 0.1, 0.35, wide],
            [(deep + 0.1) / 2., y + 0.17, 0.],
            Paint::LightStone,
        ));
    }
    let mut bones = vec![];
    let mut skulls = vec![];
    let mut sockets = vec![];
    for (row, &y0) in shelves.iter().enumerate() {
        let base = y0 + 0.35;
        for layer in 0..3 {
            let y = base + 0.16 + layer as f64 * 0.3;
            for i in 0..14 {
                let z = -wide / 2. + 0.55 + i as f64 * 0.38 + if layer % 2 == 1 { 0.19 } else { 0. };
                if z > wide / 2. - 0.4 {
                    continue;
                }
                let x1 = deep - 0.1 + wob((row * 50 + layer * 14 + i) as f64) * 0.08;
                bones.push(tube(vec![
                    [0.5, y, z, 0.16],
                    [0.7, y, z, 0.09],
                    [x1 - 0.2, y, z, 0.09],
                    [x1, y, z, 0.17],
                ]));
            }
        }
        let y = base + 0.95 + 0.36;
        for i in 0..7 {
            let z = -wide / 2. + 0.75 + i as f64 * 0.8;
            let x = deep - 0.95 + wob((row * 7 + i) as f64 + 0.5) * 0.06;
            skulls.push(tube(vec![
                [x, y, z, 0.1],
                [x + 0.15, y + 0.02, z, 0.32],
                [x + 0.45, y + 0.04, z, 0.37],
                [x + 0.75, y, z, 0.3],
                [x + 0.9, y - 0.08, z, 0.12],
            ]));
            for side in [-0.13, 0.13] {
                sockets.push(tube(vec![
                    [x + 0.72, y + 0.05, z + side, 0.08],
                    [x + 0.84, y + 0.04, z + side, 0.08],
                ]));
            }
        }
    }
    let six = Section {
        sides: Some(6),
        aspect: None,
    };
    pieces.push(tubes(&bones, Paint::Bone, six));
    pieces.push(tubes(&skulls, Paint::Bone, Section::POLE));
    pieces.push(tubes(&sockets, Paint::Stitching, six));
    made("ossuary shelf", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Bone])
}

/// How long each length of burial niches is.
const NICHES_FT: f64 = 6.;

/// A length of wall cut with burial niches, its back at x = 0 and its face to +x, running along
/// +z: three rows of two niches each, wrapped bodies laid in some, a pilaster at each joint.
fn burial_niches() -> Made {
    let (deep, tall) = (2.6, 9.);
    let mut pieces = vec![
        cuboid(
            [deep, tall, NICHES_FT],
            [deep / 2., tall / 2., NICHES_FT / 2.],
            Paint::Stone,
        )
        .wearing(Material::Blocks, 3.)
        .each(),
        cuboid(
            [deep + 0.4, 0.6, NICHES_FT],
            [(deep + 0.4) / 2., 0.3, NICHES_FT / 2.],
            Paint::LightStone,
        )
        .each(),
        cuboid(
            [deep + 0.4, 0.4, NICHES_FT],
            [(deep + 0.4) / 2., tall + 0.2, NICHES_FT / 2.],
            Paint::LightStone,
        )
        .each(),
        cuboid([0.35, tall, 0.6], [deep + 0.17, tall / 2., 0.], Paint::LightStone).each(),
        cuboid([0.35, tall, 0.6], [deep + 0.17, tall / 2., 0.], Paint::LightStone).at_end(),
    ];
    let rows = [1.7, 4.4, 7.1];
    let cols = [1.6, 4.4];
    let (nh, nl, nd) = (1.8, 2.3, 2.0);
    for &y in &rows {
        for &z in &cols {
            pieces.push(
                cuboid([nd + 0.1, nh, nl], [deep - nd / 2. + 0.05, y, z], Paint::Slate)
                    .hole()
                    .each(),
            );
        }
    }
    // Bodies in three of the six, a skull in one more.
    let mut bodies = vec![];
    for &(y, z) in &[(rows[0], cols[1]), (rows[1], cols[0]), (rows[2], cols[1])] {
        let (y, x) = (y - nh / 2. + 0.42, deep - nd / 2. + 0.1);
        bodies.push(tube(vec![
            [x, y - 0.12, z - 1.05, 0.22],
            [x, y - 0.04, z - 0.5, 0.33],
            [x, y + 0.02, z + 0.35, 0.42],
            [x, y, z + 0.7, 0.3],
            [x, y + 0.02, z + 0.95, 0.3],
            [x, y, z + 1.1, 0.1],
        ]));
    }
    pieces.push(tubes(&bodies, Paint::Cloth, Section::POLE).each());
    pieces.push(
        sphere(
            [0.7, 0.62, 0.75],
            [deep - 0.6, rows[1] - nh / 2. + 0.3, cols[1]],
            Paint::Bone,
        )
        .each(),
    );
    made("burial niches", pieces).first(&[Paint::Slate, Paint::Stone, Paint::Cloth])
}

/// The spirit braziers' fire colours: green, then pale blue.
const FIRES: [&str; 2] = [GREEN_FIRE, BLUE_FIRE];

/// A spirit brazier: a tall dark iron bowl on three splayed legs braced by a ring, coals in it and
/// a cold-coloured fire burning up out of it.
fn spirit_brazier(s: &mut Steady, hex: &'static str) -> Vec<Piece> {
    let bowl = 4.6;
    let legs: Vec<Tube> = (0..3)
        .map(|i| {
            let a = i as f64 * 120. + s.next(-4., 4.);
            let [x0, z0] = round(0.45, a);
            let [x1, z1] = round(1.3, a);
            let [x2, z2] = round(1.75, a);
            tube(vec![
                [x0, bowl - 0.1, z0, 0.13],
                [x1, 1.6, z1, 0.13],
                [x2, 0.15, z2, 0.14],
                [x2 * 1.12, 0.1, z2 * 1.12, 0.12],
            ])
        })
        .collect();
    vec![
        tubes(&legs, Paint::Iron, Section::POLE),
        tubes(&[ring([0., 1.6, 0.], 1.28, 0.09)], Paint::Iron, Section::POLE),
        post(0.6, 0.5, [0., bowl - 0.15, 0.], Paint::Worn),
        // The bowl: a dome turned over, its flat face up at the rim.
        Piece::new("dome", [2.8, 1.1, 2.8], [0., bowl + 0.45, 0.], Paint::Iron).turned([0., 0., 180.]),
        tubes(
            &[ring([0., bowl + 1.0, 0.], 1.4, 0.12)],
            Paint::Worn,
            Section::POLE,
        ),
        post(2.4, 0.2, [0., bowl + 1.08, 0.], Paint::Coals),
        sphere([1.6, 0.4, 1.6], [0., bowl + 1.15, 0.], Paint::Fixed(hex)),
        fire([0., bowl + 1.15, 0.], 0.6, 2.4, 5, hex),
        Piece::new("cloud", [1.6, 4., 1.6], [0., bowl + 3.2, 0.], Paint::Fixed(hex))
            .with("puff", json!("mote"))
            .with("count", json!(8))
            .with("cycle", json!(3.))
            .with("motion", json!("rise"))
            .with("sizes", json!([0.15, 0.06]))
            .with("opacity", json!(0.9))
            .with("glow", json!(1.0)),
    ]
}

/// A barrel `d` across and `long` long lying along z at `at`: a red wood body, a broad worn iron
/// hoop near each end, and pale heads, the +z head left off when it's `open`.
fn barrel(d: f64, long: f64, [x, y, z]: [f64; 3], upright: bool, open: bool) -> Vec<Piece> {
    let along = |off: f64| if upright { [x, y + off, z] } else { [x, y, z + off] };
    let piece = |dd: f64, l: f64, at: [f64; 3], paint: Paint| {
        let p = post(dd, l, at, paint);
        if upright { p } else { p.turned([0., 90., 0.]) }
    };
    let mut pieces = vec![
        piece(d, long, along(0.), Paint::RedWood).wearing(Material::Grain, 1.5),
        piece(d * 1.06, long * 0.12, along(long * 0.3), Paint::Worn),
        piece(d * 1.06, long * 0.12, along(-long * 0.3), Paint::Worn),
        piece(d * 0.86, 0.1, along(-long / 2. - 0.02), Paint::LightWood),
    ];
    pieces.push(if open {
        piece(d * 0.86, 0.1, along(long / 2. - 0.1), Paint::Grime)
    } else {
        piece(d * 0.86, 0.1, along(long / 2. + 0.02), Paint::LightWood)
    });
    pieces
}

/// A daubed plague sign, a ring with a cross through it, on a face square to z at `at`.
fn daub([x, y, z]: [f64; 3], r: f64) -> (Tube, [Piece; 2]) {
    let ring = tube(
        (0..=12)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 12.).sin_cos();
                [x + c * r, y + s * r, z, 0.07]
            })
            .collect(),
    );
    let bar = |turn: f64| cuboid([r * 2.3, 0.16, 0.1], [x, y, z], Paint::Red).turned([0., 0., turn]);
    (ring, [bar(40.), bar(-40.)])
}

/// Plague barrels, marked with a daubed sign: the first three stacked on their sides, two below
/// and one in their groove; the second one standing and one tipped over and leaking slime, its
/// head off beside it.
fn plague_barrels(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (d, long) = (2.3, 3.2);
    let mut pieces = vec![];
    let mut rings = vec![];
    let mut mark = |at: [f64; 3], pieces: &mut Vec<Piece>| {
        let (ring, bars) = daub(at, 0.55);
        rings.push(ring);
        pieces.extend(bars);
    };
    if k == 1 {
        for (x, y) in [(-1.2, d / 2.), (1.2, d / 2.), (0., d / 2. + 2.0)] {
            pieces.extend(barrel(d, long, [x, y, s.next(-0.15, 0.15)], false, false));
            mark([x, y, long / 2. + 0.15], &mut pieces);
        }
        for x in [-2.0, 2.0] {
            pieces.push(wedge([0.5, 0.4, 2.6], [x, 0.2, 0.], Paint::DarkWood).turned([
                0.,
                0.,
                if x < 0. { 0. } else { 180. },
            ]));
        }
    } else {
        pieces.extend(barrel(d, long, [-1.6, long / 2., -0.8], true, false));
        mark([-1.6, long / 2. + 0.2, -0.8 + d / 2. + 0.12], &mut pieces);
        pieces.extend(barrel(d, long, [1.0, d / 2., 0.4], false, true));
        mark([1.0, d / 2., 0.4 - long / 2. - 0.15], &mut pieces);
        let mouth = 0.4 + long / 2.;
        pieces.push(slime_run(
            [1.6, 0.6, 3.],
            [1.0, 0.3, mouth + 1.2],
            vec![
                [0., -0.05, -1.4, 0.9],
                [0., -0.25, -0.9, 1.1],
                [0., -0.28, 0.2, 1.4],
                [0., -0.28, 1.3, 1.8],
            ],
            0.4,
        ));
        pieces.push(slime_patch(1.5, [1.2, 0.04, mouth + 2.4]));
        pieces.push(post(d * 0.86, 0.12, [-0.4, 0.06, mouth + 0.8], Paint::LightWood).turned([0., 0., 4.]));
    }
    pieces.push(tubes(&rings, Paint::Red, Section::POLE));
    pieces
}

/// A bone cage: an iron gibbet cage shaped to a body, hung on a chain from a ring at 10 ft, the
/// bones of the one left in it slumped inside and its legs hanging out the open foot.
fn bone_cage() -> Made {
    // The cage's outline, top to foot: height and how far out its bars run.
    let profile = [
        (8.7, 0.15),
        (8.4, 0.6),
        (7.9, 0.72),
        (7.4, 0.5),
        (7.0, 1.1),
        (5.6, 0.9),
        (4.7, 1.05),
        (3.6, 0.85),
    ];
    let bars: Vec<Tube> = (0..8)
        .map(|i| {
            let a = i as f64 * 45.;
            tube(
                profile
                    .iter()
                    .map(|&(y, r)| {
                        let [x, z] = round(r, a);
                        [x, y, z * 0.8, 0.07]
                    })
                    .collect(),
            )
        })
        .collect();
    let hoops: Vec<Tube> = [(7.4, 0.5), (7.0, 1.1), (4.7, 1.05), (3.6, 0.85)]
        .iter()
        .map(|&(y, r)| {
            tube(
                (0..=16)
                    .map(|i| {
                        let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                        [c * r, y, s * r * 0.8, 0.09]
                    })
                    .collect(),
            )
        })
        .collect();
    let mut bones = vec![tube(vec![
        [0., 7.1, -0.1, 0.09],
        [0.05, 6., -0.2, 0.09],
        [0., 4.8, -0.1, 0.08],
    ])];
    for k in 0..4 {
        let y = 6.7 - k as f64 * 0.35;
        let w = 0.6 - (k as f64 - 1.).abs() * 0.08;
        bones.push(tube(vec![
            [-w, y - 0.15, -0.1, 0.05],
            [-w * 0.8, y, 0.3, 0.06],
            [0., y + 0.05, 0.45, 0.05],
            [w * 0.8, y, 0.3, 0.06],
            [w, y - 0.15, -0.1, 0.05],
        ]));
    }
    bones.push(tube(vec![
        [-0.5, 4.7, 0., 0.14],
        [0., 4.6, 0.1, 0.18],
        [0.5, 4.7, 0., 0.14],
    ]));
    for side in [-1., 1.] {
        bones.push(tube(vec![
            [side * 0.7, 6.9, 0., 0.08],
            [side * 0.8, 5.8, 0.2, 0.07],
            [side * 0.6, 5.0, 0.4, 0.07],
        ]));
        bones.push(tube(vec![
            [side * 0.35, 4.55, 0.05, 0.1],
            [side * 0.4, 3.4, 0.1, 0.09],
            [side * 0.45, 2.4, 0.2, 0.08],
            [side * 0.45, 2.2, 0.45, 0.09],
        ]));
    }
    let mut pieces = vec![
        tubes(&chain([0., 10., 0.], 3, 0.5, 0.06), Paint::Iron, Section::POLE),
        tubes(&[ring([0., 8.8, 0.], 0.2, 0.07)], Paint::Worn, Section::POLE),
        dome([0.9, 0.35, 0.8], [0., 8.55, 0.], Paint::Iron),
        tubes(&bars, Paint::Iron, Section::POLE),
        tubes(&hoops, Paint::Worn, Section::POLE),
        tubes(&bones, Paint::Bone, Section::POLE),
    ];
    pieces.extend(skull(0.75, [0.05, 7.85, 0.1], -80.));
    made("bone cage", pieces).first(&[Paint::Iron, Paint::Worn, Paint::Bone])
}

/// A shrouded pile: the dead heaped on a pallet under a stained sheet, the shapes of them showing
/// through, a bare foot and a hand out from under it, flies over it.
fn shrouded_pile() -> Made {
    let mut pieces = vec![
        cuboid([0.6, 0.4, 4.2], [-2.4, 0.2, 0.], Paint::DarkWood),
        cuboid([0.6, 0.4, 4.2], [2.4, 0.2, 0.], Paint::DarkWood),
    ];
    for (i, z) in [-1.65, -0.82, 0., 0.82, 1.65].iter().enumerate() {
        pieces.push(
            cuboid(
                [6.6, 0.25, 0.7],
                [wob(i as f64) * 0.1, 0.52, *z],
                Paint::Weathered,
            )
            .wearing(Material::Grain, 2.),
        );
    }
    pieces.push(dome([6.0, 1.4, 4.0], [0., 0.64, 0.], Paint::Cloth));
    for &(x, y, z, l, yaw) in &[
        (-0.3, 1.6, 0.8, 4.6, 8.),
        (0.4, 1.7, -0.7, 4.4, -6.),
        (0.1, 2.3, 0.1, 4.0, 15.),
    ] {
        pieces.push(sphere([l, 1.1, 1.3], [x, y, z], Paint::Cloth).turned([yaw, 0., 0.]));
        pieces.push(sphere(
            [0.95, 0.9, 0.95],
            [x + l * 0.48, y + 0.15, z - l * 0.05],
            Paint::Cloth,
        ));
    }
    // The sheet's hem, sagging over the pallet's long sides.
    for z in [-2.0, 2.0] {
        pieces.push(cuboid([5.4, 0.7, 0.12], [0., 0.75, z], Paint::Cloth).turned([
            0.,
            if z < 0. { 8. } else { -8. },
            0.,
        ]));
    }
    pieces.push(sphere([1.4, 0.15, 1.1], [0.6, 2.84, 0.2], Paint::Grime));
    pieces.push(sphere([1.0, 0.15, 0.8], [-1.2, 2.2, -0.9], Paint::Blood));
    pieces.push(sphere([0.9, 0.12, 1.2], [1.6, 2.05, 0.9], Paint::Grime));
    pieces.push(sphere([0.45, 0.35, 0.6], [-3.1, 0.95, 0.7], SALLOW));
    pieces.push(sphere([0.35, 0.3, 0.55], [-3.05, 0.9, -0.5], SALLOW));
    pieces.push(tubes(
        &[tube(vec![
            [0.8, 1.2, 2.0, 0.14],
            [0.9, 0.9, 2.35, 0.13],
            [0.95, 0.75, 2.45, 0.16],
        ])],
        SALLOW,
        Section::POLE,
    ));
    pieces.push(
        Piece::new("cloud", [4., 2.5, 3.], [0., 3.8, 0.], FLIES)
            .with("puff", json!("mote"))
            .with("count", json!(14))
            .with("cycle", json!(4.))
            .with("motion", json!("wander"))
            .with("sizes", json!([0.1, 0.1]))
            .with("opacity", json!(1.0)),
    );
    made("shrouded pile", pieces).first(&[Paint::Cloth, Paint::Blood, Paint::Weathered])
}

/// The plague's small dressing: scatter, things dropped or left, ceiling drips and wall pieces.
fn small() -> Vec<Made> {
    let scatter = |m: Made| m.walk_through().low_blocking().with("lie", json!(true));
    let mut all = vec![];
    for m in set(NAME, "spilled vials", 2, spilled_vials) {
        all.push(
            scatter(slimy(m.first(&[Paint::Glass])))
                .tagged(&["vial", "glass", "spill", "slime", "lab", "plague", "scatter"]),
        );
    }
    for m in set(NAME, "dead rats", 2, dead_rats) {
        all.push(
            scatter(m.first(&[RAT, Paint::Blood]))
                .tagged(&["rat", "vermin", "corpse", "rot", "plague", "scatter"]),
        );
    }
    for m in set(NAME, "slime drips", 2, slime_drips) {
        all.push(
            slimy(m)
                .walk_through()
                .see_through()
                .tagged(&["slime", "drip", "ceiling", "hanging", "plague"]),
        );
    }
    for m in set(NAME, "fly swarm", 2, fly_swarm) {
        all.push(
            m.first(&[Paint::Grime, Paint::Blood])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["flies", "swarm", "rot", "stain", "plague"]),
        );
    }
    for m in set(NAME, "sealed jars", 2, sealed_jars) {
        all.push(
            m.first(&[Paint::Glass, Paint::Cloth])
                .low_blocking()
                .tagged(&["jar", "glass", "specimen", "lab", "plague"]),
        );
    }
    all.push(
        scatter(bloody_bandages()).tagged(&["bandage", "cloth", "blood", "surgery", "plague", "scatter"]),
    );
    all.push(
        tray_of_bone_saws()
            .walk_through()
            .low_blocking()
            .tagged(&["tray", "saw", "tools", "surgery", "lab", "blood", "plague"]),
    );
    all.push(
        stained_apron()
            .walk_through()
            .tagged(&["apron", "hook", "blood", "butcher", "surgery", "plague", "wall"]),
    );
    all.push(
        bucket_of_offal()
            .low_blocking()
            .tagged(&["bucket", "offal", "meat", "blood", "flies", "butcher", "plague"]),
    );
    all.push(
        ledger_and_quill()
            .walk_through()
            .low_blocking()
            .tagged(&["book", "ledger", "quill", "ink", "candle", "plague"]),
    );
    all.push(
        beaked_mask()
            .low_blocking()
            .tagged(&["mask", "hat", "stand", "doctor", "plague"]),
    );
    all.push(
        mortar_and_pestle()
            .walk_through()
            .low_blocking()
            .tagged(&["mortar", "pestle", "herbs", "lab", "plague"]),
    );
    all.push(boarded_window().tagged(&[
        "window",
        "boards",
        "cross",
        "sign",
        "quarantine",
        "plague",
        "wall",
    ]));
    all.push(
        scatter(spilled_lime()).tagged(&["lime", "sack", "spill", "powder", "grave", "plague", "scatter"]),
    );
    all.push(
        grave_dirt_shovel()
            .walk_through()
            .low_blocking()
            .with("lie", json!(true))
            .tagged(&["shovel", "dirt", "grave", "tools", "necropolis", "plague"]),
    );
    all
}

/// Blood gone dark and dry.
const OLD_BLOOD: Paint = Paint::Fixed("#4a1e1a");
/// Linen grey and yellow with use.
const DINGY: Paint = Paint::Fixed("#b8ae88");
/// Old paper.
const PAPER: Paint = Paint::Fixed("#d8c8a0");
const INK: Paint = Paint::Fixed("#1e1e2a");
/// Ink gone brown on the page.
const FADED_INK: Paint = Paint::Fixed("#5a4636");
/// Dirt trodden into spilled lime.
const TRODDEN: Paint = Paint::Fixed("#8a8070");
/// A dead rat's fur, and an older one's gone dull.
const RAT: Paint = Paint::Fixed("#5c524c");
const OLD_RAT: Paint = Paint::Fixed("#706658");
/// A rat's bare tail, nose and feet.
const PINK: Paint = Paint::Fixed("#a8847a");
/// Murky stuff in a jar, and what floats in another.
const MURK: Paint = Paint::Fixed("#6e7a3a");
const ORGAN: Paint = Paint::Fixed("#7a4a3e");
const SEALING_WAX: Paint = Paint::Fixed("#7a2420");
/// Guts, and a liver.
const GUT: Paint = Paint::Fixed("#b07a6a");
const LIVER: Paint = Paint::Fixed("#5a2a28");
/// Fresh-turned grave dirt, darker and wet.
const WET_DIRT: Paint = Paint::Fixed("#4e3a28");
/// Crushed herbs.
const HERB: Paint = Paint::Fixed("#5a6a2a");
/// The dark behind a window's boards.
const HOLLOW: Paint = Paint::Fixed("#1a1816");
/// A doctor's black felt hat.
const FELT: Paint = Paint::Fixed("#2e2a2a");
/// Quicklime's chalky white.
const LIME: Paint = Paint::Fixed("#e6e2d4");
const TALLOW: Paint = Paint::Fixed("#e8dcb8");

/// Where `[x, z]` goes when turned `yaw` degrees about up, as a piece's turn turns it.
fn yawed([x, z]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, -x * s + z * c]
}

/// A box's yaw so its length runs along (dx, dz).
fn along(dx: f64, dz: f64) -> f64 {
    -dz.atan2(dx).to_degrees()
}

/// `n` spots within `r` of the middle, thick toward +x and thinning out toward -x.
fn lopsided(s: &mut Steady, n: usize, r: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|_| {
            let t = s.next(0., 1.).powf(0.55);
            [-r + 2. * r * t, s.next(-1., 1.) * r * (0.3 + 0.5 * t)]
        })
        .collect()
}

/// A glass vial 4 in tall at (x, z), standing, or lying along `yaw` when `down` with its mouth
/// toward the yaw: the dregs left in its foot and, if `corked`, its cork.
fn vial([x, z]: [f64; 2], yaw: f64, down: bool, corked: bool, dregs: Paint) -> Vec<Piece> {
    let (d, h) = (0.14, 0.33);
    let mut pieces = vec![];
    if down {
        let foot = yawed([-h / 2. + 0.06, 0.], yaw);
        pieces.push(rod(d, h, [x, d / 2., z], Paint::Glass, yaw, 0.));
        pieces.push(rod(
            d + 0.01,
            0.12,
            [x + foot[0], d / 2., z + foot[1]],
            dregs,
            yaw,
            0.,
        ));
        if corked {
            let [cx, cz] = yawed([h / 2. + 0.03, 0.], yaw);
            pieces.push(rod(0.1, 0.1, [x + cx, d / 2., z + cz], Paint::Bark, yaw, 0.));
        }
    } else {
        pieces.push(post(d, h, [x, h / 2., z], Paint::Glass));
        pieces.push(post(d + 0.01, 0.12, [x, 0.07, z], dregs));
        if corked {
            pieces.push(post(0.1, 0.1, [x, h + 0.03, z], Paint::Bark));
        }
    }
    pieces
}

/// A broken bit of glass lying at (x, z).
fn shard(s: &mut Steady, [x, z]: [f64; 2]) -> Piece {
    let w = s.next(0.12, 0.22);
    pyramid([w, 0.1, (w * 0.7).max(0.1)], [x, 0.05, z], Paint::Glass).turned([s.next(0., 360.), 0., 0.])
}

/// Vials knocked over and spilled, a few still standing with their dregs in their feet, slime
/// spreading from an open one and broken glass round it. Three vials and a spill; and a whole
/// tray's worth, thick toward +x where they fell, a bigger spill and more glass.
fn spilled_vials(s: &mut Steady, k: usize) -> Vec<Piece> {
    let dregs = [MURK, ORGAN, Paint::Slime, Paint::Brew];
    let mut pieces = vec![];
    let (open_at, open_yaw, spill) = if k == 1 {
        pieces.extend(vial([-0.35, -0.15], 0., false, true, MURK));
        pieces.extend(vial([-0.1, -0.45], 160., true, true, ORGAN));
        ([0., 0.1], 20., 0.3)
    } else {
        for (i, &at) in [[-0.6, -0.1], [-0.4, 0.2]].iter().enumerate() {
            pieces.extend(vial(at, 0., false, i == 0, dregs[i]));
        }
        for (i, at) in lopsided(s, 4, 0.7).into_iter().enumerate() {
            let yaw = s.next(-60., 60.) + if i % 2 == 0 { 0. } else { 180. };
            pieces.extend(vial(at, yaw, true, i == 1, dregs[(i + 1) % 4]));
        }
        ([0.1, 0.], -10., 0.45)
    };
    pieces.extend(vial(open_at, open_yaw, true, false, Paint::Slime));
    let mouth = yawed([0.17 + spill, 0.], open_yaw);
    let at = [open_at[0] + mouth[0], open_at[1] + mouth[1]];
    pieces.push(slime_patch(spill, [at[0], 0.05, at[1]]));
    let cork = yawed([0.25, 0.25], open_yaw);
    pieces.push(rod(
        0.1,
        0.1,
        [open_at[0] + cork[0], 0.05, open_at[1] + cork[1]],
        Paint::Bark,
        70.,
        0.,
    ));
    for _ in 0..(2 + 3 * k) {
        let [dx, dz] = crate::remains::scatter(s, spill + 0.4);
        pieces.push(shard(s, [at[0] + dx, at[1] + dz]));
    }
    pieces
}

/// A dead rat about 8 in long lying on its side at (x, z), its nose toward `yaw`: body, pointed
/// head and pink nose, its stiff legs (into `legs`) and tail (into `tails`). When `eaten`, its
/// back half is picked to a few ribs (into `ribs`) and red meat.
#[allow(clippy::too_many_arguments)]
fn rat(
    [x, z]: [f64; 2],
    yaw: f64,
    fur: Paint,
    eaten: bool,
    legs: &mut Vec<Tube>,
    tails: &mut Vec<Tube>,
    ribs: &mut Vec<Tube>,
) -> Vec<Piece> {
    let at = |lx: f64, y: f64, lz: f64| {
        let [dx, dz] = yawed([lx, lz], yaw);
        [x + dx, y, z + dz]
    };
    let mut pieces = vec![
        cone([0.18, 0.26, 0.2], at(0.39, 0.12, 0.), fur).turned([yaw, 0., -90.]),
        sphere([0.1, 0.1, 0.1], at(0.53, 0.11, 0.), PINK),
    ];
    if eaten {
        pieces.push(sphere([0.36, 0.24, 0.28], at(0.12, 0.12, 0.), fur).turned([yaw, 0., 0.]));
        pieces.push(sphere([0.24, 0.14, 0.2], at(-0.12, 0.08, 0.), Paint::Meat).turned([yaw, 0., 0.]));
        for lx in [-0.05, -0.14, -0.23] {
            let a = at(lx, 0.06, -0.11);
            let b = at(lx, 0.17, 0.);
            let c = at(lx, 0.06, 0.11);
            ribs.push(tube(vec![
                [a[0], a[1], a[2], 0.05],
                [b[0], b[1], b[2], 0.05],
                [c[0], c[1], c[2], 0.05],
            ]));
        }
    } else {
        pieces.push(sphere([0.62, 0.24, 0.3], at(0., 0.12, 0.), fur).turned([yaw, 0., 0.]));
    }
    for lx in [0.16, -0.18] {
        for dz in [0., 0.07] {
            let a = at(lx + dz, 0.09 + dz, 0.08);
            let b = at(lx + dz + 0.04, 0.09 + dz, 0.26);
            legs.push(tube(vec![[a[0], a[1], a[2], 0.05], [b[0], b[1], b[2], 0.05]]));
        }
    }
    let k = x * 7. + z * 3.;
    tails.push(tube(
        [(-0.3, 0.), (-0.5, 0.06), (-0.7, -0.02), (-0.92, 0.1)]
            .iter()
            .enumerate()
            .map(|(i, &(lx, lz))| {
                let p = at(lx, 0.05, lz + wob(k + i as f64) * 0.06);
                [p[0], p[1], p[2], 0.05]
            })
            .collect(),
    ));
    pieces
}

/// Dead rats, the plague's first sign: one stiff on its side, blood at its nose; and three dead
/// together, one older and gone dull, one eaten to the ribs by the others, droppings about them.
fn dead_rats(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (mut legs, mut tails, mut ribs) = (vec![], vec![], vec![]);
    let mut pieces = vec![];
    if k == 1 {
        let yaw = s.next(0., 360.);
        pieces.extend(rat([0., 0.], yaw, RAT, false, &mut legs, &mut tails, &mut ribs));
        let [nx, nz] = yawed([0.62, 0.05], yaw);
        pieces.push(sphere([0.3, 0.1, 0.2], [nx, 0.03, nz], Paint::Blood));
    } else {
        for (i, &(at, yaw)) in [([-0.3, -0.2], 20.), ([-0.15, 0.3], -150.), ([0.6, 0.1], 95.)]
            .iter()
            .enumerate()
        {
            let fur = if i == 1 { OLD_RAT } else { RAT };
            pieces.extend(rat(
                at,
                yaw + s.next(-15., 15.),
                fur,
                i == 2,
                &mut legs,
                &mut tails,
                &mut ribs,
            ));
        }
        pieces.push(sphere([0.4, 0.1, 0.3], [0.55, 0.03, -0.1], OLD_BLOOD));
        let mut droppings = vec![];
        for _ in 0..7 {
            let [x, z] = crate::remains::scatter(s, 1.1);
            let [dx, dz] = yawed([0.07, 0.], s.next(0., 360.));
            droppings.push(tube(vec![[x, 0.05, z, 0.05], [x + dx, 0.05, z + dz, 0.05]]));
        }
        pieces.push(tubes(&droppings, Paint::Stitching, Section::POLE));
        pieces.push(tubes(&ribs, Paint::Bone, Section::POLE));
    }
    pieces.push(tubes(&legs, PINK, Section::POLE));
    pieces.push(tubes(&tails, PINK, Section::POLE));
    pieces
}

/// How far each set of slime drips falls to the floor, in feet.
const DRIPS_FALL: [f64; 2] = [8., 12.];

/// Slime seeping through the ceiling and dripping down, the ceiling at the origin and everything
/// hanging below it: grime stained round a smear of slime, runs of it thinning to glistening drops
/// about to fall, old ones dried dark, and drops falling. One seep with its drops falling 8 ft;
/// and a line of three along a crack, more runs, falling 12 ft.
fn slime_drips(s: &mut Steady, k: usize) -> Vec<Piece> {
    let fall = DRIPS_FALL[k - 1];
    let seeps: &[f64] = if k == 1 { &[0.] } else { &[-1.2, 0., 1.1] };
    let mut pieces = vec![];
    for &x in seeps {
        let z = wob(x + 3.) * 0.2;
        pieces.push(
            Piece::new("dome", [1.7, 0.1, 1.3], [x, -0.05, z], Paint::Grime).turned([
                s.next(0., 90.),
                0.,
                180.,
            ]),
        );
        pieces.push(
            Piece::new("dome", [1.0, 0.2, 0.75], [x, -0.1, z], Paint::Slime).turned([
                s.next(0., 90.),
                0.,
                180.,
            ]),
        );
    }
    let mut runs = vec![];
    let mut dried = vec![];
    let n = if k == 1 { 4 } else { 9 };
    for i in 0..n {
        let x0 = seeps[i % seeps.len()];
        let [dx, dz] = crate::remains::scatter(s, 0.45);
        let (x, z) = (x0 + dx, dz + wob(x0 + 3.) * 0.2);
        let long = if i == 0 { 2.4 } else { s.next(0.4, 1.5) };
        let points = vec![
            [x, -0.15, z, 0.1],
            [x + s.next(-0.04, 0.04), -0.15 - long * 0.55, z, 0.07],
            [x, -0.15 - long, z, 0.05],
        ];
        if i % 4 == 3 {
            dried.push(tube(points));
        } else {
            pieces.push(sphere([0.14, 0.18, 0.14], [x, -0.2 - long, z], Paint::Slime));
            runs.push(tube(points));
        }
    }
    let (packed, size, at) = wanderdelve_edit::tube_set(&runs, None, None);
    pieces.push(
        Piece::new("flowingSurface", size, at, Paint::Slime)
            .with("surface", json!("slime"))
            .with("speed", json!(0.4))
            .with("tubes", json!(packed)),
    );
    pieces.push(tubes(&dried, Paint::Grime, Section::POLE));
    let wide = seeps.len() as f64 * 1.1;
    pieces.push(
        Piece::new("cloud", [wide, fall, 0.8], [0., -fall / 2. - 0.3, 0.], BUBBLE)
            .with("puff", json!("bubble"))
            .with("count", json!(2 + 2 * k))
            .with("cycle", json!(1.4))
            .with("motion", json!("fall"))
            .with("sizes", json!([0.14, 0.1]))
            .with("opacity", json!(0.85))
            .with("glow", json!(0.5)),
    );
    pieces
}

/// Flies over a dark stain on the floor where something lay too long: a small cloud of them low over one
/// stain, and a big one over two stains and a smear of old blood.
fn fly_swarm(_: &mut Steady, k: usize) -> Vec<Piece> {
    let (w, h, n) = if k == 1 { (2., 1.4, 12) } else { (4., 2.4, 26) };
    let mut pieces = vec![
        sphere([w * 0.8, 0.1, w * 0.6], [0., 0., 0.], Paint::Grime).mark(),
        sphere([w * 0.35, 0.1, w * 0.28], [w * 0.15, 0., -w * 0.08], OLD_BLOOD).mark(),
    ];
    if k == 2 {
        pieces.push(
            sphere([1.7, 0.1, 1.2], [-1.3, 0., 0.7], Paint::Grime)
                .turned([30., 0., 0.])
                .mark(),
        );
        pieces.push(
            sphere([2., 0.1, 0.4], [1.4, 0., 0.6], Paint::Blood)
                .turned([-25., 0., 0.])
                .mark(),
        );
    }
    pieces.push(
        Piece::new("cloud", [w, h, w * 0.8], [0., 0.3 + h / 2., 0.], FLIES)
            .with("puff", json!("mote"))
            .with("count", json!(n))
            .with("cycle", json!(4.))
            .with("motion", json!("wander"))
            .with("sizes", json!([0.1, 0.1]))
            .with("opacity", json!(1.0)),
    );
    pieces
}

/// A sealed jar `d` across and `h` tall at (x, z): murky `contents` filling it to its shoulder,
/// glass above, a neck, a lid of sealing wax or else a cloth cap tied with string, and a paper
/// label on its +x face.
fn jar(d: f64, h: f64, [x, z]: [f64; 2], contents: Paint, wax: bool) -> Vec<Piece> {
    let fill = h * 0.72;
    let mut pieces = vec![
        post(d, fill, [x, fill / 2., z], contents),
        post(d, h - fill, [x, fill + (h - fill) / 2., z], Paint::Glass),
        post(d * 0.7, 0.1, [x, h + 0.04, z], Paint::Glass),
        cuboid([0.1, h * 0.3, d * 0.5], [x + d / 2., fill * 0.55, z], PAPER),
    ];
    if wax {
        pieces.push(post(d * 0.78, 0.12, [x, h + 0.13, z], SEALING_WAX).tapered(0.8));
    } else {
        pieces.push(dome([d * 0.95, 0.14, d * 0.95], [x, h + 0.06, z], Paint::Cloth));
        pieces.push(post(d * 0.75, 0.1, [x, h + 0.1, z], Paint::Rope));
    }
    pieces
}

/// Specimen jars, sealed, murky things kept in them, labels on their fronts. Three together; and
/// four standing by one knocked over and cracked, what was in it slumped out in a puddle of its
/// fluid among the glass.
fn sealed_jars(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.extend(jar(0.6, 0.85, [-0.3, 0.], MURK, true));
        pieces.extend(jar(0.5, 0.6, [0.25, 0.15], ORGAN, false));
        pieces.extend(jar(0.4, 0.5, [0.05, -0.42], MURK, true));
    } else {
        for (i, &(d, h, at)) in [
            (0.6, 0.9, [-0.7, -0.1]),
            (0.45, 0.6, [-0.2, 0.35]),
            (0.5, 0.7, [-0.15, -0.45]),
            (0.35, 0.45, [0.3, -0.05]),
        ]
        .iter()
        .enumerate()
        {
            let contents = if i % 2 == 0 { MURK } else { ORGAN };
            pieces.extend(jar(d, h, at, contents, i != 1));
        }
        let yaw = 25.;
        pieces.push(rod(0.5, 0.45, [0.85, 0.25, 0.35], Paint::Glass, yaw, 0.));
        let [mx, mz] = yawed([0.3, 0.], yaw);
        pieces.push(rod(
            0.35,
            0.1,
            [0.85 + mx, 0.25, 0.35 + mz],
            Paint::Glass,
            yaw,
            0.,
        ));
        let [px, pz] = yawed([0.85, 0.05], yaw);
        pieces.push(
            sphere(
                [1.0, 0.1, 0.7],
                [0.85 + px, 0.03, 0.35 + pz],
                Paint::Fixed("#5e6a30"),
            )
            .turned([yaw, 0., 0.]),
        );
        pieces.push(sphere(
            [0.3, 0.16, 0.24],
            [0.85 + px * 0.8, 0.08, 0.35 + pz * 0.8],
            ORGAN,
        ));
        for _ in 0..3 {
            let [dx, dz] = crate::remains::scatter(s, 0.5);
            pieces.push(shard(s, [0.85 + px + dx, 0.35 + pz + dz]));
        }
    }
    pieces
}

/// Bandages thrown down after use: three strips of linen curling across the floor, grey with use
/// and stained with old blood and fresh, a roll half unwound and a pair of shears.
fn bloody_bandages() -> Made {
    let mut pieces = vec![];
    let strips: [&[[f64; 2]]; 3] = [
        &[
            [-1.2, -0.3],
            [-0.85, -0.2],
            [-0.5, -0.32],
            [-0.15, -0.18],
            [0.2, -0.3],
            [0.55, -0.15],
        ],
        &[[-0.6, 0.4], [-0.25, 0.3], [0.05, 0.45], [0.4, 0.35], [0.7, 0.55]],
        &[[0.5, -0.7], [0.8, -0.5], [1.0, -0.2], [1.1, 0.1]],
    ];
    for (j, strip) in strips.iter().enumerate() {
        for (i, w) in strip.windows(2).enumerate() {
            let [a, b] = [w[0], w[1]];
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let long = (dx * dx + dz * dz).sqrt() + 0.06;
            let paint = if (i + j) % 3 == 1 { Paint::Cloth } else { DINGY };
            pieces.push(
                cuboid(
                    [long, 0.1, 0.2],
                    [(a[0] + b[0]) / 2., 0.05, (a[1] + b[1]) / 2.],
                    paint,
                )
                .turned([along(dx, dz), 0., wob((i + j * 7) as f64) * 4.]),
            );
        }
    }
    for &(x, z, w, paint) in &[
        (-0.85, -0.22, 0.28, OLD_BLOOD),
        (0.2, -0.25, 0.22, Paint::Blood),
        (-0.2, 0.35, 0.3, OLD_BLOOD),
        (0.95, -0.3, 0.24, Paint::Blood),
        (0.5, 0.42, 0.16, OLD_BLOOD),
    ] {
        pieces.push(sphere([w, 0.1, w * 0.7], [x, 0.07, z], paint));
    }
    // The roll, the first strip unwinding from it.
    pieces.push(zrod(0.3, 0.22, [0.75, 0.15, -0.12], DINGY));
    pieces.push(sphere([0.15, 0.15, 0.1], [0.82, 0.22, -0.02], OLD_BLOOD));
    // The shears, open.
    for yaw in [-12., 18.] {
        pieces.push(cuboid([0.45, 0.1, 0.1], [-0.4, 0.05, 0.85], Paint::Steel).turned([yaw, 0., 0.]));
    }
    pieces.push(tubes(
        &[
            ring([-0.7, 0.05, 0.92], 0.08, 0.05),
            ring([-0.7, 0.05, 0.74], 0.08, 0.05),
        ],
        Paint::Iron,
        Section::POLE,
    ));
    made("bloody bandages", pieces).first(&[DINGY, Paint::Blood])
}

/// A surgeon's tray left as it was after the last cut: a rimmed iron tray smeared with blood, a
/// bow saw, a cleaver, two probes, a bloodied rag balled up at one end and an offcut of bone.
fn tray_of_bone_saws() -> Made {
    let mut pieces = vec![cuboid([1.9, 0.1, 1.1], [0., 0.05, 0.], Paint::Worn)];
    for z in [-0.5, 0.5] {
        pieces.push(cuboid([1.9, 0.15, 0.1], [0., 0.1, z], Paint::Worn));
    }
    for x in [-0.9, 0.9] {
        pieces.push(cuboid([0.1, 0.15, 1.1], [x, 0.1, 0.], Paint::Worn));
    }
    pieces.push(sphere([0.7, 0.1, 0.35], [-0.1, 0.11, -0.15], OLD_BLOOD).turned([10., 0., 0.]));
    pieces.push(sphere([0.45, 0.1, 0.3], [0.45, 0.11, 0.2], Paint::Blood));
    // The bow saw: its blade, its iron bow and its handle.
    pieces.push(cuboid([1.0, 0.1, 0.1], [-0.05, 0.15, -0.28], Paint::Steel));
    pieces.push(tubes(
        &[tube(vec![
            [-0.55, 0.15, -0.28, 0.05],
            [-0.45, 0.15, 0.02, 0.05],
            [0.35, 0.15, 0.02, 0.05],
            [0.45, 0.15, -0.28, 0.05],
        ])],
        Paint::Iron,
        Section::POLE,
    ));
    pieces.push(cuboid([0.3, 0.12, 0.13], [-0.68, 0.16, -0.28], Paint::DarkWood));
    // The cleaver.
    pieces.push(cuboid([0.38, 0.1, 0.26], [0.5, 0.15, 0.2], Paint::Steel).turned([15., 0., 0.]));
    pieces.push(rod(0.1, 0.32, [0.17, 0.16, 0.27], Paint::DarkWood, 15., 0.));
    // The probes.
    for (z, yaw) in [(0.36, -4.), (0.42, 6.)] {
        pieces.push(cuboid([0.45, 0.1, 0.1], [-0.4, 0.15, z], Paint::Steel).turned([yaw, 0., 0.]));
    }
    // The rag and the offcut.
    pieces.push(dome([0.45, 0.15, 0.38], [0.65, 0.1, -0.25], DINGY).turned([30., 0., 0.]));
    pieces.push(sphere([0.2, 0.1, 0.18], [0.6, 0.24, -0.22], Paint::Blood));
    pieces.extend(crate::remains::bone(0.3, 0.1, [-0.1, 0.17, 0.25], 70.));
    made("tray of bone saws", pieces).first(&[Paint::Worn, Paint::Steel, Paint::Blood])
}

/// A butcher's or surgeon's leather apron hung by its neck strap from an iron peg in a wall, its
/// back on the wall at x = 0 and its face to +x: stained dark with old blood and grime, a fresh
/// smear where hands were wiped on it, a pocket, its ties hanging, a drop running off its hem and
/// another on the floor.
fn stained_apron() -> Made {
    let pieces = vec![
        cuboid([0.1, 0.3, 0.22], [0.05, 5.7, 0.], Paint::Iron),
        rod(0.12, 0.38, [0.2, 5.72, 0.], Paint::Iron, 0., 8.),
        sphere([0.14, 0.14, 0.14], [0.38, 5.76, 0.], Paint::Worn),
        tubes(
            &[tube(vec![
                [0.12, 5.4, -0.38, 0.05],
                [0.3, 5.75, -0.06, 0.05],
                [0.3, 5.75, 0.06, 0.05],
                [0.12, 5.4, 0.38, 0.05],
            ])],
            Paint::Leather,
            Section::POLE,
        ),
        cuboid([0.1, 1.1, 0.85], [0.12, 4.9, 0.], Paint::Leather),
        cuboid([0.12, 2.1, 1.6], [0.14, 3.35, 0.], Paint::Leather).turned([0., 0., -1.]),
        tubes(
            &[
                tube(vec![
                    [0.16, 4.3, -0.8, 0.05],
                    [0.18, 3.8, -0.86, 0.05],
                    [0.17, 3.3, -0.83, 0.05],
                ]),
                tube(vec![
                    [0.16, 4.3, 0.8, 0.05],
                    [0.18, 3.7, 0.84, 0.05],
                    [0.17, 3.45, 0.88, 0.05],
                ]),
            ],
            Paint::Leather,
            Section::POLE,
        ),
        cuboid([0.1, 0.45, 0.6], [0.21, 3.75, -0.35], Paint::DarkWood),
        sphere([0.1, 0.9, 0.6], [0.2, 3.5, 0.25], OLD_BLOOD),
        sphere([0.1, 0.6, 0.75], [0.2, 4.1, -0.15], Paint::Grime),
        sphere([0.1, 0.7, 0.5], [0.2, 2.8, -0.2], OLD_BLOOD),
        sphere([0.1, 0.25, 0.45], [0.22, 3.9, 0.5], Paint::Blood).turned([0., 25., 0.]),
        sphere([0.1, 0.5, 0.25], [0.22, 2.7, 0.35], Paint::Blood),
        sphere([0.12, 0.25, 0.12], [0.17, 2.2, 0.35], Paint::Blood),
        sphere([0.45, 0.1, 0.35], [0.4, 0.04, 0.35], Paint::Blood),
    ];
    made("stained apron on a hook", pieces).first(&[Paint::Leather, Paint::Blood, Paint::Iron])
}

/// A wooden bucket heaped with offal: banded red with blood, lumps of meat, a liver and a coil of
/// gut hanging over its rim, a bone end sticking up, blood run down its side to a puddle over an
/// older one, and flies over it.
fn bucket_of_offal() -> Made {
    let pieces = vec![
        post(1.1, 1.0, [0., 0.5, 0.], Paint::Wood)
            .tapered(1.15)
            .wearing(Material::Grain, 1.),
        post(1.16, 0.12, [0., 0.2, 0.], Paint::Worn),
        post(1.27, 0.12, [0., 0.86, 0.], Paint::Worn),
        tubes(
            &[tube(vec![
                [-0.64, 0.9, 0., 0.05],
                [-0.46, 1.02, 0.45, 0.05],
                [0., 1.06, 0.66, 0.05],
                [0.46, 1.02, 0.45, 0.05],
                [0.64, 0.9, 0., 0.05],
            ])],
            Paint::Iron,
            Section::POLE,
        ),
        post(1.2, 0.1, [0., 0.96, 0.], Paint::Blood),
        sphere([0.42, 0.26, 0.36], [-0.2, 1.06, -0.12], Paint::Meat),
        sphere([0.36, 0.22, 0.3], [0.18, 1.05, -0.25], Paint::Meat).turned([40., 0., 0.]),
        sphere([0.4, 0.18, 0.3], [-0.15, 1.08, 0.25], LIVER),
        tubes(
            &[tube(vec![
                [0.05, 1.06, 0.1, 0.07],
                [0.35, 1.12, 0.25, 0.08],
                [0.6, 1.02, 0.22, 0.07],
                [0.68, 0.78, 0.3, 0.07],
                [0.66, 0.5, 0.26, 0.06],
            ])],
            GUT,
            Section::POLE,
        ),
        rod(0.1, 0.4, [0.12, 1.2, 0.05], Paint::Bone, 30., 55.),
        sphere([0.16, 0.16, 0.16], [0.23, 1.36, -0.02], Paint::Bone),
        sphere([0.1, 0.4, 0.16], [0.6, 0.7, -0.25], Paint::Blood),
        sphere([0.9, 0.1, 0.6], [0.95, 0.04, -0.2], Paint::Blood),
        sphere([1.5, 0.1, 1.0], [0.6, 0.03, 0.1], OLD_BLOOD),
        Piece::new("cloud", [1.2, 0.8, 1.2], [0., 1.7, 0.], FLIES)
            .with("puff", json!("mote"))
            .with("count", json!(8))
            .with("cycle", json!(3.))
            .with("motion", json!("wander"))
            .with("sizes", json!([0.1, 0.1]))
            .with("opacity", json!(1.0)),
    ];
    made("bucket of offal", pieces).first(&[Paint::Wood, Paint::Blood, Paint::Meat])
}

/// A ledger of the dead left open on the floor: columns of names and a tally down its pages, a
/// red ribbon, a blot where the pen dripped, an inkpot with its quill in it and more ink spilled
/// beside it, a burnt-down candle stub in its pool of wax and a torn-out page.
fn ledger_and_quill() -> Made {
    let mut lines = vec![];
    for x0 in [-0.62, 0.08] {
        for i in 0..4 {
            let z = -0.3 + i as f64 * 0.17;
            let long = 0.42 - wob(x0 + i as f64) * 0.08;
            lines.push(tube(vec![[x0, 0.2, z, 0.05], [x0 + long, 0.2, z, 0.05]]));
        }
    }
    for i in 0..4 {
        let z = 0.12 + i as f64 * 0.1;
        lines.push(tube(vec![[0.5, 0.2, z - 0.05, 0.05], [0.5, 0.2, z + 0.03, 0.05]]));
    }
    let lean = (0.25_f64).atan2(0.6).to_degrees();
    let pieces = vec![
        cuboid([1.4, 0.1, 0.95], [0., 0.05, 0.], Paint::Leather),
        cuboid([0.66, 0.12, 0.88], [-0.34, 0.14, 0.], PAPER).turned([0., 0., -3.]),
        cuboid([0.66, 0.12, 0.88], [0.34, 0.14, 0.], PAPER).turned([0., 0., 3.]),
        tubes(&lines, FADED_INK, Section::POLE),
        cuboid([0.1, 0.1, 0.45], [0.02, 0.15, 0.55], Paint::Red).turned([8., 0., 0.]),
        sphere([0.2, 0.1, 0.16], [0.28, 0.19, 0.3], INK),
        post(0.26, 0.18, [0.95, 0.09, -0.25], Paint::Slate),
        post(0.14, 0.1, [0.95, 0.16, -0.25], INK),
        tubes(
            &[tube(vec![[0.95, 0.15, -0.25, 0.05], [1.2, 0.75, -0.22, 0.05]])],
            Paint::Shell,
            Section::POLE,
        ),
        sphere([0.16, 0.45, 0.1], [1.14, 0.6, -0.23], Paint::Shell).turned([0., 0., -lean]),
        sphere([0.45, 0.1, 0.3], [0.9, 0.03, 0.15], INK),
        post(0.16, 0.18, [-0.95, 0.09, -0.3], TALLOW),
        sphere([0.45, 0.1, 0.38], [-0.95, 0.04, -0.3], TALLOW),
        sphere([0.1, 0.1, 0.1], [-0.95, 0.2, -0.3], Paint::Stitching),
        cuboid([0.6, 0.1, 0.45], [-0.95, 0.05, 0.4], PAPER).turned([25., 0., 0.]),
    ];
    made("ledger and quill", pieces).first(&[Paint::Leather, Paint::Red, Paint::Slate])
}

/// A plague doctor's beaked mask on a wooden head stand, its broad black hat on top: a leather
/// mask with a long beak curving down, round glass eyes in brass rims, a strap round the back and
/// stitches down the beak, its tip rubbed pale.
fn beaked_mask() -> Made {
    // The beak's cone, tipped from up to point +x and 15 degrees down.
    let lean = 105_f64;
    let (s, c) = lean.to_radians().sin_cos();
    let beak = |f: f64| [0.27 + s * f, 1.2 + c * f];
    let mid = beak(0.42);
    let tip = beak(0.8);
    let pieces = vec![
        post(0.7, 0.12, [0., 0.06, 0.], Paint::DarkWood).tapered(0.85),
        post(0.16, 0.85, [0., 0.5, 0.], Paint::DarkWood),
        sphere([0.55, 0.65, 0.55], [0., 1.25, 0.], Paint::Wood),
        sphere([0.62, 0.6, 0.62], [0.05, 1.26, 0.], Paint::Leather),
        cone([0.34, 0.85, 0.3], [mid[0], mid[1], 0.], Paint::Leather).turned([0., 0., -lean]),
        sphere([0.1, 0.1, 0.1], [tip[0], tip[1], 0.], Paint::Patch),
        tubes(
            &[tube(vec![
                [0.3, 1.32, 0., 0.05],
                [0.55, 1.18, 0., 0.05],
                [0.8, 1.06, 0., 0.05],
            ])],
            Paint::Stitching,
            Section::POLE,
        ),
        tubes(&[ring([0., 1.2, 0.], 0.32, 0.05)], Paint::Leather, Section::POLE),
        Piece::new("cylinder", [0.22, 0.1, 0.22], [0.3, 1.38, -0.14], Paint::Bronze).turned([0., 0., 90.]),
        Piece::new("cylinder", [0.22, 0.1, 0.22], [0.3, 1.38, 0.14], Paint::Bronze).turned([0., 0., 90.]),
        Piece::new("cylinder", [0.16, 0.1, 0.16], [0.33, 1.38, -0.14], Paint::Glass).turned([0., 0., 90.]),
        Piece::new("cylinder", [0.16, 0.1, 0.16], [0.33, 1.38, 0.14], Paint::Glass).turned([0., 0., 90.]),
        post(1.05, 0.1, [0., 1.6, 0.], FELT).turned([0., 0., 4.]),
        post(0.6, 0.4, [0., 1.82, 0.], FELT).tapered(0.85),
        post(0.62, 0.1, [0., 1.7, 0.], Paint::Leather),
    ];
    made("beaked mask on a stand", pieces).first(&[Paint::Leather, Paint::DarkWood, Paint::Bronze])
}

/// A stone mortar of crushed herbs, its pestle left leaning in it, green dust spilled round it,
/// two bundles of herbs tied with string, garlic and dried flower heads.
fn mortar_and_pestle() -> Made {
    let mut pieces = vec![
        post(0.66, 0.1, [0., 0.05, 0.], Paint::LightStone),
        post(0.56, 0.38, [0., 0.28, 0.], Paint::Stone).tapered(1.2),
        post(0.44, 0.3, [0., 0.4, 0.], HERB).hole(),
        post(0.44, 0.1, [0., 0.27, 0.], HERB),
        rod(0.13, 0.7, [0.22, 0.55, 0.], Paint::LightStone, 0., 50.),
        sphere([0.6, 0.1, 0.4], [0.45, 0.03, -0.15], HERB),
    ];
    let mut stems = vec![];
    for (x, z, yaw) in [(-0.7, 0.3, 20.), (-0.5, -0.4, -30.)] {
        for i in 0..3 {
            let off = (i as f64 - 1.) * 0.06;
            let [ax, az] = yawed([-0.35, off], yaw);
            let [bx, bz] = yawed([0.3, off * 2.5], yaw);
            stems.push(tube(vec![
                [x + ax, 0.06, z + az, 0.05],
                [x + bx, 0.07, z + bz, 0.05],
            ]));
        }
        let [lx, lz] = yawed([0.22, 0.], yaw);
        pieces.push(sphere([0.4, 0.18, 0.32], [x + lx, 0.09, z + lz], Paint::Leaves).turned([yaw, 0., 0.]));
        let [tx, tz] = yawed([-0.15, 0.], yaw);
        pieces.push(rod(0.16, 0.1, [x + tx, 0.07, z + tz], Paint::Rope, yaw, 0.));
    }
    pieces.push(tubes(&stems, Paint::Moss, Section::POLE));
    for &(x, z) in &[(0.55, 0.35), (0.72, 0.22)] {
        pieces.push(sphere([0.18, 0.15, 0.18], [x, 0.075, z], Paint::Fixed("#e8e0c8")));
    }
    for &(x, z) in &[(-0.1, 0.55), (0.1, 0.62), (0.75, -0.45)] {
        pieces.push(sphere([0.12, 0.1, 0.12], [x, 0.05, z], Paint::Violet));
    }
    for &(x, z) in &[(0.3, -0.5), (-0.25, 0.65), (0.6, 0.05)] {
        pieces.push(sphere([0.14, 0.1, 0.1], [x, 0.04, z], Paint::PaleLeaves));
    }
    made("mortar and pestle", pieces).first(&[Paint::Stone, Paint::Leaves, Paint::LightStone])
}

/// A window boarded up for quarantine, its back on the wall at x = 0 and its face to +x, its sill
/// at 3.4 ft: a stone frame, dark behind the boards, four weathered boards nailed across at odd
/// angles, a big red cross daubed over them and running, and a torn notice nailed below.
fn boarded_window() -> Made {
    let mut pieces = vec![
        cuboid([0.1, 3.0, 2.6], [0.05, 5.0, 0.], HOLLOW),
        cuboid([0.5, 0.3, 3.3], [0.25, 3.35, 0.], Paint::LightStone),
        cuboid([0.4, 0.35, 3.2], [0.2, 6.68, 0.], Paint::LightStone),
    ];
    for z in [-1.45, 1.45] {
        pieces.push(cuboid([0.35, 3.0, 0.3], [0.17, 5.0, z], Paint::Stone));
    }
    let mut nails = vec![];
    for (i, &(y, tilt, w)) in [
        (3.95, 6., 0.55),
        (4.75, -9., 0.6),
        (5.5, 4., 0.5),
        (6.2, -5., 0.6),
    ]
    .iter()
    .enumerate()
    {
        let long = 3.5 + wob(i as f64) * 0.2;
        pieces.push(
            cuboid(
                [0.16, w, long],
                [0.42, y, wob(i as f64 + 4.) * 0.1],
                Paint::Weathered,
            )
            .turned([0., tilt, 0.])
            .wearing(Material::Grain, 1.5),
        );
        for side in [-1., 1.] {
            let z = side * 1.45;
            let ny = y - z * tilt.to_radians().tan();
            nails.push(tube(vec![[0.5, ny, z, 0.05], [0.56, ny, z, 0.05]]));
        }
    }
    pieces.push(tubes(&nails, Paint::Iron, Section::POLE));
    pieces.push(cuboid([0.1, 2.9, 0.35], [0.54, 5.05, 0.05], Paint::Red));
    pieces.push(cuboid([0.1, 0.35, 2.3], [0.55, 5.35, 0.05], Paint::Red));
    for &(z, long) in &[(-0.08_f64, 0.5), (0.12, 0.3), (-0.8, 0.35), (0.7, 0.45)] {
        let y = if z.abs() > 0.5 { 5.17 } else { 3.6 };
        pieces.push(cuboid([0.1, long, 0.1], [0.55, y - long / 2., z], Paint::Red));
    }
    pieces.push(cuboid([0.1, 0.7, 0.5], [0.53, 4.25, -0.95], PAPER).turned([0., -6., 0.]));
    pieces.push(cuboid([0.1, 0.12, 0.12], [0.56, 4.55, -0.95], Paint::Iron));
    made("boarded window", pieces).first(&[Paint::Weathered, Paint::Red, Paint::Stone])
}

/// Quicklime, for burying the dead: a burlap sack slumped on its side and split, white powder
/// spilled from it in a fan that thins out toward +x, a tin scoop left in it and boot prints
/// trodden through it.
fn spilled_lime() -> Made {
    let mut s = Steady::named("plague/spilled lime");
    let mut pieces = vec![
        sphere([1.0, 0.42, 0.75], [-0.75, 0.2, 0.], Paint::Canvas)
            .turned([10., 0., 0.])
            .wearing(Material::Burlap, 1.),
        sphere([0.35, 0.3, 0.4], [-1.25, 0.18, 0.05], Paint::Canvas).wearing(Material::Burlap, 1.),
        post(0.2, 0.12, [-1.35, 0.2, 0.05], Paint::Rope).turned([0., 0., 90.]),
        sphere([0.5, 0.2, 0.45], [-0.3, 0.1, 0.], LIME),
        sphere([1.3, 0.1, 0.9], [0.2, 0.04, 0.], LIME),
    ];
    for [x, z] in lopsided(&mut s, 9, 0.8) {
        let w = s.next(0.2, 0.45);
        pieces.push(sphere([w, 0.1, w * 0.8], [x + 0.6, 0.03, z * 1.2], LIME).turned([
            s.next(0., 180.),
            0.,
            0.,
        ]));
    }
    // Boot prints, dark through the white.
    for (i, &(x, z)) in [(0.05, -0.25), (0.45, 0.2), (0.85, -0.2)].iter().enumerate() {
        pieces.push(cuboid([0.36, 0.1, 0.16], [x, 0.06, z], TRODDEN).turned([wob(i as f64) * 10., 0., 0.]));
    }
    pieces.push(cuboid([0.35, 0.12, 0.25], [0.55, 0.08, 0.45], Paint::Worn).turned([40., 0., 0.]));
    pieces.push(rod(0.1, 0.25, [0.4, 0.08, 0.62], Paint::Worn, 40., 0.));
    made("spilled lime", pieces).first(&[LIME, Paint::Canvas, Paint::Worn])
}

/// A gravedigger's shovel dropped on a heap of fresh grave dirt, its rusted blade caked and its
/// haft down on the floor: dark wet clods, a scrap of shroud and bits of old bone turned up.
fn grave_dirt_shovel() -> Made {
    let mut pieces = vec![
        dome([1.8, 0.35, 1.2], [-0.3, 0., 0.], Paint::Soil),
        dome([1.1, 0.3, 0.7], [-0.4, 0.03, 0.05], WET_DIRT),
        cuboid([0.7, 0.1, 0.55], [-0.2, 0.33, 0.], Paint::Rusty).turned([0., 0., -6.]),
        sphere([0.45, 0.1, 0.35], [-0.28, 0.38, 0.03], WET_DIRT),
        cuboid([0.25, 0.14, 0.18], [0.18, 0.3, 0.], Paint::Rusty),
        rod(0.14, 2.9, [1.7, 0.18, 0.], Paint::Wood, 0., -4.),
        tubes(
            &[tube(vec![
                [3.15, 0.08, -0.2, 0.05],
                [3.4, 0.07, -0.2, 0.05],
                [3.4, 0.07, 0.2, 0.05],
                [3.15, 0.08, 0.2, 0.05],
            ])],
            Paint::Wood,
            Section::POLE,
        ),
        cuboid([0.45, 0.1, 0.35], [-0.9, 0.12, -0.45], DINGY).turned([30., 0., 8.]),
    ];
    for &(x, z, w) in &[
        (0.5, 0.45, 0.2),
        (0.7, -0.4, 0.16),
        (-1.2, 0.4, 0.22),
        (0.35, -0.6, 0.14),
        (-1.3, -0.2, 0.18),
    ] {
        pieces.push(dodecahedron(
            [w, (w * 0.7).max(0.1), w],
            [x, w * 0.3, z],
            WET_DIRT,
        ));
    }
    pieces.extend(crate::remains::bone(0.35, 0.1, [-0.7, 0.2, 0.4], 40.));
    pieces.push(sphere([0.14, 0.1, 0.12], [0.1, 0.06, 0.6], Paint::Bone));
    made("grave-dirt shovel", pieces).first(&[Paint::Soil, Paint::Wood, Paint::Rusty])
}
