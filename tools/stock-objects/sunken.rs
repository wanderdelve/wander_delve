//! What dresses a flooded temple, a sea cave, a drowned crypt, a waterworks or a sewer: kelp and
//! coral, barnacled pillars, still pools in cut stone rims, a channel of running water, a drain
//! pouring out of a wall, bubbles rising from a crack, a toppled statue, shell-crusted urns, a
//! tide pool, weed-hung rocks and a sluice gate.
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
    all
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

/// A clump of kelp: tall blades waving from a holdfast on a stone, each swaying on its own.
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
        dodecahedron([w * 1.4, w * 0.6, w * 1.2], [0., w * 0.2, 0.], Paint::Rock)
            .turned([s.next(0., 360.), 0., 0.])
            .wearing(Material::Rock, 2.),
        Piece::new("flowingSurface", size, at, Paint::Moss)
            .with("surface", json!("slime"))
            .with("speed", json!(0.3))
            .with("sway", json!({"reach": 0.3 + tall * 0.06, "speed": 0.35}))
            .with("tubes", json!(packed)),
    ]
}

/// A coral head: a rounded brain coral ridged over its dome, plate coral in tiers beside it, a
/// few smaller knobs, all on a stone.
fn coral_head(s: &mut Steady, k: usize) -> Vec<Piece> {
    let big = [2., 3.5, 5.][k - 1];
    let r = big * 0.45;
    let mut pieces = vec![
        dodecahedron(
            [big * 1.3, big * 0.3, big * 1.1],
            [0., big * 0.08, 0.],
            Paint::Rock,
        )
        .wearing(Material::Rock, 2.),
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

/// A coral tree: a short trunk forking and forking again into knobbed tips, on a stone.
fn branching_coral(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = BRANCHING[k - 1];
    let mut all = vec![];
    let mut tips = vec![];
    fork(
        s,
        [0., 0.3, 0.],
        [0., 1., 0.],
        tall * 0.35,
        tall * 0.045,
        3,
        &mut all,
        &mut tips,
    );
    let paint = if k == 1 { Paint::Plum } else { Paint::Gold };
    let mut pieces = vec![
        dodecahedron(
            [tall * 0.4, tall * 0.12, tall * 0.35],
            [0., tall * 0.03, 0.],
            Paint::Rock,
        )
        .wearing(Material::Rock, 2.),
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

/// Bubbles rising out of a crack in the floor: a dark split between lifted lips of stone, a few
/// loose chips, a slow stream of bubbles.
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
                    [mid[0] + ox, 0.12, mid[1] + oz],
                    Paint::Rock,
                )
                .turned([yaw, 0., side * -6.]),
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
    pieces.push(sphere([1.2, 0.2, 0.8], [0.6, 0.12, 0.4], Paint::Moss));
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

/// A tide pool: a basin of wet rock round still water, starfish on its stones and in the water,
/// a few shells about it.
fn tide_pool() -> Made {
    let mut s = Steady::named("sunken/tide pool");
    let r = 2.4;
    let mut pieces = vec![
        post(r * 2. + 0.4, 0.2, [0., 0.1, 0.], DEEP),
        still_water(r + 0.1, [0., 0.5, 0.]),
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
        ([0.6, 0.62, -0.4], Paint::Plum),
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
