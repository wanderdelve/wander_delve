//! What dresses a fortified town built on a great bridge over a gorge, held by a robber lord who
//! taxes all that crosses: toll booths, a swinging toll pike, a chain boom and its windlass, a
//! treadwheel crane and small jib cranes, basket lifts, pilings and starlings round the piers,
//! scaffolds and a cliff stair down the gorge, braces under the span, a waterwheel in an arch, a
//! shrine, parapets and railings, heads on spikes, a gibbet, a board of tolls in pictures, a
//! steelyard, strongboxes, seized goods, a privy over the water, a crossbow rack, a cart
//! barricade, mooring posts, counterweights, lanterns, a toll bell, a counting table, shop
//! fronts, a plank walkway and eel traps. Under the bridge a troll keeps its den in a flooded
//! cave: its bed, its hoard of unpaid tolls, prisoners' cages, a cooking pit, a carcass heap, its
//! club and the shallows.
//!
//! Smaller things set the time: tally sticks, spilled coins, rope coils, pulley blocks, buckets
//! on ropes, nests and droppings, loose planks and broken staves, lanterns on hooks, a tar pot,
//! fishing lines over a parapet, muck on the road, things dropped, keys and a padlock, a ledger,
//! spent crossbow bolts, river weed and a dice game.
//!
//! Everything is timber, rope, wrought iron, stone, leather, wax and parchment, made by hand. A
//! wall thing's back is on a wall at x = 0 and it reaches out along +x. A hanging thing hangs
//! down from its origin, every piece at or below it. Things with water in them put foam's place
//! in the palette where their flowing surfaces name it.

use crate::harbour::{coil, ring};
use crate::kit::*;
use crate::remains::skull;
use crate::street::{crate_box, lantern};
use crate::volcanic::{embers, plume};
use serde_json::{Value, json};
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "bridge-town";

const FOAM: Paint = Paint::Fixed("#eef3f2");
const SPRAY: Paint = Paint::Fixed("#e6eef0");
const FIRE: &str = "#ff8a2a";
const CANDLE: &str = "#ffc23a";
const WAX: Paint = Paint::Fixed("#ece4d0");
const SKIN: Paint = Paint::Fixed("#d8b898");
const SILVER: Paint = Paint::Fixed("#c4c8cc");
const TAR: Paint = Paint::Fixed("#2e2826");
const TAR_STAIN: Paint = Paint::Fixed("#4a3c30");
const MUCK: Paint = Paint::Fixed("#6a5636");
const STAIN: Paint = Paint::Fixed("#6a5a3a");
const SHADOW: Paint = Paint::Fixed("#3a2c22");
const FLEECE: Paint = Paint::Fixed("#f2eee2");
const FEATHER: Paint = Paint::Fixed("#e8e4dc");
const DROPPING: Paint = Paint::Fixed("#ece8dc");
const OLD_BLOOD: Paint = Paint::Fixed("#5a2a22");
const TARRED: Paint = Paint::Fixed("#5a4232");
const WET: Paint = Paint::Fixed("#4a5458");
const EEL: Paint = Paint::Fixed("#5a6040");
const DRIP: Paint = Paint::Fixed("#a8c8d4");
const GLASS: Paint = Paint::Shining("#f0d890", 85);

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    hero(&mut all);
    den(&mut all);
    all.extend(small());
    for m in &mut all {
        for p in &mut m.pieces {
            if !matches!(p.kind, "tubes" | "flowingSurface" | "cloud") {
                p.size = p.size.map(|v| v.max(THINNEST_FT));
            }
        }
    }
    all
}

fn hero(all: &mut Vec<Made>) {
    for m in set(NAME, "toll booth", 2, toll_booth) {
        all.push(
            m.first(&[Paint::Weathered, Paint::DarkWood, Paint::RoofRed])
                .tagged(&["toll", "booth", "gate", "bridge-town", "bridge"]),
        );
    }
    for m in set(NAME, "toll pike", 2, |_, k| toll_pike(k == 2)) {
        all.push(
            m.first(&[Paint::LightWood, Paint::Worn, Paint::Stone])
                .see_through()
                .tagged(&["toll", "pike", "gate", "barrier", "bridge-town", "bridge"]),
        );
    }
    all.push(
        chain_boom()
            .repeating([BOOM_FT, 0., 0.])
            .see_through()
            .low_blocking()
            .tagged(&["chain", "boom", "barrier", "gate", "bridge-town", "repeating"]),
    );
    all.push(windlass().tagged(&["windlass", "capstan", "chain", "boom", "bridge-town"]));
    all.push(treadwheel_crane().see_through().tagged(&[
        "crane",
        "treadwheel",
        "hoist",
        "bridge-town",
        "bridge",
    ]));
    for m in set(NAME, "jib crane", 2, |_, k| jib_crane(k)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Rope, Paint::Worn])
                .see_through()
                .tagged(&["crane", "hoist", "pulley", "bridge-town", "bridge"]),
        );
    }
    for m in set(NAME, "basket lift", 2, |_, k| basket_lift(k)) {
        all.push(
            m.first(&[Paint::Straw, Paint::Rope, Paint::Weathered])
                .walk_through()
                .see_through()
                .tagged(&["basket", "lift", "rope", "hanging", "bridge-town"]),
        );
    }
    for m in set(NAME, "pilings", 3, pilings) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Worn, Paint::Water, FOAM])
                .tagged(&["pilings", "piles", "water", "pier", "bridge-town", "bridge"]),
        );
    }
    for m in set(NAME, "starling", 2, starling) {
        all.push(
            m.first(&[
                Paint::Stone,
                Paint::Weathered,
                Paint::LightStone,
                Paint::Water,
                FOAM,
            ])
            .tagged(&["starling", "pier", "cutwater", "water", "bridge-town", "bridge"]),
        );
    }
    for m in set(NAME, "scaffold", 3, scaffold) {
        all.push(
            m.first(&[Paint::PaleWood, Paint::Weathered, Paint::Rope])
                .see_through()
                .tagged(&["scaffold", "ladder", "wall", "underspan", "bridge-town"]),
        );
    }
    all.push(
        cliff_stair()
            .first(&[Paint::Weathered, Paint::Wood, Paint::Rope])
            .repeating([0., STAIR_FT, 0.])
            .see_through()
            .tagged(&[
                "stairs",
                "steps",
                "cliff",
                "wall",
                "underspan",
                "bridge-town",
                "repeating",
            ]),
    );
    for m in set(NAME, "under-braces", 2, |_, k| under_braces(k)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Worn, Paint::LightStone])
                .see_through()
                .tagged(&[
                    "braces",
                    "struts",
                    "timber",
                    "hanging",
                    "wall",
                    "underspan",
                    "bridge-town",
                ]),
        );
    }
    all.push(arch_waterwheel().tagged(&["waterwheel", "wheel", "arch", "water", "bridge-town", "bridge"]));
    all.push(
        bridge_shrine()
            .with("light", candle_light(14., 0.8, [1.9, 3.6, 0.]))
            .tagged(&[
                "shrine",
                "saint",
                "candles",
                "wall",
                "built-in",
                "light",
                "bridge-town",
            ]),
    );
    all.push(parapet().repeating([PARAPET_FT, 0., 0.]).tagged(&[
        "parapet",
        "wall",
        "stone",
        "bridge-town",
        "bridge",
        "repeating",
    ]));
    all.push(railing().repeating([RAIL_FT, 0., 0.]).see_through().tagged(&[
        "railing",
        "fence",
        "timber",
        "bridge-town",
        "bridge",
        "repeating",
    ]));
    all.push(broken_railing().see_through().tagged(&[
        "railing",
        "fence",
        "broken",
        "timber",
        "bridge-town",
        "bridge",
    ]));
    for m in set(NAME, "heads on spikes", 2, |_, k| heads_on_spikes(k)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Bone, Paint::Worn])
                .see_through()
                .tagged(&["heads", "spikes", "skulls", "gatehouse", "bridge-town"]),
        );
    }
    all.push(
        gibbet_cage()
            .see_through()
            .tagged(&["gibbet", "cage", "iron", "bones", "bridge-town"]),
    );
    all.push(tariff_board().tagged(&["tariff", "board", "toll", "tally", "bridge-town"]));
    all.push(
        steelyard()
            .see_through()
            .tagged(&["steelyard", "scales", "weigh", "toll", "bridge-town"]),
    );
    for m in set(NAME, "strongbox", 2, |s, k| strongbox(s, k == 2)) {
        all.push(m.first(&[Paint::Wood, Paint::Worn, Paint::Gold]).tagged(&[
            "strongbox",
            "chest",
            "coins",
            "toll",
            "bridge-town",
        ]));
    }
    for m in set(NAME, "seized goods", 3, seized_goods) {
        all.push(m.first(&[Paint::Canvas, Paint::RedWood, Paint::Fabric]).tagged(&[
            "goods",
            "bales",
            "barrels",
            "sacks",
            "toll",
            "bridge-town",
        ]));
    }
    all.push(
        garderobe()
            .first(&[Paint::Weathered, Paint::DarkWood, Paint::RoofRed])
            .tagged(&["garderobe", "privy", "wall", "built-in", "bridge-town", "bridge"]),
    );
    all.push(
        crossbow_rack()
            .see_through()
            .tagged(&["crossbow", "rack", "weapons", "bolts", "bridge-town"]),
    );
    for m in set(NAME, "cart barricade", 2, cart_barricade) {
        all.push(m.first(&[Paint::Wood, Paint::DarkWood, Paint::RedWood]).tagged(&[
            "cart",
            "barricade",
            "barrels",
            "barrier",
            "bridge-town",
        ]));
    }
    for k in 1..=2 {
        let m = mooring_post(&mut Steady::named(&format!("{NAME}/mooring post/{k}")), k);
        all.push(m.tagged(&["mooring", "post", "ring", "water", "bridge-town"]));
    }
    all.push(counterweight().walk_through().see_through().tagged(&[
        "counterweight",
        "stone",
        "rope",
        "hanging",
        "bridge-town",
    ]));
    for m in set(NAME, "lantern post", 2, |_, k| lantern_post(k)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Iron, Paint::Stone])
                .see_through()
                .tagged(&["lantern", "post", "lamp", "light", "bridge-town"]),
        );
    }
    all.push(
        toll_bell()
            .see_through()
            .tagged(&["bell", "toll", "frame", "gate", "bridge-town"]),
    );
    all.push(
        counting_table()
            .with("light", candle_light(8., 0.5, [2.3, 3.4, -0.8]))
            .tagged(&["table", "coins", "counting", "toll", "light", "bridge-town"]),
    );
    for m in [shop_front(1), shop_front(2)] {
        all.push(m.tagged(&[
            "shop",
            "counter",
            "shutter",
            "wall",
            "built-in",
            "market",
            "bridge-town",
        ]));
    }
    all.push(
        plank_walkway()
            .repeating([WALK_FT, 0., 0.])
            .see_through()
            .tagged(&[
                "walkway",
                "planks",
                "rope",
                "underspan",
                "bridge-town",
                "repeating",
            ]),
    );
    for m in set(NAME, "eel traps", 2, eel_traps) {
        all.push(
            m.first(&[Paint::Straw, Paint::Wood, Paint::Rope])
                .low_blocking()
                .tagged(&["eel", "traps", "wicker", "fishing", "water", "bridge-town"]),
        );
    }
}

fn den(all: &mut Vec<Made>) {
    all.push(troll_bed().walk_through().low_blocking().tagged(&[
        "troll",
        "bed",
        "furs",
        "straw",
        "den",
        "cave",
        "bridge-town",
    ]));
    all.push(troll_hoard().low_blocking().tagged(&[
        "troll",
        "hoard",
        "coins",
        "treasure",
        "den",
        "bridge-town",
    ]));
    for m in set(NAME, "prisoner cage", 2, |_, k| prisoner_cage(k)) {
        all.push(
            m.first(&[Paint::Bark, Paint::Weathered, Paint::Rope])
                .see_through()
                .tagged(&["cage", "prisoner", "rope", "troll", "den", "bridge-town"]),
        );
    }
    all.push(
        troll_cookpit()
            .with("light", fire_light(40., 1.4, [0., 2., 0.]))
            .see_through()
            .tagged(&[
                "troll",
                "fire",
                "spit",
                "pit",
                "cooking",
                "den",
                "light",
                "bridge-town",
            ]),
    );
    all.push(carcass_heap().low_blocking().tagged(&[
        "carcass",
        "bones",
        "skulls",
        "cart",
        "troll",
        "den",
        "bridge-town",
    ]));
    all.push(troll_club().walk_through().see_through().low_blocking().tagged(&[
        "club",
        "weapon",
        "troll",
        "den",
        "bridge-town",
    ]));
    for m in set(NAME, "shallows", 2, shallows) {
        all.push(
            m.first(&[Paint::Water, FOAM, Paint::Rock])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["water", "shallows", "pool", "cave", "den", "bridge-town"]),
        );
    }
}

// Helpers.

fn fire_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ff9a40", "motion": "flicker", "radius": radius, "strength": strength, "at": at})
}

fn lamp_light(radius: f64, strength: f64, at: [f64; 3], also: &[[f64; 3]]) -> Value {
    let mut light =
        json!({"color": "#ffcf7a", "motion": "flicker", "radius": radius, "strength": strength, "at": at});
    if !also.is_empty() {
        light["also"] = json!(also);
    }
    light
}

fn candle_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ffad5c", "motion": "flicker", "radius": radius, "strength": strength, "at": at})
}

/// Stock fire: a tongue licking up `h` from each spot in `wicks`, `r` round at its foot, each
/// flickering on its own.
fn tongues(wicks: &[[f64; 3]], h: f64, r: f64, hex: &'static str, sway: f64) -> Piece {
    let all: Vec<Tube> = wicks
        .iter()
        .enumerate()
        .map(|(i, &[x, y, z])| {
            let k = i as f64 * 3.7;
            tube(vec![
                [x, y, z, r],
                [
                    x + wob(k) * r * 0.4,
                    y + h * 0.4,
                    z + wob(k + 1.) * r * 0.3,
                    r * 0.8,
                ],
                [x + wob(k + 2.) * r * 0.5, y + h, z, (r * 0.15).max(0.02)],
            ])
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&all, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(hex))
        .with("surface", json!("flame"))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": sway}))
        .with("speed", json!(1.6 + h))
        .with("tubes", json!(packed))
}

/// A still disc of water `radius` across at `at`, barely stirring, foam about its rim; foam sits
/// at `foam` in the palette.
fn water_disc(radius: f64, at: [f64; 3], foam: u32) -> Piece {
    Piece::new(
        "flowingSurface",
        [radius * 2., 0.1, radius * 2.],
        at,
        Paint::Water,
    )
    .with("surface", json!("water"))
    .with("patch", json!({"radius": radius, "out": 0.03, "swirl": 0.06}))
    .with(
        "over",
        json!({"surface": "foam", "color": foam, "edges": 0.3, "slow": 0.05, "sharp": 0.4}),
    )
}

/// Water running along each of `strips` ([x, y, z, width], from the piece's middle `at`), its
/// `surface` water or whitewater, `speed` feet a second, `froth` how much foam it carries.
fn water_strips(
    size: [f64; 3],
    at: [f64; 3],
    strips: Vec<Vec<[f64; 4]>>,
    surface: &str,
    speed: f64,
    froth: f64,
    foam: u32,
) -> Piece {
    Piece::new("flowingSurface", size, at, Paint::Water)
        .with("surface", json!(surface))
        .with("strips", json!(strips))
        .with("speed", json!(speed))
        .with("ripple", json!(0.08))
        .with(
            "over",
            json!({"surface": "foam", "color": foam, "edges": froth, "fast": froth, "sharp": 0.4}),
        )
}

/// A straight timber from `a` to `b`, `r` from its middle to a face.
fn timber(a: [f64; 3], b: [f64; 3], r: f64) -> Tube {
    tube(vec![[a[0], a[1], a[2], r], [b[0], b[1], b[2], r]])
}

/// A hand-hewn pole from `a` to `b`, wavering a little.
fn pole(a: [f64; 3], b: [f64; 3], r: f64, seed: f64) -> Tube {
    let long = dist(a, b);
    tube(wavering(a, b, 3, (long * 0.012).min(0.12), r, seed))
}

/// A rope from `a` to `b` sagging `sag` at its middle.
fn sagging(a: [f64; 3], b: [f64; 3], sag: f64, r: f64) -> Tube {
    let n = 8;
    tube(
        (0..=n)
            .map(|i| {
                let f = i as f64 / n as f64;
                [
                    a[0] + (b[0] - a[0]) * f,
                    a[1] + (b[1] - a[1]) * f - sag * 4. * f * (1. - f),
                    a[2] + (b[2] - a[2]) * f,
                    r,
                ]
            })
            .collect(),
    )
}

/// Square timbers.
fn beams(all: &[Tube], paint: Paint) -> Piece {
    tubes(all, paint, Section::plank(1.))
}

/// Round poles.
fn poles(all: &[Tube], paint: Paint) -> Piece {
    tubes(all, paint, Section::POLE)
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}

fn norm([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt().max(1e-9);
    [x / l, y / l, z / l]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A chain link `long` long centred at `at`, running along `dir`, lying flat or on edge.
fn link(at: [f64; 3], dir: [f64; 3], long: f64, upright: bool, t: f64) -> Tube {
    let u = norm(dir);
    let side = if u[1].abs() > 0.95 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let flat = norm(cross(side, u));
    let v = if upright { norm(cross(u, flat)) } else { flat };
    tube(
        (0..=12)
            .map(|i| {
                let (s, c) = (i as f64 / 12. * TAU).sin_cos();
                [
                    at[0] + u[0] * c * long / 2. + v[0] * s * long * 0.3,
                    at[1] + u[1] * c * long / 2. + v[1] * s * long * 0.3,
                    at[2] + u[2] * c * long / 2. + v[2] * s * long * 0.3,
                    t,
                ]
            })
            .collect(),
    )
}

/// A chain of links `long` long and `t` thick slung from `a` to `b`, sagging `sag` at its middle.
fn slung_chain(a: [f64; 3], b: [f64; 3], sag: f64, long: f64, t: f64) -> Vec<Tube> {
    let n = ((dist(a, b) + sag) / (long * 0.78)).round().max(1.) as usize;
    (0..n)
        .map(|i| {
            let f = (i as f64 + 0.5) / n as f64;
            let at = [
                a[0] + (b[0] - a[0]) * f,
                a[1] + (b[1] - a[1]) * f - sag * 4. * f * (1. - f),
                a[2] + (b[2] - a[2]) * f,
            ];
            let dir = [b[0] - a[0], b[1] - a[1] - sag * 4. * (1. - 2. * f), b[2] - a[2]];
            link(at, dir, long, i % 2 == 1, t)
        })
        .collect()
}

/// A ring `r` round in the plane through `at` across `u` and `v`.
fn hoop(at: [f64; 3], r: f64, t: f64, u: [f64; 3], v: [f64; 3]) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 / 16. * TAU).sin_cos();
                [
                    at[0] + (u[0] * c + v[0] * s) * r,
                    at[1] + (u[1] * c + v[1] * s) * r,
                    at[2] + (u[2] * c + v[2] * s) * r,
                    t,
                ]
            })
            .collect(),
    )
}

/// A spoked wheel `d` across at `at` in the plane across `u` and `v`: its rim and spokes as
/// tubes, and its hub.
fn wheel_of(d: f64, at: [f64; 3], u: [f64; 3], v: [f64; 3], spokes: usize) -> (Vec<Tube>, Piece) {
    let r = d / 2. - 0.14;
    let mut all = vec![hoop(at, r, 0.14, u, v)];
    for k in 0..spokes {
        let (s, c) = (k as f64 / spokes as f64 * TAU).sin_cos();
        let end = [
            at[0] + (u[0] * c + v[0] * s) * r,
            at[1] + (u[1] * c + v[1] * s) * r,
            at[2] + (u[2] * c + v[2] * s) * r,
        ];
        all.push(timber(at, end, 0.08));
    }
    let hub = d * 0.22;
    (all, sphere([hub, hub, hub], at, Paint::Worn))
}

/// Where `[x, z]` goes when turned `yaw` degrees about up, as a piece's turn turns it.
fn yawed([x, z]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, -x * s + z * c]
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A barrel `d` across and `h` long, standing with its foot's middle at `at`, or lying on its
/// side along `yaw` when `lying`: staves, two broad hoops, a head.
fn barrel(d: f64, h: f64, at: [f64; 3], lying: Option<f64>) -> Vec<Piece> {
    let parts = [
        (post(d, h, [0., 0., 0.], Paint::RedWood), true),
        (post(d + 0.08, h * 0.14, [0., -h * 0.3, 0.], Paint::Worn), false),
        (post(d + 0.08, h * 0.14, [0., h * 0.3, 0.], Paint::Worn), false),
        (
            post(d * 0.86, 0.1, [0., h / 2. + 0.02, 0.], Paint::LightWood),
            false,
        ),
    ];
    parts
        .into_iter()
        .map(|(p, grain)| {
            let p = if grain { p.wearing(Material::Grain, 1.) } else { p };
            match lying {
                None => {
                    let mut p = p;
                    p.at = [at[0], at[1] + h / 2. + p.at[1], at[2]];
                    p
                }
                Some(yaw) => {
                    let [dx, dz] = yawed([-p.at[1], 0.], yaw);
                    let mut p = p.turned([yaw, 0., 90.]);
                    p.at = [at[0] + dx, at[1] + d / 2., at[2] + dz];
                    p
                }
            }
        })
        .collect()
}

/// A sack `w` across slumped at `[x, z]`, turned `yaw`: a stuffed body and its tied neck.
fn sack(w: f64, [x, y, z]: [f64; 3], yaw: f64, paint: Paint) -> Vec<Piece> {
    vec![
        sphere([w, w * 0.8, w * 0.85], [x, y + w * 0.36, z], paint)
            .turned([yaw, 0., 0.])
            .wearing(Material::Burlap, 0.6),
        sphere([w * 0.3, w * 0.3, w * 0.3], [x, y + w * 0.78, z], paint),
    ]
}

/// A bale `size` of cloth or wool bound in canvas, its foot's middle at `at`, turned `yaw`, two
/// rope bands round it.
fn bale(size: [f64; 3], at: [f64; 3], yaw: f64) -> Vec<Piece> {
    let [w, h, d] = size;
    let mid = [at[0], at[1] + h / 2., at[2]];
    let band = |f: f64| {
        let [dx, dz] = yawed([w * f, 0.], yaw);
        cuboid(
            [0.2, h + 0.06, d + 0.06],
            [mid[0] + dx, mid[1], mid[2] + dz],
            Paint::Rope,
        )
        .turned([yaw, 0., 0.])
    };
    vec![
        cuboid(size, mid, Paint::Canvas)
            .turned([yaw, 0., 0.])
            .wearing(Material::Burlap, 0.8),
        band(-0.28),
        band(0.28),
    ]
}

/// A coin lying at `at`, tipped `tilt` degrees.
fn coin(at: [f64; 3], tilt: f64, paint: Paint) -> Piece {
    post(0.24, 0.1, at, paint).turned([0., tilt, tilt * 0.6])
}

/// Where a bit of a clump lies, in a patch `w` by `d`: bunched toward its -x side when `side`,
/// or toward its middle, thinning out.
fn spot(s: &mut Steady, [w, d]: [f64; 2], side: bool) -> [f64; 2] {
    let u = s.next(0., 1.);
    if side {
        let x = (u.powf(1.8) - 0.5) * w;
        let z = s.next(-0.5, 0.5) * d * (1. - 0.5 * u);
        [x, z]
    } else {
        let [x, z] = round(u.powf(1.6) * 0.5, s.next(0., 360.));
        [x * w, z * d]
    }
}

/// A flat ragged patch `w` by `d` at `at`, lying just over the floor.
fn patch(s: &mut Steady, w: f64, d: f64, at: [f64; 3], paint: Paint) -> Piece {
    let n = 9;
    let outline: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64 * 360. + s.next(-12., 12.)).to_radians();
            let r = 0.5 * s.next(0.55, 1.0);
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    Piece::new("polygon", [w, 0.1, d], at, paint)
        .with("outline", json!(outline))
        .turned([s.next(0., 360.), 0., 0.])
}

/// A lump `w` across and `h` high sitting at (x, z), a little sunk in the floor.
fn lump(s: &mut Steady, w: f64, h: f64, [x, z]: [f64; 2], paint: Paint) -> Piece {
    let (w, h) = (w.max(0.1), h.max(0.1));
    let d = (w * s.next(0.7, 1.0)).max(0.1);
    dodecahedron([w, h, d], [x, h * 0.38, z], paint).turned([
        s.next(0., 360.),
        s.next(-15., 15.),
        s.next(-15., 15.),
    ])
}

/// A bone `long` long from `[x, y, z]` along `yaw`, its knobbed ends thicker.
fn bone_tube(long: f64, d: f64, [x, y, z]: [f64; 3], yaw: f64) -> Tube {
    let [dx, dz] = yawed([long / 2., 0.], yaw);
    tube(vec![
        [x - dx, y, z - dz, d * 0.9],
        [x - dx * 0.8, y, z - dz * 0.8, d * 0.5],
        [x + dx * 0.8, y, z + dz * 0.8, d * 0.5],
        [x + dx, y, z + dz, d * 0.9],
    ])
}

// The gate and the toll.

/// A toll booth: a timber booth of weathered boards on a dark sill, dark corner posts, a window
/// in its front with a counter on brackets under it and its shutter propped up over it as a hood.
/// The first is narrow with a roof sloping to its front and tally sticks on its counter; the
/// second is wider with a gabled roof, a side door and coins on its counter.
fn toll_booth(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (w, d, h) = [(5.5, 4.5, 7.), (7.5, 5.5, 7.4)][k - 1];
    let top = 0.5 + h;
    let front = d / 2.;
    let mut pieces = vec![
        cuboid([w, h, d], [0., 0.5 + h / 2., 0.], Paint::Weathered).wearing(Material::Boards, 2.),
        cuboid([w + 0.6, 0.5, d + 0.6], [0., 0.25, 0.], Paint::DarkWood),
        cuboid([w * 0.62, 2.4, 1.2], [0., 4.7, front], Paint::DarkWood).hole(),
        cuboid([w * 0.6, 2.3, 0.1], [0., 4.7, front - 0.55], SHADOW),
        cuboid([w * 0.7, 0.35, 0.35], [0., 6.05, front + 0.05], Paint::DarkWood),
        cuboid([w * 0.72, 0.25, 1.6], [0., 3.4, front + 0.6], Paint::LightWood)
            .wearing(Material::Planks, 1.5),
        cuboid([w * 0.66, 0.18, 2.3], [0., 6.25, front + 1.0], Paint::Wood).turned([0., 20., 0.]),
    ];
    for x in [-w * 0.28, w * 0.28] {
        pieces.push(wedge([0.3, 0.9, 1.1], [x, 2.85, front + 0.55], Paint::DarkWood).turned([0., 0., 180.]));
    }
    pieces.push(poles(
        &[
            pole(
                [-w * 0.3, 3.5, front + 1.3],
                [-w * 0.3, 5.9, front + 2.0],
                0.07,
                1.,
            ),
            pole([w * 0.3, 3.5, front + 1.3], [w * 0.3, 5.9, front + 2.0], 0.07, 2.),
        ],
        Paint::Wood,
    ));
    for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        pieces.push(
            cuboid(
                [0.6, h + 0.3, 0.6],
                [x * w / 2., 0.5 + h / 2. + 0.1, z * d / 2.],
                Paint::DarkWood,
            )
            .turned([0., s.next(-1., 1.), s.next(-1.5, 1.5)]),
        );
    }
    if k == 1 {
        pieces.push(
            wedge([w + 1.4, 1.4, d + 1.8], [0., top + 0.7, 0.2], Paint::RoofRed)
                .wearing(Material::Shingles, 2.),
        );
        pieces.push(tubes(
            &(0..5)
                .map(|i| {
                    timber(
                        [-0.4, 3.62, front + 0.3 + i as f64 * 0.12],
                        [0.6, 3.62, front + 0.2 + i as f64 * 0.12],
                        0.06,
                    )
                })
                .collect::<Vec<_>>(),
            Paint::PaleWood,
            Section::POLE,
        ));
        pieces.push(post(0.24, 0.3, [w * 0.25, 3.68, front + 0.5], Paint::Gold));
    } else {
        let rise = d / 2. * 0.5;
        for side in [-1., 1.] {
            pieces.push(
                cuboid(
                    [w + 1.4, 0.35, d / 2. / 0.894 + 0.8],
                    [0., top + rise / 2. + 0.2, side * d / 4.],
                    Paint::RoofRed,
                )
                .turned([0., side * 26.6, 0.])
                .wearing(Material::Shingles, 2.),
            );
            pieces.push(
                wedge(
                    [w, rise, d / 2.],
                    [0., top + rise / 2., side * d / 4.],
                    Paint::Weathered,
                )
                .turned([if side < 0. { 180. } else { 0. }, 0., 0.]),
            );
        }
        pieces.push(cuboid(
            [0.15, 5.6, 2.4],
            [w / 2. + 0.08, 3.3, -0.4],
            Paint::DarkWood,
        ));
        for y in [1.6, 4.9] {
            pieces.push(cuboid([0.12, 0.3, 1.6], [w / 2. + 0.18, y, -0.9], Paint::Worn));
        }
        pieces.push(post(0.9, 0.12, [-w * 0.2, 3.58, front + 0.6], Paint::Bronze));
        for (dx, n) in [(0.15, 0.3), (0.5, 0.4)] {
            pieces.push(post(
                0.24,
                n,
                [w * 0.2 + dx, 3.52 + n / 2., front + 0.5],
                Paint::Gold,
            ));
        }
    }
    pieces
}

/// A toll pike: a long spiked pole that swings level across the road on an iron-capped post set
/// in a stone footing, a stone lashed to its short end to balance it. Closed, its far end lies in
/// the fork of a rest post; swung open, it stands along the roadside and the fork is empty.
fn toll_pike(open: bool) -> Vec<Piece> {
    let yaw = if open { 78. } else { 0. };
    let at = |[x, y, z]: [f64; 3]| {
        let [a, b] = yawed([x, z], yaw);
        [a, y, b]
    };
    let mut spikes = vec![];
    for i in 0..10 {
        let x = 1.6 + i as f64 * 1.15;
        let (dy, dz) = match i % 3 {
            0 => (1.0, 0.),
            1 => (0.6, 0.7),
            _ => (0.6, -0.7),
        };
        let a = at([x, 4.62, 0.]);
        let b = at([x + 0.1, 4.62 + dy, dz]);
        spikes.push(tube(vec![[a[0], a[1], a[2], 0.09], [b[0], b[1], b[2], 0.02]]));
    }
    let mut pieces = vec![
        beams(
            &[tube(vec![
                {
                    let p = at([-3.2, 4.6, 0.]);
                    [p[0], p[1], p[2], 0.28]
                },
                {
                    let p = at([6., 4.42, 0.]);
                    [p[0], p[1], p[2], 0.26]
                },
                {
                    let p = at([13.6, 4.45, 0.]);
                    [p[0], p[1], p[2], 0.22]
                },
            ])],
            Paint::LightWood,
        ),
        cuboid([2.6, 1., 2.6], [0., 0.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([1., 3.2, 1.], [0., 2.6, 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
        post(1.3, 0.3, [0., 4.2, 0.], Paint::Worn),
        post(0.3, 0.8, [0., 4.75, 0.], Paint::Iron),
        tubes(
            &spikes,
            Paint::Worn,
            Section {
                sides: Some(4),
                aspect: None,
            },
        ),
    ];
    for x in [-0.8, 0.8] {
        pieces.push(cuboid([0.25, 0.66, 0.66], at([x, 4.6, 0.]), Paint::Worn).turned([yaw, 0., 0.]));
    }
    pieces.push(dodecahedron([1.5, 1.2, 1.3], at([-2.9, 4.1, 0.]), Paint::Stone).turned([yaw + 20., 0., 0.]));
    let tail = at([-2.9, 4.1, 0.]);
    pieces.push(tubes(
        &[hoop(
            tail,
            0.62,
            0.07,
            [0., 1., 0.],
            norm([at([0., 0., 1.])[0], 0., at([0., 0., 1.])[2]]),
        )],
        Paint::Rope,
        Section::POLE,
    ));
    pieces.push(cuboid([0.8, 3.9, 0.8], [13.4, 1.95, 0.], Paint::Weathered).wearing(Material::Grain, 1.5));
    for z in [-0.42, 0.42] {
        pieces.push(cuboid([0.7, 0.7, 0.25], [13.4, 4.2, z], Paint::Weathered).turned([0., z * 20., 0.]));
    }
    pieces
}

/// How far apart a chain boom's posts stand.
const BOOM_FT: f64 = 10.;

/// A chain boom: a heavy chain slung between squat posts on stone footings, an iron collar on
/// each post where the chain is made fast, the posts' tops pointed.
fn chain_boom() -> Made {
    let mut pieces = vec![];
    for (x, last) in [(0., false), (BOOM_FT, true)] {
        let parts = [
            cuboid([1.8, 0.6, 1.8], [x, 0.3, 0.], Paint::LightStone),
            cuboid([1.2, 3.8, 1.2], [x, 2.5, 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
            pyramid([1.3, 0.6, 1.3], [x, 4.7, 0.], Paint::Weathered),
            cuboid([1.36, 0.4, 1.36], [x, 3.6, 0.], Paint::Worn),
        ];
        for p in parts {
            pieces.push(if last { p.at_end() } else { p.each() });
        }
    }
    pieces.push(
        tubes(
            &slung_chain([0.75, 3.55, 0.], [BOOM_FT - 0.75, 3.55, 0.], 1.9, 1.3, 0.14),
            Paint::Rusty,
            Section::POLE,
        )
        .each(),
    );
    made("chain boom", pieces).first(&[Paint::Weathered, Paint::Rusty, Paint::Worn])
}

/// A windlass for the boom chain: a timber drum on crossed sills, a broad head with two capstan
/// bars through it, an iron ratchet ring and pawl at its foot, the chain wound round the drum and
/// trailing off along the ground.
fn windlass() -> Made {
    let helix: Vec<[f64; 4]> = (0..=44)
        .map(|i| {
            let a = i as f64 / 9. * TAU;
            [a.cos() * 1.45, 1.75 + i as f64 * 0.042, a.sin() * 1.45, 0.14]
        })
        .collect();
    let mut links = slung_chain([1.6, 1.7, 0.2], [9., 0.16, 1.2], 0., 1.1, 0.12);
    links.push(tube(helix));
    let pieces = vec![
        post(2.6, 3.2, [0., 2.6, 0.], Paint::Wood).wearing(Material::Grain, 1.2),
        cuboid([9., 0.8, 1.], [0., 0.4, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([1., 0.8, 9.], [0., 0.4, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        post(3.4, 0.5, [0., 1.05, 0.], Paint::Wood),
        post(3.1, 0.22, [0., 1.38, 0.], Paint::Worn),
        cuboid([0.3, 0.3, 1.3], [1.9, 1.0, -0.4], Paint::Worn).turned([25., 0., 0.]),
        post(3.4, 0.7, [0., 4.55, 0.], Paint::LightWood),
        post(3.48, 0.16, [0., 4.85, 0.], Paint::Worn),
        rod(0.35, 9.5, [0., 4.5, 0.], Paint::LightWood, 12., 0.),
        rod(0.35, 9.5, [0., 4.6, 0.], Paint::LightWood, 102., 0.),
        tubes(&links, Paint::Rusty, Section::POLE),
    ];
    made("windlass", pieces).first(&[Paint::Wood, Paint::Rusty, Paint::DarkWood])
}

/// A treadwheel crane: a great wheel walked from inside, its rims, spokes and treads, turning a
/// drum on its axle between A-frames on long sills; a jib raking up from the sill's end with a
/// pulley at its tip, rope from the drum over it down to a hook and a slung crate, stays back to
/// the sills.
fn treadwheel_crane() -> Made {
    let c = [0., 8., 0.];
    let r = 7.;
    let rims: Vec<Tube> = [-2.2, 2.2]
        .into_iter()
        .map(|z| hoop([0., 8., z], r, 0.3, [1., 0., 0.], [0., 1., 0.]))
        .collect();
    let mut spokes = vec![];
    for z in [-2.2, 2.2] {
        for k in 0..8 {
            let [x, y] = round(r, k as f64 * 45. + 22.5);
            spokes.push(timber([0., 8., z * 0.5], [x, 8. + y, z], 0.2));
        }
    }
    let treads: Vec<Tube> = (0..18)
        .map(|k| {
            let [x, y] = round(r - 0.35, k as f64 * 20.);
            timber([x, 8. + y, -2.3], [x, 8. + y, 2.3], 0.12)
        })
        .collect();
    let mut frame = vec![];
    for z in [-3.2, 3.2] {
        frame.push(pole([-4.8, 1., z], [0., 8.7, z * 0.92], 0.35, z));
        frame.push(pole([4.8, 1., z], [0., 8.7, z * 0.92], 0.35, z + 5.));
    }
    let tip = [16.5, 18.5, 0.];
    let ropes = vec![
        sagging([0.4, 8.7, 0.], [16.2, 18.9, 0.], 0.3, 0.1),
        timber([16.8, 18.2, 0.], [16.8, 8.2, 0.], 0.1),
        sagging(tip, [-8.6, 1.1, 0.], 0.6, 0.09),
        sagging(tip, [8.5, 1.1, -3.2], 0.2, 0.08),
        sagging(tip, [8.5, 1.1, 3.2], 0.2, 0.08),
        timber([16.8, 7.6, 0.], [15.8, 6.3, -0.9], 0.07),
        timber([16.8, 7.6, 0.], [17.8, 6.3, 0.9], 0.07),
    ];
    let mut pieces = vec![
        tubes(&treads, Paint::Weathered, Section::plank(2.)),
        cuboid([19., 1., 1.1], [0.5, 0.5, -3.2], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([19., 1., 1.1], [0.5, 0.5, 3.2], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([1.2, 0.9, 7.8], [-7.5, 1.3, 0.], Paint::DarkWood),
        cuboid([1.2, 0.9, 7.8], [8.5, 1.3, 0.], Paint::DarkWood),
        beams(&frame, Paint::Wood),
        zrod(1.6, 3.6, c, Paint::LightWood),
        zrod(0.6, 7.4, c, Paint::Worn),
        tubes(&rims, Paint::Wood, Section::POLE),
        beams(&spokes, Paint::Wood),
        beams(&[pole([8.5, 1.6, 0.], tip, 0.45, 9.)], Paint::Wood),
        zrod(1.0, 0.6, [16.6, 18.4, 0.], Paint::DarkWood),
        tubes(&ropes, Paint::Rope, Section::POLE),
        tubes(
            &[tube(vec![
                [16.8, 8.3, 0., 0.1],
                [16.8, 7.6, 0., 0.1],
                [16.5, 7.3, 0., 0.09],
                [16.6, 7.6, 0., 0.08],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
    ];
    pieces.extend(crate_box([2.4, 2.2, 2.4], [16.8, 5.2, 0.], [18., 0., 0.]));
    made("treadwheel crane", pieces).first(&[Paint::Wood, Paint::Rope, Paint::Weathered])
}

/// A jib crane: a timber post with an arm out from its top and a brace under it, iron straps at
/// the joints, a pulley at the arm's end, its rope down to a hook and back along the arm. The
/// first stands on a stone block; the second is taller, on crossed sills, with a winch drum on
/// its post and a bale hung on its hook.
fn jib_crane(k: usize) -> Vec<Piece> {
    let (h, reach) = [(9.5, 5.5), (12.5, 7.)][k - 1];
    let foot = if k == 1 { 1.2 } else { 0.8 };
    let hook_y = if k == 1 { 4.2 } else { 5.6 };
    let mut pieces = vec![
        beams(
            &[
                pole([0., foot, 0.], [0.05, h, 0.], 0.4, k as f64),
                pole([0., h - 0.7, 0.], [reach, h - 0.4, 0.], 0.3, k as f64 + 3.),
                pole([0., h - 3.4, 0.], [reach * 0.6, h - 0.6, 0.], 0.22, k as f64 + 6.),
            ],
            Paint::Weathered,
        ),
        pyramid([0.9, 0.5, 0.9], [0.05, h + 0.25, 0.], Paint::Weathered),
        zrod(0.8, 0.5, [reach - 0.3, h - 0.95, 0.], Paint::DarkWood),
        cuboid([0.95, 0.35, 0.95], [0., h - 0.7, 0.], Paint::Worn),
        cuboid([0.7, 0.3, 0.7], [reach * 0.6, h - 0.6, 0.], Paint::Worn).turned([0., 0., -4.]),
        tubes(
            &[
                timber([reach - 0.1, h - 1.0, 0.], [reach - 0.1, hook_y + 0.4, 0.], 0.07),
                sagging([reach - 0.5, h - 0.6, 0.1], [0.4, h - 0.9, 0.1], 0.2, 0.07),
                timber([0.42, h - 0.9, 0.1], [0.42, 3.2, 0.2], 0.07),
            ],
            Paint::Rope,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [reach - 0.1, hook_y + 0.4, 0., 0.08],
                [reach - 0.1, hook_y - 0.2, 0., 0.08],
                [reach - 0.35, hook_y - 0.45, 0., 0.07],
                [reach - 0.45, hook_y - 0.15, 0., 0.06],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
    ];
    if k == 1 {
        pieces.push(cuboid([2.4, 1.2, 2.4], [0., 0.6, 0.], Paint::Stone).wearing(Material::Blocks, 2.));
        pieces.push(cuboid([0.3, 0.3, 0.6], [0.5, 3.2, 0.2], Paint::Worn));
    } else {
        pieces.push(cuboid([6., 0.8, 0.9], [0., 0.4, 0.], Paint::DarkWood));
        pieces.push(cuboid([0.9, 0.8, 6.], [0., 0.4, 0.], Paint::DarkWood));
        pieces.push(zrod(1.0, 1.4, [0.95, 3.4, 0.], Paint::Rope));
        pieces.push(cuboid([0.25, 1.4, 0.25], [0.95, 3.4, 0.85], Paint::Worn));
        pieces.push(rod(0.15, 0.7, [0.95, 2.8, 1.0], Paint::Wood, 90., 0.));
        pieces.extend(bale([1.6, 1.3, 1.2], [reach - 0.2, hook_y - 2.0, 0.], 10.));
        pieces.push(tubes(
            &[
                timber(
                    [reach - 0.1, hook_y - 0.3, 0.],
                    [reach - 0.8, hook_y - 0.75, 0.5],
                    0.06,
                ),
                timber(
                    [reach - 0.1, hook_y - 0.3, 0.],
                    [reach + 0.5, hook_y - 0.75, -0.5],
                    0.06,
                ),
            ],
            Paint::Rope,
            Section::POLE,
        ));
    }
    pieces
}

/// A basket lift, hanging from a beam: a stub of the beam, a pulley block, a rope down to a
/// willow basket on a four-legged bridle, the hauling end hanging down beside it. The first
/// hangs short and empty; the second hangs long and carries a sack and cabbages.
fn basket_lift(k: usize) -> Vec<Piece> {
    let (long, w) = [(6., 2.2), (10., 2.8)][k - 1];
    let y = -long;
    let top = y + 0.9;
    let meet = top + 2.2;
    let mut ropes = vec![
        timber([0.15, -1.6, 0.], [0.15, meet, 0.], 0.07),
        timber([-0.25, -1.6, 0.], [-0.3, y - 1.8, 0.1], 0.07),
    ];
    for a in [45., 135., 225., 315.] {
        let [x, z] = round(w / 2. - 0.05, a);
        ropes.push(timber([0.15, meet, 0.], [x, top, z], 0.05));
    }
    let mut pieces = vec![
        post(w, 1.8, [0., y, 0.], Paint::Straw)
            .tapered(1.18)
            .wearing(Material::Burlap, 0.5),
        cuboid([1., 0.8, 4.], [0., -0.4, 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
        cuboid([0.5, 0.9, 0.4], [0., -1.3, 0.], Paint::DarkWood),
        zrod(0.6, 0.45, [0., -1.4, 0.], Paint::LightWood),
        tubes(&ropes, Paint::Rope, Section::POLE),
        tubes(
            &[ring([0., top, 0.], w * 0.59, 0.1, false)],
            Paint::Wood,
            Section::POLE,
        ),
        tubes(
            &[
                timber([0., -0.8, 0.], [0., -0.85, 0.], 0.18),
                ring([0.15, meet, 0.], 0.14, 0.05, true),
            ],
            Paint::Worn,
            Section::POLE,
        ),
        sphere([0.3, 0.3, 0.3], [-0.3, y - 1.9, 0.1], Paint::Rope),
    ];
    if k == 2 {
        pieces.extend(sack(1.2, [-0.3, top - 0.7, 0.2], 20., Paint::Cloth));
        pieces.push(sphere(
            [0.6, 0.55, 0.6],
            [0.6, top + 0.1, -0.3],
            Paint::PaleLeaves,
        ));
        pieces.push(sphere([0.5, 0.45, 0.5], [0.4, top + 0.05, 0.5], Paint::Leaves));
    }
    pieces
}

/// Pilings: a cluster of timber piles standing in water, leaning a little, each with two iron
/// bands and its cut top pale, weed thick at the waterline, ropes lashing them together, foam
/// round their feet. Their feet go on down under the water. Three, five and seven piles.
fn pilings(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5, 7][k - 1];
    let mut piles = vec![];
    let mut bands = vec![];
    let mut weed = vec![];
    let mut tops = vec![];
    let mut feet = vec![];
    for i in 0..n {
        let [x, z] = if i == 0 {
            [0., 0.]
        } else {
            round(
                1.75 + (i / 7) as f64,
                i as f64 * 360. / (n - 1) as f64 + s.next(-12., 12.),
            )
        };
        let r = s.next(0.62, 0.8);
        let h = s.next(3., 4. + k as f64 * 1.4);
        let lean = [s.next(-0.35, 0.35), s.next(-0.35, 0.35)];
        let along = |y: f64| {
            [
                x + lean[0] * (y + 2.5) / (h + 2.5),
                y,
                z + lean[1] * (y + 2.5) / (h + 2.5),
            ]
        };
        let (a, b) = (along(-2.5), along(h));
        piles.push(tube(vec![[a[0], a[1], a[2], r], [b[0], b[1], b[2], r]]));
        for y in [1.2, h - 0.7] {
            bands.push(ring(along(y), r + 0.04, 0.1, false));
        }
        weed.push(ring(along(0.35), r + 0.03, 0.22, false));
        tops.push(
            post(r * 1.9, 0.3, [b[0], h + 0.1, b[2]], Paint::PaleWood).turned([
                s.next(0., 90.),
                s.next(-6., 6.),
                0.,
            ]),
        );
        feet.push(along(h * 0.6));
    }
    let lashes: Vec<Tube> = (1..n).map(|i| sagging(feet[0], feet[i], 0.2, 0.08)).collect();
    let mut pieces = vec![
        tubes(&piles, Paint::Weathered, Section::POLE).wearing(Material::Grain, 2.),
        tubes(&bands, Paint::Worn, Section::POLE),
        water_disc(3.4 + k as f64 * 0.6, [0., 0.05, 0.], 3),
        tubes(&weed, Paint::Moss, Section::POLE),
        tubes(&lashes, Paint::Rope, Section::POLE),
    ];
    pieces.extend(tops);
    pieces
}

/// A starling: a boat-shaped footing round a bridge pier, pointed upstream (+x) and down,
/// rubble-filled stone ringed with driven timber piles and a timber wale along its top, the river
/// breaking white round its point. The first is a bare footing to set round a pier; the second is
/// longer and carries a stump of the pier with its own cutwater.
fn starling(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (l, w) = [(16., 7.), (24., 9.)][k - 1];
    let end = l / 2. - w / 2.;
    let side = w / 2_f64.sqrt();
    let mut pieces = vec![
        cuboid([l - w, 3.2, w], [0., 0.6, 0.], Paint::Stone).wearing(Material::Stone, 3.),
        cuboid([side, 3.2, side], [end, 0.6, 0.], Paint::Stone)
            .turned([45., 0., 0.])
            .wearing(Material::Stone, 3.),
        cuboid([side, 3.2, side], [-end, 0.6, 0.], Paint::Stone)
            .turned([45., 0., 0.])
            .wearing(Material::Stone, 3.),
    ];
    let o = 0.45;
    let outline = [
        [l / 2. + o, 0.],
        [end, w / 2. + o],
        [-end, w / 2. + o],
        [-l / 2. - o, 0.],
        [-end, -w / 2. - o],
        [end, -w / 2. - o],
        [l / 2. + o, 0.],
    ];
    let mut piles = vec![];
    let mut wale = vec![];
    for pair in outline.windows(2) {
        let ([x0, z0], [x1, z1]) = (pair[0], pair[1]);
        let long = (x1 - x0).hypot(z1 - z0);
        let n = (long / 1.5).round().max(1.) as usize;
        for i in 0..n {
            let f = i as f64 / n as f64;
            let (x, z) = (x0 + (x1 - x0) * f, z0 + (z1 - z0) * f);
            piles.push(tube(vec![
                [x, -1.2, z, 0.38],
                [x, 2.0 + s.next(-0.2, 0.25), z, 0.36],
            ]));
        }
        wale.push([x0, 1.75, z0, 0.3]);
    }
    wale.push([outline[6][0], 1.75, outline[6][1], 0.3]);
    pieces.push(tubes(&piles, Paint::Weathered, Section::POLE));
    pieces.push(tubes(&[tube(wale)], Paint::Wood, Section::plank(1.)));
    let tip = l / 2.;
    let strip = |side: f64| {
        vec![
            [tip + 4., 0., side * 0.5, 1.2],
            [tip + 0.4, 0., side * (w * 0.3 + 0.9), 1.6],
            [end, 0., side * (w / 2. + 1.2), 1.8],
            [-end, 0., side * (w / 2. + 1.4), 1.8],
            [-tip - 3., 0., side * 0.9, 1.4],
        ]
    };
    pieces.push(water_strips(
        [l + 8., 0.2, w + 5.],
        [0., 0.1, 0.],
        vec![strip(1.), strip(-1.)],
        "whitewater",
        3.,
        0.6,
        4,
    ));
    if k == 1 {
        for _ in 0..4 {
            let at = [s.next(-end, end), s.next(-w * 0.3, w * 0.3)];
            let w = s.next(0.8, 1.4);
            pieces.push(lump(s, w, 0.7, at, Paint::Stone));
            pieces.last_mut().unwrap().at[1] += 2.1;
        }
    } else {
        let pl = l - w - 2.;
        let pw = w - 2.6;
        pieces.push(cuboid([pl, 6., pw], [0., 5.2, 0.], Paint::LightStone).wearing(Material::Blocks, 2.5));
        pieces.push(
            cuboid(
                [pw / 2_f64.sqrt(), 6., pw / 2_f64.sqrt()],
                [pl / 2., 5.2, 0.],
                Paint::LightStone,
            )
            .turned([45., 0., 0.])
            .wearing(Material::Blocks, 2.5),
        );
        pieces.push(cuboid([pl + 0.6, 0.5, pw + 0.6], [0., 8.4, 0.], Paint::Stone));
        pieces.push(cuboid(
            [pl * 0.6, 0.5, 0.12],
            [-1., 2.6, pw / 2. + 0.02],
            Paint::Moss,
        ));
    }
    pieces
}

// The underspan.

/// A scaffold against a wall: rows of lashed poles, one near the wall and one out from it, with
/// ledgers along each lift, putlogs from the wall across them, boards laid on the putlogs, rope
/// lashings at the joints, diagonal braces and ladders from lift to lift. The wall is at x = 0
/// and it reaches out along +x. Two bays and two lifts; three bays and three lifts; one bay
/// four lifts high, with a hoist and a bucket on its top.
fn scaffold(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (bays, lifts) = [(2, 2), (3, 3), (1, 4)][k - 1];
    let bay = 7.;
    let lift = 6.;
    let wide = bays as f64 * bay;
    let high = lifts as f64 * lift;
    let mut uprights = vec![];
    let mut lashes = vec![];
    let mut putlogs = vec![];
    let mut boards = vec![];
    let mut braces = vec![];
    let mut ladder = vec![];
    for i in 0..=bays {
        let z = -wide / 2. + i as f64 * bay;
        for x in [0.8, 4.6] {
            let lean = s.next(-0.15, 0.15);
            uprights.push(pole(
                [x, 0., z],
                [x + lean, high + 1.6, z + s.next(-0.15, 0.15)],
                0.28,
                x + z,
            ));
        }
    }
    for l in 1..=lifts {
        let y = l as f64 * lift;
        for x in [0.8, 4.6] {
            uprights.push(pole(
                [x, y - 0.2, -wide / 2. - 0.5],
                [x, y - 0.25, wide / 2. + 0.5],
                0.22,
                y + x,
            ));
            for i in 0..=bays {
                let z = -wide / 2. + i as f64 * bay;
                lashes.push(tube(lashing([x, z], 0.28, [y - 0.5, y + 0.1], 2., 0.06)));
            }
        }
        for i in 0..=bays {
            let z = -wide / 2. + i as f64 * bay + 0.4;
            putlogs.push(pole([0., y + 0.05, z], [5.1, y + 0.1, z], 0.2, y + z));
        }
        for b in 0..4 {
            let x = 1.2 + b as f64 * 0.95 + s.next(-0.06, 0.06);
            boards.push(timber(
                [x, y + 0.34, -wide / 2. - s.next(0.1, 0.6)],
                [x, y + 0.36, wide / 2. + s.next(0.1, 0.6)],
                0.1,
            ));
        }
        let z = if l % 2 == 0 {
            wide / 2. - 1.6
        } else {
            -wide / 2. + 1.6
        };
        let y0 = y - lift + if l == 1 { 0. } else { 0.4 };
        for dz in [-0.75, 0.75] {
            ladder.push(timber([3.9, y0, z + dz], [3.3, y + 2.6, z + dz], 0.12));
        }
        for r in 0..7 {
            let f = (r as f64 + 0.5) / 7.;
            let (x, yy) = (3.9 - 0.6 * f, y0 + (y + 2.6 - y0) * f);
            ladder.push(timber([x, yy, z - 0.8], [x, yy, z + 0.8], 0.07));
        }
    }
    for i in 0..bays {
        let z = -wide / 2. + i as f64 * bay;
        let (a, b) = if i % 2 == 0 { (0., high) } else { (high, 0.) };
        braces.push(pole(
            [4.8, a.max(0.3), z + 0.3],
            [4.8, b.max(0.3), z + bay - 0.3],
            0.18,
            z,
        ));
    }
    let mut pieces = vec![
        tubes(&uprights, Paint::PaleWood, Section::POLE),
        tubes(&boards, Paint::Weathered, Section::plank(4.5)),
        tubes(&lashes, Paint::Rope, Section::POLE),
        tubes(&putlogs, Paint::Bark, Section::POLE),
        tubes(&braces, Paint::PaleWood, Section::POLE),
        tubes(&ladder, Paint::LightWood, Section::POLE),
    ];
    if k == 3 {
        let top = high + 1.2;
        pieces.push(tubes(
            &[pole([0., top, 0.4], [7.4, top + 0.3, 0.4], 0.22, 7.)],
            Paint::Bark,
            Section::POLE,
        ));
        pieces.push(cuboid([0.45, 0.8, 0.4], [7., top - 0.7, 0.4], Paint::DarkWood));
        pieces.push(tubes(
            &[
                timber([7.2, top - 1.1, 0.4], [7.2, 2.4, 0.4], 0.06),
                timber([6.8, top - 1.1, 0.4], [6.4, 0.2, 1.4], 0.06),
            ],
            Paint::Rope,
            Section::POLE,
        ));
        pieces.push(post(1.1, 1.1, [7.2, 1.6, 0.4], Paint::Wood).tapered(1.15));
        pieces.push(post(1.2, 0.12, [7.2, 1.9, 0.4], Paint::Worn));
    }
    pieces
}

/// How high one turn of a cliff stair climbs.
const STAIR_FT: f64 = 8.;

/// A cliff stair: timber treads zigzagging up a rock face as a dogleg, a flight up on the
/// outside and a flight back up beside it against the rock, so neither runs under the other, with
/// a landing across both at each turn. It's carried on stringers and on struts driven into the
/// rock, with rope run through posts along each flight's open side. The rock is at x = 0 and it
/// reaches out along +x; each turn climbs the step above the last.
fn cliff_stair() -> Made {
    let half = STAIR_FT / 2.;
    let mut treads = vec![];
    let mut frame = vec![];
    let mut posts = vec![];
    let mut rope = vec![];
    let steps = 5;
    let run = 7. / steps as f64;
    for (y0, z0, dir, x0, x1) in [(0., -4., 1., 4.2, 7.8), (half, 3., -1., 0.3, 3.9)] {
        for i in 0..steps {
            let y = y0 + (i as f64 + 1.) * half / (steps as f64 + 1.);
            let z = z0 + dir * (i as f64 + 0.5) * run;
            treads.push(timber([x0, y, z], [x1, y + wob(y) * 0.04, z], 0.12));
        }
        for x in [x0 + 0.2, x1 - 0.2] {
            frame.push(timber(
                [x, y0 - 0.3, z0 - dir * 0.3],
                [x, y0 + half - 0.4, z0 + dir * 7.3],
                0.22,
            ));
        }
        let rail = x1 + 0.1;
        posts.push(pole(
            [rail, y0, z0 - dir * 0.2],
            [rail, y0 + 3.3, z0 - dir * 0.2],
            0.16,
            y0,
        ));
        rope.push(sagging(
            [rail, y0 + 3.1, z0 - dir * 0.2],
            [rail, y0 + half + 3.1, z0 + dir * 7.2],
            0.35,
            0.06,
        ));
    }
    for (y, z) in [(0., -3.8_f64), (half, 3.1)] {
        for b in 0..2 {
            let dz = z.signum() * (0.6 + b as f64 * 1.1);
            treads.push(timber(
                [0.3, y + 0.1, z + dz * 0.5],
                [7.8, y + 0.12, z + dz * 0.5],
                0.12,
            ));
        }
        let z = z + z.signum() * 0.6;
        frame.push(timber([0., y - 0.2, z], [8.1, y - 0.2, z], 0.2));
        if y > 0. {
            frame.push(timber([0., y - 3.5, z], [7.4, y - 0.35, z], 0.18));
        }
    }
    // The turn's landing railed along its far edge, from the first flight's rail to the second's.
    for x in [7.9, 4.0] {
        posts.push(pole([x, half, 4.4], [x, half + 3.3, 4.4], 0.16, x));
        rope.push(sagging([x, half + 3.1, 4.4], [x, half + 3.1, 3.2], 0.1, 0.06));
    }
    rope.push(sagging(
        [7.9, half + 3.1, 4.4],
        [4.0, half + 3.1, 4.4],
        0.25,
        0.06,
    ));
    let pieces = vec![
        tubes(&treads, Paint::Weathered, Section::plank(4.6)).each(),
        tubes(&frame, Paint::Wood, Section::plank(1.)).each(),
        tubes(&posts, Paint::Wood, Section::POLE).each(),
        tubes(&rope, Paint::Rope, Section::POLE).each(),
        tubes(
            &[
                timber([0.3, STAIR_FT + 0.1, -4.1], [7.8, STAIR_FT + 0.12, -4.1], 0.12),
                timber([0.3, STAIR_FT + 0.1, -4.75], [7.8, STAIR_FT + 0.12, -4.75], 0.12),
            ],
            Paint::Weathered,
            Section::plank(4.6),
        )
        .at_end(),
        tubes(
            &[pole([4.0, STAIR_FT, -4.2], [4.0, STAIR_FT + 3.3, -4.2], 0.16, 5.)],
            Paint::Wood,
            Section::POLE,
        )
        .at_end(),
    ];
    made("cliff stair", pieces)
}

/// Braces under the span, hanging from the deck: raking timber struts from a wall plate on a
/// stone corbel low on the pier up and out to joists under the deck, a tie across them, iron
/// straps where they meet. The pier is at x = 0 and the deck's underside at the origin. The first
/// has a strut each side; the second fans three each side with two ties.
fn under_braces(k: usize) -> Vec<Piece> {
    let (drop, zs, reaches): (f64, [f64; 2], &[f64]) = if k == 1 {
        (10., [-2.5, 2.5], &[7.])
    } else {
        (13., [-3., 3.], &[3.5, 6.2, 9.])
    };
    let out = reaches.last().copied().unwrap_or(7.) + 1.;
    let mut struts = vec![];
    let mut straps = vec![];
    for z in zs {
        struts.push(timber([0.2, -0.5, z], [out, -0.5, z], 0.32));
        for (i, &x) in reaches.iter().enumerate() {
            struts.push(pole(
                [0.8, -drop + 0.4 + i as f64 * 0.3, z],
                [x, -1.0, z],
                0.36,
                x + z,
            ));
            straps.push(cuboid([0.9, 0.3, 0.9], [x, -1.1, z], Paint::Worn).turned([0., 0., -20.]));
        }
    }
    struts.push(timber(
        [0.6, -drop + 0.1, zs[0] - 0.8],
        [0.6, -drop + 0.1, zs[1] + 0.8],
        0.45,
    ));
    struts.push(timber(
        [reaches[0] * 0.55, -drop * 0.5, zs[0]],
        [reaches[0] * 0.55, -drop * 0.5, zs[1]],
        0.22,
    ));
    if k == 2 {
        struts.push(timber([5.4, -3.6, zs[0]], [5.4, -3.6, zs[1]], 0.22));
    }
    let mut pieces = vec![
        beams(&struts, Paint::Weathered),
        cuboid(
            [1.6, 1.1, (zs[1] - zs[0]) + 2.2],
            [0.7, -drop - 0.6, 0.],
            Paint::LightStone,
        )
        .wearing(Material::Blocks, 2.),
    ];
    pieces.extend(straps);
    pieces
}

/// A waterwheel set in a bridge arch: two stone piers carrying an arch of alternate voussoirs, a
/// spandrel each side and a capping course; the wheel on its iron axle between the piers, its
/// rims, spokes and paddles, dipping into the river running through the arch, white where the
/// paddles churn it, spray rising.
fn arch_waterwheel() -> Made {
    let wc = [0., 4.6, 0.];
    let mut pieces = vec![
        cuboid([7., 9., 2.6], [0., 3.5, -6.3], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([7., 9., 2.6], [0., 3.5, 6.3], Paint::Stone).wearing(Material::Blocks, 2.5),
    ];
    for i in 0..7 {
        let t = (i as f64 + 0.5) * 180. / 7.;
        let (s, c) = t.to_radians().sin_cos();
        let paint = if i % 2 == 0 {
            Paint::LightStone
        } else {
            Paint::Stone
        };
        pieces.push(cuboid([7.2, 1.7, 2.5], [0., 8. + 5.85 * s, 5.85 * c], paint).turned([0., 90. - t, 0.]));
    }
    for z in [-6.1, 6.1] {
        pieces.push(cuboid([7., 6.6, 3.], [0., 11.3, z], Paint::Stone).wearing(Material::Blocks, 2.5));
    }
    pieces.push(cuboid([7.6, 0.8, 15.6], [0., 15.1, 0.], Paint::LightStone));
    pieces.push(zrod(0.7, 10.4, wc, Paint::Worn));
    for z in [-4.9, 4.9] {
        pieces.push(cuboid([1.3, 1.3, 0.4], [0., 4.6, z], Paint::Worn));
    }
    let rims: Vec<Tube> = [-1.7, 1.7]
        .into_iter()
        .map(|z| hoop([0., 4.6, z], 5.4, 0.25, [1., 0., 0.], [0., 1., 0.]))
        .collect();
    pieces.push(tubes(&rims, Paint::Wood, Section::POLE));
    let mut spokes = vec![];
    for z in [-1.7, 1.7] {
        for k in 0..6 {
            let [x, y] = round(5.4, k as f64 * 60. + 15.);
            spokes.push(timber([0., 4.6, z * 0.4], [x, 4.6 + y, z], 0.18));
        }
    }
    pieces.push(tubes(&spokes, Paint::Wood, Section::plank(1.)));
    for k in 0..8 {
        let a = k as f64 * 45. + 10.;
        let [x, y] = round(5.9, a);
        pieces.push(
            cuboid([1.8, 0.25, 3.8], [x, 4.6 + y, 0.], Paint::Weathered)
                .turned([0., 0., a])
                .wearing(Material::Grain, 0.8),
        );
    }
    pieces.push(water_strips(
        [24., 0.2, 10.],
        [0., 0.05, 0.],
        vec![vec![
            [12., 0., 0., 9.6],
            [4., 0., 0.2, 9.8],
            [-4., 0., -0.2, 9.8],
            [-12., 0., 0., 9.6],
        ]],
        "water",
        2.2,
        0.3,
        4,
    ));
    pieces.push(water_strips(
        [8., 0.2, 4.],
        [-1.5, 0.12, 0.],
        vec![vec![[3., 0., 0., 3.2], [0., 0., 0., 3.8], [-4., 0., 0., 3.]]],
        "whitewater",
        4.,
        0.8,
        4,
    ));
    pieces.push(plume([5., 3., 4.], [-1., 1.4, 0.], SPRAY, [0.6, 2.2], 0.25));
    made("arch waterwheel", pieces).first(&[Paint::Stone, Paint::Wood, Paint::LightStone, Paint::Water, FOAM])
}

// The span.

/// A bridge shrine built into a wall: a stone plinth with a coping shelf, a niche between jambs
/// under a lintel and a pointed hood, its back painted plum; a painted saint on a little plinth
/// in it, robed in blue with a gold halo, hands joined; candle stubs burning on the shelf in a
/// pool of wax, a pot of flowers. The wall is at x = 0 and it reaches out along +x.
fn bridge_shrine() -> Made {
    let mut pieces = vec![
        cuboid([1.8, 2.6, 4.4], [0.9, 1.3, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([2.4, 0.35, 5.], [1.2, 2.78, 0.], Paint::LightStone),
        cuboid([0.3, 4.3, 3.], [0.15, 5.1, 0.], Paint::Plum),
        cuboid([1.4, 0.6, 4.6], [0.7, 7.5, 0.], Paint::Stone),
        pyramid([1.6, 1.4, 5.], [0.8, 8.5, 0.], Paint::LightStone),
        cuboid([0.8, 0.4, 0.9], [0.7, 3.15, 0.], Paint::LightStone),
        cone([1.2, 2.4, 1.1], [0.7, 4.55, 0.], Paint::Blue),
        sphere([0.8, 0.75, 0.9], [0.7, 5.6, 0.], Paint::Blue),
        sphere([0.5, 0.6, 0.5], [0.72, 6.2, 0.], SKIN),
        sphere([0.25, 0.3, 0.22], [1.12, 5.25, 0.], SKIN),
        tubes(
            &[hoop([0.42, 6.3, 0.], 0.45, 0.06, [0., 1., 0.], [0., 0., 1.])],
            Paint::Gold,
            Section::POLE,
        ),
        cuboid([0.12, 0.2, 1.0], [1.0, 3.45, 0.], Paint::Gold),
        post(1.4, 0.1, [1.85, 3.0, 0.2], WAX),
    ];
    for z in [-1.9, 1.9] {
        pieces.push(cuboid([1.2, 4.3, 0.8], [0.6, 5.1, z], Paint::Stone).wearing(Material::Blocks, 1.5));
    }
    let mut wicks = vec![];
    for (i, (x, z, h)) in [
        (1.6, -0.9, 0.6),
        (2.0, -0.4, 0.35),
        (1.7, 0.3, 0.8),
        (2.1, 0.8, 0.25),
        (1.6, 1.2, 0.45),
    ]
    .into_iter()
    .enumerate()
    {
        let d = 0.2 + (i % 2) as f64 * 0.06;
        pieces.push(post(d, h, [x, 2.95 + h / 2., z], WAX));
        wicks.push([x, 2.97 + h, z]);
    }
    pieces.push(tongues(&wicks, 0.32, 0.07, CANDLE, 0.03));
    pieces.push(post(0.6, 0.6, [1.7, 3.25, -1.8], Paint::Clay).tapered(0.75));
    pieces.push(sphere([0.75, 0.6, 0.7], [1.7, 3.85, -1.8], Paint::Violet));
    made("bridge shrine", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Blue])
}

/// How long a parapet section is.
const PARAPET_FT: f64 = 8.;

/// A stone parapet: a wall of dressed blocks on a footing course, a broad pale coping, a
/// pilaster at each joint, a streak of moss low on its outer face.
fn parapet() -> Made {
    let half = PARAPET_FT / 2.;
    let pieces = vec![
        cuboid([PARAPET_FT, 3., 1.6], [half, 2.1, 0.], Paint::Stone)
            .wearing(Material::Blocks, 2.)
            .each(),
        cuboid([PARAPET_FT, 0.6, 2.0], [half, 0.3, 0.], Paint::Stone).each(),
        cuboid(
            [PARAPET_FT + 0.05, 0.45, 2.1],
            [half, 3.82, 0.],
            Paint::LightStone,
        )
        .each(),
        cuboid([1.2, 4.4, 2.2], [0., 2.2, 0.], Paint::LightStone).each(),
        cuboid([1.2, 4.4, 2.2], [PARAPET_FT, 2.2, 0.], Paint::LightStone).at_end(),
        cuboid([3., 0.4, 0.1], [half + 1.2, 0.85, -1.02], Paint::Moss).each(),
    ];
    made("parapet", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// How long a railing section is.
const RAIL_FT: f64 = 6.;

/// A timber railing: weathered posts with pointed caps, a top rail and a mid rail between them,
/// sagging a little.
fn railing() -> Made {
    let pieces = vec![
        cuboid([0.6, 3.8, 0.6], [0., 1.9, 0.], Paint::Weathered)
            .wearing(Material::Grain, 1.5)
            .turned([0., 0., 1.5])
            .each(),
        pyramid([0.7, 0.4, 0.7], [0.05, 4.0, 0.], Paint::Weathered).each(),
        cuboid([0.6, 3.8, 0.6], [RAIL_FT, 1.9, 0.], Paint::Weathered)
            .wearing(Material::Grain, 1.5)
            .at_end(),
        pyramid([0.7, 0.4, 0.7], [RAIL_FT, 4.0, 0.], Paint::Weathered).at_end(),
        tubes(
            &[
                sagging([0., 3.5, 0.], [RAIL_FT, 3.5, 0.], 0.08, 0.22),
                sagging([0., 1.8, 0.], [RAIL_FT, 1.8, 0.], 0.05, 0.18),
            ],
            Paint::PaleWood,
            Section::plank(1.),
        )
        .each(),
    ];
    made("railing", pieces).first(&[Paint::Weathered, Paint::PaleWood])
}

/// A broken railing: two lengths of timber railing where something went through it, the middle
/// post snapped off short and splintered, the top rail broken and hanging down to the ground, the
/// mid rail gone from one side and lying on the deck.
fn broken_railing() -> Made {
    let mut pieces = vec![];
    for x in [0., 12.] {
        pieces.push(cuboid([0.6, 3.8, 0.6], [x, 1.9, 0.], Paint::Weathered).wearing(Material::Grain, 1.5));
        pieces.push(pyramid([0.7, 0.4, 0.7], [x, 4.0, 0.], Paint::Weathered));
    }
    pieces.push(cuboid([0.6, 1.6, 0.6], [6., 0.8, 0.], Paint::Weathered).turned([0., 0., -6.]));
    pieces.push(wedge([0.6, 0.7, 0.3], [6.05, 1.9, 0.15], Paint::PaleWood).turned([90., 0., 0.]));
    pieces.push(wedge([0.4, 0.5, 0.3], [5.9, 1.8, -0.15], Paint::PaleWood).turned([-90., 0., 0.]));
    pieces.push(tubes(
        &[
            sagging([6., 3.5, 0.], [12., 3.5, 0.], 0.1, 0.22),
            timber([0., 3.5, 0.], [3.4, 3.35, 0.1], 0.22),
            timber([0.1, 1.8, 0.], [2.6, 1.7, 0.], 0.18),
            timber([3.6, 3.3, 0.2], [5.2, 0.25, 1.2], 0.2),
            timber([6.6, 0.2, 1.8], [10.8, 0.2, 2.6], 0.18),
        ],
        Paint::PaleWood,
        Section::plank(1.),
    ));
    pieces.push(tubes(
        &[
            tube(vec![[3.4, 3.35, 0.1, 0.12], [3.75, 3.45, 0.12, 0.04]]),
            tube(vec![[2.6, 1.7, 0., 0.1], [2.95, 1.78, 0.05, 0.03]]),
            tube(vec![[6.6, 0.2, 1.8, 0.1], [6.2, 0.24, 1.7, 0.03]]),
        ],
        Paint::Wood,
        Section {
            sides: Some(4),
            aspect: None,
        },
    ));
    for (x, z, yaw) in [(7.5, 0.9, 30.), (4.6, 1.6, -50.), (8.4, -0.8, 80.)] {
        pieces.push(cuboid([0.5, 0.1, 0.12], [x, 0.06, z], Paint::PaleWood).turned([yaw, 0., 0.]));
    }
    made("broken railing", pieces).first(&[Paint::Weathered, Paint::PaleWood])
}

/// Heads on spikes for a gatehouse top: pikes stood in a strapped timber beam, iron heads on
/// them, a head set on each below its point. The first has three skulls; the second five pikes,
/// three of them bare skulls without their jaws and two tarred heads with hair still on them.
fn heads_on_spikes(k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let long = n as f64 * 1.6 + 1.;
    let mut pikes = vec![];
    let mut points = vec![];
    let mut hair = vec![];
    let mut pieces = vec![
        cuboid([long, 0.8, 1.0], [0., 0.4, 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        cuboid([0.4, 0.86, 1.06], [-long * 0.3, 0.4, 0.], Paint::Worn),
        cuboid([0.4, 0.86, 1.06], [long * 0.3, 0.4, 0.], Paint::Worn),
    ];
    for i in 0..n {
        let x = -long / 2. + 1.1 + i as f64 * 1.6;
        let top = 6.2 + wob(i as f64 + k as f64 * 5.) * 0.9;
        let lean = wob(i as f64 * 3. + 1.) * 0.35;
        pikes.push(tube(vec![[x, 0.6, 0., 0.12], [x + lean, top, 0., 0.11]]));
        points.push(tube(vec![
            [x + lean, top, 0., 0.13],
            [x + lean * 1.05, top + 0.8, 0., 0.02],
        ]));
        let hy = top - 1.3;
        let hx = x + lean * (hy / top);
        let yaw = wob(i as f64 + 9.) * 30.;
        if k == 2 && i % 2 == 1 {
            pieces.push(sphere([0.78, 0.92, 0.85], [hx, hy, 0.], TARRED).turned([
                yaw,
                0.,
                wob(i as f64) * 8.,
            ]));
            let [nx, nz] = yawed([0., 0.42], yaw);
            pieces.push(cuboid([0.18, 0.26, 0.2], [hx + nx, hy - 0.02, nz], TARRED).turned([yaw, 0., 0.]));
            for j in 0..4 {
                let [dx, dz] = round(0.28, j as f64 * 70. + 150.);
                hair.push(tube(vec![
                    [hx + dx, hy + 0.3, dz, 0.06],
                    [hx + dx * 1.5, hy - 0.05, dz * 1.4, 0.05],
                    [hx + dx * 1.6, hy - 0.45, dz * 1.6, 0.03],
                ]));
            }
        } else if k == 2 {
            let mut sk = skull(0.85, [hx, hy, 0.], yaw);
            sk.remove(1);
            pieces.extend(sk);
        } else {
            pieces.extend(skull(0.85, [hx, hy, 0.], yaw));
        }
    }
    pieces.push(tubes(&pikes, Paint::PaleWood, Section::POLE));
    pieces.push(tubes(
        &points,
        Paint::Worn,
        Section {
            sides: Some(4),
            aspect: None,
        },
    ));
    if !hair.is_empty() {
        pieces.push(tubes(&hair, Paint::Fixed("#3a2a20"), Section::POLE));
    }
    pieces
}

/// A gibbet cage: a timber post on a stone footing with an arm and a brace, iron straps at the
/// joints; an iron cage of bars and hoops hung from the arm's end on a short chain, a skull and
/// bones in its bottom.
fn gibbet_cage() -> Made {
    let (cx, base, top) = (5.2, 4.8, 10.6);
    let mut bars = vec![];
    for i in 0..10 {
        let [x, z] = round(1.3, i as f64 * 36.);
        bars.push(tube(vec![
            [cx + x, base, z, 0.08],
            [cx + x, top - 0.6, z, 0.08],
            [cx + x * 0.5, top, z * 0.5, 0.08],
            [cx, top + 0.25, 0., 0.08],
        ]));
    }
    bars.push(timber([cx - 1.3, base, 0.], [cx + 1.3, base, 0.], 0.1));
    bars.push(timber([cx, base, -1.3], [cx, base, 1.3], 0.1));
    let hoops: Vec<Tube> = [base, 7.6, top - 0.6]
        .into_iter()
        .map(|y| ring([cx, y, 0.], 1.33, 0.11, false))
        .chain([ring([cx, top + 0.45, 0.], 0.25, 0.08, true)])
        .collect();
    let mut chain = crate::arcane::chain([cx, 13.05, 0.], 3, 0.8, 0.08);
    chain.push(timber([cx, 13.1, 0.], [cx, 12.95, 0.], 0.1));
    let mut pieces = vec![
        beams(
            &[
                pole([0., 1., 0.], [0.05, 14., 0.], 0.45, 1.),
                pole([0., 13.2, 0.], [cx + 0.6, 13.5, 0.], 0.35, 2.),
                pole([0., 10., 0.], [3.2, 13.2, 0.], 0.25, 3.),
            ],
            Paint::Weathered,
        ),
        cuboid([2.4, 1., 2.4], [0., 0.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        pyramid([1.0, 0.5, 1.0], [0.05, 14.25, 0.], Paint::Weathered),
        cuboid([1.05, 0.4, 1.05], [0., 13.2, 0.], Paint::Worn),
        cuboid([0.7, 0.35, 0.8], [3.2, 13.25, 0.], Paint::Worn),
        tubes(&bars, Paint::Iron, Section::POLE),
        tubes(&hoops, Paint::Worn, Section::POLE),
        tubes(&chain, Paint::Rusty, Section::POLE),
    ];
    pieces.extend(skull(0.8, [cx + 0.3, base + 0.38, 0.2], 40.));
    pieces.push(tubes(
        &[
            bone_tube(1.4, 0.14, [cx - 0.3, base + 0.15, -0.3], 20.),
            bone_tube(1.1, 0.12, [cx - 0.1, base + 0.15, 0.5], 110.),
        ],
        Paint::Bone,
        Section::POLE,
    ));
    made("gibbet cage", pieces).first(&[Paint::Weathered, Paint::Iron, Paint::Worn])
}

/// A tariff board with no words on it: a painted board in a red border on two posts under a
/// little pent roof, a row for each toll: a cart, a sheep, a barrel and a bale, each with tally
/// strokes after it in black, grouped in fives, and a gold coin at the row's end.
fn tariff_board() -> Made {
    let face = 0.2;
    let mut pieces = vec![
        cuboid([5.6, 3.9, 0.3], [0., 5.6, 0.], Paint::Canvas),
        cuboid([6.1, 0.3, 0.36], [0., 7.6, 0.], Paint::Red),
        cuboid([6.1, 0.3, 0.36], [0., 3.6, 0.], Paint::Red),
        cuboid([0.3, 4.2, 0.36], [-2.9, 5.6, 0.], Paint::Red),
        cuboid([0.3, 4.2, 0.36], [2.9, 5.6, 0.], Paint::Red),
        beams(
            &[
                pole([-3.3, 0., -0.3], [-3.3, 8.1, -0.3], 0.3, 1.),
                pole([3.3, 0., -0.3], [3.3, 8.1, -0.3], 0.3, 2.),
            ],
            Paint::Weathered,
        ),
        cuboid([7.4, 0.25, 1.6], [0., 8.25, 0.15], Paint::RoofRed).turned([0., 14., 0.]),
        cuboid([0.9, 0.4, 0.1], [-2.0, 7.0, face], Paint::Wood),
        zrod(0.35, 0.12, [-2.25, 6.72, face + 0.02], Paint::DarkWood),
        zrod(0.35, 0.12, [-1.75, 6.72, face + 0.02], Paint::DarkWood),
        sphere([0.75, 0.45, 0.12], [-2.0, 6.05, face], FLEECE),
        sphere([0.28, 0.26, 0.12], [-1.55, 6.15, face + 0.02], Paint::Stitching),
        cuboid([0.45, 0.62, 0.1], [-2.0, 5.15, face], Paint::RedWood),
        cuboid([0.52, 0.1, 0.12], [-2.0, 5.3, face + 0.02], Paint::Worn),
        cuboid([0.52, 0.1, 0.12], [-2.0, 5.0, face + 0.02], Paint::Worn),
        cuboid([0.75, 0.45, 0.1], [-2.0, 4.2, face], Paint::Straw),
        cuboid([0.12, 0.5, 0.12], [-2.0, 4.2, face + 0.02], Paint::Rope),
    ];
    let mut strokes = vec![];
    for (row, count) in [(7.0, 7), (6.1, 3), (5.15, 5), (4.2, 2)] {
        for i in 0..count {
            let x = -1.2 + i as f64 * 0.24 + (i / 5) as f64 * 0.2;
            strokes.push(timber([x, row - 0.22, face], [x + 0.02, row + 0.22, face], 0.05));
            if i % 5 == 4 {
                strokes.push(timber(
                    [x - 1.0, row - 0.15, face + 0.02],
                    [x + 0.08, row + 0.15, face + 0.02],
                    0.05,
                ));
            }
        }
        pieces.push(zrod(
            0.32,
            0.1,
            [1.6 + count as f64 * 0.08, row, face],
            Paint::Gold,
        ));
    }
    pieces.push(tubes(&strokes, Paint::Stitching, Section::POLE));
    made("tariff board", pieces).first(&[Paint::Canvas, Paint::Red, Paint::Weathered])
}

/// A steelyard: a timber frame on two feet with a crossbeam, an iron weigh beam hung from it by
/// a hook, a pan on three chains from its short arm with a sack in it, and a pear-shaped weight
/// hung on its long arm, notches along it.
fn steelyard() -> Made {
    let beam_y = 6.2;
    let mut chains = vec![];
    for a in [90., 210., 330.] {
        let [x, z] = round(0.7, a);
        chains.push(timber([-1.0, beam_y - 0.2, 0.], [-1.0 + x, 3.75, z], 0.04));
    }
    chains.push(timber([0., 7.6, 0.], [0., beam_y + 0.15, 0.], 0.07));
    chains.push(timber([2.4, beam_y, 0.], [2.4, beam_y - 0.8, 0.], 0.05));
    let pieces = vec![
        beams(
            &[
                pole([-2.2, 0.6, 0.], [-2.2, 7.9, 0.], 0.3, 1.),
                pole([2.2, 0.6, 0.], [2.2, 7.9, 0.], 0.3, 2.),
                timber([-2.7, 7.75, 0.], [2.7, 7.75, 0.], 0.3),
                pole([-2.2, 4.8, 0.], [-1.0, 7.5, 0.], 0.16, 3.),
            ],
            Paint::Wood,
        ),
        cuboid([0.8, 0.6, 3.], [-2.2, 0.3, 0.], Paint::DarkWood),
        cuboid([0.8, 0.6, 3.], [2.2, 0.3, 0.], Paint::DarkWood),
        tubes(
            &[tube(vec![
                [-1.1, beam_y - 0.05, 0., 0.12],
                [0., beam_y, 0., 0.12],
                [3.3, beam_y + 0.2, 0., 0.09],
            ])],
            Paint::Worn,
            Section::plank(0.7),
        ),
        tubes(&chains, Paint::Worn, Section::POLE),
        post(1.6, 0.25, [-1.0, 3.6, 0.], Paint::Bronze).tapered(1.2),
        post(1.0, 0.8, [-1.0, 4.1, 0.], Paint::Cloth).wearing(Material::Burlap, 0.5),
        sphere([0.5, 0.7, 0.5], [2.4, beam_y - 1.1, 0.], Paint::Rusty),
        post(0.3, 0.12, [2.4, beam_y - 0.72, 0.], Paint::Worn),
        cuboid([0.1, 0.14, 0.26], [1.2, beam_y + 0.1, 0.], Paint::Iron),
        cuboid([0.1, 0.14, 0.26], [1.8, beam_y + 0.13, 0.], Paint::Iron),
        cuboid([0.1, 0.14, 0.26], [2.9, beam_y + 0.17, 0.], Paint::Iron),
    ];
    made("steelyard", pieces).first(&[Paint::Wood, Paint::Worn, Paint::Bronze])
}

/// Where `local`, part of a lid hinged at `hinge` along x, goes when the lid swings open
/// `deg` degrees back about the hinge.
fn swung([x, y, z]: [f64; 3], hinge: [f64; 3], deg: f64) -> [f64; 3] {
    let (s, c) = (-deg).to_radians().sin_cos();
    [hinge[0] + x, hinge[1] + y * c - z * s, hinge[2] + y * s + z * c]
}

/// A strongbox: an iron-bound chest of oak, three broad straps over it, bands round its foot and
/// its lid's edge, corner caps. Shut, a hasp and a box padlock hold it; open, its lid stands back
/// on its hinges and coins heap up out of it and spill over the floor, a coin bag beside it.
fn strongbox(s: &mut Steady, open: bool) -> Vec<Piece> {
    let (w, h, d) = (3.2, 2.0, 2.0);
    let body = h * 0.7;
    let mut pieces = vec![
        cuboid([w, body, d], [0., body / 2., 0.], Paint::Wood).wearing(Material::Boards, 1.2),
        cuboid([w + 0.08, 0.3, d + 0.08], [0., 0.15, 0.], Paint::Worn),
        cuboid([w + 0.1, 0.25, d + 0.1], [0., body - 0.12, 0.], Paint::Worn),
    ];
    for x in [-w * 0.32, 0., w * 0.32] {
        pieces.push(cuboid(
            [0.4, body + 0.04, d + 0.08],
            [x, body / 2., 0.],
            Paint::Worn,
        ));
    }
    let lid = h - body;
    if !open {
        pieces.push(cuboid(
            [w + 0.06, lid, d + 0.06],
            [0., body + lid / 2., 0.],
            Paint::LightWood,
        ));
        for x in [-w * 0.32, 0., w * 0.32] {
            pieces.push(cuboid(
                [0.42, lid + 0.04, d + 0.1],
                [x, body + lid / 2., 0.],
                Paint::Worn,
            ));
        }
        for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            pieces.push(cuboid(
                [0.42, 0.42, 0.42],
                [x * (w / 2. - 0.16), h - 0.16, z * (d / 2. - 0.16)],
                Paint::Worn,
            ));
        }
        pieces.push(cuboid(
            [0.36, 0.7, 0.12],
            [0., body - 0.05, d / 2. + 0.1],
            Paint::Worn,
        ));
        pieces.push(cuboid(
            [0.5, 0.45, 0.24],
            [0., body - 0.45, d / 2. + 0.22],
            Paint::Rusty,
        ));
        pieces.push(tubes(
            &[tube(vec![
                [-0.14, body - 0.25, d / 2. + 0.22, 0.05],
                [-0.14, body - 0.02, d / 2. + 0.22, 0.05],
                [0.14, body - 0.02, d / 2. + 0.22, 0.05],
                [0.14, body - 0.25, d / 2. + 0.22, 0.05],
            ])],
            Paint::Worn,
            Section::POLE,
        ));
        pieces.push(cuboid(
            [0.1, 0.16, 0.1],
            [0., body - 0.5, d / 2. + 0.35],
            Paint::Stitching,
        ));
    } else {
        let hinge = [0., body, -d / 2.];
        let deg = 105.;
        pieces.push(
            cuboid(
                [w + 0.06, lid, d + 0.06],
                swung([0., lid / 2., d / 2.], hinge, deg),
                Paint::LightWood,
            )
            .turned([0., -deg, 0.]),
        );
        for x in [-w * 0.32, 0., w * 0.32] {
            pieces.push(
                cuboid(
                    [0.42, lid + 0.04, d + 0.1],
                    swung([x, lid / 2., d / 2.], hinge, deg),
                    Paint::Worn,
                )
                .turned([0., -deg, 0.]),
            );
        }
        pieces.push(
            cuboid(
                [0.36, 0.7, 0.12],
                swung([0., -0.1, d + 0.1], hinge, deg),
                Paint::Worn,
            )
            .turned([0., -deg, 0.]),
        );
        pieces.push(Piece::new(
            "dome",
            [w * 0.88, 0.6, d * 0.82],
            [0., body + 0.2, 0.05],
            Paint::Gold,
        ));
        pieces.push(Piece::new(
            "dome",
            [w * 0.4, 0.35, d * 0.4],
            [0.5, body + 0.5, 0.2],
            Paint::Gold,
        ));
        for _ in 0..6 {
            let [x, z] = spot(s, [3.6, 1.6], false);
            let tilt = s.next(-12., 12.);
            pieces.push(coin(
                [x + 0.4, 0.06, z + d / 2. + 0.9],
                tilt,
                if s.next(0., 1.) < 0.3 { SILVER } else { Paint::Gold },
            ));
        }
        pieces.extend(sack(0.8, [w / 2. + 0.6, 0., 0.6], 30., Paint::Leather));
    }
    pieces
}

/// Seized goods heaped where the toll men left them. The first is bales and sacks with a bolt of
/// red cloth across them; the second barrels and a crate of pottery packed in straw; the third a
/// big mixed heap of barrels, bales, a crate, sacks and bolts of cloth.
fn seized_goods(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    match k {
        1 => {
            pieces.extend(bale([2.6, 1.6, 1.8], [0., 0., 0.], 8.));
            pieces.extend(bale([2.4, 1.5, 1.7], [0.3, 1.6, -0.1], -6.));
            pieces.extend(bale([2.5, 1.6, 1.8], [-0.4, 0., 2.1], 82.));
            for (x, z, yaw) in [(2.2, 0.8, 20.), (2.4, -1.0, 70.), (-2.3, -0.6, 140.)] {
                pieces.extend(sack(1.5, [x, 0., z], yaw, Paint::Cloth));
            }
            pieces.push(rod(0.8, 3.4, [0.2, 3.5, -0.1], Paint::Fabric, 80., 0.));
            pieces.push(rod(0.6, 3.6, [0.2, 3.5, -0.1], Paint::Gold, 80., 0.));
        }
        2 => {
            pieces.extend(barrel(2.3, 3.2, [0., 0., 0.], None));
            pieces.extend(barrel(2.3, 3.2, [2.4, 0., 0.4], None));
            pieces.extend(barrel(2.3, 3.2, [1.1, 0., 2.4], Some(70.)));
            pieces.extend(crate_box([2.4, 2.0, 2.2], [-2.6, 1.0, 0.6], [12., 0., 0.]));
            pieces.push(
                Piece::new("dome", [2.2, 0.5, 2.0], [-2.6, 1.95, 0.6], Paint::Straw).turned([12., 0., 0.]),
            );
            for (x, z, h) in [
                (-3.1, 0.2, 1.1),
                (-2.2, 0.3, 1.3),
                (-2.9, 1.1, 0.9),
                (-2.1, 1.0, 1.0),
            ] {
                pieces.push(post(0.7, h, [x, 2.0 + h / 2., z], Paint::Clay).tapered(0.7));
            }
            pieces.push(
                post(0.6, 0.6, [-1.0, 0.3, 2.3], Paint::Clay)
                    .tapered(0.6)
                    .turned([0., 0., 80.]),
            );
        }
        _ => {
            pieces.extend(barrel(2.3, 3.2, [-2.6, 0., -1.2], None));
            pieces.extend(barrel(2.3, 3.2, [-1.6, 0., 1.4], Some(-20.)));
            pieces.extend(bale([2.6, 1.6, 1.8], [0.6, 0., -1.0], 4.));
            pieces.extend(bale([2.4, 1.5, 1.7], [0.8, 1.6, -0.9], -10.));
            pieces.extend(crate_box([2.4, 2.2, 2.4], [3.4, 1.1, 0.2], [20., 0., 0.]));
            for (x, z, yaw) in [(1.4, 1.6, 30.), (3.0, 2.6, 100.), (-3.6, 1.2, 160.)] {
                pieces.extend(sack(1.5, [x, 0., z], yaw + s.next(-10., 10.), Paint::Cloth));
            }
            pieces.push(rod(0.8, 3.2, [0.8, 3.5, -0.8], Paint::Blue, 70., 0.));
            pieces.push(rod(0.8, 3.0, [-0.2, 0.4, 2.8], Paint::Fabric, 10., 0.));
        }
    }
    pieces
}

/// A garderobe: a timber privy box jutting from a wall over the water, its floor on joists
/// cantilevered out of the wall and propped by raking struts, a pent roof, a dark hole under its
/// seat seen from below and a stain down the wall beneath it. The wall is at x = 0 and it reaches
/// out along +x; its floor is at the origin and its struts reach down below.
fn garderobe() -> Made {
    let pieces = vec![
        cuboid([3.5, 6.4, 3.8], [1.95, 3.2, 0.], Paint::Weathered).wearing(Material::Boards, 1.6),
        cuboid([0.5, 7., 0.5], [3.65, 3.3, -1.85], Paint::DarkWood),
        cuboid([0.5, 7., 0.5], [3.65, 3.3, 1.85], Paint::DarkWood),
        cuboid([4.8, 0.6, 0.6], [2.4, -0.3, -1.4], Paint::DarkWood),
        cuboid([4.8, 0.6, 0.6], [2.4, -0.3, 1.4], Paint::DarkWood),
        beams(
            &[
                timber([0.2, -4.6, -1.4], [3.6, -0.6, -1.4], 0.26),
                timber([0.2, -4.6, 1.4], [3.6, -0.6, 1.4], 0.26),
            ],
            Paint::DarkWood,
        ),
        cuboid([4.5, 0.3, 4.7], [2.1, 6.75, 0.], Paint::RoofRed)
            .turned([0., 0., -14.])
            .wearing(Material::Shingles, 2.),
        cuboid([1.2, 0.1, 1.2], [2.2, -0.04, 0.], SHADOW),
        cuboid([0.1, 4.6, 1.0], [0.05, -2.6, 0.2], STAIN),
        cuboid([0.12, 0.5, 0.9], [3.72, 5.4, 0.], Paint::Stitching),
        cuboid([0.12, 0.3, 3.9], [3.75, 0.2, 0.], Paint::DarkWood),
    ];
    made("garderobe", pieces)
}

/// A crossbow rack: a timber rack on two feet with four crossbows stood in it, their stirrups
/// at the floor, their prods spanned and their stocks leaning back on its top rail; a barrel
/// beside it full of bolts, fletchings up.
fn crossbow_rack() -> Made {
    let mut pieces = vec![
        cuboid([0.6, 0.5, 2.6], [-2.6, 0.25, 0.], Paint::DarkWood),
        cuboid([0.6, 0.5, 2.6], [2.6, 0.25, 0.], Paint::DarkWood),
        cuboid([0.5, 4.6, 0.5], [-2.6, 2.55, -0.3], Paint::Wood).wearing(Material::Grain, 1.5),
        cuboid([0.5, 4.6, 0.5], [2.6, 2.55, -0.3], Paint::Wood).wearing(Material::Grain, 1.5),
        cuboid([6., 0.45, 0.6], [0., 4.6, -0.3], Paint::Wood),
        cuboid([6., 0.35, 0.8], [0., 0.6, 0.4], Paint::DarkWood),
    ];
    let mut prods = vec![];
    let mut strings = vec![];
    for (i, x) in [-1.8, -0.6, 0.6, 1.8].into_iter().enumerate() {
        let lean = -8. - i as f64;
        pieces.push(cuboid([0.3, 3.6, 0.28], [x, 2.6, 0.12], Paint::RedWood).turned([0., lean, 0.]));
        prods.push(tube(vec![
            [x - 1.1, 1.05, 0.55, 0.06],
            [x - 0.5, 1.05, 0.75, 0.09],
            [x + 0.5, 1.05, 0.75, 0.09],
            [x + 1.1, 1.05, 0.55, 0.06],
        ]));
        prods.push(ring([x, 0.82, 0.68], 0.2, 0.05, true));
        strings.push(tube(vec![
            [x - 1.08, 1.05, 0.55, 0.03],
            [x, 1.7, 0.42, 0.03],
            [x + 1.08, 1.05, 0.55, 0.03],
        ]));
    }
    pieces.push(tubes(&prods, Paint::Worn, Section::POLE));
    pieces.push(tubes(&strings, Paint::Rope, Section::POLE));
    pieces.extend(barrel(2.0, 2.6, [4.4, 0., 0.3], None));
    let mut shafts = vec![];
    let mut fletch = vec![];
    for i in 0..12 {
        let [x, z] = round(0.15 + (i % 3) as f64 * 0.22, i as f64 * 47.);
        let tip = [4.4 + x * 2.2, 3.7 + wob(i as f64) * 0.15, 0.3 + z * 2.2];
        shafts.push(timber([4.4 + x, 2.3, 0.3 + z], tip, 0.05));
        fletch.push(tube(vec![
            [tip[0], tip[1] - 0.35, tip[2], 0.07],
            [tip[0] + x * 0.1, tip[1], tip[2] + z * 0.1, 0.05],
        ]));
    }
    pieces.push(tubes(&shafts, Paint::LightWood, Section::POLE));
    pieces.push(tubes(&fletch, Paint::Cloth, Section::plank(2.5)));
    made("crossbow rack", pieces).first(&[Paint::Wood, Paint::Worn, Paint::RedWood])
}

/// A cart barricade: a cart tipped over to block a way, barrels rolled up beside it. The first
/// lies upside down with its shafts in the air, one wheel still on its axle and the other
/// leaning against it; the second lies on its side, a wheel up, three barrels and a plank laid
/// against it, a sack fallen at its foot.
fn cart_barricade(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.push(
            cuboid([6., 1.8, 4.], [0., 0.9, 0.], Paint::Wood)
                .turned([0., 0., 4.])
                .wearing(Material::Boards, 1.5),
        );
        for z in [-1.4, 1.4] {
            pieces.push(cuboid([6.4, 0.4, 0.45], [0., 2.0, z], Paint::DarkWood).turned([0., 0., 4.]));
        }
        pieces.push(zrod(0.4, 5.4, [-0.4, 2.45, 0.], Paint::DarkWood));
        pieces.push(beams(
            &[
                pole([2.8, 2.0, -1.2], [6.8, 4.6, -1.0], 0.2, 1.),
                pole([2.8, 2.0, 1.2], [6.6, 4.8, 1.0], 0.2, 2.),
            ],
            Paint::DarkWood,
        ));
        let (mut rim, hub) = wheel_of(4.2, [-0.4, 2.6, 2.75], [1., 0., 0.], [0., 0.12, 1.], 8);
        let (rim2, hub2) = wheel_of(4.2, [-1.2, 2.1, -2.6], [1., 0., 0.], [0., 1., -0.25], 8);
        rim.extend(rim2);
        pieces.push(tubes(&rim, Paint::Wood, Section::POLE));
        pieces.push(hub);
        pieces.push(hub2);
        pieces.extend(barrel(2.3, 3.2, [4.4, 0., 1.6], None));
        pieces.extend(barrel(2.3, 3.2, [-4.2, 0., -0.8], Some(70. + s.next(-10., 10.))));
    } else {
        pieces.push(cuboid([6., 4., 1.8], [0., 2., 0.], Paint::Wood).wearing(Material::Boards, 1.5));
        for y in [0.6, 3.4] {
            pieces.push(cuboid([6.4, 0.45, 0.4], [0., y, -1.05], Paint::DarkWood));
        }
        pieces.push(cuboid([0.4, 5.4, 0.4], [-0.4, 2., -1.4], Paint::DarkWood));
        let (rim, hub) = wheel_of(4.2, [-0.4, 4.8, -1.4], [1., 0., 0.], [0., 0., 1.], 8);
        pieces.push(tubes(&rim, Paint::Wood, Section::POLE));
        pieces.push(hub);
        pieces.push(beams(
            &[pole([2.8, 0.6, -1.2], [7., 0.3, -2.4], 0.2, 3.)],
            Paint::DarkWood,
        ));
        pieces.extend(barrel(2.3, 3.2, [-1.8, 0., 2.0], None));
        pieces.extend(barrel(2.3, 3.2, [0.7, 0., 2.2], None));
        pieces.extend(barrel(2.3, 3.2, [3.6, 0., 1.8], Some(100.)));
        pieces.push(
            cuboid([7., 0.3, 1.0], [-0.3, 2.2, 1.35], Paint::Weathered)
                .turned([0., 0., 18.])
                .wearing(Material::Grain, 1.5),
        );
        pieces.extend(sack(1.4, [-4.0, 0., 1.0], 40., Paint::Cloth));
    }
    pieces
}

/// A mooring post with an iron ring. The first is a timber post with a slanted top, the ring on a
/// staple and a rope run through it and off along the ground; the second a squat round post of
/// dressed stone with a pale cap, the ring on an iron plate and a rope coiled round it. Both are
/// green with weed where the water reaches.
fn mooring_post(s: &mut Steady, k: usize) -> Made {
    if k == 1 {
        made(
            "mooring post 1",
            vec![
                post(1.1, 4., [0., 2., 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
                wedge([1.1, 0.45, 1.1], [0., 4.22, 0.], Paint::PaleWood),
                cuboid([0.25, 0.5, 0.25], [0.6, 2.75, 0.], Paint::Worn),
                tubes(
                    &[ring([0.72, 2.2, 0.], 0.42, 0.08, true)],
                    Paint::Worn,
                    Section::POLE,
                ),
                tubes(
                    &[tube(vec![
                        [0.72, 1.8, 0.1, 0.12],
                        [0.9, 1.2, 0.4, 0.12],
                        [1.3, 0.15, 0.6, 0.12],
                        [2.8, 0.13, 1.0, 0.12],
                        [4.6, 0.13, 0.4, 0.12],
                    ])],
                    Paint::Rope,
                    Section::POLE,
                ),
                post(1.2, 0.7, [0., 0.35, 0.], Paint::Moss),
            ],
        )
        .first(&[Paint::Weathered, Paint::Worn, Paint::Rope])
    } else {
        made(
            "mooring post 2",
            vec![
                post(1.7, 3.2, [0., 1.6, 0.], Paint::Stone)
                    .tapered(0.88)
                    .wearing(Material::Blocks, 1.5),
                Piece::new("dome", [1.7, 0.6, 1.7], [0., 3.5, 0.], Paint::LightStone),
                cuboid([0.12, 0.7, 0.6], [0.78, 2.2, 0.], Paint::Worn),
                tubes(
                    &[ring([0.86, 1.7, 0.], 0.4, 0.08, true)],
                    Paint::Worn,
                    Section::POLE,
                ),
                coil(s, 3, 2.1, 0.12, [0., 2.4, 0.]),
                post(1.85, 0.6, [0., 0.3, 0.], Paint::Moss),
            ],
        )
        .first(&[Paint::Stone, Paint::Worn, Paint::Rope])
    }
}

/// A counterweight, hanging: a pulley block at the origin, a rope down from it to an iron eye in
/// a block of dressed stone bound with two iron straps.
fn counterweight() -> Made {
    let pieces = vec![
        cuboid([2.2, 1.8, 2.2], [0., -5.3, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([2.3, 1.9, 0.4], [0., -5.3, 0.], Paint::Worn),
        cuboid([0.4, 1.9, 2.3], [0., -5.3, 0.], Paint::Worn),
        cuboid([0.6, 0.9, 0.5], [0., -0.45, 0.], Paint::DarkWood),
        tubes(
            &[timber([0., -0.9, 0.], [0., -4.0, 0.], 0.14)],
            Paint::Rope,
            Section::POLE,
        ),
        tubes(
            &[ring([0., -4.2, 0.], 0.3, 0.08, true)],
            Paint::Worn,
            Section::POLE,
        ),
    ];
    made("counterweight", pieces).first(&[Paint::Stone, Paint::Worn, Paint::Rope])
}

/// A lantern post: a timber post on a stone footing with a bracketed arm, an iron lantern hung
/// from it, burning. The second is taller, with an arm each way and a lantern on each.
fn lantern_post(k: usize) -> Vec<Piece> {
    let h = [9.5, 11.][k - 1];
    let arms: &[f64] = if k == 1 { &[1.] } else { &[-1., 1.] };
    let mut timbers = vec![pole([0., 0.8, 0.], [0.05, h, 0.], 0.36, k as f64)];
    let mut pieces = vec![
        cuboid([1.6, 0.8, 1.6], [0., 0.4, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        pyramid([0.8, 0.4, 0.8], [0.05, h + 0.2, 0.], Paint::Weathered),
    ];
    let mut wicks = vec![];
    for &side in arms {
        timbers.push(timber([0., h - 0.6, 0.], [side * 2.6, h - 0.55, 0.], 0.18));
        timbers.push(timber([0., h - 2.2, 0.], [side * 1.6, h - 0.7, 0.], 0.12));
        let lx = side * 2.2;
        let ly = h - 2.0;
        pieces.push(cuboid([0.1, 0.4, 0.1], [lx, ly + 1.15, 0.], Paint::Iron));
        pieces.extend(lantern([lx, ly, 0.]));
        wicks.push([lx, ly - 0.25, 0.]);
    }
    pieces.insert(0, beams(&timbers, Paint::Weathered));
    pieces.push(tongues(&wicks, 0.35, 0.09, CANDLE, 0.03));
    pieces
}

/// A toll bell: a bronze bell hung in a little timber frame under a shingled gable, its clapper
/// rope hanging down to be pulled when a cart tries to run the gate.
fn toll_bell() -> Made {
    let pieces = vec![
        beams(
            &[
                pole([-2., 0.4, 0.], [-2., 7.5, 0.], 0.3, 1.),
                pole([2., 0.4, 0.], [2., 7.5, 0.], 0.3, 2.),
                timber([-2.5, 7.4, 0.], [2.5, 7.4, 0.], 0.3),
                timber([-2., 0.4, -1.4], [-2., 0.4, 1.4], 0.35),
                timber([2., 0.4, -1.4], [2., 0.4, 1.4], 0.35),
            ],
            Paint::Weathered,
        ),
        post(1.9, 1.8, [0., 6.0, 0.], Paint::Bronze).tapered(0.6),
        tubes(
            &[ring([0., 5.15, 0.], 1.0, 0.12, false)],
            Paint::Bronze,
            Section::POLE,
        ),
        cuboid([0.7, 0.5, 1.0], [0., 7.0, 0.], Paint::DarkWood),
        sphere([0.4, 0.4, 0.4], [0., 5.0, 0.], Paint::Iron),
        tubes(
            &[timber([0., 4.8, 0.], [0.1, 2.5, 0.2], 0.06)],
            Paint::Rope,
            Section::POLE,
        ),
        sphere([0.22, 0.3, 0.22], [0.1, 2.4, 0.2], Paint::Rope),
        cuboid([5.6, 0.25, 1.9], [0., 8.25, -0.75], Paint::RoofRed)
            .turned([0., -32., 0.])
            .wearing(Material::Shingles, 1.5),
        cuboid([5.6, 0.25, 1.9], [0., 8.25, 0.75], Paint::RoofRed)
            .turned([0., 32., 0.])
            .wearing(Material::Shingles, 1.5),
    ];
    made("toll bell", pieces).first(&[Paint::Weathered, Paint::Bronze, Paint::RoofRed])
}

/// A counting table: a plank top on two trestles, coins counted into stacks of gold, silver and
/// copper, a little balance, an open ledger, a bundle of tally sticks and a candle stub burning.
fn counting_table() -> Made {
    let y = 2.95;
    let mut legs = vec![];
    for x in [-2.3, 2.3] {
        for z in [-1., 1.] {
            legs.push(timber([x + 0.3 * z, 0., z * 1.2], [x, y - 0.15, z * 0.5], 0.14));
        }
        legs.push(timber([x, y - 0.3, -0.9], [x, y - 0.3, 0.9], 0.15));
    }
    legs.push(timber([-2.3, 0.9, 0.], [2.3, 0.9, 0.], 0.13));
    let mut pieces = vec![
        cuboid([6., 0.3, 2.8], [0., y - 0.15, 0.], Paint::LightWood).wearing(Material::Planks, 1.5),
        beams(&legs, Paint::Wood),
    ];
    for (x, z, h, paint) in [
        (-1.8, 0.4, 0.4, Paint::Gold),
        (-1.45, 0.5, 0.25, Paint::Gold),
        (-1.6, 0.85, 0.3, SILVER),
        (-1.1, 0.8, 0.5, Paint::Copper),
    ] {
        pieces.push(post(0.24, h, [x, y + h / 2., z], paint));
    }
    pieces.extend([
        post(0.5, 0.12, [0.2, y + 0.06, 0.6], Paint::Bronze),
        post(0.12, 0.8, [0.2, y + 0.5, 0.6], Paint::Bronze),
        cuboid([1.2, 0.1, 0.1], [0.2, y + 0.9, 0.6], Paint::Bronze),
        post(0.4, 0.1, [-0.35, y + 0.55, 0.6], Paint::Bronze),
        post(0.4, 0.1, [0.75, y + 0.6, 0.6], Paint::Bronze),
        cuboid([1.6, 0.1, 1.1], [0.9, y + 0.05, -0.5], Paint::Leather),
        cuboid([0.75, 0.1, 1.0], [0.55, y + 0.12, -0.5], Paint::Cloth).turned([0., 0., 4.]),
        cuboid([0.75, 0.1, 1.0], [1.27, y + 0.12, -0.5], Paint::Cloth).turned([0., 0., -4.]),
        tubes(
            &(0..5)
                .map(|i| {
                    timber(
                        [-1.6, y + 0.07, -0.6 + i as f64 * 0.12],
                        [-0.5, y + 0.07, -0.66 + i as f64 * 0.13],
                        0.06,
                    )
                })
                .collect::<Vec<_>>(),
            Paint::PaleWood,
            Section::POLE,
        ),
        post(0.5, 0.1, [2.3, y + 0.05, -0.8], WAX),
        post(0.22, 0.35, [2.3, y + 0.25, -0.8], WAX),
        tongues(&[[2.3, y + 0.43, -0.8]], 0.3, 0.07, CANDLE, 0.03),
    ]);
    made("counting table", pieces).first(&[Paint::LightWood, Paint::Wood, Paint::Gold])
}

/// A shop front on a bridge house: a dark frame round an open shop, its lower shutter let down on
/// brackets as a counter and its upper shutter propped out as a hood, the shop's boarded back wall
/// behind with two shelves of more stock. The first sells cloth, bolts on the counter and a length hung over its edge; the
/// second sells pots and candles, jars on the counter and candles hung by their wicks. The
/// wall is at x = 0 and it reaches out along +x.
fn shop_front(k: usize) -> Made {
    let mut pieces = vec![
        cuboid([0.6, 2.8, 6.4], [0.3, 1.4, 0.], Paint::Weathered).wearing(Material::Boards, 1.5),
        cuboid([0.6, 8., 0.6], [0.3, 4., -3.5], Paint::DarkWood),
        cuboid([0.6, 8., 0.6], [0.3, 4., 3.5], Paint::DarkWood),
        cuboid([0.7, 0.7, 7.6], [0.35, 7.6, 0.], Paint::DarkWood),
        cuboid([0.2, 4.4, 6.4], [0.1, 5.0, 0.], Paint::Wood).wearing(Material::Boards, 1.0),
        cuboid([0.8, 0.12, 6.2], [0.6, 4.7, 0.], Paint::LightWood),
        cuboid([0.8, 0.12, 6.2], [0.6, 5.9, 0.], Paint::LightWood),
        cuboid([2.2, 0.3, 6.4], [1.4, 3.0, 0.], Paint::Wood).wearing(Material::Boards, 1.2),
        cuboid([2.6, 0.25, 6.8], [1.25, 7.0, 0.], Paint::Wood)
            .turned([0., 0., -22.])
            .wearing(Material::Boards, 1.2),
        poles(
            &[
                pole([2.3, 3.2, -2.9], [2.4, 6.55, -2.9], 0.07, 1.),
                pole([2.3, 3.2, 2.9], [2.4, 6.55, 2.9], 0.07, 2.),
            ],
            Paint::Wood,
        ),
    ];
    for z in [-2.4, 2.4] {
        pieces.push(wedge([0.3, 1.0, 1.6], [0.9, 2.35, z], Paint::DarkWood).turned([90., 0., 180.]));
    }
    if k == 1 {
        for (i, (z, paint)) in [
            (-1.8, Paint::Fabric),
            (-0.9, Paint::Blue),
            (0.1, Paint::Plum),
            (1.3, Paint::Teal),
        ]
        .into_iter()
        .enumerate()
        {
            pieces.push(rod(
                0.6,
                1.9,
                [1.2 + (i % 2) as f64 * 0.2, 3.45, z],
                paint,
                0.,
                0.,
            ));
        }
        for (i, z) in [-2.6, -1.7, -0.8, 0.4, 1.3, 2.4].into_iter().enumerate() {
            let paint = [
                Paint::Blue,
                Paint::Red,
                Paint::Fabric,
                Paint::Teal,
                Paint::Plum,
                Paint::Cloth,
            ][i];
            pieces.push(cuboid([0.6, 0.45, 0.7], [0.55, 4.99, z], paint));
            let paint = [
                Paint::Cloth,
                Paint::Plum,
                Paint::Blue,
                Paint::Fabric,
                Paint::Red,
                Paint::Teal,
            ][i];
            pieces.push(cuboid([0.6, 0.4, 0.7], [0.55, 6.16, z + 0.15], paint));
        }
        pieces.push(cuboid([0.12, 2.2, 1.0], [2.55, 2.0, 0.1], Paint::Plum));
        pieces.push(cuboid([0.1, 0.1, 3.0], [1.8, 3.2, 2.2], Paint::PaleWood).turned([20., 0., 0.]));
        made("shop front 1", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Fabric])
    } else {
        for (z, h) in [(-2.4, 1.3), (-1.6, 0.9), (-0.7, 1.5), (0.3, 1.0), (1.2, 0.8)] {
            pieces.push(post(0.8, h, [1.3, 3.15 + h / 2., z], Paint::Clay).tapered(0.7));
        }
        for (i, z) in [-2.6, -1.9, -1.1, -0.3, 0.6, 1.5, 2.4].into_iter().enumerate() {
            let h = 0.5 + (i % 3) as f64 * 0.15;
            pieces.push(post(0.5, h, [0.55, 4.76 + h / 2., z], Paint::Clay).tapered(0.75));
            if i % 2 == 0 {
                pieces.push(post(0.4, 0.4, [0.55, 6.16, z + 0.3], Paint::Clay).tapered(0.8));
            }
        }
        let candles: Vec<Tube> = (0..8)
            .map(|i| {
                let z = 0.6 + i as f64 * 0.32;
                let y = 6.9 - (i % 3) as f64 * 0.25;
                tube(vec![[1.6, y, z, 0.1], [1.6, y - 1.2, z, 0.1]])
            })
            .collect();
        pieces.push(tubes(&candles, WAX, Section::POLE));
        pieces.push(tubes(
            &[timber([1.6, 6.95, 0.3], [1.6, 6.95, 3.2], 0.07)],
            Paint::Wood,
            Section::POLE,
        ));
        made("shop front 2", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Clay])
    }
}

/// How long a length of plank walkway is.
const WALK_FT: f64 = 6.;

/// A plank walkway: rough planks laid across two stringers, a post each side at each joint with a
/// rope handrail slung between them.
fn plank_walkway() -> Made {
    let mut planks = vec![];
    let mut x = 0.25;
    let mut i = 0;
    while x < WALK_FT - 0.3 {
        let w = 0.8 + wob(i as f64) * 0.15;
        planks.push(timber(
            [x + w / 2., 0.75, -1.9],
            [x + w / 2. + wob(i as f64 + 3.) * 0.1, 0.75, 1.9],
            0.1,
        ));
        x += w + 0.12;
        i += 1;
    }
    let pieces = vec![
        tubes(&planks, Paint::Weathered, Section::plank(4.)).each(),
        tubes(
            &[
                timber([0., 0.4, -1.5], [WALK_FT, 0.4, -1.5], 0.22),
                timber([0., 0.4, 1.5], [WALK_FT, 0.4, 1.5], 0.22),
            ],
            Paint::DarkWood,
            Section::plank(1.),
        )
        .each(),
        tubes(
            &[
                pole([0., 0., -2.], [0., 3.8, -2.05], 0.18, 1.),
                pole([0., 0., 2.], [0., 3.8, 2.05], 0.18, 2.),
            ],
            Paint::Wood,
            Section::POLE,
        )
        .each(),
        tubes(
            &[
                pole([WALK_FT, 0., -2.], [WALK_FT, 3.8, -2.05], 0.18, 1.),
                pole([WALK_FT, 0., 2.], [WALK_FT, 3.8, 2.05], 0.18, 2.),
            ],
            Paint::Wood,
            Section::POLE,
        )
        .at_end(),
        tubes(
            &[
                sagging([0., 3.5, -2.05], [WALK_FT, 3.5, -2.05], 0.5, 0.07),
                sagging([0., 3.5, 2.05], [WALK_FT, 3.5, 2.05], 0.5, 0.07),
            ],
            Paint::Rope,
            Section::POLE,
        )
        .each(),
    ];
    made("plank walkway", pieces).first(&[Paint::Weathered, Paint::DarkWood, Paint::Rope])
}

/// Eel traps: long wicker cones with a willow ring at the mouth and bands along them, laid by the
/// water. The first is two side by side with a coil of line; the second three heaped, an eel
/// slipping out of one's mouth, the ground wet round them.
fn eel_traps(s: &mut Steady, k: usize) -> Vec<Piece> {
    let at: &[([f64; 3], f64)] = if k == 1 {
        &[([0., 0.7, -0.9], 8.), ([0.3, 0.7, 0.9], -6.)]
    } else {
        &[
            ([0., 0.7, -0.8], 4.),
            ([0.4, 0.7, 0.8], -10.),
            ([0.2, 1.9, 0.], 2.),
        ]
    };
    let mut pieces = vec![];
    let mut rings = vec![];
    for &(c, yaw) in at {
        pieces.push(
            cone([1.4, 3.6, 1.4], c, Paint::Straw)
                .turned([yaw, 0., -90.])
                .wearing(Material::Burlap, 0.4),
        );
        for (f, r) in [(-1.75, 0.7), (-0.6, 0.5), (0.5, 0.3)] {
            let [dx, dz] = yawed([f, 0.], yaw);
            let [ux, uz] = yawed([0., 1.], yaw);
            rings.push(hoop(
                [c[0] + dx, c[1], c[2] + dz],
                r,
                0.07,
                [0., 1., 0.],
                [ux, 0., uz],
            ));
        }
    }
    pieces.push(tubes(&rings, Paint::Wood, Section::POLE));
    if k == 1 {
        pieces.push(coil(s, 2, 1.4, 0.06, [-2.6, 0., 0.4]));
    } else {
        pieces.insert(0, patch(s, 6., 4., [0., 0.02, 0.], WET).mark());
        pieces.push(tubes(
            &[tube(vec![
                [-1.6, 0.6, -0.8, 0.12],
                [-2.3, 0.3, -0.6, 0.14],
                [-2.9, 0.12, -1.1, 0.12],
                [-3.4, 0.1, -0.7, 0.06],
            ])],
            EEL,
            Section::POLE,
        ));
    }
    pieces
}

// The troll's den.

/// A troll's bed: a great heap of straw fading into the floor, old straw trodden out round it,
/// furs thrown over it, stolen cloaks in red and blue, a pair of sacks for a pillow, a gnawed
/// bone in the straw.
fn troll_bed() -> Made {
    let mut s = Steady::named("bridge-town/troll bed");
    let mut pieces = vec![
        patch(&mut s, 12., 9., [0., 0.02, 0.], Paint::OldStraw).mark(),
        sphere([10., 1.6, 7.5], [0., -0.2, 0.], Paint::Straw)
            .blend(0.35)
            .wearing(Material::Thatch, 2.),
    ];
    for (x, z, w, d, yaw) in [
        (-1.2, -0.6, 4.2, 3.0, 20.),
        (1.6, 0.8, 3.6, 2.8, -30.),
        (0.4, -1.8, 3.0, 2.2, 75.),
    ] {
        pieces.push(sphere([w, 0.5, d], [x, 0.55, z], Paint::Fur).turned([yaw, 0., s.next(-5., 5.)]));
    }
    pieces.push(sphere([1.2, 0.3, 0.9], [-1.6, 0.85, -0.3], Paint::Leather).turned([40., 0., 0.]));
    pieces.push(cuboid([3.2, 0.2, 2.4], [2.2, 0.75, -1.4], Paint::Fabric).turned([-25., 4., 8.]));
    pieces.push(cuboid([2.8, 0.2, 2.0], [-2.6, 0.6, 1.6], Paint::Blue).turned([35., -6., -5.]));
    pieces.push(sphere([0.25, 0.25, 0.25], [2.9, 0.9, -1.0], Paint::Gold));
    pieces.extend(sack(1.8, [-3.6, 0.2, -1.2], 70., Paint::Cloth));
    pieces.extend(sack(1.6, [-3.4, 0.2, 0.4], 100., Paint::Patch));
    let wisps: Vec<Tube> = (0..14)
        .map(|i| {
            let [x, z] = round(s.next(3.8, 5.6), i as f64 * 26. + s.next(-8., 8.));
            let yaw = s.next(0., 360.);
            let [dx, dz] = yawed([0.4, 0.], yaw);
            tube(vec![
                [x - dx, 0.06, z * 0.75 - dz, 0.05],
                [x + dx, 0.06, z * 0.75 + dz, 0.05],
            ])
        })
        .collect();
    pieces.push(tubes(&wisps, Paint::Straw, Section::POLE));
    pieces.push(tubes(
        &[bone_tube(1.6, 0.18, [1.2, 0.95, 1.6], 30.)],
        Paint::Bone,
        Section::POLE,
    ));
    made("troll bed", pieces).first(&[Paint::Straw, Paint::Fur, Paint::Fabric])
}

/// A troll's hoard of unpaid tolls: coins heaped up and spilling, buckles and a boot or two off
/// the travellers who couldn't pay, a cart wheel leaned against the heap, a purse split open.
fn troll_hoard() -> Made {
    let mut s = Steady::named("bridge-town/troll hoard");
    let mut pieces = vec![
        Piece::new("dome", [5., 1.6, 4.2], [0., 0., 0.], Paint::Gold),
        Piece::new("dome", [2.6, 1.0, 2.2], [1.6, 1.0, -0.4], Paint::Gold),
        Piece::new("dome", [2.4, 0.6, 2.0], [-2.2, 0., 1.4], Paint::Copper),
    ];
    for _ in 0..9 {
        let [x, z] = round(s.next(2.6, 4.2), s.next(0., 360.));
        let tilt = s.next(-15., 15.);
        let paint = [Paint::Gold, SILVER, Paint::Copper][(s.next(0., 2.99)) as usize];
        pieces.push(coin([x, 0.06, z], tilt, paint));
    }
    let buckles: Vec<Tube> = [(2.8, 1.8, 20.), (-1.0, 2.6, 70.), (-3.4, -1.2, 130.)]
        .into_iter()
        .map(|(x, z, yaw)| {
            let corner = |a: f64, b: f64| {
                let [dx, dz] = yawed([a, b], yaw);
                [x + dx, 0.08, z + dz, 0.05]
            };
            tube(vec![
                corner(-0.2, -0.15),
                corner(0.2, -0.15),
                corner(0.2, 0.15),
                corner(-0.2, 0.15),
                corner(-0.2, -0.15),
            ])
        })
        .collect();
    pieces.push(tubes(&buckles, Paint::Worn, Section::POLE));
    pieces.push(cuboid([0.45, 1.0, 0.55], [-2.8, 0.5, -0.4], Paint::Leather).turned([20., 0., 0.]));
    pieces.push(cuboid([1.0, 0.35, 0.45], [-2.55, 0.18, -0.4], Paint::Leather).turned([20., 0., 0.]));
    pieces.push(cuboid([1.0, 0.45, 0.55], [3.2, 0.25, -1.4], Paint::Leather).turned([-40., 0., 90.]));
    pieces.push(cuboid([0.9, 0.35, 0.45], [3.6, 0.2, -0.8], Paint::Leather).turned([-40., 0., 0.]));
    let (rim, hub) = wheel_of(4.4, [-0.6, 2.0, -2.6], [1., 0., 0.], [0., 0.9, 0.45], 8);
    pieces.push(tubes(&rim, Paint::Wood, Section::POLE));
    pieces.push(hub);
    pieces.push(sphere([0.8, 0.45, 0.7], [2.4, 0.22, 2.4], Paint::Leather));
    pieces.push(tubes(
        &[ring([2.4, 0.42, 2.4], 0.2, 0.05, false)],
        Paint::Rope,
        Section::POLE,
    ));
    made("troll hoard", pieces).first(&[Paint::Gold, Paint::Leather, Paint::Wood])
}

/// A prisoner's cage: a box of rough poles lashed with rope at every crossing, bars close on all
/// sides and over the top, slats for a floor. The first is a squat cage for one; the second is
/// bigger, with a door section lashed shut and a bowl inside.
fn prisoner_cage(k: usize) -> Vec<Piece> {
    let (w, d, h) = [(4.5, 4.5, 4.6), (6.5, 5.5, 6.2)][k - 1];
    let (hx, hz) = (w / 2., d / 2.);
    let corners = [[-hx, -hz], [hx, -hz], [hx, hz], [-hx, hz], [-hx, -hz]];
    let mut frame = vec![];
    for c in &corners[..4] {
        frame.push(pole(
            [c[0], 0., c[1]],
            [c[0], h + 0.3, c[1]],
            0.3,
            c[0] + c[1] * 3.,
        ));
    }
    for pair in corners.windows(2) {
        let ([x0, z0], [x1, z1]) = (pair[0], pair[1]);
        for y in [0.35, h] {
            frame.push(pole([x0, y, z0], [x1, y, z1], 0.24, y + x0 + z1));
        }
    }
    let mut bars = vec![];
    let mut lashes = vec![];
    let gap = 0.75;
    for pair in corners.windows(2) {
        let ([x0, z0], [x1, z1]) = (pair[0], pair[1]);
        let long = (x1 - x0).hypot(z1 - z0);
        let n = (long / gap).round() as usize;
        for i in 1..n {
            let f = i as f64 / n as f64;
            let (x, z) = (x0 + (x1 - x0) * f, z0 + (z1 - z0) * f);
            bars.push(pole([x, 0.2, z], [x, h + 0.15, z], 0.13, x * 7. + z));
            for y in [0.35, h] {
                lashes.push(tube(lashing([x, z], 0.13, [y - 0.15, y + 0.15], 1.5, 0.05)));
            }
        }
    }
    let n = (w / gap).round() as usize;
    for i in 1..n {
        let x = -hx + i as f64 * w / n as f64;
        bars.push(pole([x, h + 0.25, -hz], [x, h + 0.25, hz], 0.12, x));
        bars.push(timber([x, 0.45, -hz + 0.1], [x, 0.45, hz - 0.1], 0.1));
    }
    let mut pieces = vec![
        tubes(&frame, Paint::Bark, Section::POLE),
        tubes(&bars, Paint::Weathered, Section::POLE),
        tubes(&lashes, Paint::Rope, Section::POLE),
    ];
    if k == 2 {
        pieces.push(tubes(
            &[
                pole([-0.8, 0.5, hz + 0.25], [-0.8, h - 0.3, hz + 0.25], 0.16, 1.),
                pole([1.4, 0.5, hz + 0.25], [1.4, h - 0.3, hz + 0.25], 0.16, 2.),
                pole([-0.9, 1.4, hz + 0.3], [1.5, 1.4, hz + 0.3], 0.13, 3.),
                pole([-0.9, h - 0.8, hz + 0.3], [1.5, h - 0.8, hz + 0.3], 0.13, 4.),
            ],
            Paint::PaleWood,
            Section::POLE,
        ));
        pieces.push(tubes(
            &[
                tube(lashing([1.4, hz + 0.25], 0.16, [2.4, 2.9], 3., 0.06)),
                tube(vec![
                    [1.55, 2.6, hz + 0.45, 0.06],
                    [1.7, 2.0, hz + 0.55, 0.06],
                    [1.65, 1.6, hz + 0.6, 0.05],
                ]),
            ],
            Paint::Rope,
            Section::POLE,
        ));
        pieces.push(post(0.9, 0.35, [-1.6, 0.72, -1.2], Paint::Clay).tapered(1.3));
        pieces.push(post(0.7, 0.1, [-1.6, 0.86, -1.2], Paint::Water));
    }
    pieces
}

/// A troll's cooking pit: a ring of big rocks round a sunk fire, the floor scorched round it and
/// its coals fading into the floor, a whole haunch roasting on a spit between two forked logs,
/// big gnawed bones thrown aside, flames and embers.
fn troll_cookpit() -> Made {
    let mut s = Steady::named("bridge-town/troll cookpit");
    let mut pieces = vec![
        post(10., 0.1, [0., 0., 0.], Paint::Char).mark(),
        sphere([4.4, 0.5, 4.4], [0., -0.1, 0.], Paint::Coals).blend(0.08),
        sphere([2.2, 0.3, 2.2], [0., 0.12, 0.], Paint::Glow),
    ];
    for i in 0..9 {
        let a = i as f64 * 40. + s.next(-8., 8.);
        let [x, z] = round(3.0, a);
        let w = s.next(1.4, 2.0);
        pieces.push(
            dodecahedron([w, w * 0.7, w * 0.85], [x, w * 0.25, z], Paint::Rock).turned([
                s.next(0., 360.),
                s.next(-10., 10.),
                0.,
            ]),
        );
    }
    let mut logs = vec![];
    for x in [-4.2, 4.2] {
        logs.push(pole([x, 0., 0.], [x, 5.6, 0.], 0.42, x));
        logs.push(pole([x, 5.2, 0.], [x - 0.9, 7.2, 0.2], 0.25, x + 1.));
        logs.push(pole([x, 5.2, 0.], [x + 0.9, 7.1, -0.2], 0.25, x + 2.));
    }
    pieces.push(tubes(&logs, Paint::Bark, Section::POLE));
    pieces.push(tubes(
        &[pole([-5.4, 6.3, 0.], [5.6, 6.2, 0.], 0.22, 5.)],
        Paint::PaleWood,
        Section::POLE,
    ));
    pieces.push(sphere([3.2, 2.0, 2.0], [0.4, 6.0, 0.], Paint::Meat));
    pieces.push(sphere([1.6, 1.0, 1.4], [-0.6, 6.6, 0.3], Paint::Char));
    pieces.push(rod(0.5, 1.4, [-1.7, 6.2, 0.], Paint::Bone, 0., 0.));
    pieces.push(tongues(
        &[
            [0., 0.2, 0.],
            [0.8, 0.2, 0.4],
            [-0.7, 0.2, 0.5],
            [0.3, 0.2, -0.8],
            [-0.5, 0.2, -0.5],
        ],
        3.4,
        0.5,
        FIRE,
        0.25,
    ));
    pieces.push(tubes(
        &[
            bone_tube(2.6, 0.28, [5.2, 0.25, 2.6], 30.),
            bone_tube(2.2, 0.24, [-5.0, 0.22, -2.2], 110.),
            bone_tube(1.8, 0.22, [2.4, 0.2, -4.4], 160.),
        ],
        Paint::Bone,
        Section::POLE,
    ));
    pieces.push(embers([2.5, 5., 2.5], [0., 4.5, 0.], 10));
    made("troll cookpit", pieces).first(&[Paint::Rock, Paint::Bark, Paint::Meat])
}

/// A carcass heap: ox skulls with their horns, a broken cart's boards and half a wheel, gnawed
/// long bones and a rack of ribs, scraps of meat, an old stain on the floor under them.
fn carcass_heap() -> Made {
    let mut s = Steady::named("bridge-town/carcass heap");
    let mut pieces = vec![patch(&mut s, 7., 5., [0., 0.02, 0.], OLD_BLOOD).mark()];
    let mut horns = vec![];
    for (x, z, yaw, tip) in [(-1.6, 0.4, 20., 0.), (1.4, -1.0, 150., 25.)] {
        let [fx, fz] = yawed([1.0, 0.], yaw);
        pieces.push(sphere([1.5, 1.1, 1.3], [x, 0.55, z], Paint::Bone).turned([yaw, 0., tip]));
        pieces
            .push(cuboid([1.3, 0.6, 0.7], [x + fx, 0.35, z + fz], Paint::Bone).turned([yaw, 0., tip * 0.5]));
        for side in [-1., 1.] {
            let [sx, sz] = yawed([-0.1, side * 0.6], yaw);
            let [ox, oz] = yawed([-0.2, side * 1.5], yaw);
            horns.push(tube(vec![
                [x + sx, 0.9, z + sz, 0.16],
                [x + ox, 1.2, z + oz, 0.12],
                [x + ox * 1.1 + fx * 0.4, 1.8, z + oz * 1.1 + fz * 0.4, 0.05],
            ]));
        }
    }
    pieces.push(tubes(&horns, Paint::Antler, Section::POLE));
    pieces.push(
        cuboid([3.2, 0.3, 1.0], [0.6, 0.5, 1.6], Paint::Wood)
            .turned([15., 0., 10.])
            .wearing(Material::Grain, 1.5),
    );
    pieces.push(cuboid([2.4, 0.3, 0.9], [-0.4, 0.2, 2.4], Paint::Wood).turned([-30., 0., 0.]));
    pieces.push(cuboid([0.4, 1.8, 0.4], [2.6, 0.7, 1.4], Paint::DarkWood).turned([0., 20., 30.]));
    let mut half: Vec<Tube> = vec![tube(
        (0..=8)
            .map(|i| {
                let a = i as f64 / 8. * std::f64::consts::PI;
                [-3.0 + a.cos() * 1.9, 0.14, -1.6 + a.sin() * 1.9, 0.14]
            })
            .collect(),
    )];
    for i in 1..4 {
        let a = i as f64 / 4. * std::f64::consts::PI;
        half.push(timber(
            [-3.0, 0.14, -1.6],
            [-3.0 + a.cos() * 1.9, 0.14, -1.6 + a.sin() * 1.9],
            0.08,
        ));
    }
    pieces.push(tubes(&half, Paint::Wood, Section::POLE));
    let mut bones = vec![
        bone_tube(2.0, 0.22, [0.2, 0.2, -0.2], 60.),
        bone_tube(1.6, 0.2, [3.0, 0.18, 0.2], 10.),
        bone_tube(1.4, 0.18, [-0.6, 0.6, -1.4], 100.),
        bone_tube(1.8, 0.2, [-2.2, 0.18, 1.8], 140.),
    ];
    for i in 0..5 {
        let x = 1.6 + i as f64 * 0.35;
        bones.push(tube(vec![
            [x, 0.15, 2.4, 0.08],
            [x + 0.1, 0.75, 2.0, 0.07],
            [x + 0.15, 0.9, 1.4, 0.06],
        ]));
    }
    pieces.push(tubes(&bones, Paint::Bone, Section::POLE));
    pieces.push(sphere([0.6, 0.35, 0.5], [0.4, 0.25, 0.6], Paint::Meat));
    pieces.push(sphere([0.45, 0.3, 0.4], [2.2, 0.2, -1.8], Paint::Meat));
    made("carcass heap", pieces).first(&[Paint::Bone, Paint::Wood, Paint::Antler])
}

/// A troll's club: a young tree trunk lying on the floor, its root end a great knot studded with
/// iron spikes, a grip wound with hide at the thin end, the cut end pale.
fn troll_club() -> Made {
    let grip: Vec<[f64; 4]> = (0..=40)
        .map(|i| {
            let a = i as f64 / 8. * TAU;
            let x = -3.4 + i as f64 * 0.04;
            [x, 0.3 + a.sin() * 0.3, a.cos() * 0.3, 0.06]
        })
        .collect();
    let mut spikes = vec![];
    for i in 0..7 {
        let a = i as f64 * 52.;
        let (s, c) = a.to_radians().sin_cos();
        let base = [3.1 + wob(i as f64) * 0.3, 0.7 + s * 0.6, c * 0.6];
        spikes.push(tube(vec![
            [base[0], base[1], base[2], 0.08],
            [
                base[0] + wob(i as f64 + 4.) * 0.2,
                base[1] + s * 0.5,
                base[2] + c * 0.5,
                0.02,
            ],
        ]));
    }
    let pieces = vec![
        tubes(
            &[tube(vec![
                [-3.6, 0.28, 0., 0.26],
                [-0.5, 0.38, 0.05, 0.36],
                [2.4, 0.56, 0., 0.55],
            ])],
            Paint::Bark,
            Section::POLE,
        )
        .wearing(Material::Grain, 1.5),
        dodecahedron([1.7, 1.4, 1.5], [3.0, 0.7, 0.], Paint::Bark).turned([20., 10., 0.]),
        tubes(&[tube(grip)], Paint::Leather, Section::POLE),
        tubes(
            &spikes,
            Paint::Worn,
            Section {
                sides: Some(4),
                aspect: None,
            },
        ),
        rod(0.5, 0.12, [-3.66, 0.28, 0.], Paint::PaleWood, 0., 0.),
    ];
    made("troll club", pieces).first(&[Paint::Bark, Paint::Leather, Paint::Worn])
}

/// The shallows of a flooded cave: still water lying on the floor, a dark wet margin round it,
/// stones half drowned along its edge and pebbles in it. The second is longer, a slow run of
/// water with weed standing up in it.
fn shallows(s: &mut Steady, k: usize) -> Vec<Piece> {
    let r = [4., 6.][k - 1];
    let mut pieces = vec![patch(s, r * 2.6, r * 2., [0., 0.02, 0.], WET).mark()];
    if k == 1 {
        pieces.push(water_disc(r, [0., 0.05, 0.], 1));
    } else {
        pieces.push(water_strips(
            [r * 2.4, 0.2, r * 1.4],
            [0., 0.05, 0.],
            vec![vec![
                [r * 1.1, 0., 0.4, 3.2],
                [0., 0., 0.8, r * 0.9],
                [-r * 1.1, 0., -0.4, 3.],
            ]],
            "water",
            0.3,
            0.2,
            1,
        ));
        let weed: Vec<Tube> = (0..9)
            .map(|i| {
                let [x, z] = spot(s, [r * 1.4, 2.], true);
                tube(wavering(
                    [x, 0., z],
                    [x + 0.1, s.next(0.8, 1.6), z],
                    3,
                    0.08,
                    0.05,
                    i as f64,
                ))
            })
            .collect();
        pieces.push(tubes(&weed, Paint::Moss, Section::POLE));
    }
    let n = [7, 10][k - 1];
    for i in 0..n {
        let a = i as f64 * 360. / n as f64 + s.next(-14., 14.);
        let [x, z] = round(r * s.next(0.85, 1.05), a);
        let w = s.next(0.8, 1.8);
        let at = if k == 2 { [x * 1.15, z * 0.6] } else { [x, z * 0.8] };
        pieces.push(lump(s, w, w * 0.6, at, Paint::Rock));
    }
    for _ in 0..5 {
        let at = spot(s, [r, r * 0.8], false);
        let w = s.next(0.2, 0.4);
        pieces.push(lump(s, w, w * 0.6, at, Paint::Limestone));
    }
    pieces
}

// The small dressing: scatter, edge strips, hanging things and things left lying about.

fn small() -> Vec<Made> {
    let mut all = vec![];
    let scatter = |m: Made| m.walk_through().see_through().low_blocking();
    for m in set(NAME, "tally sticks", 2, tally_sticks) {
        all.push(
            scatter(m.first(&[Paint::PaleWood, Paint::DarkWood, Paint::Rope])).tagged(&[
                "tally",
                "sticks",
                "toll",
                "scatter",
                "bridge-town",
            ]),
        );
    }
    for m in set(NAME, "coin spill", 2, coin_spill) {
        all.push(
            scatter(m.first(&[Paint::Gold, Paint::Copper, Paint::Leather])).tagged(&[
                "coins",
                "scatter",
                "toll",
                "treasure",
                "bridge-town",
            ]),
        );
    }
    for m in set(NAME, "rope coils", 3, rope_coils) {
        all.push(scatter(m.first(&[Paint::Rope, Paint::Worn])).tagged(&[
            "rope",
            "coil",
            "scatter",
            "bridge-town",
        ]));
    }
    for (m, k) in set(NAME, "pulley blocks", 2, |_, k| pulley_block(k))
        .into_iter()
        .zip(1..)
    {
        let m = m
            .first(&[Paint::Wood, Paint::Rope, Paint::Worn])
            .walk_through()
            .see_through();
        all.push(if k == 1 {
            m.low_blocking()
                .tagged(&["pulley", "block", "rope", "scatter", "bridge-town"])
        } else {
            m.tagged(&["pulley", "block", "rope", "hanging", "bridge-town"])
        });
    }
    for m in set(NAME, "rope buckets", 2, |_, k| rope_buckets(k)) {
        all.push(
            m.first(&[Paint::Wood, Paint::Worn, Paint::Rope])
                .walk_through()
                .see_through()
                .tagged(&["bucket", "rope", "hanging", "water", "bridge-town"]),
        );
    }
    for m in set(NAME, "nests", 2, nests) {
        all.push(
            scatter(m.first(&[Paint::Bark, Paint::Straw, Paint::Shell])).tagged(&[
                "nest",
                "birds",
                "beam",
                "bridge-town",
            ]),
        );
    }
    for m in set(NAME, "droppings", 2, droppings) {
        all.push(scatter(m.first(&[Paint::Bone, Paint::Ash])).tagged(&[
            "droppings",
            "birds",
            "floor",
            "scatter",
            "bridge-town",
        ]));
    }
    for m in set(NAME, "loose planks", 2, loose_planks) {
        all.push(
            m.first(&[Paint::Weathered, Paint::PaleWood, Paint::Iron])
                .low_blocking()
                .tagged(&["planks", "timber", "scatter", "bridge-town"]),
        );
    }
    for m in set(NAME, "broken staves", 2, broken_staves) {
        all.push(
            scatter(m.first(&[Paint::RedWood, Paint::Worn, Paint::LightWood])).tagged(&[
                "staves",
                "barrel",
                "crate",
                "broken",
                "scatter",
                "bridge-town",
            ]),
        );
    }
    for (m, k) in set(NAME, "hook lantern", 2, |_, k| hook_lantern(k))
        .into_iter()
        .zip(1..)
    {
        let y = [-1.6, -3.2][k - 1];
        all.push(
            m.first(&[Paint::Iron, Paint::Worn])
                .with("light", lamp_light(26., 1., [0., y - 0.1, 0.], &[]))
                .walk_through()
                .see_through()
                .tagged(&["lantern", "hook", "hanging", "light", "bridge-town"]),
        );
    }
    all.push(scatter(tar_pot()).tagged(&["tar", "pot", "brush", "bridge-town"]));
    for m in set(NAME, "fishing lines", 2, fishing_lines) {
        all.push(
            m.first(&[Paint::LightWood, Paint::Stone, Paint::Silk])
                .walk_through()
                .see_through()
                .tagged(&["fishing", "lines", "rods", "parapet", "wall", "bridge-town"]),
        );
    }
    for m in set(NAME, "road muck", 2, road_muck) {
        all.push(
            scatter(m.first(&[Paint::Straw, Paint::Soil, Paint::OldStraw])).tagged(&[
                "muck",
                "straw",
                "dung",
                "road",
                "scatter",
                "bridge-town",
            ]),
        );
    }
    for m in set(NAME, "lost things", 2, |_, k| lost_things(k)) {
        all.push(
            scatter(m.first(&[Paint::Leather, Paint::Plum, Paint::Worn])).tagged(&[
                "shoe",
                "hat",
                "purse",
                "lost",
                "scatter",
                "bridge-town",
            ]),
        );
    }
    all.push(scatter(keys_and_padlock()).tagged(&["keys", "padlock", "iron", "bridge-town"]));
    all.push(scatter(ledger()).tagged(&["ledger", "book", "quill", "seal", "counter", "bridge-town"]));
    for m in set(NAME, "spent bolts", 2, spent_bolts) {
        all.push(
            scatter(m.first(&[Paint::LightWood, Paint::Worn, Paint::Cloth])).tagged(&[
                "bolts",
                "crossbow",
                "arrows",
                "scatter",
                "bridge-town",
            ]),
        );
    }
    for m in set(NAME, "weed fringe", 2, weed_fringe) {
        all.push(
            m.first(&[Paint::Moss, Paint::Grime])
                .walk_through()
                .see_through()
                .tagged(&["weed", "drip", "hanging", "water", "underspan", "bridge-town"]),
        );
    }
    all.push(dice_game().low_blocking().see_through().tagged(&[
        "dice",
        "game",
        "barrel",
        "coins",
        "bridge-town",
    ]));
    all
}

/// Notches across the top of a stick from `a` to `b`, `n` of them.
fn notches(a: [f64; 3], b: [f64; 3], n: usize, r: f64, out: &mut Vec<Tube>) {
    let side = norm(cross([0., 1., 0.], [b[0] - a[0], 0., b[2] - a[2]]));
    for i in 0..n {
        let f = 0.15 + i as f64 * 0.7 / n.max(1) as f64;
        let p = [a[0] + (b[0] - a[0]) * f, a[1] + r * 0.8, a[2] + (b[2] - a[2]) * f];
        out.push(timber(
            [p[0] - side[0] * r, p[1], p[2] - side[2] * r],
            [p[0] + side[0] * r, p[1], p[2] + side[2] * r],
            0.05,
        ));
    }
}

/// Tally sticks: hazel sticks cut with notches for what was owed. The first is a bundle of six
/// tied with twine; the second a stick split into its stock and foil laid apart, a few loose
/// sticks fanned out and a little knife.
fn tally_sticks(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut sticks = vec![];
    let mut cuts = vec![];
    let r = 0.07;
    if k == 1 {
        for i in 0..6 {
            let z = -0.2 + (i % 3) as f64 * 0.14;
            let y = r + (i / 3) as f64 * 0.12;
            let a = [-0.65 + s.next(-0.08, 0.08), y, z];
            let b = [0.65 + s.next(-0.08, 0.08), y, z + s.next(-0.05, 0.05)];
            sticks.push(timber(a, b, r));
            if i >= 3 {
                notches(a, b, 3 + i, r, &mut cuts);
            }
        }
        let mut pieces = vec![
            tubes(&sticks, Paint::PaleWood, Section::POLE),
            tubes(&cuts, Paint::DarkWood, Section::POLE),
        ];
        pieces.push(tubes(
            &[-0.3, 0.3].map(|x| hoop([x, 0.14, -0.06], 0.26, 0.05, [0., 1., 0.], [0., 0., 1.])),
            Paint::Rope,
            Section::POLE,
        ));
        pieces
    } else {
        let pairs = [
            ([-0.7, r, -0.3], [0.7, r, -0.25], 9),
            ([-0.5, r, 0.05], [0.5, r, 0.0], 9),
        ];
        for (a, b, n) in pairs {
            sticks.push(timber(a, b, r));
            notches(a, b, n, r, &mut cuts);
        }
        for i in 0..3 {
            let yaw = -20. + i as f64 * 25. + s.next(-5., 5.);
            let [dx, dz] = yawed([0.55, 0.], yaw);
            let c = [0.9, r, 0.5];
            let a = [c[0] - dx, r, c[2] - dz];
            let b = [c[0] + dx, r, c[2] + dz];
            sticks.push(timber(a, b, r));
            notches(a, b, 2 + i * 2, r, &mut cuts);
        }
        vec![
            tubes(&sticks, Paint::PaleWood, Section::POLE),
            tubes(&cuts, Paint::DarkWood, Section::POLE),
            wedge([0.5, 0.1, 0.12], [-0.6, 0.05, 0.5], Paint::Steel).turned([30., 0., 0.]),
            cuboid([0.4, 0.12, 0.14], [-1.0, 0.06, 0.73], Paint::DarkWood).turned([30., 0., 0.]),
        ]
    }
}

/// Spilled coins: gold, silver and copper scattered from where they fell, bunched to one side, a
/// short stack still standing. The second spills out of a purse split open.
fn coin_spill(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [10, 16][k - 1];
    let w = [1.6, 2.6][k - 1];
    let mut pieces = vec![];
    if k == 2 {
        pieces.push(sphere([0.7, 0.35, 0.6], [-w * 0.45, 0.17, 0.], Paint::Leather).turned([30., 0., 15.]));
        pieces.push(tubes(
            &[ring([-w * 0.45 + 0.3, 0.2, 0.1], 0.16, 0.05, true)],
            Paint::Rope,
            Section::POLE,
        ));
    } else {
        pieces.push(post(0.24, 0.4, [-0.4, 0.2, 0.1], Paint::Gold));
    }
    for i in 0..n {
        let [x, z] = spot(s, [w, w * 0.7], true);
        let tilt = if i % 4 == 0 {
            s.next(20., 50.)
        } else {
            s.next(-6., 6.)
        };
        let paint = match i % 5 {
            0 | 3 => Paint::Copper,
            1 => SILVER,
            _ => Paint::Gold,
        };
        pieces.push(coin([x, 0.06 + tilt.abs() / 400., z], tilt, paint));
    }
    pieces
}

/// Rope coils. The first is a small coil; the second two coils, one dropped half over the other,
/// a loose end snaking off; the third a big coil with an iron hook spliced to its end and a short
/// length lying in loops beside it.
fn rope_coils(s: &mut Steady, k: usize) -> Vec<Piece> {
    match k {
        1 => vec![coil(s, 3, 1.8, 0.1, [0., 0., 0.])],
        2 => {
            let mut a = coil(s, 3, 2.0, 0.11, [0., 0., 0.]);
            a.turn = [0., 0., 0.];
            vec![
                a,
                coil(s, 2, 1.7, 0.1, [0.9, 0.2, 0.5]).turned([0., 6., 8.]),
                tubes(
                    &[tube(vec![
                        [1.0, 0.1, -0.6, 0.1],
                        [1.8, 0.1, -0.9, 0.1],
                        [2.4, 0.1, -0.3, 0.1],
                        [3.2, 0.1, -0.5, 0.1],
                    ])],
                    Paint::Rope,
                    Section::POLE,
                ),
            ]
        }
        _ => vec![
            coil(s, 4, 3.0, 0.14, [0., 0., 0.]),
            tubes(
                &[tube(vec![
                    [1.5, 0.14, 0.2, 0.14],
                    [2.4, 0.14, 0.9, 0.14],
                    [3.4, 0.14, 0.6, 0.14],
                    [3.2, 0.14, -0.4, 0.14],
                    [2.2, 0.14, -0.6, 0.14],
                    [2.6, 0.14, -1.4, 0.14],
                ])],
                Paint::Rope,
                Section::POLE,
            ),
            tubes(
                &[tube(vec![
                    [2.6, 0.14, -1.4, 0.1],
                    [2.7, 0.14, -2.0, 0.1],
                    [2.4, 0.14, -2.3, 0.09],
                    [2.2, 0.14, -2.0, 0.07],
                ])],
                Paint::Worn,
                Section::POLE,
            ),
        ],
    }
}

/// A pulley block. The first lies on the ground, a big and a small block with rope still rove
/// through them and a hook; the second hangs from its origin by its hook, rope running down both
/// sides of it, a hook on one end and a knot on the other.
fn pulley_block(k: usize) -> Vec<Piece> {
    if k == 1 {
        vec![
            cuboid([1.0, 0.5, 0.65], [0., 0.25, 0.], Paint::Wood).turned([20., 0., 0.]),
            cuboid([1.06, 0.2, 0.7], [0., 0.25, 0.], Paint::Worn).turned([20., 0., 0.]),
            cuboid([0.7, 0.36, 0.45], [1.6, 0.18, 0.9], Paint::Wood).turned([-30., 0., 0.]),
            tubes(
                &[
                    tube(vec![
                        [-0.6, 0.15, 0.25, 0.08],
                        [-1.4, 0.1, 0.6, 0.08],
                        [-2.2, 0.1, 0.2, 0.08],
                    ]),
                    tube(vec![
                        [0.45, 0.2, -0.1, 0.08],
                        [1.2, 0.12, 0.6, 0.08],
                        [1.9, 0.12, 1.3, 0.08],
                        [2.8, 0.1, 1.2, 0.08],
                    ]),
                ],
                Paint::Rope,
                Section::POLE,
            ),
            tubes(
                &[tube(vec![
                    [-0.75, 0.15, -0.3, 0.08],
                    [-1.2, 0.15, -0.5, 0.08],
                    [-1.3, 0.15, -0.2, 0.07],
                ])],
                Paint::Worn,
                Section::POLE,
            ),
        ]
    } else {
        vec![
            cuboid([0.65, 1.0, 0.45], [0., -1.2, 0.], Paint::Wood),
            cuboid([0.7, 0.2, 0.5], [0., -1.55, 0.], Paint::Worn),
            zrod(0.7, 0.3, [0., -1.05, 0.], Paint::LightWood),
            tubes(
                &[
                    timber([-0.28, -1.3, 0.], [-0.3, -5.6, 0.05], 0.07),
                    timber([0.28, -1.3, 0.], [0.32, -7.4, -0.05], 0.07),
                ],
                Paint::Rope,
                Section::POLE,
            ),
            tubes(
                &[
                    tube(vec![
                        [0., -0.05, 0., 0.08],
                        [0., -0.4, 0., 0.08],
                        [0.15, -0.55, 0., 0.07],
                        [0., -0.7, 0., 0.08],
                    ]),
                    tube(vec![
                        [0.32, -7.4, -0.05, 0.08],
                        [0.32, -7.9, -0.05, 0.08],
                        [0.1, -8.1, -0.05, 0.07],
                        [0.0, -7.85, -0.05, 0.06],
                    ]),
                ],
                Paint::Worn,
                Section::POLE,
            ),
            sphere([0.26, 0.26, 0.26], [-0.3, -5.65, 0.05], Paint::Rope),
        ]
    }
}

/// A bucket on a rope at `at`: tapered staves, two hoops, its bail, water in it.
fn bucket([x, y, z]: [f64; 3], out: &mut Vec<Tube>) -> Vec<Piece> {
    out.push(hoop([x, y + 0.55, z], 0.62, 0.05, [1., 0., 0.], [0., 1., 0.]));
    vec![
        post(1.1, 1.1, [x, y, z], Paint::Wood)
            .tapered(1.15)
            .wearing(Material::Grain, 0.6),
        post(1.2, 0.14, [x, y - 0.3, z], Paint::Worn),
        post(1.3, 0.14, [x, y + 0.35, z], Paint::Worn),
        post(1.1, 0.1, [x, y + 0.5, z], Paint::Water),
    ]
}

/// Buckets on ropes, hanging from their origin: a wooden bucket of water on a rope, drips
/// falling from its bottom. The first hangs one bucket deep; the second two at different depths.
fn rope_buckets(k: usize) -> Vec<Piece> {
    let at: &[[f64; 3]] = if k == 1 {
        &[[0., -8., 0.]]
    } else {
        &[[-0.5, -5.5, 0.2], [0.8, -9.5, -0.3]]
    };
    let mut pieces = vec![];
    let mut bails = vec![];
    let mut ropes = vec![];
    for &[x, y, z] in at {
        pieces.extend(bucket([x, y, z], &mut bails));
        ropes.push(timber([x, 0., z], [x, y + 1.17, z], 0.06));
        pieces.push(
            Piece::new("cloud", [0.4, 3., 0.4], [x, y - 2.1, z], DRIP)
                .with("puff", json!("soft"))
                .with("count", json!(3))
                .with("cycle", json!(1.6))
                .with("motion", json!("fall"))
                .with("sizes", json!([0.1, 0.08]))
                .with("opacity", json!(0.8)),
        );
    }
    pieces.push(tubes(&bails, Paint::Worn, Section::POLE));
    pieces.push(tubes(&ropes, Paint::Rope, Section::POLE));
    pieces
}

/// Twigs woven round in a ring `r` across at `at`, `n` of them.
fn twig_ring(s: &mut Steady, at: [f64; 3], r: f64, n: usize) -> Vec<Tube> {
    (0..n)
        .map(|i| {
            let a0 = i as f64 * 360. / n as f64 + s.next(-10., 10.);
            let a1 = a0 + s.next(50., 90.);
            let lift = s.next(0., r * 0.35);
            let points = [a0, (a0 + a1) / 2., a1]
                .into_iter()
                .map(|a| {
                    let [x, z] = round(r * s.next(0.85, 1.12), a);
                    [at[0] + x, at[1] + lift, at[2] + z, 0.05]
                })
                .collect();
            tube(points)
        })
        .collect()
}

/// Birds' nests on a beam top. The first is a big nest of sticks with three eggs in its lining;
/// the second two small straw nests side by side, a few white feathers lying by them.
fn nests(s: &mut Steady, k: usize) -> Vec<Piece> {
    if k == 1 {
        let twigs = twig_ring(s, [0., 0.18, 0.], 0.85, 18);
        let mut pieces = vec![
            tubes(&twigs, Paint::Bark, Section::POLE),
            Piece::new("dome", [1.3, 0.3, 1.2], [0., 0.08, 0.], Paint::Straw),
        ];
        for (x, z) in [(-0.12, 0.05), (0.15, -0.1), (0.08, 0.2)] {
            pieces.push(sphere([0.22, 0.18, 0.28], [x, 0.4, z], Paint::Shell).turned([x * 300., 0., 80.]));
        }
        pieces
    } else {
        let mut twigs = twig_ring(s, [-0.6, 0.12, 0.], 0.45, 9);
        twigs.extend(twig_ring(s, [0.6, 0.12, 0.1], 0.4, 8));
        let mut pieces = vec![
            tubes(&twigs, Paint::OldStraw, Section::POLE),
            Piece::new("dome", [0.75, 0.22, 0.7], [-0.6, 0.04, 0.], Paint::Straw),
            Piece::new("dome", [0.65, 0.2, 0.6], [0.6, 0.04, 0.1], Paint::Straw),
            sphere([0.16, 0.13, 0.2], [0.6, 0.26, 0.1], Paint::Shell),
        ];
        for (x, z, yaw) in [(1.2, 0.5, 30.), (-1.2, -0.4, 120.), (0.1, -0.5, 80.)] {
            pieces.push(wedge([0.4, 0.1, 0.14], [x, 0.05, z], FEATHER).turned([yaw, 0., 0.]));
        }
        pieces
    }
}

/// Bird droppings, lying on the floor as stains: white splats with grey hearts. The first is a
/// clump under a perch, thick in the middle; the second a long line under a beam's edge.
fn droppings(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [12, 18][k - 1];
    (0..n)
        .map(|i| {
            let [x, z] = if k == 1 {
                spot(s, [2., 1.6], false)
            } else {
                [s.next(-3., 3.), s.next(-0.25, 0.25) + wob(i as f64) * 0.1]
            };
            let w = s.next(0.12, 0.42);
            let paint = if i % 4 == 0 {
                Paint::Ash
            } else if i % 3 == 0 {
                DROPPING
            } else {
                Paint::Bone
            };
            let at = [x, 0.02 + i as f64 * 0.001, z];
            let d = w * s.next(0.6, 1.);
            patch(s, w, d, at, paint).mark()
        })
        .collect()
}

/// Loose planks. The first is two weathered planks dropped one across the other; the second a
/// little stack of four, askew, one slid off and leaning to the ground, a broken end and a few
/// nails.
fn loose_planks(s: &mut Steady, k: usize) -> Vec<Piece> {
    if k == 1 {
        vec![
            cuboid([5.2, 0.3, 0.9], [0., 0.15, 0.], Paint::Weathered)
                .turned([8., 0., 0.])
                .wearing(Material::Grain, 1.5),
            cuboid([4.6, 0.3, 0.8], [0.4, 0.42, 0.2], Paint::PaleWood)
                .turned([-38., 0., 3.])
                .wearing(Material::Grain, 1.5),
        ]
    } else {
        let mut pieces = vec![];
        for i in 0..4 {
            let paint = if i % 2 == 0 {
                Paint::Weathered
            } else {
                Paint::PaleWood
            };
            pieces.push(
                cuboid(
                    [5.4, 0.3, 0.9],
                    [s.next(-0.2, 0.2), 0.15 + i as f64 * 0.3, s.next(-0.15, 0.15)],
                    paint,
                )
                .turned([s.next(-6., 6.), 0., 0.])
                .wearing(Material::Grain, 1.5),
            );
        }
        pieces.push(
            cuboid([5.0, 0.3, 0.9], [3.6, 0.6, 0.4], Paint::Weathered)
                .turned([10., 0., -14.])
                .wearing(Material::Grain, 1.5),
        );
        pieces.push(cuboid([1.4, 0.3, 0.8], [-3.2, 0.15, 1.0], Paint::PaleWood).turned([50., 0., 0.]));
        pieces.push(wedge([0.5, 0.25, 0.7], [-2.35, 0.15, 1.5], Paint::PaleWood).turned([140., 0., 0.]));
        let nails: Vec<Tube> = [(-1.2, 1.3, 20.), (-0.9, 1.5, 80.), (0.6, -1.0, 140.)]
            .into_iter()
            .map(|(x, z, yaw)| {
                let [dx, dz] = yawed([0.15, 0.], yaw);
                timber([x - dx, 0.05, z - dz], [x + dx, 0.05, z + dz], 0.05)
            })
            .collect();
        pieces.push(tubes(&nails, Paint::Iron, Section::POLE));
        pieces
    }
}

/// Broken staves: the bowed staves of a stove-in barrel and slats off a smashed crate scattered
/// round a sprung hoop. The second has the barrel's head come apart into its boards.
fn broken_staves(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 9][k - 1];
    let w = [2.4, 3.4][k - 1];
    let staves: Vec<Tube> = (0..n)
        .map(|_| {
            let [x, z] = spot(s, [w, w * 0.8], k == 1);
            let yaw = s.next(0., 360.);
            let [dx, dz] = yawed([1.35, 0.], yaw);
            tube(vec![
                [x - dx, 0.07, z - dz, 0.06],
                [x, 0.2, z, 0.06],
                [x + dx, 0.07, z + dz, 0.06],
            ])
        })
        .collect();
    let mut pieces = vec![
        tubes(&staves, Paint::RedWood, Section::plank(2.5)),
        tubes(
            &[tube(
                (0..=12)
                    .map(|i| {
                        let (sn, c) = (i as f64 / 12. * TAU).sin_cos();
                        [
                            0.3 + c * 1.0,
                            0.07 + (sn * 0.5).max(0.) * 0.3,
                            -0.2 + sn * 0.8,
                            0.06,
                        ]
                    })
                    .collect(),
            )],
            Paint::Worn,
            Section::plank(2.),
        ),
    ];
    for i in 0..3 {
        let [x, z] = spot(s, [w, w * 0.8], false);
        let yaw = s.next(0., 180.);
        let long = s.next(1.2, 2.2);
        pieces.push(
            cuboid([long, 0.1, 0.4], [x, 0.05 + i as f64 * 0.02, z], Paint::LightWood).turned([yaw, 0., 0.]),
        );
    }
    if k == 2 {
        for (i, dz) in [-0.5, 0., 0.5].into_iter().enumerate() {
            let long = [1.4, 1.9, 1.3][i];
            pieces.push(
                cuboid(
                    [long, 0.12, 0.45],
                    [-0.9 + i as f64 * 0.15, 0.06, 1.2 + dz],
                    Paint::LightWood,
                )
                .turned([20. + i as f64 * 9., 0., 0.]),
            );
        }
    }
    pieces
}

/// A lantern on a hook, hanging from its origin, burning. The first is an iron lantern on an S
/// hook; the second a round horn lantern lower down on a short chain.
fn hook_lantern(k: usize) -> Vec<Piece> {
    if k == 1 {
        let y = -1.6;
        let mut pieces = vec![tubes(
            &[tube(vec![
                [0., -0.02, 0., 0.06],
                [0.2, -0.15, 0., 0.06],
                [0.05, -0.32, 0., 0.06],
                [0., -0.45, 0., 0.06],
                [-0.15, -0.55, 0., 0.06],
            ])],
            Paint::Iron,
            Section::POLE,
        )];
        pieces.extend(lantern([0., y + 0.05, 0.]));
        pieces.push(tongues(&[[0., y - 0.2, 0.]], 0.35, 0.09, CANDLE, 0.03));
        pieces
    } else {
        let y = -3.2;
        let mut chain = crate::arcane::chain([0., 0., 0.], 4, 0.55, 0.05);
        let bars: Vec<Tube> = (0..4)
            .map(|i| {
                let [x, z] = round(0.42, i as f64 * 90. + 45.);
                timber([x, y - 0.5, z], [x, y + 0.55, z], 0.05)
            })
            .collect();
        chain.extend(bars);
        vec![
            tubes(&chain, Paint::Iron, Section::POLE),
            post(0.8, 1.0, [0., y, 0.], GLASS),
            cone([1.05, 0.55, 1.05], [0., y + 0.8, 0.], Paint::Iron),
            post(1.0, 0.15, [0., y - 0.55, 0.], Paint::Iron),
            post(1.02, 0.12, [0., y + 0.5, 0.], Paint::Worn),
            post(0.3, 0.2, [0., y + 1.15, 0.], Paint::Worn),
            tongues(&[[0., y - 0.3, 0.]], 0.4, 0.1, CANDLE, 0.03),
        ]
    }
}

/// A tar pot: a squat cast pot on three stubby legs, black tar in it with a brush left standing
/// in it, tar run down its side and stained into the ground round it.
fn tar_pot() -> Made {
    let mut s = Steady::named("bridge-town/tar pot");
    let mut pieces = vec![
        sphere([1.5, 1.2, 1.5], [0., 0.85, 0.], Paint::Rusty),
        patch(&mut s, 2.4, 2.0, [0.2, 0.02, 0.1], TAR_STAIN).mark(),
        tubes(
            &[ring([0., 1.35, 0.], 0.62, 0.08, false)],
            Paint::Worn,
            Section::POLE,
        ),
        post(1.15, 0.1, [0., 1.3, 0.], TAR),
        tubes(
            &[timber([0.15, 1.1, 0.1], [0.85, 2.5, 0.35], 0.07)],
            Paint::Wood,
            Section::POLE,
        ),
        cuboid([0.26, 0.4, 0.3], [0.12, 1.25, 0.1], TAR).turned([0., 0., -27.]),
    ];
    for a in [30., 150., 270.] {
        let [x, z] = round(0.5, a);
        pieces.push(cuboid([0.25, 0.45, 0.25], [x, 0.22, z], Paint::Rusty));
    }
    let drips: Vec<Tube> = [(20., 0.8), (75., 0.6), (200., 0.7)]
        .into_iter()
        .map(|(a, low)| {
            let [x, z] = round(0.66, a);
            let [x2, z2] = round(0.74, a);
            tube(vec![
                [x, 1.32, z, 0.06],
                [x2, 1.0, z2, 0.05],
                [x2 * 0.95, low, z2 * 0.95, 0.05],
            ])
        })
        .collect();
    pieces.push(tubes(&drips, TAR, Section::POLE));
    made("tar pot", pieces).first(&[Paint::Rusty, Paint::Worn, Paint::Wood])
}

/// Fishing lines over a parapet: rods laid on its coping, their butts weighed down with stones,
/// their tips out over the edge and the lines hanging far down with lead weights. The coping's
/// inner edge is at x = 0 with its top at the origin, and the lines hang below it along +x. The
/// first has two rods; the second three, a fish hooked on one line and a creel on the coping.
fn fishing_lines(s: &mut Steady, k: usize) -> Vec<Piece> {
    let zs: &[f64] = if k == 1 { &[-1.2, 1.0] } else { &[-2.2, 0.2, 2.4] };
    let mut rods = vec![];
    let mut lines = vec![];
    let mut pieces = vec![];
    for (i, &z) in zs.iter().enumerate() {
        let tip = [
            6.4 + s.next(-0.4, 0.4),
            1.4 + s.next(-0.2, 0.3),
            z + s.next(-0.4, 0.4),
        ];
        rods.push(tube(vec![
            [0.3, 0.1, z, 0.09],
            [3., 0.55, z + (tip[2] - z) * 0.4, 0.07],
            [tip[0], tip[1], tip[2], 0.04],
        ]));
        let low = -9. - i as f64 * 2.5 - s.next(0., 2.);
        lines.push(timber(tip, [tip[0] + 0.1, low, tip[2]], 0.05));
        pieces.push(sphere(
            [0.14, 0.2, 0.14],
            [tip[0] + 0.1, low - 0.1, tip[2]],
            Paint::Iron,
        ));
        let w = s.next(0.45, 0.6);
        pieces.push(lump(s, w, w * 0.7, [0.6, z], Paint::Stone));
        if k == 2 && i == 1 {
            let y = low + 3.;
            pieces.push(sphere(
                [0.24, 0.9, 0.16],
                [tip[0] + 0.1, y - 0.5, tip[2]],
                Paint::Fish,
            ));
            pieces.push(
                wedge([0.3, 0.3, 0.1], [tip[0] + 0.1, y - 1.05, tip[2]], Paint::Fish).turned([0., 0., 180.]),
            );
        }
    }
    pieces.push(tubes(&rods, Paint::LightWood, Section::POLE));
    pieces.push(tubes(&lines, Paint::Silk, Section::POLE));
    if k == 2 {
        pieces.push(
            post(1.0, 0.9, [1.0, 0.45, 1.3], Paint::Straw)
                .tapered(0.85)
                .wearing(Material::Burlap, 0.4),
        );
        pieces.push(cuboid([1.0, 0.12, 0.9], [1.0, 0.95, 1.3], Paint::Wood).turned([0., 0., 8.]));
    }
    pieces
}

/// Muck on the road: dung and trodden straw on the cobbles, stains of it lying on the ground,
/// lumps bunched where a beast stood, stalks strewn about. The second is wetter, with a puddle and
/// a cabbage leaf dropped off a cart.
fn road_muck(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [2.6, 3.6][k - 1];
    let mut pieces = vec![
        patch(s, w, w * 0.7, [0., 0.02, 0.], MUCK).mark(),
        patch(s, w * 0.6, w * 0.4, [-w * 0.2, 0.025, 0.2], Paint::OldStraw).mark(),
    ];
    if k == 2 {
        pieces.push(patch(s, 1.6, 1.1, [w * 0.3, 0.03, -0.3], WET).mark());
        pieces.push(sphere([0.6, 0.12, 0.45], [w * 0.1, 0.06, 0.7], Paint::PaleLeaves).turned([40., 0., 0.]));
    }
    for _ in 0..[5, 8][k - 1] {
        let at = spot(s, [w * 0.6, w * 0.4], true);
        let c = s.next(0.2, 0.42);
        pieces.push(lump(s, c, c * 0.55, at, Paint::Soil));
    }
    let stalks: Vec<Tube> = (0..[14, 22][k - 1])
        .map(|_| {
            let [x, z] = spot(s, [w, w * 0.7], false);
            let yaw = s.next(0., 180.);
            let [dx, dz] = yawed([s.next(0.2, 0.45), 0.], yaw);
            tube(vec![[x - dx, 0.05, z - dz, 0.05], [x + dx, 0.05, z + dz, 0.05]])
        })
        .collect();
    pieces.push(tubes(&stalks, Paint::Straw, Section::POLE));
    pieces
}

/// A shoe at `at` turned `yaw`, on its side when `fallen`: a sole, an upper, a toe and a buckle.
fn shoe(at: [f64; 3], yaw: f64, fallen: bool) -> Vec<Piece> {
    let roll = if fallen { 80. } else { 0. };
    let lift = if fallen { 0.2 } else { 0. };
    let p = |x: f64, y: f64| {
        let [dx, dz] = yawed([x, 0.], yaw);
        [at[0] + dx, at[1] + y + lift, at[2] + dz]
    };
    vec![
        cuboid([0.95, 0.12, 0.38], p(0., 0.06), Paint::DarkWood).turned([yaw, 0., roll]),
        cuboid([0.6, 0.38, 0.36], p(-0.15, 0.3), Paint::Leather).turned([yaw, 0., roll]),
        sphere([0.42, 0.28, 0.36], p(0.28, 0.2), Paint::Leather).turned([yaw, 0., roll]),
        cuboid([0.12, 0.12, 0.38], p(0.05, 0.35), Paint::Worn).turned([yaw, 0., roll]),
    ]
}

/// Lost things dropped in the road. The first is a shoe and a felt hat with a feather in it,
/// squashed flat; the second a purse spilling coins, a glove and a shoe fallen on its side.
fn lost_things(k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.extend(shoe([-0.8, 0., 0.3], 30., false));
        pieces.push(post(1.4, 0.1, [0.8, 0.05, -0.2], Paint::Plum).turned([0., 6., 4.]));
        pieces.push(
            post(0.8, 0.4, [0.85, 0.25, -0.2], Paint::Plum)
                .tapered(0.8)
                .turned([0., 6., 18.]),
        );
        pieces.push(cuboid([0.8, 0.12, 0.85], [0.85, 0.32, -0.2], Paint::Leather).turned([0., 6., 18.]));
        pieces.push(wedge([0.9, 0.1, 0.2], [1.2, 0.4, 0.1], FEATHER).turned([-30., 0., 15.]));
    } else {
        pieces.push(sphere([0.7, 0.4, 0.6], [0., 0.2, 0.], Paint::Leather).turned([20., 0., 10.]));
        pieces.push(tubes(
            &[ring([0.3, 0.34, 0.05], 0.15, 0.05, true)],
            Paint::Rope,
            Section::POLE,
        ));
        for (i, (x, z)) in [(0.55, 0.2), (0.8, -0.1), (0.7, 0.45), (1.1, 0.25)]
            .into_iter()
            .enumerate()
        {
            pieces.push(coin(
                [x, 0.06, z],
                (i as f64 * 17.) % 20. - 10.,
                if i == 2 { SILVER } else { Paint::Gold },
            ));
        }
        pieces.push(cuboid([0.55, 0.14, 0.45], [-1.1, 0.07, 0.6], Paint::Leather).turned([60., 0., 0.]));
        pieces.push(tubes(
            &(0..4)
                .map(|i| {
                    let [dx, dz] = yawed([0.25, -0.15 + i as f64 * 0.1], 60.);
                    let [ex, ez] = yawed([0.55, -0.18 + i as f64 * 0.12], 60.);
                    tube(vec![
                        [-1.1 + dx, 0.06, 0.6 + dz, 0.05],
                        [-1.1 + ex, 0.06, 0.6 + ez, 0.045],
                    ])
                })
                .collect::<Vec<_>>(),
            Paint::Leather,
            Section::POLE,
        ));
        pieces.extend(shoe([0.2, 0., -1.0], -70., true));
    }
    pieces
}

/// Keys and a padlock: a ring of four big iron keys and an old box padlock lying open, its
/// shackle up, its keyhole dark.
fn keys_and_padlock() -> Made {
    let mut keys = vec![ring([0., 0.07, 0.], 0.3, 0.05, false)];
    let mut bits = vec![];
    for (i, a) in [200., 240., 280., 320.].into_iter().enumerate() {
        let [rx, rz] = round(0.3, a);
        let [ex, ez] = round(1.1 + i as f64 * 0.12, a + 8.);
        keys.push(timber([rx * 1.25, 0.06, rz * 1.25], [ex, 0.06, ez], 0.05));
        keys.push(ring([rx * 1.6, 0.06, rz * 1.6], 0.12, 0.05, false));
        bits.push(cuboid([0.14, 0.1, 0.18], [ex, 0.05, ez], Paint::Worn).turned([-(a + 8.), 0., 0.]));
    }
    let mut pieces = vec![tubes(&keys, Paint::Worn, Section::POLE)];
    pieces.extend(bits);
    pieces.extend([
        cuboid([0.6, 0.26, 0.5], [1.2, 0.13, 0.8], Paint::Rusty).turned([25., 0., 0.]),
        cuboid([0.64, 0.1, 0.54], [1.2, 0.26, 0.8], Paint::Worn).turned([25., 0., 0.]),
        tubes(
            &[tube(vec![
                [1.05, 0.28, 0.85, 0.05],
                [1.0, 0.28, 1.25, 0.05],
                [1.2, 0.28, 1.4, 0.05],
                [1.38, 0.28, 1.18, 0.05],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        cuboid([0.12, 0.1, 0.1], [1.3, 0.27, 0.65], Paint::Stitching).turned([25., 0., 0.]),
    ]);
    made("keys and padlock", pieces).first(&[Paint::Worn, Paint::Rusty])
}

/// A ledger for a counter top: a leather-bound book lying open, its pages ruled with columns of
/// ink marks, a quill in an inkpot beside it, a folded letter closed with a red wax seal and a
/// stick of sealing wax.
fn ledger() -> Made {
    let mut marks = vec![];
    for page in [-0.5, 0.5] {
        for row in 0..7 {
            let z = -0.55 + row as f64 * 0.17;
            let long = 0.5 + wob(row as f64 + page * 9.) * 0.15;
            let x0 = page - 0.3;
            marks.push(timber([x0, 0.24, z], [x0 + long, 0.24, z], 0.05));
        }
    }
    let pieces = vec![
        cuboid([2.1, 0.12, 1.55], [0., 0.06, 0.], Paint::Leather),
        cuboid([0.98, 0.1, 1.42], [-0.5, 0.17, 0.], Paint::Cloth).turned([0., 0., 3.]),
        cuboid([0.98, 0.1, 1.42], [0.5, 0.17, 0.], Paint::Cloth).turned([0., 0., -3.]),
        tubes(&marks, Paint::Stitching, Section::POLE),
        post(0.34, 0.32, [1.45, 0.16, -0.45], Paint::Iron),
        post(0.38, 0.08, [1.45, 0.33, -0.45], Paint::Worn),
        tubes(
            &[timber([1.45, 0.2, -0.45], [1.8, 1.0, -0.6], 0.025)],
            Paint::Bone,
            Section::POLE,
        ),
        cuboid([0.12, 0.6, 0.1], [1.72, 0.85, -0.57], FEATHER).turned([20., 0., 24.]),
        cuboid([0.8, 0.1, 0.55], [1.3, 0.05, 0.55], Paint::Cloth).turned([-15., 0., 0.]),
        post(0.24, 0.1, [1.3, 0.12, 0.55], Paint::Red),
        rod(0.12, 0.6, [-1.4, 0.06, 0.7], Paint::Red, 30., 0.),
    ];
    made("ledger", pieces).first(&[Paint::Leather, Paint::Cloth, Paint::Red])
}

/// Spent crossbow bolts: short bolts with iron heads and pale vanes, some lying where they fell,
/// some stuck slanting in the ground, one snapped in two.
fn spent_bolts(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 9][k - 1];
    let w = [2.4, 3.6][k - 1];
    let mut shafts = vec![];
    let mut heads = vec![];
    let mut vanes = vec![];
    for i in 0..n {
        let [x, z] = spot(s, [w, w * 0.7], false);
        let yaw = s.next(0., 360.);
        let stuck = i % 3 == 1;
        let (tip, tail) = if stuck {
            let [dx, dz] = yawed([0.85, 0.], yaw);
            ([x, -0.1, z], [x + dx, 0.75, z + dz])
        } else {
            let [dx, dz] = yawed([0.65, 0.], yaw);
            ([x - dx, 0.06, z - dz], [x + dx, 0.06, z + dz])
        };
        if i == n - 1 {
            let mid = [(tip[0] + tail[0]) / 2., 0.06, (tip[2] + tail[2]) / 2.];
            shafts.push(timber(tip, [mid[0] - 0.05, 0.06, mid[2]], 0.05));
            shafts.push(timber(
                [mid[0] + 0.2, 0.06, mid[2] + 0.15],
                [tail[0] + 0.2, 0.06, tail[2] + 0.2],
                0.05,
            ));
        } else {
            shafts.push(timber(tip, tail, 0.05));
        }
        if !stuck {
            let dir = norm([tip[0] - tail[0], 0., tip[2] - tail[2]]);
            heads.push(tube(vec![
                [tip[0], 0.07, tip[2], 0.07],
                [tip[0] + dir[0] * 0.25, 0.07, tip[2] + dir[2] * 0.25, 0.02],
            ]));
        }
        let back = norm([tail[0] - tip[0], tail[1] - tip[1], tail[2] - tip[2]]);
        vanes.push(tube(vec![
            [
                tail[0] - back[0] * 0.3,
                tail[1] - back[1] * 0.3 + 0.02,
                tail[2] - back[2] * 0.3,
                0.06,
            ],
            [tail[0], tail[1] + 0.02, tail[2], 0.05],
        ]));
    }
    vec![
        tubes(&shafts, Paint::LightWood, Section::POLE),
        tubes(
            &heads,
            Paint::Worn,
            Section {
                sides: Some(4),
                aspect: None,
            },
        ),
        tubes(&vanes, Paint::Cloth, Section::plank(2.5)),
    ]
}

/// River weed hanging from the underside of a pier or beam: green strands hanging from their
/// origin and wavering down, dark slime beading their tips, drips falling. The second is longer
/// and wider, its strands from a mat of weed along the beam.
fn weed_fringe(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [8, 14][k - 1];
    let wide = [3., 6.][k - 1];
    let mut strands = vec![];
    let mut beads = vec![];
    for i in 0..n {
        let z = -wide / 2. + (i as f64 + s.next(0.2, 0.8)) / n as f64 * wide;
        let long = s.next(1., 1.8) * [1., 1.7][k - 1];
        let x = s.next(-0.3, 0.3);
        strands.push(tube(wavering(
            [x, 0., z],
            [x + s.next(-0.2, 0.2), -long, z],
            4,
            0.12,
            0.07,
            i as f64 * 3.,
        )));
        if i % 3 == 0 {
            beads.push(sphere([0.14, 0.18, 0.14], [x, -long - 0.05, z], Paint::Grime));
        }
    }
    let mut pieces = vec![tubes(&strands, Paint::Moss, Section::POLE)];
    pieces.extend(beads);
    if k == 2 {
        pieces.push(cuboid([0.7, 0.2, wide + 0.3], [0., -0.1, 0.], Paint::Moss));
    }
    pieces.push(
        Piece::new(
            "cloud",
            [0.6, 3., wide * 0.6],
            [0., -[1.8, 3.][k - 1] - 1.5, 0.],
            DRIP,
        )
        .with("puff", json!("soft"))
        .with("count", json!(2 + k))
        .with("cycle", json!(2.))
        .with("motion", json!("fall"))
        .with("sizes", json!([0.1, 0.08]))
        .with("opacity", json!(0.7)),
    );
    pieces
}

/// A dice game the gate guards left: a barrel stood on end for a table, three bone dice and a
/// leather cup tipped over on its head, coins staked, a log stool beside it.
fn dice_game() -> Made {
    let top = 3.2;
    let mut pieces = barrel(2.3, top, [0., 0., 0.], None);
    for (x, z, yaw) in [(0.2, 0.3, 10.), (-0.3, 0.1, 40.), (0.4, -0.3, 70.)] {
        pieces.push(cuboid([0.2, 0.2, 0.2], [x, top + 0.12, z], Paint::Bone).turned([yaw, 0., 0.]));
        pieces.push(cuboid([0.1, 0.1, 0.1], [x, top + 0.2, z], Paint::Stitching).turned([yaw, 0., 0.]));
    }
    pieces.push(
        post(0.45, 0.6, [-0.4, top + 0.24, -0.5], Paint::Leather)
            .tapered(0.8)
            .turned([30., 0., 90.]),
    );
    for (x, z, paint) in [
        (0.6, 0.5, Paint::Gold),
        (0.75, 0.25, Paint::Copper),
        (-0.6, 0.55, SILVER),
        (-0.75, 0.3, Paint::Copper),
    ] {
        pieces.push(coin([x, top + 0.07, z], 0., paint));
    }
    pieces.push(post(1.3, 1.6, [2.2, 0.8, 0.6], Paint::Bark).wearing(Material::Grain, 1.));
    pieces.push(post(1.25, 0.1, [2.2, 1.62, 0.6], Paint::PaleWood));
    made("dice game", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::Bone])
}
