//! What dresses a flooded temple, a sea cave, a drowned crypt, a waterworks or a sewer: kelp and
//! coral, barnacled pillars, still pools in cut stone rims, a channel of running water, a drain
//! pouring out of a wall, bubbles rising from a crack, a toppled statue, shell-crusted urns, a
//! tide pool, weed-hung rocks and a sluice gate. Smaller things set the time: shells drifted in
//! sand, puddles, barnacled stones, starfish, sodden planks, drips from the ceiling, algae down a
//! wall, anemones, a drowned lantern, a rusted chain, sea glass and coins, crab-picked bones and
//! scraps of net.
//!
//! A wall thing's back is on a wall at x = 0 and it reaches out along +x. A ceiling thing hangs
//! down from its origin, on the ceiling.
//!
//! Every object with water in it puts water first, and foam second, so a placement can change the
//! water's colour, and its flowing surfaces name foam by its place.

use crate::kit::*;
use serde_json::json;
use std::f64::consts::TAU;

const NAME: &str = "sunken";

/// Where foam sits in the palette of an object that puts water and foam first.
const FOAM_AT: u32 = 1;

const FOAM: Paint = Paint::Fixed("#eef3f2");
/// The dark below still water, and the inside of a drain.
const DEEP: Paint = Paint::Fixed("#1c2428");
const SAND: Paint = Paint::Fixed("#d6c08c");
/// A coral's ridges, a shade under its own colour.
const RIDGE: Paint = Paint::Fixed("#b8664e");
const BUBBLE: Paint = Paint::Fixed("#cfe6ee");

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "kelp strands", 3, kelp) {
        all.push(
            m.first(&[Paint::Moss, Paint::Rock])
                .walk_through()
                .see_through()
                .tagged(&["kelp", "weed", "sunken", "water", "plant"]),
        );
    }
    for m in set(NAME, "coral head", 3, coral_head) {
        all.push(
            m.first(&[Paint::Coral, Paint::Teal, Paint::Plum])
                .tagged(&["coral", "sunken", "sea"]),
        );
    }
    for m in set(NAME, "branching coral", 2, branching_coral) {
        let first = if m.name.ends_with('1') {
            Paint::Plum
        } else {
            Paint::Gold
        };
        all.push(
            m.first(&[first, Paint::Rock])
                .see_through()
                .tagged(&["coral", "sunken", "sea"]),
        );
    }
    for m in set(NAME, "barnacled pillar", 2, barnacled_pillar) {
        all.push(
            m.first(&[Paint::Stone, Paint::Shell, Paint::Moss])
                .tagged(&["pillar", "column", "sunken", "temple", "ruin"]),
        );
    }
    for m in set(NAME, "still pool", 3, |s, k| still_pool(s, POOLS[k - 1])) {
        all.push(
            wet(m)
                .walk_through()
                .low_blocking()
                .tagged(&["pool", "water", "sunken", "built-in"]),
        );
    }
    all.push(
        wet(water_channel())
            .repeating([CHANNEL_FT, 0., 0.])
            .low_blocking()
            .tagged(&["channel", "water", "sunken", "sewer", "built-in"]),
    );
    all.push(
        wet(drain_outflow()).tagged(&["drain", "grate", "water", "sunken", "sewer", "wall", "built-in"]),
    );
    all.push(
        bubble_vent()
            .walk_through()
            .see_through()
            .tagged(&["bubbles", "vent", "water", "sunken", "floor"]),
    );
    all.push(
        sunken_statue()
            .low_blocking()
            .tagged(&["statue", "sunken", "temple", "ruin"]),
    );
    for m in set(NAME, "crusted urn", 2, crusted_urn) {
        all.push(
            m.first(&[Paint::Clay, Paint::Shell, SAND])
                .tagged(&["urn", "amphora", "sunken", "shells"]),
        );
    }
    all.push(
        wet(tide_pool())
            .walk_through()
            .tagged(&["pool", "water", "sunken", "sea", "shells", "starfish"]),
    );
    for m in set(NAME, "weed-draped rock", 2, weed_rock) {
        all.push(
            m.first(&[Paint::Rock, Paint::Moss, Paint::Teal])
                .tagged(&["rock", "boulder", "weed", "sunken", "sea"]),
        );
    }
    all.push(wet(sluice_gate()).tagged(&["sluice", "gate", "water", "sunken", "waterworks", "built-in"]));
    small(&mut all);
    all
}

/// The small things: scatter on the floor, strips along a wall's foot and face, and drips from
/// the ceiling.
fn small(all: &mut Vec<Made>) {
    for m in set(NAME, "shells and sand drift", 3, sand_drift) {
        all.push(
            m.first(&[Paint::Shell, Paint::Moss])
                .walk_through()
                .low_blocking()
                .tagged(&["sand", "shells", "drift", "sunken", "sea", "wall"]),
        );
    }
    for m in set(NAME, "puddle", 3, puddles) {
        all.push(
            wet(m)
                .walk_through()
                .low_blocking()
                .tagged(&["puddle", "water", "wet", "sunken", "scatter"]),
        );
    }
    for m in set(NAME, "barnacled stones", 2, barnacled_stones) {
        all.push(
            m.first(&[Paint::Rock, Paint::Shell, Paint::Teal])
                .walk_through()
                .low_blocking()
                .tagged(&["stones", "pebbles", "barnacles", "sunken", "sea", "scatter"]),
        );
    }
    for m in set(NAME, "starfish and urchins", 2, starfish_and_urchins) {
        all.push(
            m.first(&[Paint::Coral, Paint::Gold, Paint::Plum])
                .walk_through()
                .low_blocking()
                .tagged(&["starfish", "urchin", "shells", "sunken", "sea", "scatter"]),
        );
    }
    for m in set(NAME, "waterlogged planks", 2, waterlogged_planks) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Rusty, Paint::Moss])
                .walk_through()
                .low_blocking()
                .tagged(&["planks", "wreckage", "driftwood", "sunken", "scatter"]),
        );
    }
    for m in set(NAME, "ceiling water drip", 2, ceiling_drip) {
        all.push(
            m.first(&[Paint::Limestone, Paint::Teal])
                .walk_through()
                .see_through()
                .tagged(&["drip", "water", "sunken", "ceiling", "cave", "hanging"]),
        );
    }
    for m in set(NAME, "algae streak", 2, algae_streak) {
        all.push(
            m.first(&[Paint::Moss, Paint::Teal])
                .walk_through()
                .see_through()
                .tagged(&["algae", "stain", "streak", "damp", "sunken", "wall"]),
        );
    }
    for m in set(NAME, "anemones", 2, anemones) {
        all.push(
            m.first(&[Paint::Coral, Paint::Plum, Paint::Rock])
                .walk_through()
                .low_blocking()
                .tagged(&["anemone", "sunken", "sea", "scatter"]),
        );
    }
    all.push(
        wet(drowned_lantern())
            .walk_through()
            .low_blocking()
            .tagged(&["lantern", "puddle", "wreckage", "sunken"]),
    );
    all.push(
        wet(rusted_chain())
            .walk_through()
            .low_blocking()
            .tagged(&["chain", "rust", "puddle", "water", "sunken", "scatter"]),
    );
    all.push(sea_glass_and_coins().walk_through().low_blocking().tagged(&[
        "sea glass",
        "coins",
        "purse",
        "treasure",
        "sunken",
        "scatter",
    ]));
    all.push(
        crab_bones()
            .walk_through()
            .low_blocking()
            .tagged(&["bones", "skull", "crab", "remains", "sunken", "scatter"]),
    );
    all.push(
        net_scraps()
            .walk_through()
            .low_blocking()
            .tagged(&["net", "rope", "wreckage", "sunken", "scatter"]),
    );
}

/// An object with water in it: water, then foam, first in its palette.
fn wet(m: Made) -> Made {
    let mut first = vec![Paint::Water, FOAM];
    first.extend(
        m.first
            .iter()
            .copied()
            .filter(|p| *p != Paint::Water && *p != FOAM),
    );
    m.first(&first)
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A box's yaw so its length runs along (dx, dz).
fn along(dx: f64, dz: f64) -> f64 {
    -dz.atan2(dx).to_degrees()
}

/// A still disc of water `radius` across at `at`, barely stirring, foam about its rim.
pub fn still_water(radius: f64, at: [f64; 3]) -> Piece {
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
        json!({"surface": "foam", "color": FOAM_AT, "edges": 0.25, "slow": 0.05, "sharp": 0.4}),
    )
}

/// Water running along `points` ([x, y, z, width], from the piece's middle `at`), `speed` feet a
/// second, quickening `quicken` times by its end; `size` its box; `froth` how much foam it carries.
pub fn water_run(
    size: [f64; 3],
    at: [f64; 3],
    points: Vec<[f64; 4]>,
    speed: f64,
    quicken: f64,
    froth: f64,
) -> Piece {
    Piece::new("flowingSurface", size, at, Paint::Water)
        .with("surface", json!("water"))
        .with("strips", json!([points]))
        .with("speed", json!(speed))
        .with("quicken", json!(quicken))
        .with("ripple", json!(0.06))
        .with(
            "over",
            json!({"surface": "foam", "color": FOAM_AT, "edges": froth, "fast": froth, "sharp": 0.4}),
        )
}

/// Barnacles: `n` little shell cones and knobs scattered through a box `size` round `at`.
fn barnacles(s: &mut Steady, n: usize, size: [f64; 3], at: [f64; 3]) -> Vec<Piece> {
    (0..n)
        .map(|i| {
            let p = [
                at[0] + s.next(-0.5, 0.5) * size[0],
                at[1] + s.next(-0.5, 0.5) * size[1],
                at[2] + s.next(-0.5, 0.5) * size[2],
            ];
            let w = s.next(0.25, 0.5);
            if i % 2 == 0 {
                cone([w, w * 0.8, w], p, Paint::Shell).turned([0., s.next(-40., 40.), s.next(-40., 40.)])
            } else {
                sphere([w, w * 0.6, w], p, Paint::Shell)
            }
        })
        .collect()
}

/// Barnacles: `n` little shell cones and knobs crusting the face of an egg (`round`) or an
/// upright cylinder whose foot is at `at`, `radii` across and up, from `span[0]` to `span[1]` of
/// its height (-1 to 1 for an egg, from its middle; 0 to 1 for a cylinder, from its foot).
fn crusted(
    s: &mut Steady,
    n: usize,
    at: [f64; 3],
    radii: [f64; 3],
    span: [f64; 2],
    round: bool,
) -> Vec<Piece> {
    (0..n)
        .map(|i| {
            let a = s.next(0., TAU);
            let t = s.next(span[0], span[1]);
            let (out, y) = if round {
                ((1. - t * t).max(0.).sqrt(), at[1] + radii[1] * t)
            } else {
                (1., at[1] + radii[1] * t)
            };
            let p = [
                at[0] + radii[0] * out * a.cos(),
                y,
                at[2] + radii[2] * out * a.sin(),
            ];
            let w = s.next(0.25, 0.45);
            if i % 2 == 0 {
                cone([w, w * 0.8, w], p, Paint::Shell).turned([-a.to_degrees(), 0., -60.])
            } else {
                sphere([w, w * 0.6, w], p, Paint::Shell)
            }
        })
        .collect()
}

/// Streamers of weed hanging down a round thing `r` across at (x, z), from `top` to `foot`,
/// `n` of them round it from angle `from` to `to` degrees, as flat swept blades.
fn streamers(
    s: &mut Steady,
    n: usize,
    [x, z]: [f64; 2],
    r: f64,
    [top, foot]: [f64; 2],
    [from, to]: [f64; 2],
    paint: Paint,
) -> Piece {
    let blades: Vec<_> = (0..n)
        .map(|i| {
            let a = from + (to - from) * (i as f64 + s.next(0.2, 0.8)) / n as f64;
            let low = foot + (top - foot) * s.next(0., 0.45);
            let steps = 5;
            let points = (0..=steps)
                .map(|j| {
                    let f = j as f64 / steps as f64;
                    let y = top - (top - low) * f;
                    // Over the top's shoulder, then down the side, standing a little off it.
                    let reach = r * (0.55 + 0.45 * (f * 2.).min(1.)) + 0.12;
                    let [dx, dz] = round(reach, a + wob(i as f64 * 7. + j as f64) * 6.);
                    [x + dx, y, z + dz, 0.12 * (1. - f * 0.4)]
                })
                .collect();
            tube(points)
        })
        .collect();
    tubes(&blades, paint, Section::plank(3.))
}

/// The kelp's heights, in feet.
const KELPS: [f64; 3] = [4., 8., 14.];

/// A clump of kelp: tall blades waving from a holdfast on a low hump of the floor, each swaying on
/// its own.
fn kelp(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = KELPS[k - 1];
    let n = [5, 7, 9][k - 1];
    let blades: Vec<_> = (0..n)
        .map(|i| {
            let [x0, z0] = round(s.next(0.1, 0.5 + tall * 0.04), i as f64 / n as f64 * 360.);
            let h = tall * if i == 0 { 1. } else { s.next(0.6, 0.95) };
            let phase = s.next(0., TAU);
            let lean = round(s.next(0.2, 0.8) * (tall / 8.).min(1.), s.next(0., 360.));
            let steps = 6;
            let points = (0..=steps)
                .map(|j| {
                    let f = j as f64 / steps as f64;
                    let wave = (f * 5. + phase).sin() * 0.35 * f;
                    [
                        x0 + lean[0] * f + wave,
                        h * f,
                        z0 + lean[1] * f + wave * 0.6,
                        (0.28 - 0.18 * f).max(0.08) * (0.8 + tall / 20.),
                    ]
                })
                .collect();
            tube(points)
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&blades, None, None);
    let w = 1.0 + tall * 0.08;
    vec![
        // Sunk so its sides meet the floor low and shallow, with no rim.
        sphere([w * 1.6, w * 0.8, w * 1.4], [0., -w * 0.2, 0.], Paint::Rock).ground(),
        Piece::new("flowingSurface", size, at, Paint::Moss)
            .with("surface", json!("slime"))
            .with("speed", json!(0.3))
            .with("sway", json!({"reach": 0.3 + tall * 0.06, "speed": 0.35}))
            .with("tubes", json!(packed)),
    ]
}

/// A coral head: a rounded brain coral ridged over its dome, plate coral in tiers beside it, a
/// few smaller knobs, all on a low hump of the floor.
fn coral_head(s: &mut Steady, k: usize) -> Vec<Piece> {
    let big = [2., 3.5, 5.][k - 1];
    let r = big * 0.45;
    let mut pieces = vec![
        // Sunk so its sides meet the floor low and shallow, with no rim.
        sphere(
            [big * 1.3, big * 0.3, big * 1.1],
            [0., -big * 0.07, 0.],
            Paint::Rock,
        )
        .ground(),
        sphere([r * 2., r * 1.5, r * 2.], [0., r * 0.7, 0.], Paint::Coral),
    ];
    // Ridges wandering over the dome.
    let ridges: Vec<_> = (0..3)
        .map(|i| {
            let yaw = i as f64 * 60. + s.next(-15., 15.);
            tube(
                (0..=8)
                    .map(|j| {
                        let t = (j as f64 / 8. - 0.5) * 2.6;
                        let [dx, dz] = round(t.sin() * r * 1.0, yaw);
                        let wiggle = wob(i as f64 * 11. + j as f64) * r * 0.08;
                        [dx + wiggle, r * 0.7 + t.cos() * r * 0.75, dz - wiggle, r * 0.07]
                    })
                    .collect(),
            )
        })
        .collect();
    pieces.push(tubes(&ridges, RIDGE, Section::POLE));
    // Plate coral in tiers on a stub, off to one side.
    let a = s.next(0., 360.);
    let [px, pz] = round(r * 1.25, a);
    let tiers = 1 + k;
    pieces.push(post(r * 0.3, big * 0.55, [px, big * 0.27, pz], Paint::Teal));
    for t in 0..tiers {
        let f = t as f64 / tiers as f64;
        let d = r * (1.4 - f * 0.6) * s.next(0.85, 1.1);
        pieces.push(
            post(
                d,
                0.16 + r * 0.04,
                [px + s.next(-0.1, 0.1) * r, big * (0.2 + f * 0.45), pz],
                Paint::Teal,
            )
            .tapered(0.85)
            .turned([0., s.next(-8., 8.), s.next(-8., 8.)]),
        );
    }
    // Knobs round the rest.
    for i in 0..(2 + k) {
        let [x, z] = round(
            r * s.next(0.9, 1.3),
            a + 120. + i as f64 * 50. + s.next(-15., 15.),
        );
        let w = r * s.next(0.35, 0.6);
        let paint = if i % 2 == 0 { Paint::Plum } else { Paint::Gold };
        pieces.push(sphere([w, w * 0.8, w], [x, w * 0.35, z], paint));
    }
    pieces
}

/// The branching corals' heights, in feet.
const BRANCHING: [f64; 2] = [5., 9.];

/// A coral tree: a short trunk forking and forking again into knobbed tips, from a low hump of
/// the floor.
fn branching_coral(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = BRANCHING[k - 1];
    let mut all = vec![];
    let mut tips = vec![];
    fork(
        s,
        [0., tall * 0.03, 0.],
        [0., 1., 0.],
        tall * 0.35,
        tall * 0.045,
        3,
        &mut all,
        &mut tips,
    );
    let paint = if k == 1 { Paint::Plum } else { Paint::Gold };
    let mut pieces = vec![
        // Sunk so its sides meet the floor low and shallow, with no rim.
        sphere(
            [tall * 0.5, tall * 0.2, tall * 0.45],
            [0., -tall * 0.05, 0.],
            Paint::Rock,
        )
        .ground(),
        tubes(&all, paint, Section::POLE),
    ];
    for t in tips.iter().take(10) {
        let w = tall * 0.035 + 0.12;
        pieces.push(sphere([w, w, w], *t, paint));
    }
    pieces
}

/// A branch from `from` toward `dir`, `long` feet, `r` thick, forking `depth` more times.
#[allow(clippy::too_many_arguments)]
fn fork(
    s: &mut Steady,
    from: [f64; 3],
    dir: [f64; 3],
    long: f64,
    r: f64,
    depth: u32,
    all: &mut Vec<wanderdelve_render::objects::tubes::Tube>,
    tips: &mut Vec<[f64; 3]>,
) {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let d = dir.map(|v| v / len);
    let mid = [
        from[0] + d[0] * long * 0.5 + s.next(-0.15, 0.15) * long,
        from[1] + d[1] * long * 0.5,
        from[2] + d[2] * long * 0.5 + s.next(-0.15, 0.15) * long,
    ];
    let end = [
        from[0] + d[0] * long,
        from[1] + d[1] * long,
        from[2] + d[2] * long,
    ];
    all.push(tube(vec![
        [from[0], from[1], from[2], r],
        [mid[0], mid[1], mid[2], r * 0.9],
        [end[0], end[1], end[2], r * 0.75],
    ]));
    if depth == 0 {
        tips.push(end);
        return;
    }
    let spin = s.next(0., 360.);
    for side in [0., 180.] {
        let spread = s.next(25., 40.).to_radians();
        let [ox, oz] = round(spread.sin(), spin + side);
        let child = [
            d[0] * spread.cos() + ox,
            d[1] * spread.cos() + 0.15,
            d[2] * spread.cos() + oz,
        ];
        let next = long * s.next(0.7, 0.85);
        fork(s, end, child, next, r * 0.72, depth - 1, all, tips);
    }
}

/// A dressed stone column crusted low down with barnacles and weed, a green tide stain round its
/// foot: whole and 14 ft tall, or broken off at 6 ft with its drum fallen beside it.
fn barnacled_pillar(s: &mut Steady, k: usize) -> Vec<Piece> {
    let whole = k == 1;
    let shaft = if whole { 12. } else { 5.2 };
    let d = 2.2;
    let foot = 1.3;
    let mut pieces = vec![
        cuboid([3.6, 0.7, 3.6], [0., 0.35, 0.], Paint::Stone).wearing(Material::Blocks, 3.),
        cuboid([3.0, 0.6, 3.0], [0., 1.0, 0.], Paint::LightStone),
        post(d, shaft, [0., foot + shaft / 2., 0.], Paint::Stone)
            .tapered(0.94)
            .wearing(Material::Stone, 3.),
        post(d + 0.12, 2.6, [0., foot + 1.3, 0.], Paint::Teal).tapered(0.97),
        cuboid([3.7, 0.2, 3.7], [0., 0.72, 0.], Paint::Teal),
    ];
    if whole {
        pieces.push(post(2.6, 0.5, [0., foot + shaft + 0.25, 0.], Paint::LightStone).tapered(1.2));
        pieces.push(cuboid(
            [3.2, 0.5, 3.2],
            [0., foot + shaft + 0.75, 0.],
            Paint::LightStone,
        ));
    } else {
        // The break: jagged stubs on the shaft's top.
        for i in 0..3 {
            let [x, z] = round(0.5, i as f64 * 120. + s.next(-20., 20.));
            let h = s.next(0.6, 1.2);
            pieces.push(
                pyramid([1.1, h, 1.0], [x, foot + shaft + h * 0.3, z], Paint::Stone).turned([
                    s.next(0., 360.),
                    s.next(-10., 10.),
                    0.,
                ]),
            );
        }
        // The fallen drum, and the capital beside it.
        pieces
            .push(rod(d, 3.4, [3.6, d / 2. - 0.05, 0.8], Paint::Stone, 25., 0.).wearing(Material::Stone, 3.));
        pieces.push(rod(d + 0.1, 1.2, [2.92, d / 2., 1.12], Paint::Teal, 25., 0.));
        pieces.push(cuboid([3.2, 0.5, 3.2], [-2.4, 0.6, 2.8], Paint::LightStone).turned([20., 8., 14.]));
        pieces.extend(barnacles(s, 5, [2.6, 0.6, 1.2], [3.5, 1.9, 0.8]));
    }
    pieces.extend(crusted(
        s,
        if whole { 10 } else { 7 },
        [0., foot, 0.],
        [d / 2. + 0.05, 2.4, d / 2. + 0.05],
        [0., 1.],
        false,
    ));
    pieces.extend(barnacles(s, 4, [3.4, 0.2, 3.4], [0., 1.3, 0.]));
    let top = foot + (if whole { 5. } else { 3.5 });
    pieces.push(streamers(
        s,
        6,
        [0., 0.],
        d / 2.,
        [top, foot],
        [0., 300.],
        Paint::Moss,
    ));
    pieces
}

/// The pools: how wide each is across its water, in feet.
const POOLS: [f64; 3] = [4., 8., 14.];

/// A pool of still dark water in a cut stone rim: an eight-sided kerb of blocks with a lighter
/// coping, green stain along the waterline, moss on a few stones.
fn still_pool(s: &mut Steady, across: f64) -> Vec<Piece> {
    let r = across / 2.;
    let wide = 1.0 + across * 0.04;
    let apo = r + wide / 2.;
    let side = 2. * (apo + wide / 2.) * (22.5f64).to_radians().tan();
    let mut pieces = vec![
        post(across + 0.4, 0.2, [0., 0.1, 0.], DEEP),
        still_water(r + 0.2, [0., 0.62, 0.]),
    ];
    for i in 0..8 {
        let a = i as f64 * 45. + 22.5;
        let [x, z] = round(apo, a);
        let yaw = along(-a.to_radians().sin(), a.to_radians().cos());
        pieces.push(
            cuboid([side, 0.9, wide], [x, 0.45, z], Paint::Stone)
                .turned([yaw, 0., 0.])
                .wearing(Material::Blocks, 2.5),
        );
        pieces.push(
            cuboid([side - 0.05, 0.25, wide + 0.2], [x, 1.02, z], Paint::LightStone).turned([
                yaw + s.next(-1.5, 1.5),
                0.,
                0.,
            ]),
        );
        let [ix, iz] = round(apo - wide / 2. - 0.02, a);
        pieces.push(cuboid([side * 0.8, 0.3, 0.1], [ix, 0.7, iz], Paint::Teal).turned([yaw, 0., 0.]));
    }
    for i in 0..3 {
        let a = s.next(0., 360.) + i as f64 * 120.;
        let [x, z] = round(apo, a);
        let w = s.next(0.8, 1.6);
        pieces.push(sphere([w, 0.2, wide * 0.7], [x, 1.16, z], Paint::Moss).turned([-a, 0., 0.]));
    }
    pieces
}

/// How long each length of a water channel is.
const CHANNEL_FT: f64 = 8.;

/// A length of water running east in a stone channel: kerbs of dressed blocks each side with a
/// lighter coping, green stain along the waterline, the water running between them.
fn water_channel() -> Made {
    let mut pieces = vec![];
    for z in [-2.2, 2.2] {
        pieces.push(
            cuboid([CHANNEL_FT, 1.3, 1.4], [CHANNEL_FT / 2., 0.65, z], Paint::Stone)
                .wearing(Material::Blocks, 3.)
                .each(),
        );
        pieces.push(
            cuboid(
                [CHANNEL_FT - 0.1, 0.3, 1.6],
                [CHANNEL_FT / 2., 1.45, z],
                Paint::LightStone,
            )
            .each(),
        );
        let inner = z - z.signum() * 0.72;
        pieces.push(
            cuboid(
                [CHANNEL_FT, 0.35, 0.1],
                [CHANNEL_FT / 2., 0.85, inner],
                Paint::Teal,
            )
            .each(),
        );
    }
    pieces.push(cuboid([CHANNEL_FT, 0.3, 3.2], [CHANNEL_FT / 2., 0.15, 0.], DEEP).each());
    let half = CHANNEL_FT / 2.;
    pieces.push(
        water_run(
            [CHANNEL_FT, 0.2, 3.],
            [half, 0.7, 0.],
            vec![[-half, 0., 0., 3.], [0., 0., 0., 3.], [half, 0., 0., 3.]],
            3.,
            1.,
            0.12,
        )
        .each(),
    );
    made("water channel", pieces)
}

/// A drain in a wall: an arched opening in a stone surround with a dark iron grate, water pouring
/// out over its sill into a stone basin, a green stain under it and weed hanging off the arch. The
/// wall is at x = 0; it stands out along +x.
fn drain_outflow() -> Made {
    let sill = 1.9;
    let mut pieces = vec![
        cuboid([1.0, 7., 6.4], [0.5, 3.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([0.84, 1.8, 2.6], [0.6, sill + 0.9, 0.], DEEP).hole(),
        rod(2.6, 0.84, [0.6, sill + 1.8, 0.], DEEP, 0., 0.).hole(),
        cuboid([1.3, 0.4, 3.4], [0.65, sill - 0.2, 0.], Paint::LightStone),
    ];
    // The arch's voussoirs, round the opening's head.
    let arch: Vec<_> = vec![tube(
        (0..=10)
            .map(|i| {
                let a = i as f64 / 10. * std::f64::consts::PI;
                [1.08, sill + 1.8 + a.sin() * 1.55, a.cos() * 1.55, 0.3]
            })
            .collect(),
    )];
    pieces.push(tubes(&arch, Paint::LightStone, Section::plank(1.)));
    for z in [-1.55, 1.55] {
        pieces.push(cuboid([0.6, 1.8, 0.6], [1.08, sill + 0.9, z], Paint::LightStone));
    }
    // The grate: upright bars and a crossbar, standing just out from the face.
    let mut bars: Vec<_> = (0..5)
        .map(|i| {
            let z = -1.0 + i as f64 * 0.5;
            let head = sill + 1.8 + (1.3f64.powi(2) - z * z).max(0.).sqrt() - 0.05;
            tube(vec![[1.12, sill, z, 0.08], [1.12, head, z, 0.08]])
        })
        .collect();
    bars.push(tube(vec![
        [1.12, sill + 1.4, -1.25, 0.08],
        [1.12, sill + 1.4, 1.25, 0.08],
    ]));
    pieces.push(tubes(&bars, Paint::Iron, Section::POLE));
    // Out through the grate, over the sill and down into the basin.
    let points = vec![
        [-0.8, 0.5, 0., 1.6],
        [-0.2, 0.45, 0., 1.7],
        [0.3, 0.25, 0., 1.8],
        [0.55, -0.2, 0., 1.8],
        [0.75, -0.45, 0., 1.9],
    ];
    pieces.push(water_run(
        [2., 1.2, 2.2],
        [1.6, sill - 0.4, 0.],
        points,
        2.5,
        2.5,
        0.3,
    ));
    // The basin.
    pieces.push(cuboid([3.4, 0.3, 4.6], [2.9, 0.15, 0.], DEEP));
    for (size, at) in [
        ([0.7, 1.3, 5.4], [4.6, 0.65, 0.]),
        ([3.8, 1.3, 0.7], [2.95, 0.65, -2.35]),
        ([3.8, 1.3, 0.7], [2.95, 0.65, 2.35]),
    ] {
        pieces.push(cuboid(size, at, Paint::Stone).wearing(Material::Blocks, 2.));
        let cap = [size[0] + 0.15, 0.25, size[2] + 0.15];
        pieces.push(cuboid(cap, [at[0], 1.42, at[2]], Paint::LightStone));
    }
    pieces.push(
        Piece::new("flowingSurface", [3., 0.1, 3.], [2.75, 1.0, 0.], Paint::Water)
            .with("surface", json!("water"))
            .with("patch", json!({"radius": 1.5, "out": 0.6, "swirl": 0.2}))
            .with(
                "over",
                json!({"surface": "foam", "color": FOAM_AT, "start": 0.7, "edges": 0.3, "sharp": 0.4}),
            ),
    );
    pieces.push(
        Piece::new("cloud", [2., 1.2, 2.4], [2.4, 1.5, 0.], FOAM)
            .with("puff", json!("soft"))
            .with("count", json!(8))
            .with("cycle", json!(2.))
            .with("motion", json!("spread"))
            .with("sizes", json!([0.6, 1.6]))
            .with("opacity", json!(0.3)),
    );
    // Stain down the face where the water has run for years, and weed off the arch.
    pieces.push(cuboid([0.1, 3.2, 0.8], [1.03, 3.6 + 0.9, -2.3], Paint::Teal));
    pieces.push(cuboid([0.1, 2.6, 1.2], [1.03, 4.9, 2.4], Paint::Moss));
    let mut s = Steady::named("sunken/drain outflow");
    let weed: Vec<_> = (0..5)
        .map(|i| {
            let z = -1.4 + i as f64 * 0.7 + s.next(-0.15, 0.15);
            let top = sill + 1.8 + (1.6f64.powi(2) - z * z).max(0.).sqrt();
            let long = s.next(0.8, 1.8);
            tube(vec![
                [1.3, top, z, 0.1],
                [1.35, top - long * 0.5, z + s.next(-0.1, 0.1), 0.08],
                [1.3, top - long, z, 0.05],
            ])
        })
        .collect();
    pieces.push(tubes(&weed, Paint::Moss, Section::plank(3.)));
    made("drain outflow", pieces).first(&[Paint::Stone, Paint::Teal])
}

/// Bubbles rising out of a crack in the floor: a dark split between lips of the floor lifted
/// along it, their outer edges sunk, a few loose chips, a moss stain, a slow stream of bubbles.
fn bubble_vent() -> Made {
    let mut s = Steady::named("sunken/bubble vent");
    let long = 6.;
    let n = 5;
    let mut pieces = vec![];
    let mut last = [-long / 2., 0.];
    for i in 1..=n {
        let x = -long / 2. + long * i as f64 / n as f64;
        let z = if i == n { 0. } else { s.next(-0.7, 0.7) };
        let (dx, dz) = (x - last[0], z - last[1]);
        let len = (dx * dx + dz * dz).sqrt();
        let yaw = along(dx, dz);
        let mid = [(x + last[0]) / 2., (z + last[1]) / 2.];
        pieces.push(cuboid([len + 0.2, 0.12, 0.5], [mid[0], 0.06, mid[1]], DEEP).turned([yaw, 0., 0.]));
        for side in [-1., 1.] {
            let [ox, oz] = round(0.55, -yaw + 90. * side);
            pieces.push(
                cuboid(
                    [len + 0.1, 0.3, 0.7],
                    [mid[0] + ox, 0.02, mid[1] + oz],
                    Paint::Rock,
                )
                .turned([yaw, 0., side * -20.])
                .ground(),
            );
        }
        last = [x, z];
    }
    for _ in 0..4 {
        let [x, z] = [
            s.next(-long / 2., long / 2.),
            s.next(1.0, 1.8) * if s.next(0., 1.) > 0.5 { 1. } else { -1. },
        ];
        let w = s.next(0.4, 0.8);
        pieces.push(
            dodecahedron([w, w * 0.6, w], [x, w * 0.2, z], Paint::Rock).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    pieces.push(sphere([1.6, 0.1, 1.1], [0.6, 0., 0.4], Paint::Moss).mark());
    for (x, count) in [(-1.2, 10), (1.3, 14)] {
        pieces.push(
            Piece::new("cloud", [1.6, 9., 1.6], [x, 4.6, 0.], BUBBLE)
                .with("puff", json!("bubble"))
                .with("count", json!(count))
                .with("cycle", json!(3.5))
                .with("motion", json!("rise"))
                .with("sizes", json!([0.2, 0.45]))
                .with("opacity", json!(0.8)),
        );
    }
    made("bubble vent", pieces).first(&[Paint::Rock, BUBBLE])
}

/// A robed statue toppled on its side and half sunk in sand, its plinth still on its feet, weed
/// draped over it and barnacles crusting its folds.
fn sunken_statue() -> Made {
    let mut s = Steady::named("sunken/sunken statue");
    // Lying along x, head to the west, its front facing +z, its side on the ground.
    let y = 1.25;
    let mut pieces = vec![
        sphere([9., 0.9, 4.], [0., 0.1, 0.4], SAND),
        rod(2.5, 5.8, [0.9, y, 0.], Paint::Marble, 0., 0.).tapered(0.72),
        sphere([2.0, 2.5, 2.6], [-2.2, y, 0.], Paint::Marble),
        sphere([1.5, 1.6, 1.6], [-3.5, y, 0.1], Paint::Marble),
        sphere([1.75, 1.7, 1.75], [-3.65, y + 0.05, -0.15], Paint::Marble),
        cuboid([1.2, 2.9, 2.9], [4.4, 1.45, 0.], Paint::Marble).turned([0., 0., 4.]),
        cuboid([0.5, 3.3, 3.3], [5.1, 1.6, 0.], Paint::LightStone).turned([0., 0., 4.]),
        // Arms folded across the chest.
        rod(0.7, 2.2, [-1.4, y + 0.3, 1.05], Paint::Marble, 10., -15.),
        rod(0.7, 2.2, [-1.2, y - 0.45, 1.05], Paint::Marble, -8., 15.),
    ];
    // Folds of the robe.
    for i in 0..3 {
        let z = -0.6 + i as f64 * 0.6;
        pieces.push(
            cuboid(
                [4.2, 0.2, 0.2],
                [1.6, y + (1.1f64 * 1.1 - z * z).sqrt(), z],
                Paint::Marble,
            )
            .turned([0., 0., -2.]),
        );
    }
    // Green stain round the plinth's foot.
    pieces.push(cuboid([1.25, 0.8, 2.95], [4.4, 0.4, 0.], Paint::Teal).turned([0., 0., 4.]));
    pieces.extend(barnacles(&mut s, 9, [5., 0.6, 2.], [0.8, y + 0.95, 0.2]));
    pieces.extend(barnacles(&mut s, 3, [0.2, 2.2, 2.6], [5.4, 1.6, 0.]));
    let weed: Vec<_> = (0..5)
        .map(|i| {
            let x = -2.8 + i as f64 * 1.3 + s.next(-0.3, 0.3);
            let back = s.next(0.5, 1.4);
            tube(vec![
                [x, 0.2, -1.4, 0.12],
                [x + 0.1, y + 0.7, -1.0, 0.12],
                [x - 0.1, y + 1.3, 0., 0.11],
                [x, y + 0.8, 1.25, 0.09],
                [x + 0.1, y + 0.8 - back, 1.45, 0.06],
            ])
        })
        .collect();
    pieces.push(tubes(&weed, Paint::Moss, Section::plank(3.)));
    made("sunken statue", pieces).first(&[Paint::Marble, Paint::Moss, Paint::Shell])
}

/// A big amphora crusted with shells, weed on its neck: standing upright, or fallen on its side
/// with sand spilling out of its mouth.
fn crusted_urn(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![
        post(1.0, 0.6, [0., 0.3, 0.], Paint::Clay).tapered(1.3),
        sphere([2.5, 3.3, 2.5], [0., 2.1, 0.], Paint::Clay),
        post(0.9, 1.2, [0., 4.1, 0.], Paint::Clay).tapered(0.85),
        post(1.25, 0.3, [0., 4.75, 0.], Paint::Clay),
        post(2.3, 0.3, [0., 3.1, 0.], Paint::Brick).tapered(0.75),
    ];
    let handles: Vec<_> = [-1., 1.]
        .into_iter()
        .map(|side| {
            tube(vec![
                [side * 0.4, 4.4, 0., 0.14],
                [side * 1.0, 4.4, 0., 0.14],
                [side * 1.1, 3.8, 0., 0.14],
                [side * 0.95, 3.2, 0., 0.14],
            ])
        })
        .collect();
    pieces.push(tubes(&handles, Paint::Clay, Section::POLE));
    pieces.extend(crusted(s, 13, [0., 2.1, 0.], [1.2, 1.6, 1.2], [-0.7, 0.6], true));
    pieces.push(streamers(
        s,
        3,
        [0., 0.],
        0.45,
        [4.6, 3.2],
        [20., 200.],
        Paint::Moss,
    ));
    if k == 1 {
        return pieces;
    }
    // Fallen: swung over onto its side, its mouth dipping to the sand.
    let mut pieces: Vec<Piece> = pieces.into_iter().map(|p| p.tipped(100., [0., 1.25])).collect();
    pieces.push(sphere([3.6, 0.7, 2.8], [-5.0, 0.1, 0.2], SAND));
    pieces.push(
        Piece::new("flowingSurface", [3.6, 0.1, 3.6], [-5.6, 0.12, 0.4], SAND)
            .with("surface", json!("sand"))
            .with("patch", json!({"radius": 1.8, "out": 0.05}))
            .with("dissolve", json!({"end": 0.4})),
    );
    pieces.push(sphere([1.8, 0.4, 1.6], [-0.6, 0.05, 0.], SAND));
    pieces
}

/// A tide pool: a basin of wet rock round still water lying low on a dark wet stain, starfish on
/// its stones and in the water, a few shells about it.
fn tide_pool() -> Made {
    let mut s = Steady::named("sunken/tide pool");
    let r = 2.4;
    let mut pieces = vec![
        post(r * 2. + 1.4, 0.1, [0., 0., 0.], DEEP).mark(),
        still_water(r + 0.1, [0., 0.06, 0.]),
    ];
    let n = 11;
    let mut rocks = vec![];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-10., 10.);
        let [x, z] = round(r + 0.6 + s.next(-0.2, 0.4), a);
        let w = s.next(1.4, 2.4);
        let h = s.next(0.8, 1.6);
        rocks.push([x, h * 0.85, z]);
        pieces.push(
            dodecahedron([w, h, w * 0.85], [x, h * 0.35, z], Paint::Rock)
                .turned([s.next(0., 360.), s.next(-10., 10.), s.next(-10., 10.)])
                .wearing(Material::Rock, 2.),
        );
    }
    for (i, (at, paint)) in [
        (rocks[1], Paint::Coral),
        (rocks[6], Paint::Gold),
        ([0.6, 0.14, -0.4], Paint::Plum),
    ]
    .into_iter()
    .enumerate()
    {
        let spin = s.next(0., 72.);
        let arms: Vec<_> = (0..5)
            .map(|j| {
                let [dx, dz] = round(0.55, spin + j as f64 * 72. + wob(i as f64 * 5. + j as f64) * 8.);
                tube(vec![
                    [at[0], at[1], at[2], 0.13],
                    [at[0] + dx, at[1] - 0.04, at[2] + dz, 0.05],
                ])
            })
            .collect();
        pieces.push(tubes(&arms, paint, Section::plank(2.)));
    }
    for i in 0..4 {
        let [x, z] = round(r + s.next(1.4, 2.2), i as f64 * 90. + s.next(0., 60.));
        let w = s.next(0.3, 0.5);
        pieces.push(if i % 2 == 0 {
            cone([w, w * 0.9, w], [x, w * 0.35, z], Paint::Shell).turned([0., 0., 70.])
        } else {
            sphere([w, w * 0.5, w * 0.8], [x, w * 0.2, z], Paint::Shell)
        });
    }
    pieces.push(sphere(
        [1.6, 0.25, 1.0],
        [rocks[3][0], rocks[3][1], rocks[3][2]],
        Paint::Moss,
    ));
    made("tide pool", pieces).first(&[Paint::Rock, Paint::Shell])
}

/// A boulder hung with streamers of weed: a rounded rock with a smaller one leaning on it, weed
/// over its top and down its sides in two greens.
fn weed_rock(s: &mut Steady, k: usize) -> Vec<Piece> {
    let big = [4., 7.][k - 1];
    let mut pieces = vec![
        dodecahedron([big * 1.25, big, big * 1.1], [0., big * 0.42, 0.], Paint::Rock)
            .turned([s.next(0., 360.), s.next(-8., 8.), 0.])
            .wearing(Material::Rock, 2.5),
        dodecahedron(
            [big * 0.6, big * 0.5, big * 0.55],
            [big * 0.62, big * 0.2, big * 0.3],
            Paint::Rock,
        )
        .turned([s.next(0., 360.), 0., 10.])
        .wearing(Material::Rock, 2.),
        sphere(
            [big * 0.8, big * 0.16, big * 0.7],
            [0., big * 0.9, 0.],
            Paint::Moss,
        ),
    ];
    let r = big * 0.55;
    pieces.push(streamers(
        s,
        5 + k * 2,
        [0., 0.],
        r,
        [big * 0.92, 0.],
        [0., 360.],
        Paint::Moss,
    ));
    pieces.push(streamers(
        s,
        3 + k,
        [0., 0.],
        r * 0.98,
        [big * 0.85, big * 0.1],
        [30., 330.],
        Paint::Teal,
    ));
    pieces.extend(barnacles(
        s,
        3 + k * 2,
        [big * 1.1, big * 0.35, big * 1.0],
        [0., big * 0.25, 0.],
    ));
    pieces
}

/// A sluice gate: a timber gate banded in iron between two stone piers, a lintel over them with a
/// spoked iron wheel on its stand to wind the gate up, water seeping out under it.
fn sluice_gate() -> Made {
    let mut pieces = vec![
        cuboid([8.4, 0.3, 3.4], [0., 0.15, 0.], Paint::Stone).wearing(Material::Blocks, 3.),
        cuboid([4.8, 0.3, 3.2], [0., 0.17, 0.], DEEP),
    ];
    for x in [-3.3, 3.3] {
        pieces.push(cuboid([1.8, 8., 2.2], [x, 4., 0.], Paint::Stone).wearing(Material::Blocks, 2.5));
        pieces.push(cuboid(
            [0.3, 7.6, 0.8],
            [x - x.signum() * 1.0, 3.9, 0.],
            Paint::Worn,
        ));
        pieces.push(cuboid([1.8, 2.4, 0.1], [x, 1.2, 1.12], Paint::Teal));
    }
    pieces.push(cuboid([8.6, 1.2, 2.6], [0., 8.6, 0.], Paint::LightStone).wearing(Material::Blocks, 2.5));
    // The gate, raised a hand off the sill.
    pieces.push(cuboid([4.7, 5.2, 0.5], [0., 3.2, 0.], Paint::Weathered).wearing(Material::Boards, 2.));
    for y in [1.4, 4.9] {
        pieces.push(cuboid([4.8, 0.7, 0.6], [0., y, 0.], Paint::Worn));
    }
    pieces.push(cuboid([4.7, 0.6, 0.56], [0., 0.95, 0.], Paint::Teal));
    for x in [-1.2, 1.2] {
        pieces.push(post(0.3, 2.6, [x, 7.0, 0.], Paint::Worn));
    }
    // The wheel on its stand atop the lintel.
    for x in [-0.6, 0.6] {
        pieces.push(cuboid([0.4, 1.6, 0.8], [x, 10., 0.], Paint::Iron));
    }
    pieces.push(rod(0.3, 1.8, [0., 10.6, 0.], Paint::Worn, 0., 0.));
    let r = 1.5;
    let mut wheel: Vec<_> = vec![tube(
        (0..=16)
            .map(|i| {
                let a = i as f64 / 16. * TAU;
                [1.0, 10.6 + a.sin() * r, a.cos() * r, 0.13]
            })
            .collect(),
    )];
    for i in 0..4 {
        let a = i as f64 / 8. * TAU;
        let (sn, c) = a.sin_cos();
        wheel.push(tube(vec![
            [1.0, 10.6 - sn * r, -c * r, 0.09],
            [1.0, 10.6 + sn * r, c * r, 0.09],
        ]));
    }
    pieces.push(tubes(&wheel, Paint::Iron, Section::POLE));
    pieces.push(post(0.5, 0.3, [1.0, 10.6, 0.], Paint::Worn).turned([0., 0., 90.]));
    // Water seeping out under the gate.
    pieces.push(water_run(
        [4.6, 0.3, 4.],
        [0., 0.4, 2.2],
        vec![[0., 0., -2., 4.4], [0., -0.05, 0.5, 4.4], [0., -0.35, 2., 4.6]],
        2.,
        1.3,
        0.2,
    ));
    made("sluice gate", pieces).first(&[Paint::Stone, Paint::Weathered, Paint::Worn])
}

/// Sand blown thin and pale round a drift.
const DRY_SAND: Paint = Paint::Fixed("#e4d6b0");
/// Sand gone dark with wet, along a drift's toe.
const WET_SAND: Paint = Paint::Fixed("#b0995e");
/// A shell bleached and broken, older than the rest.
const OLD_SHELL: Paint = Paint::Fixed("#bfb393");
/// A shell's pink inside.
const BLUSH: Paint = Paint::Fixed("#d8a898");
/// Stone or floor darkened by standing water.
const WET_FLOOR: Paint = Paint::Fixed("#3e4a4a");
/// The silt a puddle leaves round its rim.
const SILT: Paint = Paint::Fixed("#6a6850");
/// Wood that has lain in water for years.
const SODDEN: Paint = Paint::Fixed("#7a6a4e");
/// Fresh rust, bleeding orange.
const RUST: Paint = Paint::Fixed("#9a5a30");
/// Bone stained by years in water.
const OLD_BONE: Paint = Paint::Fixed("#c8c2a2");
/// Rope sodden and dark.
const WET_ROPE: Paint = Paint::Fixed("#9a8a5a");
/// Gold coins gone dull.
const TARNISH: Paint = Paint::Fixed("#a88a3a");
/// Copper coins gone green.
const VERDIGRIS: Paint = Paint::Fixed("#6a9a80");
/// Sea glass, frosted by the tide: green, blue, pale and brown.
const SEA_GLASS: [Paint; 4] = [
    Paint::Fixed("#8cc8a8"),
    Paint::Fixed("#9cc4d4"),
    Paint::Fixed("#d4e0d0"),
    Paint::Fixed("#a87a48"),
];
/// A live urchin's dark spines and body.
const URCHIN: Paint = Paint::Fixed("#3a2838");
/// An urchin's empty shell, bleached pink-white.
const BLEACHED: Paint = Paint::Fixed("#d8bcb4");
/// A starfish dried out on the floor.
const DRIED: Paint = Paint::Fixed("#c8a878");
/// A drowned lantern's murky glass.
const MURKY: Paint = Paint::Fixed("#7e9a94");
/// A ceiling's stone dark round a drip.
const WET_CEILING: Paint = Paint::Fixed("#56626a");
/// A trickle of water down a wall.
const TRICKLE: Paint = Paint::Fixed("#8aa8a0");

/// A spot in a clump `[w, d]` across: thick in its middle and thinning out, or thick at its -x
/// end and thinning out toward +x when `one_side`.
fn spot(s: &mut Steady, [w, d]: [f64; 2], one_side: bool) -> [f64; 2] {
    if one_side {
        let u = s.next(0., 1.).powf(1.8);
        [-w / 2. + w * u, s.next(-0.5, 0.5) * d * (1. - 0.5 * u)]
    } else {
        let r = s.next(0., 1.).powf(1.5);
        let a = s.next(0., TAU);
        [w / 2. * r * a.cos(), d / 2. * r * a.sin()]
    }
}

/// Where a thing `long` long, middle at `[x, z]` and turned `yaw` degrees, is `f` of the way
/// along it from its middle (-0.5 to 0.5).
fn along_yaw([x, z]: [f64; 2], long: f64, yaw: f64, f: f64) -> [f64; 2] {
    let a = yaw.to_radians();
    [x + a.cos() * long * f, z - a.sin() * long * f]
}

/// A small shell `w` across at `at`, sunk a little: a winkle, a clam, or a broken bit.
fn shell(s: &mut Steady, i: usize, w: f64, at: [f64; 3]) -> Piece {
    let yaw = s.next(0., 360.);
    match i % 3 {
        0 => sphere([w * 1.2, (w * 0.5).max(0.1), w * 0.7], at, Paint::Shell).turned([yaw, 0., 0.]),
        1 => sphere(
            [w, (w * 0.4).max(0.1), w * 0.85],
            at,
            if i.is_multiple_of(2) { Paint::Shell } else { BLUSH },
        )
        .turned([yaw, 0., s.next(-15., 15.)]),
        _ => pyramid([w * 0.8, w * 0.35, w * 0.6].map(|v| v.max(0.1)), at, OLD_SHELL).turned([yaw, 0., 0.]),
    }
}

/// How long each drift of sand runs along its wall, in feet.
const DRIFTS: [f64; 3] = [3., 5., 8.];

/// Sand drifted against the foot of a wall: mounds banked highest at the wall and spreading low
/// in front, their feet fading into paler sand blown thin round them, a darker wet line staining
/// the floor along their toe, winkles and clams half sunk in it, thickest by the
/// wall, and a strand of dried weed left at the tide line. Its back is on the wall at x = 0; it
/// reaches out along +x and runs along z, 3, 5 or 8 ft.
fn sand_drift(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = DRIFTS[k - 1];
    let n = 1 + k;
    let reach = 1.2 + 0.3 * k as f64;
    let mut pieces = vec![
        cuboid(
            [reach + 0.6, 0.1, long + 0.3],
            [(reach + 0.6) / 2., 0., 0.],
            DRY_SAND,
        )
        .mark(),
    ];
    for i in 0..n {
        let jog = if i == 0 || i == n - 1 {
            0.
        } else {
            s.next(-0.2, 0.2)
        };
        let z = -long / 2. + long * (i as f64 + 0.5) / n as f64 + jog;
        let seg = long / n as f64 * s.next(1.1, 1.25);
        let high = s.next(0.26, 0.36);
        pieces.push(sphere([1.0, high * 2., seg], [0.5, 0., z], SAND).blend(0.2));
        let front = reach * s.next(0.85, 1.05);
        pieces.push(
            sphere(
                [front - 0.2, high * 1.1, seg],
                [(front + 0.2) / 2., 0., z + jog],
                SAND,
            )
            .blend(0.12),
        );
    }
    pieces.push(sphere([0.8, 0.1, long * 0.95], [reach * 0.95, 0., 0.], WET_SAND).mark());
    for i in 0..(4 + 3 * k) {
        let x = 0.25 + (reach - 0.3) * s.next(0., 1.).powf(1.4);
        let z = s.next(-0.46, 0.46) * long;
        // About where the sand's face is at x, the shell sunk a little in it.
        let y = 0.3 * (1. - x / reach).max(0.) + 0.04;
        let w = s.next(0.2, 0.34);
        pieces.push(shell(s, i, w, [x, y, z]));
    }
    let weed: Vec<_> = (0..=6)
        .map(|j| {
            let f = j as f64 / 6.;
            let x = reach * 0.85 + 0.12 * (f * 7. + k as f64).sin();
            [x, 0.06, long * (f * 0.55 - 0.3), 0.05]
        })
        .collect();
    pieces.push(tubes(&[tube(weed)], Paint::Moss, Section::POLE));
    pieces
}

/// One puddle `r` across its water at `[x, z]`: a dark wet patch and a ring of silt staining the
/// floor, the water lying on them.
fn puddle(s: &mut Steady, [x, z]: [f64; 2], r: f64) -> Vec<Piece> {
    let stretch = s.next(0.9, 1.25);
    vec![
        Piece::new(
            "cylinder",
            [r * 2. * stretch + 1.4, 0.1, r * 2. + 1.2],
            [x, 0., z],
            WET_FLOOR,
        )
        .turned([s.next(0., 360.), 0., 0.])
        .mark(),
        post(r * 2. + 0.6, 0.1, [x, 0., z], SILT).mark(),
        still_water(r, [x, 0.04, z]),
    ]
}

/// Puddles on the floor, each still water on a darker wet patch with silt round its rim. The
/// first is one small round puddle with a shell at its edge; the second runs off in three, small
/// to large toward a low spot, weed scum at its end; the third is five small ones close together
/// at one side and thinning out.
fn puddles(s: &mut Steady, k: usize) -> Vec<Piece> {
    let pools: Vec<([f64; 2], f64)> = match k {
        1 => vec![([0., 0.], 0.9)],
        2 => {
            let mut x = -1.8;
            (0..3)
                .map(|i| {
                    let r = [0.55, 0.8, 1.2][i];
                    let p = ([x + r, s.next(-0.25, 0.25)], r);
                    x += r * 1.75;
                    p
                })
                .collect()
        }
        _ => (0..5)
            .map(|i| {
                (
                    spot(s, [3.2, 2.], true),
                    s.next(0.3, 0.65) * if i == 0 { 1.2 } else { 1. },
                )
            })
            .collect(),
    };
    let mut pieces: Vec<Piece> = pools.iter().flat_map(|&(at, r)| puddle(s, at, r)).collect();
    match k {
        1 => pieces.push(shell(s, 1, 0.3, [0.95, 0.06, 0.2])),
        2 => {
            let ([x, z], r) = pools[2];
            pieces.push(
                sphere([1.0, 0.1, 0.6], [x + r * 0.7, 0.07, z + 0.3], Paint::Moss).turned([30., 0., 0.]),
            );
            pieces.push(sphere(
                [0.5, 0.1, 0.4],
                [x + r * 0.3, 0.07, z - r * 0.8],
                Paint::Moss,
            ));
        }
        _ => {
            for _ in 0..3 {
                let [x, z] = spot(s, [3.4, 2.2], true);
                let w = s.next(0.18, 0.3);
                pieces.push(dodecahedron(
                    [w, (w * 0.6).max(0.1), w],
                    [x, w * 0.2, z],
                    Paint::Rock,
                ));
            }
        }
    }
    pieces
}

/// A loose clump of fist-sized stones, the biggest crusted with barnacles and stained green on
/// the side that lay in water. The first is six in a round clump; the second ten, thick at one
/// end and trailing off.
fn barnacled_stones(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 10][k - 1];
    let wide = [2.0, 3.4][k - 1];
    let mut pieces = vec![];
    let mut big = vec![];
    for i in 0..n {
        let [x, z] = spot(s, [wide, wide * 0.7], k == 2);
        let w = if i < 3 {
            s.next(0.55, 0.7)
        } else {
            s.next(0.22, 0.45)
        };
        let h = w * s.next(0.5, 0.65);
        let yaw = s.next(0., 360.);
        let paint = if i % 4 == 3 { Paint::Stone } else { Paint::Rock };
        pieces.push(dodecahedron([w, h, w * 0.85], [x, h * 0.3, z], paint).turned([
            yaw,
            s.next(-10., 10.),
            0.,
        ]));
        if i < 3 {
            big.push((x, z, w, h));
        }
    }
    for &(x, z, w, h) in &big {
        pieces.push(sphere(
            [w * 0.95, h * 0.45, w * 0.7],
            [x, h * 0.1, z + w * 0.12],
            Paint::Teal,
        ));
        for _ in 0..(1 + k) {
            let [dx, dz] = round(s.next(0., w * 0.3), s.next(0., 360.));
            let b = s.next(0.1, 0.14);
            pieces.push(
                cone(
                    [b, (b * 0.8).max(0.1), b],
                    [x + dx, h * 0.72, z + dz],
                    Paint::Shell,
                )
                .turned([0., s.next(-20., 20.), s.next(-20., 20.)]),
            );
        }
    }
    pieces
}

/// A starfish `reach` from its middle to its arms' tips at `at`, its arms curling up a little at
/// their tips; when `stub`, one arm is a short nub growing back.
fn starfish(s: &mut Steady, at: [f64; 3], reach: f64, stub: bool, paint: Paint) -> Piece {
    let spin = s.next(0., 72.);
    let arms: Vec<_> = (0..5)
        .map(|j| {
            let long = if stub && j == 0 {
                reach * 0.35
            } else {
                reach * s.next(0.85, 1.05)
            };
            let a = spin + j as f64 * 72. + s.next(-8., 8.);
            let [mx, mz] = round(long * 0.55, a + s.next(-6., 6.));
            let [tx, tz] = round(long, a);
            let r = reach * 0.13;
            tube(vec![
                [at[0], at[1], at[2], r],
                [at[0] + mx, at[1] - 0.01, at[2] + mz, r * 0.6],
                [at[0] + tx, at[1] + 0.03, at[2] + tz, r * 0.25],
            ])
        })
        .collect();
    tubes(&arms, paint, Section::POLE)
}

/// An urchin `r` round at `[x, z]`: a dark domed body bristling with spines.
fn urchin(s: &mut Steady, [x, z]: [f64; 2], r: f64) -> Vec<Piece> {
    let spines: Vec<_> = (0..12)
        .map(|i| {
            let a = i as f64 / 12. * 360. + s.next(-12., 12.);
            let up = s.next(10., 70.).to_radians();
            let [dx, dz] = round(up.cos(), a);
            let dir = [dx, up.sin(), dz];
            let out = |f: f64| {
                [
                    x + dir[0] * r * f,
                    r * 0.6 + dir[1] * r * f * 0.7,
                    z + dir[2] * r * f,
                ]
            };
            let [a0, a1, a2] = out(0.8);
            let [b0, b1, b2] = out(1.9);
            tube(vec![[a0, a1, a2, 0.03], [b0, b1, b2, 0.012]])
        })
        .collect();
    vec![
        sphere([r * 2., r * 1.4, r * 2.], [x, r * 0.6, z], URCHIN),
        tubes(&spines, URCHIN, Section::POLE),
    ]
}

/// Starfish and urchins washed up together: starfish in coral, gold and plum, urchins with their
/// spines, and the empty bleached shells of dead ones, one cracked into pieces. The second has
/// more, a starfish dried out and another growing back an arm.
fn starfish_and_urchins(s: &mut Steady, k: usize) -> Vec<Piece> {
    let wide = [2.2, 3.4][k - 1];
    let stars: &[Paint] = if k == 1 {
        &[Paint::Coral, Paint::Gold]
    } else {
        &[Paint::Plum, Paint::Coral, DRIED]
    };
    let mut pieces = vec![];
    for (i, &paint) in stars.iter().enumerate() {
        let [x, z] = spot(s, [wide, wide * 0.6], false);
        let reach = s.next(0.28, 0.42);
        pieces.push(starfish(s, [x, 0.05, z], reach, k == 2 && i == 1, paint));
    }
    for _ in 0..(1 + k) {
        let at = spot(s, [wide, wide * 0.6], false);
        let r = s.next(0.14, 0.2);
        pieces.extend(urchin(s, at, r));
    }
    for i in 0..k {
        let [x, z] = spot(s, [wide, wide * 0.6], false);
        let r = s.next(0.13, 0.18);
        pieces.push(sphere([r * 2., r * 1.2, r * 2.], [x, r * 0.4, z], BLEACHED));
        if i == 0 {
            for j in 0..2 {
                let [dx, dz] = round(r * 2.2, s.next(0., 360.) + j as f64 * 140.);
                pieces.push(
                    pyramid([0.16, 0.1, 0.12], [x + dx, 0.04, z + dz], BLEACHED).turned([
                        s.next(0., 360.),
                        0.,
                        0.,
                    ]),
                );
            }
        }
    }
    if k == 2 {
        for i in 0..3 {
            let [x, z] = spot(s, [wide, wide * 0.6], false);
            let w = s.next(0.15, 0.25);
            pieces.push(shell(s, i, w, [x, 0.05, z]));
        }
    }
    pieces
}

/// Broken planks that lay a long time in water: dark sodden boards in a loose heap, one propped
/// across another, split at their ends, rusted nails standing out of them, weed draped over one
/// and barnacles on another. The first is three boards; the second five.
fn waterlogged_planks(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let mut pieces = vec![];
    let mut laid = vec![];
    for i in 0..n {
        let long = s.next(1.8, 3.6);
        let wide = s.next(0.4, 0.6);
        let yaw = s.next(0., 180.);
        let mid = spot(s, [2.6, 2.], false);
        let propped = i == n - 1;
        let (y, tilt) = if propped {
            (0.2, s.next(6., 9.))
        } else {
            (0.06, s.next(-1.5, 1.5))
        };
        let paint = if i % 2 == 0 { SODDEN } else { Paint::Weathered };
        pieces.push(cuboid([long, 0.12, wide], [mid[0], y, mid[1]], paint).turned([yaw, 0., tilt]));
        laid.push((mid, long, yaw, wide, y));
        if i % 2 == 0 {
            // A split end: a narrow tongue of the board going on past the break.
            let [ex, ez] = along_yaw(mid, long, yaw, 0.5);
            let off = round(wide * 0.2, -yaw + 90.);
            let [tx, tz] = along_yaw([ex + off[0], ez + off[1]], 0.5, yaw, 0.4);
            pieces.push(cuboid([0.5, 0.1, wide * 0.4], [tx, y, tz], paint).turned([
                yaw + s.next(-6., 6.),
                0.,
                tilt,
            ]));
        }
        if i < 3 {
            for f in [-0.35, 0.3] {
                let [nx, nz] = along_yaw(mid, long, yaw, f + s.next(-0.05, 0.05));
                pieces.push(post(0.1, 0.22, [nx, y + 0.12, nz], Paint::Rusty).turned([
                    0.,
                    s.next(-20., 20.),
                    s.next(-25., 25.),
                ]));
            }
        }
    }
    let (mid, long, yaw, wide, y) = laid[0];
    let side = round(wide * 0.7, -yaw + 90.);
    let at = along_yaw(mid, long, yaw, 0.1);
    let weed = vec![tube(vec![
        [at[0] + side[0], 0.05, at[1] + side[1], 0.05],
        [at[0] + side[0] * 0.5, y + 0.08, at[1] + side[1] * 0.5, 0.045],
        [at[0], y + 0.08, at[1], 0.045],
        [at[0] - side[0] * 0.6, y + 0.07, at[1] - side[1] * 0.6, 0.04],
        [at[0] - side[0] * 1.1, 0.05, at[1] - side[1] * 1.1, 0.05],
    ])];
    pieces.push(tubes(&weed, Paint::Moss, Section::POLE));
    let (mid, long, yaw, _, y) = laid[1];
    for _ in 0..3 {
        let [bx, bz] = along_yaw(mid, long, yaw, s.next(-0.4, 0.0));
        let b = s.next(0.1, 0.14);
        pieces.push(cone([b, (b * 0.8).max(0.1), b], [bx, y + 0.08, bz], Paint::Shell));
    }
    pieces
}

/// How far each ceiling drip falls to the floor, in feet.
const DRIP_FALLS: [f64; 2] = [8., 14.];

/// Water dripping from a ceiling: the stone dark and green round a few short mineral straws, a
/// drop hanging off each tip, drops falling one by one. It hangs down from its origin at the top:
/// the first's drops fall 8 ft, the second's, with more straws, 14 ft.
fn ceiling_drip(s: &mut Steady, k: usize) -> Vec<Piece> {
    let fall = DRIP_FALLS[k - 1];
    let mut pieces = vec![
        post(1.4 + 0.5 * k as f64, 0.1, [0., -0.05, 0.], WET_CEILING),
        Piece::new("cylinder", [0.9, 0.1, 0.6], [0.2, -0.07, 0.1], Paint::Teal).turned([
            s.next(0., 360.),
            0.,
            0.,
        ]),
    ];
    for _ in 0..(2 + k) {
        let [x, z] = spot(s, [1.0, 1.0], false);
        let long = s.next(0.25, 0.7);
        pieces.push(
            cone([0.14, long, 0.14], [x, -0.08 - long / 2., z], Paint::Limestone).turned([0., 180., 0.]),
        );
        pieces.push(sphere([0.1, 0.13, 0.1], [x, -0.1 - long - 0.03, z], BUBBLE));
    }
    pieces.push(
        Piece::new("cloud", [0.8, fall, 0.8], [0., -fall / 2. - 0.4, 0.], BUBBLE)
            .with("puff", json!("bubble"))
            .with("count", json!(2 + k))
            .with("cycle", json!(1.2 + 0.2 * k as f64))
            .with("motion", json!("fall"))
            .with("sizes", json!([0.12, 0.1]))
            .with("opacity", json!(0.8)),
    );
    pieces
}

/// How tall each algae streak runs down its wall, in feet.
const STREAKS: [f64; 2] = [4., 7.];

/// Algae streaked down a wall below a seep: a dark crack high up, green running down from it and
/// fanning wider toward the floor, a darker wet core with water trickling down it, slime spread
/// on the floor at its foot. The first is 4 ft tall; the second 7 ft, splitting in two. Its back
/// is on the wall at x = 0; it lies on the wall's face and reaches out along +x.
fn algae_streak(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = STREAKS[k - 1];
    let mut pieces = vec![cuboid([0.12, 0.6, 0.16], [0.05, tall - 0.3, 0.], DEEP).turned([0., 0., 0.])];
    let feet: &[f64] = if k == 1 { &[0.1] } else { &[-0.6, 0.7] };
    let steps = 5;
    let mut trickles = vec![];
    for (j, &zf) in feet.iter().enumerate() {
        let mut core = vec![];
        for i in (if j == 0 { 0 } else { 1 })..steps {
            let f = i as f64 / (steps - 1) as f64;
            let h = tall / steps as f64 * 1.6;
            let y = tall - h / 2. - 0.05 - (tall - h - 0.1) * f;
            let z = zf * f * f + wob(i as f64 + j as f64 * 9.) * 0.08;
            let w = 0.3 + 0.9 * f * f;
            pieces.push(sphere([0.1, h, w], [0.05, y, z], Paint::Moss));
            pieces.push(sphere(
                [0.1, h * 0.9, w * 0.45],
                [0.07, y, z + s.next(-0.05, 0.05)],
                Paint::Teal,
            ));
            core.push([0.13, y, z, 0.05]);
        }
        if j == 0 {
            core.insert(0, [0.13, tall - 0.3, 0., 0.05]);
        } else {
            core.insert(0, [0.13, tall - 0.5, 0., 0.05]);
        }
        core.push([0.13, 0.1, zf, 0.04]);
        trickles.push(tube(core));
        pieces.push(sphere([1.5, 0.1, 1.7], [0.75, 0., zf], Paint::Moss).mark());
    }
    let (packed, size, at) = wanderdelve_edit::tube_set(&trickles, None, None);
    pieces.push(
        Piece::new("flowingSurface", size, at, TRICKLE)
            .with("surface", json!("slime"))
            .with("speed", json!(0.8))
            .with("tubes", json!(packed)),
    );
    pieces
}

/// Sea anemones on a stone: squat columns opening into crowns of tentacles that sway in the
/// water, in coral and plum, one shut tight into a knob, the stone crusted with a few barnacles
/// and the floor round it stained green. The first is three on a stone; the second six on two.
fn anemones(s: &mut Steady, k: usize) -> Vec<Piece> {
    let rocks: &[([f64; 2], f64, usize)] = if k == 1 {
        &[([0., 0.], 1.4, 3)]
    } else {
        &[([-0.4, 0.], 1.5, 4), ([0.9, 0.5], 1.0, 2)]
    };
    let mut pieces = vec![];
    let mut crowns: [Vec<_>; 2] = [vec![], vec![]];
    let mut n = 0;
    for &([rx, rz], w, count) in rocks {
        pieces.push(
            dodecahedron([w, w * 0.42, w * 0.85], [rx, w * 0.14, rz], Paint::Rock).turned([
                s.next(0., 360.),
                0.,
                s.next(-6., 6.),
            ]),
        );
        pieces.push(sphere([w * 1.5, 0.1, w * 1.3], [rx, 0., rz], Paint::Teal).mark());
        let top = w * 0.31;
        for i in 0..count {
            let [dx, dz] = round(
                w * s.next(0.1, 0.3),
                i as f64 / count as f64 * 360. + s.next(-20., 20.),
            );
            let [x, z] = [rx + dx, rz + dz];
            let d = s.next(0.2, 0.32);
            let h = s.next(0.18, 0.32);
            let paint = if n % 2 == 0 { Paint::Coral } else { Paint::Plum };
            n += 1;
            if k == 2 && i == 3 {
                // Shut tight.
                pieces.push(sphere(
                    [d * 1.1, d * 0.8, d * 1.1],
                    [x, top + d * 0.3, z],
                    Paint::Plum,
                ));
                continue;
            }
            pieces.push(post(d, h, [x, top + h / 2., z], paint).tapered(1.2));
            let y = top + h;
            let spin = s.next(0., 40.);
            for t in 0..9 {
                let a = spin + t as f64 * 40.;
                let p = |out: f64, up: f64, r: f64| {
                    let [ox, oz] = round(out, a);
                    [x + ox, y + up, z + oz, r]
                };
                crowns[(n + 1) % 2].push(tube(vec![
                    p(d * 0.45, 0., 0.04),
                    p(d * 0.45 + 0.1, 0.12, 0.03),
                    p(d * 0.45 + 0.13, 0.22, 0.02),
                ]));
            }
        }
        for _ in 0..2 {
            let [dx, dz] = round(w * 0.42, s.next(0., 360.));
            pieces.push(cone(
                [0.12, 0.1, 0.12],
                [rx + dx, w * 0.2, rz + dz * 0.85],
                Paint::Shell,
            ));
        }
    }
    for (crown, paint) in crowns.iter().zip([Paint::Coral, Paint::Plum]) {
        let (packed, size, at) = wanderdelve_edit::tube_set(crown, None, None);
        pieces.push(
            Piece::new("flowingSurface", size, at, paint)
                .with("surface", json!("slime"))
                .with("speed", json!(0.2))
                .with("sway", json!({"reach": 0.06, "speed": 0.4}))
                .with("tubes", json!(packed)),
        );
    }
    pieces
}

/// A lantern lost in water and left on its side in a puddle: its frame rusted through, its
/// glass gone murky and one pane broken out in shards beside it, weed caught on its ring and
/// rust blooming orange on its cap and foot.
fn drowned_lantern() -> Made {
    let mut s = Steady::named("sunken/drowned lantern");
    // Built standing, its foot at the origin, then laid over on its side.
    let mut upright = vec![
        post(0.55, 0.12, [0., 0.06, 0.], Paint::Rusty),
        post(0.42, 0.62, [0., 0.43, 0.], MURKY),
        post(0.55, 0.1, [0., 0.79, 0.], Paint::Rusty),
        cone([0.5, 0.25, 0.5], [0., 0.96, 0.], Paint::Rusty),
        sphere([0.16, 0.12, 0.16], [0.12, 0.08, 0.2], RUST),
        sphere([0.2, 0.12, 0.16], [-0.1, 0.92, 0.12], RUST),
    ];
    for [x, z] in [[0.2, 0.2], [-0.2, 0.2], [-0.2, -0.2], [0.2, -0.2]] {
        upright.push(post(0.1, 0.62, [x, 0.43, z], Paint::Rusty));
    }
    let ring: Vec<_> = (0..=10)
        .map(|i| {
            let a = i as f64 / 10. * TAU;
            [a.sin() * 0.14, 1.22 + a.cos() * 0.14, 0., 0.05]
        })
        .collect();
    upright.push(tubes(&[tube(ring)], Paint::Rusty, Section::POLE));
    let mut pieces: Vec<Piece> = upright.into_iter().map(|p| p.tipped(90., [0., 0.2])).collect();
    // Its foot is at x = 0.2 now, its ring out at x = -1.0.
    let mut water = puddle(&mut s, [-0.35, 0.1], 1.1);
    pieces.append(&mut water);
    for i in 0..2 {
        pieces.push(
            pyramid(
                [0.22, 0.1, 0.16],
                [0.4 + i as f64 * 0.25, 0.04, 0.5 + i as f64 * 0.15],
                MURKY,
            )
            .turned([s.next(0., 360.), 0., 0.]),
        );
    }
    let weed = vec![tube(vec![
        [-1.0, 0.2, 0., 0.05],
        [-1.15, 0.1, 0.2, 0.05],
        [-1.3, 0.08, 0.55, 0.05],
        [-1.2, 0.08, 0.9, 0.05],
    ])];
    pieces.push(tubes(&weed, Paint::Moss, Section::POLE));
    made("drowned lantern", pieces).first(&[Paint::Rusty])
}

/// A length of chain rusted orange lying in a puddle: a dozen heavy links wandering across the
/// floor, flat and upright in turn, the last one rusted open, rust bled out in a stain where it
/// leaves the water and flakes of it about.
fn rusted_chain() -> Made {
    let mut s = Steady::named("sunken/rusted chain");
    let mut links = vec![];
    let mut at = [-2.0, -0.3];
    let mut heading: f64 = 15.;
    let n = 12;
    let mut middle = at;
    for i in 0..n {
        let h = heading.to_radians();
        let (dx, dz) = (h.cos(), h.sin());
        let (ax, az) = (-dz, dx);
        let last = i == n - 1;
        let points = (0..=if last { 7 } else { 10 })
            .map(|j| {
                let a = j as f64 / 10. * TAU;
                let (along, off) = (a.cos() * 0.2, a.sin() * 0.1);
                if i % 2 == 0 {
                    [
                        at[0] + dx * along + ax * off,
                        0.05,
                        at[1] + dz * along + az * off,
                        0.05,
                    ]
                } else {
                    [at[0] + dx * along, 0.13 + off, at[1] + dz * along, 0.05]
                }
            })
            .collect();
        links.push(tube(points));
        if i == n / 2 {
            middle = at;
        }
        at = [at[0] + dx * 0.32, at[1] + dz * 0.32];
        heading += s.next(-22., 18.);
    }
    let mut pieces = puddle(&mut s, middle, 1.3);
    pieces.push(tubes(&links, Paint::Rusty, Section::POLE));
    pieces.push(
        Piece::new("cylinder", [1.6, 0.1, 0.9], [at[0] - 0.2, 0., at[1] + 0.1], RUST)
            .turned([-heading, 0., 0.])
            .mark(),
    );
    for _ in 0..4 {
        let [x, z] = spot(&mut s, [1.2, 0.8], false);
        pieces.push(
            cuboid([0.12, 0.1, 0.1], [at[0] - 0.4 + x, 0.04, at[1] + z], RUST).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]),
        );
    }
    made("rusted chain in a puddle", pieces).first(&[Paint::Rusty])
}

/// Sea glass and old coins scattered from a rotted purse: the purse split and flattened, coins
/// gone dull gold or green spilling from its mouth, one up on its edge, and frosted pebbles of
/// green, blue, white and brown glass among them, thinning out away from it.
fn sea_glass_and_coins() -> Made {
    let mut s = Steady::named("sunken/sea glass and coins");
    let mut pieces = vec![
        sphere([0.55, 0.22, 0.45], [-1.0, 0.08, 0.], Paint::Leather).turned([20., 0., 0.]),
        sphere([0.3, 0.12, 0.34], [-0.74, 0.05, 0.08], Paint::Fixed("#5e4430")).turned([20., 0., 0.]),
    ];
    for i in 0..11 {
        let [x, z] = spot(&mut s, [2.2, 1.4], true);
        let paint = if i % 3 == 2 { VERDIGRIS } else { TARNISH };
        let coin = post(0.14, 0.1, [x + 0.4, 0.05, z], paint);
        pieces.push(if i == 4 {
            post(0.14, 0.1, [x + 0.4, 0.08, z], paint).turned([s.next(0., 360.), 0., 80.])
        } else {
            coin.turned([0., s.next(-10., 10.), s.next(-10., 10.)])
        });
    }
    for i in 0..8 {
        let [x, z] = spot(&mut s, [2.6, 1.6], true);
        let w = s.next(0.13, 0.22);
        pieces.push(
            dodecahedron([w, 0.1, (w * 0.8).max(0.1)], [x + 0.5, 0.04, z], SEA_GLASS[i % 4]).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]),
        );
    }
    made("sea glass and coins", pieces).first(&[Paint::Leather])
}

/// A crab `w` across facing +x at `at`: a shell, four legs a side bent down to the ground at
/// `ground`, two claws held up in front.
fn crab(at: [f64; 3], w: f64, ground: f64) -> Vec<Piece> {
    let [x, y, z] = at;
    let legs: Vec<_> = [-1., 1.]
        .into_iter()
        .flat_map(|side| {
            (0..4).map(move |i| {
                // Fanned out round the side, the front legs reaching forward.
                let a = (side * (90. - (1.3 - i as f64) * 32.)).to_radians();
                let at = |r: f64| [x + a.cos() * w * r * 0.8, z + a.sin() * w * r];
                let [x0, z0] = at(0.3);
                let [x1, z1] = at(0.6);
                let [x2, z2] = at(0.85);
                tube(vec![
                    [x0, y, z0, w * 0.06],
                    [x1, y + w * 0.15, z1, w * 0.05],
                    [x2, ground + w * 0.03, z2, w * 0.03],
                ])
            })
        })
        .collect();
    vec![
        sphere([w * 0.8, w * 0.35, w], at, Paint::Coral),
        tubes(&legs, Paint::Coral, Section::POLE),
        sphere(
            [w * 0.35, w * 0.2, w * 0.22].map(|v| v.max(0.1)),
            [x + w * 0.55, y + w * 0.05, z - w * 0.25],
            Paint::Coral,
        ),
        sphere(
            [w * 0.4, w * 0.22, w * 0.25].map(|v| v.max(0.1)),
            [x + w * 0.6, y + w * 0.08, z + w * 0.25],
            Paint::Coral,
        ),
    ]
}

/// Bones picked clean by crabs: a skull stained green below its waterline, weed hanging from an
/// eye and barnacles on its crown, a thigh bone, a shin, three ribs and knuckles of spine, a crab
/// on the skull and a bigger one picking at the ribs.
fn crab_bones() -> Made {
    let mut s = Steady::named("sunken/crab-picked bones");
    let mut pieces = vec![
        sphere([0.5, 0.45, 0.6], [0., 0.22, 0.], OLD_BONE),
        sphere([0.4, 0.3, 0.34], [0., 0.15, 0.25], OLD_BONE),
        sphere([0.13, 0.13, 0.13], [-0.1, 0.2, 0.4], DEEP).hole(),
        sphere([0.13, 0.13, 0.13], [0.1, 0.2, 0.4], DEEP).hole(),
        sphere([0.53, 0.18, 0.64], [0., 0.06, 0.04], Paint::Teal),
    ];
    for _ in 0..3 {
        let [dx, dz] = round(s.next(0.05, 0.15), s.next(0., 360.));
        pieces.push(cone([0.1, 0.1, 0.1], [dx, 0.44, dz - 0.05], Paint::Shell));
    }
    pieces.push(tubes(
        &[tube(vec![
            [-0.1, 0.2, 0.43, 0.05],
            [-0.12, 0.12, 0.5, 0.05],
            [-0.08, 0.05, 0.62, 0.05],
        ])],
        Paint::Moss,
        Section::POLE,
    ));
    // A thigh bone and a shin, a knob at each end.
    for (mid, long, yaw, d) in [([0.95, -0.35], 1.5, 25., 0.13), ([0.4, -0.95], 1.2, -60., 0.11)] {
        pieces.push(rod(d, long, [mid[0], d / 2., mid[1]], OLD_BONE, yaw, 0.));
        for f in [-0.5, 0.5] {
            let [x, z] = along_yaw(mid, long, yaw, f);
            pieces.push(sphere([d * 1.7, d * 1.3, d * 1.5], [x, d * 0.6, z], OLD_BONE));
        }
    }
    // Ribs lying arched, and a few knuckles of spine.
    let ribs: Vec<_> = (0..3)
        .map(|i| {
            let x = 1.2 + i as f64 * 0.22;
            tube(vec![
                [x, 0.04, 0.3, 0.04],
                [x + 0.05, 0.18, 0.55, 0.04],
                [x + 0.08, 0.2, 0.8, 0.035],
                [x + 0.1, 0.04, 1.05, 0.03],
            ])
        })
        .collect();
    pieces.push(tubes(&ribs, OLD_BONE, Section::POLE));
    for i in 0..3 {
        pieces.push(
            post(
                0.17,
                0.12,
                [1.05 + i as f64 * 0.22, 0.06, 0.1 - i as f64 * 0.04],
                OLD_BONE,
            )
            .turned([0., s.next(-15., 15.), 90. + s.next(-10., 10.)]),
        );
    }
    pieces.extend(crab([0.02, 0.48, -0.02], 0.3, 0.38));
    pieces.extend(crab([1.65, 0.1, 1.2], 0.5, 0.));
    made("crab-picked bones", pieces).first(&[Paint::Coral, Paint::Moss])
}

/// A torn scrap of fishing net lying sodden on the floor, draped over a stone, a hole torn through
/// it and its edges ragged, two corks and a cracked glass float still on its head rope, weed
/// caught in its mesh.
fn net_scraps() -> Made {
    let mut s = Steady::named("sunken/net scraps");
    let hump = |x: f64, z: f64| 0.05 + 0.28 * (-((x - 0.4).powi(2) + (z - 0.1).powi(2)) / 0.15).exp();
    let hole = |x: f64, z: f64| (x + 0.5).powi(2) / 0.25 + (z + 0.2).powi(2) / 0.12 < 1.;
    let mut cords = vec![];
    let mut run = |line: &dyn Fn(f64) -> [f64; 2], from: f64, to: f64, seed: f64| {
        let n = ((to - from) / 0.2).ceil() as usize;
        let mut part: Vec<[f64; 4]> = vec![];
        for i in 0..=n {
            let t = from + (to - from) * i as f64 / n as f64;
            let [x, z] = line(t);
            if hole(x, z) {
                if part.len() > 1 {
                    cords.push(tube(std::mem::take(&mut part)));
                }
                part.clear();
                continue;
            }
            part.push([x, hump(x, z) + wob(seed + i as f64) * 0.02, z, 0.03]);
        }
        if part.len() > 1 {
            cords.push(tube(part));
        }
    };
    for i in 0..8 {
        let z = -0.9 + i as f64 * 0.25;
        let reach = 1.5 * (1. - (z / 1.2).powi(2)).sqrt();
        let (a, b) = (-reach + s.next(0., 0.35), reach - s.next(0., 0.35));
        run(&move |t| [t, z + wob(t * 3. + z) * 0.03], a, b, i as f64 * 7.);
    }
    for i in 0..10 {
        let x = -1.35 + i as f64 * 0.3;
        let reach = 1.1 * (1. - (x / 1.6).powi(2)).sqrt();
        let (a, b) = (-reach + s.next(0., 0.3), reach - s.next(0., 0.3));
        run(
            &move |t| [x + wob(t * 3. + x) * 0.03, t],
            a,
            b,
            100. + i as f64 * 7.,
        );
    }
    let head: Vec<_> = (0..=8)
        .map(|i| {
            let x = -1.3 + i as f64 * 0.33;
            [x, 0.06, -1.02 + wob(i as f64 + 40.) * 0.04, 0.05]
        })
        .collect();
    let mut pieces = vec![
        dodecahedron([0.75, 0.38, 0.6], [0.4, 0.1, 0.1], Paint::Rock).turned([30., 0., 0.]),
        tubes(&cords, WET_ROPE, Section::POLE),
        tubes(&[tube(head)], WET_ROPE, Section::POLE),
        cuboid([0.28, 0.14, 0.16], [-0.8, 0.07, -1.02], Paint::Bark).turned([8., 0., 0.]),
        cuboid([0.28, 0.14, 0.16], [0.2, 0.07, -1.0], Paint::Bark).turned([-6., 0., 0.]),
        sphere([0.36, 0.34, 0.36], [1.05, 0.17, -1.0], Paint::Fixed("#7aa898")),
        cuboid([0.1, 0.3, 0.1], [1.05, 0.22, -0.83], DEEP).turned([0., 20., 15.]),
    ];
    let weed = vec![
        tube(wavering([-1.2, 0.07, 0.6], [-0.1, 0.12, -0.3], 4, 0.03, 0.05, 3.)),
        tube(wavering([0.9, 0.07, 0.8], [0.6, 0.2, 0.35], 3, 0.03, 0.05, 9.)),
    ];
    pieces.push(tubes(&weed, Paint::Moss, Section::POLE));
    made("net scraps", pieces).first(&[Paint::Moss])
}
