//! What dresses a lava cave, a fire-lit forge deep under a mountain, or a dragon's hot lair: lava
//! pools ringed with basalt, lava falling down a face, a channel of it running in a cut trough,
//! glowing cracks across a floor, a magma vent, basalt columns, obsidian spikes, boulders with
//! lava showing through their cracks, a sulphur vent, a fire jet and a heap of cinders.
//!
//! Every object with lava in it puts lava, crust and basalt first, in that order, so a placement
//! can turn the lava green or violet for a stranger fire, and its flowing surfaces name those
//! colours by their places.

use crate::kit::*;
use serde_json::{Value, json};
use std::f64::consts::TAU;

const NAME: &str = "volcanic";

/// Where crust sits in the palette of an object that puts lava, crust and basalt first.
const CRUST_AT: u32 = 1;

const EMBER: Paint = Paint::Fixed("#ffb040");
const SMOKE: Paint = Paint::Fixed("#77706a");
const STEAM: Paint = Paint::Fixed("#e6e2d8");
const FIRE: &str = "#ff8a2a";

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for (m, r) in set(NAME, "lava pool", 3, |s, k| lava_pool(s, POOLS[k - 1]))
        .into_iter()
        .zip(POOLS)
    {
        all.push(
            hot(m, r * 3. + 20., 1.2, [0., 1., 0.])
                .walk_through()
                .low_blocking()
                .tagged(&["lava", "volcanic", "cave", "light"]),
        );
    }
    for (m, h) in set(NAME, "lava fall", 2, |s, k| lava_fall(s, FALLS[k - 1]))
        .into_iter()
        .zip(FALLS)
    {
        all.push(
            hot(m, h + 25., 1.3, [0., h * 0.4, 2.])
                .see_through()
                .tagged(&["lava", "volcanic", "cave", "light"]),
        );
    }
    all.push(
        hot(lava_channel(), 22., 1., [4., 1., 0.])
            .repeating([CHANNEL_FT, 0., 0.])
            .low_blocking()
            .tagged(&["lava", "volcanic", "channel", "light"]),
    );
    for m in set(NAME, "lava crack", 3, lava_crack) {
        all.push(
            hot(m, 14., 0.8, [0., 0.5, 0.])
                .walk_through()
                .see_through()
                .tagged(&["lava", "volcanic", "floor", "light"]),
        );
    }
    all.push(hot(magma_vent(), 30., 1.3, [0., 5., 0.]).tagged(&["lava", "volcanic", "vent", "light"]));
    for m in set(NAME, "basalt columns", 3, basalt_columns) {
        all.push(
            m.first(&[Paint::Basalt, Paint::LightStone])
                .tagged(&["rock", "volcanic", "cave"]),
        );
    }
    for m in set(NAME, "obsidian spikes", 2, obsidian_spikes) {
        all.push(
            m.first(&[Paint::Obsidian, Paint::Basalt])
                .tagged(&["rock", "volcanic", "crystal"]),
        );
    }
    for m in set(NAME, "lava-veined boulder", 3, veined_boulder) {
        all.push(hot(m, 12., 0.7, [0., 1.5, 0.]).tagged(&["rock", "volcanic", "lava", "light"]));
    }
    all.push(
        sulfur_vent()
            .walk_through()
            .see_through()
            .tagged(&["volcanic", "vent", "steam"]),
    );
    all.push(
        fire_jet()
            .see_through()
            .tagged(&["volcanic", "fire", "trap", "light"]),
    );
    for m in set(NAME, "cinder heap", 2, cinder_heap) {
        all.push(
            m.first(&[Paint::Ash, Paint::Crust, Paint::Coals])
                .with("light", light(10., 0.6, [0., 0.8, 0.]))
                .walk_through()
                .see_through()
                .tagged(&["volcanic", "ash", "light"]),
        );
    }
    all.extend(small());
    all
}

/// An object with lava in it: lava, crust and basalt first, and a flickering lava light.
fn hot(m: Made, radius: f64, strength: f64, at: [f64; 3]) -> Made {
    m.first(&[Paint::Lava, Paint::Crust, Paint::Basalt])
        .with("light", light(radius, strength, at))
}

fn light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ff7a30", "motion": "flicker", "radius": radius.min(150.), "strength": strength, "at": at})
}

/// A still patch of lava `radius` across, turning slowly under its crust, at `at`.
pub fn lava_patch(radius: f64, at: [f64; 3]) -> Piece {
    Piece::new("flowingSurface", [radius * 2., 0.1, radius * 2.], at, Paint::Lava)
        .with("surface", json!("lava"))
        .with("patch", json!({"radius": radius, "out": 0.12, "swirl": 0.08}))
        .with(
            "over",
            json!({"surface": "crust", "color": CRUST_AT, "cover": 0.18, "edges": 0.8, "slow": 0.3, "sharp": 0.65}),
        )
}

/// Lava running along `points` ([x, y, z, width], from the piece's middle `at`), `speed` feet a
/// second, quickening `quicken` times by its end; `size` its box.
fn lava_run(size: [f64; 3], at: [f64; 3], points: Vec<[f64; 4]>, speed: f64, quicken: f64) -> Piece {
    // A narrow run is all edge, so its crust stays light or it hides the lava.
    let widest = points.iter().map(|p| p[3]).fold(0., f64::max);
    let edges = (widest / 10.).clamp(0.1, 0.7);
    Piece::new("flowingSurface", size, at, Paint::Lava)
        .with("surface", json!("lava"))
        .with("strips", json!([points]))
        .with("speed", json!(speed))
        .with("quicken", json!(quicken))
        .with(
            "over",
            json!({"surface": "crust", "color": CRUST_AT, "edges": edges, "slow": 0.4, "fast": 0.0, "sharp": 0.6}),
        )
}

/// Embers rising off hot rock through a box `size` at `at`.
pub fn embers(size: [f64; 3], at: [f64; 3], count: u32) -> Piece {
    Piece::new("cloud", size, at, EMBER)
        .with("puff", json!("ember"))
        .with("count", json!(count))
        .with("cycle", json!(3.0))
        .with("motion", json!("rise"))
        .with("sizes", json!([0.2, 0.08]))
        .with("opacity", json!(0.9))
        .with("glow", json!(1.0))
}

/// Smoke or steam rising, puffs growing from `sizes[0]` to `sizes[1]` feet.
pub fn plume(size: [f64; 3], at: [f64; 3], paint: Paint, sizes: [f64; 2], opacity: f64) -> Piece {
    Piece::new("cloud", size, at, paint)
        .with("puff", json!("soft"))
        .with("count", json!(14))
        .with("cycle", json!(5.0))
        .with("motion", json!("rise"))
        .with("sizes", json!(sizes))
        .with("opacity", json!(opacity))
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A ring of `n` basalt stones round a hollow `r` across, each lit on its top.
fn rim(s: &mut Steady, r: f64, n: usize, high: f64) -> Vec<Piece> {
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * 360. + s.next(-10., 10.);
            let [x, z] = round(r + s.next(-0.3, 0.4), a);
            let w = s.next(1.6, 2.6) * (0.6 + r / 12.).min(1.6);
            let h = high * s.next(0.6, 1.3);
            dodecahedron([w, h, w * s.next(0.7, 1.0)], [x, h * 0.32, z], Paint::Basalt).turned([
                s.next(0., 360.),
                s.next(-12., 12.),
                s.next(-12., 12.),
            ])
        })
        .collect()
}

/// The pools: how wide each is across its lava, in feet.
const POOLS: [f64; 3] = [4., 7., 11.];

/// A pool of lava sunk a little in the floor, ringed with broken basalt, the floor round it
/// stained dark with crust, embers rising off it.
fn lava_pool(s: &mut Steady, r: f64) -> Vec<Piece> {
    let n = (r * 1.4).round() as usize + 5;
    let mut pieces = vec![
        post(r * 2. + 3.5, 0.1, [0., 0., 0.], Paint::Crust).mark(),
        lava_patch(r, [0., 0.06, 0.]),
    ];
    pieces.extend(rim(s, r + 0.5, n.min(24), 1.4 + r * 0.08));
    pieces.push(embers(
        [r * 1.6, 5. + r * 0.4, r * 1.6],
        [0., 3. + r * 0.2, 0.],
        10 + r as u32 * 2,
    ));
    pieces
}

/// The falls' heights, in feet.
const FALLS: [f64; 2] = [12., 30.];

/// Lava spilling over a basalt face `h` tall: the face in stepped slabs, a lip at the top, the
/// fall down its front quickening as it drops, a pool at its foot, embers.
fn lava_fall(s: &mut Steady, h: f64) -> Vec<Piece> {
    let w = 6. + h * 0.1;
    let mut pieces = vec![];
    let steps = if h > 20. { 4 } else { 3 };
    for k in 0..steps {
        let f = k as f64 / steps as f64;
        let hh = h * (1. - f);
        pieces.push(
            cuboid(
                [w + 3. + s.next(-0.5, 0.8), hh, 3.2],
                [s.next(-0.3, 0.3), hh / 2., -2.6 - f * 3.],
                Paint::Basalt,
            )
            .turned([s.next(-3., 3.), 0., 0.])
            .wearing(Material::Rock, 4.),
        );
    }
    for side in [-1., 1.] {
        pieces.push(
            dodecahedron(
                [3.4, h * 0.7, 3.],
                [side * (w / 2. + 1.6), h * 0.35, -0.8],
                Paint::Basalt,
            )
            .turned([s.next(0., 360.), 0., side * 4.])
            .wearing(Material::Rock, 3.),
        );
    }
    pieces.push(cuboid([w + 0.6, 0.6, 1.4], [0., h - 0.1, -1.0], Paint::Crust));
    // Down the face: off the lip, curving out, and onto the pool.
    let y0 = h / 2.;
    let points = vec![
        [0., y0 - 0.1, -1.6, w * 0.8],
        [0., y0 - 0.3, -0.6, w * 0.85],
        [0., y0 - h * 0.35, -0.1, w * 0.8],
        [0., y0 - h * 0.7, 0.2, w * 0.82],
        [0., -y0 + 0.6, 0.5, w * 0.9],
        [0., -y0 + 0.35, 1.6, w],
    ];
    pieces.push(lava_run([w + 1., h, 4.], [0., y0, 0.], points, 2.5, 3.));
    pieces.push(post(w + 4., 0.3, [0., 0.15, 2.8], Paint::Crust));
    pieces.push(lava_patch(w / 2. + 1., [0., 0.34, 2.8]));
    pieces.extend(
        rim(s, w / 2. + 1.6, 7, 1.6)
            .into_iter()
            .map(|p| {
                let mut p = p;
                p.at[2] += 2.8;
                p
            })
            .filter(|p| p.at[2] > 1.2),
    );
    pieces.push(embers([w + 2., h * 0.8, 4.], [0., h * 0.45, 1.5], 24));
    pieces
}

/// How long each length of a lava channel is.
const CHANNEL_FT: f64 = 8.;

/// A length of lava running east in a trough cut in the floor: kerbs of dressed basalt each side
/// with a lighter coping, the lava between them, embers over it.
fn lava_channel() -> Made {
    let mut pieces = vec![];
    for z in [-2.2, 2.2] {
        pieces.push(
            cuboid([CHANNEL_FT, 1.1, 1.4], [CHANNEL_FT / 2., 0.55, z], Paint::Basalt)
                .wearing(Material::Blocks, 3.)
                .each(),
        );
        pieces.push(
            cuboid(
                [CHANNEL_FT - 0.1, 0.3, 1.6],
                [CHANNEL_FT / 2., 1.25, z],
                Paint::LightStone,
            )
            .each(),
        );
    }
    pieces.push(cuboid([CHANNEL_FT, 0.3, 3.2], [CHANNEL_FT / 2., 0.15, 0.], Paint::Crust).each());
    let half = CHANNEL_FT / 2.;
    pieces.push(
        lava_run(
            [CHANNEL_FT, 0.2, 3.],
            [half, 0.75, 0.],
            vec![[-half, 0., 0., 3.], [0., 0., 0., 3.], [half, 0., 0., 3.]],
            1.2,
            1.,
        )
        .each(),
    );
    pieces.push(embers([CHANNEL_FT, 3., 2.4], [half, 2., 0.], 6).each());
    made("lava channel", pieces)
}

/// A crack across the floor with lava welling in it: a zigzag of glowing run between dark lips of
/// crust stained into the floor, a few loose chips.
fn lava_crack(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [6., 10., 14.][k - 1];
    let n = 4 + k;
    let mut points = vec![];
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let x = -long / 2. + f * long;
        let z = if i == 0 || i == n { 0. } else { s.next(-0.9, 0.9) };
        let w = if i == 0 || i == n { 0.2 } else { s.next(0.7, 1.2) };
        points.push([x, 0., z, w]);
    }
    let mut pieces = vec![];
    for pair in points.windows(2) {
        let ([x0, _, z0, w0], [x1, _, z1, w1]) = (pair[0], pair[1]);
        let (dx, dz) = (x1 - x0, z1 - z0);
        let len = (dx * dx + dz * dz).sqrt();
        let yaw = -dz.atan2(dx).to_degrees();
        let wide = (w0 + w1) / 2. + 0.9;
        pieces.push(
            cuboid(
                [len + 0.6, 0.1, wide + 0.8],
                [(x0 + x1) / 2., 0., (z0 + z1) / 2.],
                Paint::Crust,
            )
            .turned([yaw, 0., 0.])
            .mark(),
        );
    }
    pieces.push(lava_run(
        [long + 1., 0.2, 3.],
        [0., 0.04, 0.],
        points.clone(),
        0.6,
        1.,
    ));
    for _ in 0..(2 + k) {
        let x = s.next(-long / 2., long / 2.);
        let z = s.next(0.8, 1.6) * if s.next(0., 1.) > 0.5 { 1. } else { -1. };
        let w = s.next(0.4, 0.8);
        pieces.push(
            dodecahedron([w, w * 0.6, w], [x, w * 0.2, z], Paint::Basalt).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    pieces.push(embers([long * 0.8, 2.5, 1.5], [0., 1.4, 0.], 5 + k as u32 * 2));
    pieces
}

/// A magma vent: a squat cone of crusted basalt built up round a throat of lava, slabs slumped at
/// its foot, smoke and embers rising off it.
fn magma_vent() -> Made {
    let mut s = Steady::named("volcanic/magma vent");
    let mut pieces = vec![
        post(12., 2., [0., 1., 0.], Paint::Basalt)
            .tapered(0.8)
            .wearing(Material::Rock, 3.),
        post(9.6, 2.6, [0., 3.3, 0.], Paint::Basalt)
            .tapered(0.6)
            .wearing(Material::Rock, 3.),
        post(5.8, 1.0, [0., 5.1, 0.], Paint::Crust).tapered(0.85),
        post(4.4, 1.2, [0., 5.2, 0.], Paint::Crust).hole(),
        lava_patch(2.1, [0., 4.9, 0.]),
    ];
    for i in 0..7 {
        let a = i as f64 / 7. * 360. + s.next(-15., 15.);
        let [x, z] = round(5.6, a);
        pieces.push(
            wedge([2.6, 1.4, 2.0], [x, 0.6, z], Paint::Basalt)
                .turned([-a + 90., 0., s.next(-8., 8.)])
                .wearing(Material::Rock, 2.),
        );
    }
    // Lava that spilled over the lip and down one flank, crusted where it cooled.
    pieces.push(lava_run(
        [2., 5., 6.],
        [0., 3., 3.4],
        vec![
            [0., 2.0, -1.6, 1.1],
            [0., 0.9, -0.2, 1.3],
            [0., -1.0, 1.4, 1.5],
            [0., -2.4, 2.8, 1.8],
        ],
        0.8,
        1.5,
    ));
    pieces.push(embers([4., 8., 4.], [0., 9., 0.], 18));
    pieces.push(plume([5., 14., 5.], [0., 12., 0.], SMOKE, [2., 7.], 0.35));
    made("magma vent", pieces)
}

/// Basalt columns: a cluster of six-sided pillars standing together, their tops at steps, the
/// cracked ends a lighter grey.
fn basalt_columns(s: &mut Steady, k: usize) -> Vec<Piece> {
    let count = [5, 7, 9][k - 1];
    let tall = [6., 10., 16.][k - 1];
    let mut pieces = vec![];
    let mut tops = vec![];
    for i in 0..count {
        let ring = if i == 0 { 0. } else { 1.9 + (i / 6) as f64 * 1.8 };
        let a = i as f64 * 61. + s.next(-8., 8.);
        let [x, z] = round(ring, a);
        let h = tall * s.next(0.45, 1.0) * if i == 0 { 1.0 } else { 0.85 };
        let d = s.next(1.7, 2.1);
        let lean = [s.next(-3., 3.), 0., s.next(-3., 3.)];
        pieces.push(
            tubes(
                &[tube(vec![[x, 0., z, d / 2.], [x, h, z, d / 2.]])],
                Paint::Basalt,
                Section {
                    sides: Some(6),
                    aspect: None,
                },
            )
            .turned(lean)
            .with(
                "tile",
                json!({"image": Material::Rock.image(), "every": 3.0, "jitter": 0.12}),
            ),
        );
        tops.push(tube(vec![
            [x, h, z, d / 2. - 0.05],
            [x, h + 0.25, z, d / 2. - 0.12],
        ]));
    }
    pieces.push(tubes(
        &tops,
        Paint::LightStone,
        Section {
            sides: Some(6),
            aspect: None,
        },
    ));
    for _ in 0..3 {
        let [x, z] = round(s.next(2.5, 4.), s.next(0., 360.));
        let w = s.next(1.0, 1.6);
        pieces.push(
            tubes(
                &[tube(vec![[x - w / 2., 0.5, z, 0.8], [x + w / 2., 0.5, z, 0.8]])],
                Paint::Basalt,
                Section {
                    sides: Some(6),
                    aspect: None,
                },
            )
            .turned([s.next(0., 180.), 0., 0.]),
        );
    }
    pieces
}

/// Obsidian spikes: black glass broken up through the floor in long splinters, their faces
/// catching the light, heaving up a low hump of the floor at their foot. The hump is sunk so its
/// sides meet the floor shallow, with no rim.
fn obsidian_spikes(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 8][k - 1];
    let tall = [4.5, 8.][k - 1];
    let mut pieces = vec![sphere([tall * 1.2, 1.2, tall * 1.0], [0., -0.35, 0.], Paint::Basalt).ground()];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-20., 20.);
        let r = if i == 0 { 0. } else { s.next(0.6, tall * 0.35) };
        let [x, z] = round(r, a);
        let h = tall * s.next(0.4, 1.0);
        let w = h * s.next(0.18, 0.28);
        let tilt = r / tall * 60.;
        let piece = if i % 2 == 0 {
            pyramid([w, h, w * 0.8], [x, h * 0.4, z], Paint::Obsidian)
        } else {
            cone([w, h, w], [x, h * 0.4, z], Paint::Obsidian)
        };
        pieces.push(piece.turned([-a, 0., -tilt.min(35.)]));
    }
    pieces
}

/// A boulder of cooled lava with the heat still showing through its cracks: a dark rounded lump,
/// glowing seams across it, a slump of crust at its foot.
fn veined_boulder(s: &mut Steady, k: usize) -> Vec<Piece> {
    let size = [2.5, 4., 6.][k - 1];
    let mut pieces = vec![
        dodecahedron(
            [size * 1.3, size, size * 1.1],
            [0., size * 0.42, 0.],
            Paint::Basalt,
        )
        .turned([s.next(0., 360.), s.next(-10., 10.), 0.])
        .wearing(Material::Rock, 2.),
        dodecahedron(
            [size * 0.8, size * 0.6, size * 0.7],
            [size * 0.5, size * 0.25, size * 0.3],
            Paint::Crust,
        )
        .turned([s.next(0., 360.), 0., 0.]),
    ];
    for i in 0..(3 + k) {
        let a = i as f64 * 83. + s.next(-20., 20.);
        let [x, z] = round(size * 0.55, a);
        let y = size * s.next(0.25, 0.7);
        pieces.push(
            cuboid([size * s.next(0.35, 0.6), 0.14, 0.18], [x, y, z], Paint::Lava).turned([
                -a + 90.,
                s.next(-30., 30.),
                s.next(-40., 40.),
            ]),
        );
    }
    pieces.push(embers(
        [size, size * 0.8, size],
        [0., size * 0.9, 0.],
        4 + k as u32 * 2,
    ));
    pieces
}

/// A sulphur vent: a low cone of basalt round a steaming hole, ringed with yellow crust, its foot
/// fading into the floor through a sulphur stain, stained stones about it.
fn sulfur_vent() -> Made {
    let mut s = Steady::named("volcanic/sulfur vent");
    let mut pieces = vec![
        post(6.4, 0.1, [0., 0., 0.], Paint::Sulfur).mark(),
        post(3.6, 0.9, [0., 0.15, 0.], Paint::Basalt)
            .tapered(0.6)
            .blend(0.35),
        post(1.6, 0.8, [0., 0.4, 0.], Paint::Crust).hole(),
        tubes(
            &[tube(
                (0..=12)
                    .map(|i| {
                        let a = i as f64 / 12. * TAU;
                        [a.cos() * 1.0, 0.62, a.sin() * 1.0, 0.16]
                    })
                    .collect(),
            )],
            Paint::Sulfur,
            Section::POLE,
        ),
    ];
    for i in 0..5 {
        let [x, z] = round(s.next(2.0, 3.0), i as f64 * 72. + s.next(-15., 15.));
        let w = s.next(0.5, 0.9);
        pieces.push(dodecahedron(
            [w, w * 0.6, w],
            [x, w * 0.25, z],
            if i % 2 == 0 { Paint::Sulfur } else { Paint::Basalt },
        ));
    }
    pieces.push(plume([2.5, 10., 2.5], [0., 5.5, 0.], STEAM, [0.8, 4.], 0.45));
    made("sulfur vent", pieces).first(&[Paint::Sulfur, Paint::Basalt, Paint::Crust])
}

/// A fire jet: a ring of scorched iron set in a basalt slab, a column of flame roaring up out of
/// it, sparks.
fn fire_jet() -> Made {
    let mut tongues = vec![];
    for i in 0..5 {
        let a = i as f64 / 5. * TAU;
        let (c, sn) = (a.cos() * 0.5, a.sin() * 0.5);
        tongues.push(tube(vec![
            [c, 0., sn, 0.55],
            [c * 0.8 + wob(i as f64) * 0.2, 3., sn * 0.8, 0.5],
            [c * 0.5, 6.5, sn * 0.5 + wob(i as f64 + 3.) * 0.3, 0.32],
            [0., 9.5 + wob(i as f64 + 5.), 0., 0.05],
        ]));
    }
    let (packed, size, at) = wanderdelve_edit::tube_set(&tongues, None, None);
    let mut pieces = vec![
        cuboid([5., 0.5, 5.], [0., 0.25, 0.], Paint::Basalt).wearing(Material::Blocks, 2.5),
        post(2.6, 0.4, [0., 0.6, 0.], Paint::Worn),
        post(1.8, 0.5, [0., 0.65, 0.], Paint::Rusty).hole(),
        Piece::new(
            "flowingSurface",
            size,
            [at[0], at[1] + 0.7, at[2]],
            Paint::Fixed(FIRE),
        )
        .with("surface", json!("flame"))
        .with("dissolve", json!({"end": 0.5, "edges": 0.7}))
        .with("sway", json!({"reach": 0.4, "speed": 2.}))
        .with("speed", json!(6.))
        .with("tubes", json!(packed)),
        Piece::new("cloud", [2., 10., 2.], [0., 7., 0.], EMBER)
            .with("puff", json!("spark"))
            .with("count", json!(20))
            .with("cycle", json!(1.5))
            .with("motion", json!("rise"))
            .with("sizes", json!([0.18, 0.06]))
            .with("opacity", json!(1.0))
            .with("glow", json!(1.0)),
    ];
    for (x, z) in [(-2.1, -2.1), (2.1, -2.1), (-2.1, 2.1), (2.1, 2.1)] {
        pieces.push(cuboid([0.5, 0.2, 0.5], [x, 0.55, z], Paint::Worn));
    }
    made("fire jet", pieces)
        .first(&[Paint::Basalt, Paint::Worn, Paint::Rusty])
        .with(
            "light",
            json!({"color": "#ff9a40", "motion": "flicker", "radius": 35, "strength": 1.5, "at": [0, 4, 0]}),
        )
}

/// Fine ash blown pale round a heap.
const FINE_ASH: Paint = Paint::Fixed("#cdc8be");

/// A heap of cinders: grey ash heaped over clinker, its middle sunk so it meets the ground
/// shallow and its foot fading into it, with no rim, paler ash dusting the ground round it, coals
/// still red in its hollow, a few embers.
fn cinder_heap(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [3., 5.][k - 1];
    let mut pieces = vec![
        post(w * 1.9, 0.1, [0., 0., 0.], FINE_ASH).mark(),
        sphere([w * 1.4, w * 0.8, w * 1.2], [0., 0.1 - w * 0.175, 0.], Paint::Ash).blend(0.3),
    ];
    for _ in 0..(4 + k * 2) {
        let [x, z] = round(s.next(0.3, w * 0.6), s.next(0., 360.));
        let c = s.next(0.4, 0.8);
        pieces.push(
            dodecahedron([c, c * 0.7, c], [x, w * 0.2, z], Paint::Crust).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    // Its coals bed into the heap's crown, standing just out of the ash.
    let crown = 0.1 + w * 0.225;
    pieces.push(sphere(
        [w * 0.5, 0.25, w * 0.4],
        [w * 0.1, crown - 0.04, 0.],
        Paint::Coals,
    ));
    pieces.push(sphere(
        [w * 0.3, 0.14, w * 0.25],
        [w * 0.1, crown + 0.06, 0.],
        Paint::Glow,
    ));
    pieces.push(embers([w, 2.5, w], [0., 1.6, 0.], 5));
    pieces
}

// The small dressing: scatter, edge strips, ceiling drips and things left lying about.

/// Old sulphur, dulled to ochre where it has weathered.
const OLD_SULFUR: Paint = Paint::Fixed("#a89040");
/// The white bloom that dries round sulphur and steam.
const BLOOM: Paint = Paint::Fixed("#e4e0c8");
/// Brimstone gone ochre-brown where it burned.
const BURNT_SULFUR: Paint = Paint::Fixed("#9a7030");
/// Sulphur melted red-brown by its own flame.
const MELTED_SULFUR: Paint = Paint::Fixed("#8a4422");
/// Brimstone's flame, a pale blue.
const BLUE_FIRE: &str = "#6a9aff";
/// Soot streaked up a wall.
const SOOT: Paint = Paint::Fixed("#5a524c");

fn small() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "pumice scatter", 3, pumice_scatter) {
        all.push(
            m.first(&[Paint::Limestone, Paint::Ash])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["pumice", "volcanic", "scatter", "rock"]),
        );
    }
    for m in set(NAME, "obsidian shards", 3, obsidian_shards) {
        all.push(
            m.first(&[Paint::Obsidian, Paint::Basalt])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["obsidian", "volcanic", "scatter", "crystal"]),
        );
    }
    for (m, k) in set(NAME, "ember chips", 2, ember_chips).into_iter().zip(1..) {
        all.push(
            m.first(&[Paint::Crust, Paint::Coals, Paint::Lava])
                .with("light", light(5. + k as f64 * 2., 0.5, [0., 0.4, 0.]))
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["embers", "volcanic", "scatter", "light"]),
        );
    }
    for m in set(NAME, "ash drift", 2, ash_drift) {
        all.push(
            m.first(&[Paint::Ash, Paint::Crust])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["ash", "volcanic", "wall", "drift"]),
        );
    }
    for (m, k) in set(NAME, "ropy lava", 2, ropy_lava).into_iter().zip(1..) {
        let m = if k == 2 {
            hot(m, 8., 0.6, [1.8, 0.5, 0.])
        } else {
            m.first(&[Paint::Crust, Paint::Basalt])
        };
        all.push(
            m.walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["lava", "volcanic", "floor", "rock"]),
        );
    }
    for m in set(NAME, "sulfur crust", 2, sulfur_crust) {
        all.push(
            m.first(&[Paint::Sulfur, OLD_SULFUR, Paint::Basalt])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["sulfur", "volcanic", "scatter", "floor"]),
        );
    }
    for m in set(NAME, "ceiling lava drip", 2, ceiling_drip) {
        all.push(
            m.first(&[Paint::Crust, Paint::Lava])
                .with("light", light(10., 0.7, [0., -1.4, 0.]))
                .walk_through()
                .see_through()
                .tagged(&["lava", "volcanic", "ceiling", "drip", "light"]),
        );
    }
    for m in set(NAME, "steaming crack", 2, steaming_crack) {
        all.push(
            m.first(&[Paint::Crust, OLD_SULFUR, Paint::Basalt])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["steam", "volcanic", "floor", "vent"]),
        );
    }
    for (m, k) in set(NAME, "brimstone lumps", 2, brimstone_lumps)
        .into_iter()
        .zip(1..)
    {
        let m = m
            .first(&[Paint::Sulfur, BURNT_SULFUR, Paint::Basalt])
            .walk_through()
            .see_through()
            .low_blocking();
        all.push(if k == 2 {
            m.with(
                "light",
                json!({"color": BLUE_FIRE, "motion": "flicker", "radius": 8, "strength": 0.7, "at": [0.6, 0.6, 0.2]}),
            )
            .tagged(&["brimstone", "sulfur", "volcanic", "scatter", "fire", "light"])
        } else {
            m.tagged(&["brimstone", "sulfur", "volcanic", "scatter"])
        });
    }
    all.push(
        melted_helm()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["helm", "armour", "volcanic", "remains"]),
    );
    all.push(
        charred_hand()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["bones", "hand", "volcanic", "remains", "ash"]),
    );
    all.push(
        scorched_pick()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["pick", "tool", "volcanic", "mine"]),
    );
    // Small bits are drawn no thinner than a piece may be.
    for m in &mut all {
        for p in &mut m.pieces {
            p.size = p.size.map(|v| v.max(THINNEST_FT));
        }
    }
    all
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

/// A dome `size`, its flat floor at `foot`.
fn dome(size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, y + size[1] / 2., z], paint)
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

/// Pumice scatter: pale, light lumps of frothed rock, most fist-sized, a few dirtied grey with
/// ash, bunched to one side (the third round its middle).
fn pumice_scatter(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [7, 12, 18][k - 1];
    let w = [1.6, 2.6, 3.6][k - 1];
    (0..n)
        .map(|i| {
            let at = spot(s, [w, w * 0.8], k < 3);
            let big = if i < 2 { 1.5 } else { 1. };
            let size = s.next(0.12, 0.26) * big;
            let paint = if i % 4 == 3 { Paint::Ash } else { Paint::Limestone };
            let h = size * s.next(0.6, 0.85);
            lump(s, size, h, at, paint)
        })
        .collect()
}

/// Obsidian shards: black glass broken into flakes lying flat, a few splinters standing up on
/// end, round the core they were struck from in the larger two, some basalt grit among them.
fn obsidian_shards(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 10, 14][k - 1];
    let w = [1.2, 2., 2.8][k - 1];
    let mut pieces = vec![];
    if k > 1 {
        pieces.push(lump(s, 0.42, 0.32, [-w * 0.25, 0.], Paint::Obsidian));
    }
    for i in 0..n {
        let [x, z] = spot(s, [w, w * 0.7], true);
        let yaw = s.next(0., 360.);
        pieces.push(if i % 4 == 2 {
            let h = s.next(0.24, 0.42);
            pyramid([0.12, h, 0.1], [x, h * 0.42, z], Paint::Obsidian).turned([
                yaw,
                s.next(-20., 20.),
                s.next(-20., 20.),
            ])
        } else {
            let long = s.next(0.22, 0.5);
            wedge(
                [long, 0.1, long * s.next(0.35, 0.6)],
                [x, 0.06, z],
                Paint::Obsidian,
            )
            .turned([yaw, 0., s.next(-12., 12.)])
        });
    }
    for _ in 0..(k + 1) {
        let at = spot(s, [w, w * 0.7], true);
        pieces.push(lump(s, 0.12, 0.1, at, Paint::Basalt));
    }
    pieces
}

/// Glowing ember chips: chips of crust spat from a pool, a few still red or bright at their
/// tops, bunched where they landed, a thread of embers lifting off them.
fn ember_chips(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [8, 14][k - 1];
    let w = [1.4, 2.6][k - 1];
    let mut pieces = vec![];
    for i in 0..n {
        let [x, z] = spot(s, [w, w * 0.7], true);
        let c = s.next(0.12, 0.28);
        let h = c * 0.7;
        pieces.push(lump(
            s,
            c,
            h,
            [x, z],
            if i % 3 == 1 { Paint::Coals } else { Paint::Crust },
        ));
        if i % 3 == 0 {
            let paint = if i % 2 == 0 { Paint::Lava } else { Paint::Glow };
            pieces.push(sphere(
                [(c * 0.6).max(0.1), 0.1, (c * 0.5).max(0.1)],
                [x, h * 0.72, z],
                paint,
            ));
        }
    }
    pieces.push(embers(
        [w * 0.6, 1.4, w * 0.5],
        [-w * 0.2, 0.8, 0.],
        3 + k as u32 * 2,
    ));
    pieces
}

/// An ash drift against a wall: grey ash heaped up the wall's foot along z, the wall at x = 0
/// and the drift reaching out along +x with nothing behind the wall, its toe a paler, finer ash,
/// clinkers and pumice lying in it. Each heap's foot fades into the floor, and the toe lies on it
/// as a stain. The second is longer, with soot streaked up the wall above it.
fn ash_drift(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [5., 9.][k - 1];
    let heaps = [4, 6][k - 1];
    let mut pieces = vec![];
    for i in 0..heaps {
        let z = -long / 2. + (i as f64 + 0.5) / heaps as f64 * long + s.next(-0.3, 0.3);
        let reach = s.next(1.2, 2.0);
        let h = s.next(0.5, 1.0);
        let along = long / heaps as f64 * s.next(1.0, 1.5);
        // A wedge's tall face is its -z; turned a quarter it stands against the wall, and a
        // dome over its slope rounds the heap off.
        pieces.push(
            wedge([along * 0.8, h, reach], [reach / 2., h / 2. - 0.1, z], Paint::Ash)
                .turned([90., 0., 0.])
                .blend(0.3),
        );
        pieces.push(
            dome(
                [reach * 1.6, h * 0.75 + 0.15, along],
                [reach * 0.8, -0.15, z + s.next(-0.2, 0.2)],
                Paint::Ash,
            )
            .blend(0.3),
        );
        pieces.push(
            dome(
                [reach * 1.4, 0.1, along * 0.9],
                [reach * 1.6, 0., z + s.next(-0.4, 0.4)],
                Paint::Fixed("#b4aea4"),
            )
            .mark(),
        );
    }
    for i in 0..(heaps + 2) {
        let x = s.next(1.0, 2.6);
        let z = s.next(-long / 2., long / 2.);
        let c = s.next(0.15, 0.35);
        let paint = if i % 3 == 0 {
            Paint::Limestone
        } else {
            Paint::Crust
        };
        pieces.push(lump(s, c, c * 0.7, [x, z], paint));
    }
    if k == 2 {
        for (z, h) in [(-1.6, 3.2), (0.8, 4.4), (2.6, 2.4)] {
            pieces.push(cuboid([0.1, h, s.next(0.8, 1.4)], [0.05, h / 2. + 0.4, z], SOOT));
        }
    }
    pieces
}

/// Ropy cooled lava: a sheet of lava that set as it crept, its skin wrinkled into ropes bowed
/// the way it flowed (+x). The second is wider, and at its toe a fresh tongue of lava is still
/// breaking out under the crust.
fn ropy_lava(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [4., 6.][k - 1];
    let d = [3., 4.][k - 1];
    let ropes = [5, 7][k - 1];
    let mut pieces = vec![];
    if k == 2 {
        pieces.push(lava_patch(0.5, [w / 2. - 0.2, 0.1, 0.3]));
    }
    pieces.push(dome([w, 0.22, d], [0., 0., 0.], Paint::Crust));
    let mut lines = vec![];
    for i in 0..ropes {
        let x0 = -w * 0.38 + i as f64 / ropes as f64 * w * 0.7;
        let half = d * 0.38 * (1. - (x0 / w).abs());
        let bow = s.next(0.4, 0.7);
        lines.push(tube(
            (0..=6)
                .map(|j| {
                    let t = j as f64 / 3. - 1.;
                    let x = x0 + bow * (1. - t * t) + wob(i as f64 * 7. + j as f64) * 0.05;
                    [x, 0.2, t * half, 0.07]
                })
                .collect(),
        ));
    }
    pieces.push(tubes(&lines, Paint::Basalt, Section::POLE));
    if k == 2 {
        pieces.push(dome([1.4, 0.24, 1.6], [w / 2. - 0.6, 0.02, 0.3], Paint::Crust));
        pieces.push(embers([1., 1., 1.], [w / 2. - 0.2, 0.6, 0.3], 3));
    }
    pieces
}

/// Sulphur crust: yellow crust dried over the floor in patches lying on it as stains, ochre where
/// it's old, a white bloom at its edges and stubby crystals growing on it. The second has
/// crusted over a few basalt stones instead.
fn sulfur_crust(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.push(patch(s, 3.2, 2.4, [0., 0.02, 0.], OLD_SULFUR).mark());
        pieces.push(patch(s, 2.2, 1.6, [0.3, 0.03, 0.1], Paint::Sulfur).mark());
        pieces.push(patch(s, 1.0, 0.8, [-0.9, 0.035, -0.5], Paint::Sulfur).mark());
        pieces.push(patch(s, 0.7, 0.5, [1.1, 0.025, 0.7], BLOOM).mark());
        for _ in 0..7 {
            let [x, z] = spot(s, [2., 1.4], false);
            let h = s.next(0.12, 0.3);
            pieces.push(
                pyramid([0.1, h, 0.1], [x + 0.3, h * 0.45, z], Paint::Sulfur).turned([
                    s.next(0., 90.),
                    s.next(-15., 15.),
                    s.next(-15., 15.),
                ]),
            );
        }
    } else {
        pieces.push(patch(s, 2.8, 2.2, [0., 0.02, 0.], OLD_SULFUR).mark());
        for (x, z, w) in [(-0.5, 0.1, 0.7), (0.4, -0.3, 0.55), (0.6, 0.6, 0.4)] {
            let h = w * 0.55;
            pieces.push(lump(s, w, h, [x, z], Paint::Basalt));
            pieces.push(
                dodecahedron([w * 0.85, h * 0.45, w * 0.75], [x, h * 0.62, z], Paint::Sulfur).turned([
                    s.next(0., 360.),
                    0.,
                    0.,
                ]),
            );
            for _ in 0..3 {
                let [dx, dz] = round(w * 0.25, s.next(0., 360.));
                let c = s.next(0.12, 0.2);
                pieces.push(
                    pyramid([0.1, c, 0.1], [x + dx, h * 0.75 + c * 0.4, z + dz], Paint::Sulfur).turned([
                        0.,
                        s.next(-20., 20.),
                        s.next(-20., 20.),
                    ]),
                );
            }
        }
        pieces.push(patch(s, 0.8, 0.6, [-1., 0.03, -0.6], BLOOM).mark());
    }
    pieces
}

/// A drip of lava from a cave's roof, hanging down from its origin at the roof: a crust boss on
/// the roof, crust stalactites below it with lava running down one side and a bright drop at
/// the tip, drops still falling from it. The second has three stalactites.
fn ceiling_drip(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![dodecahedron(
        [1.6 + k as f64 * 0.4, 0.3, 1.4 + k as f64 * 0.3],
        [0., -0.1, 0.],
        Paint::Crust,
    )];
    let tips: &[(f64, f64, f64)] = if k == 1 {
        &[(0., 0., 1.4)]
    } else {
        &[(0., 0., 2.0), (0.6, 0.3, 1.0), (-0.4, -0.4, 0.7)]
    };
    let mut runs = vec![];
    for &(x, z, long) in tips {
        let d = 0.3 + long * 0.15;
        pieces.push(
            cone([d, long, d], [x, -long / 2. - 0.1, z], Paint::Crust).turned([s.next(0., 360.), 0., 180.]),
        );
        runs.push(tube(vec![
            [x + d * 0.4, -0.15, z, 0.07],
            [x + d * 0.25, -long * 0.5, z + 0.03, 0.06],
            [x + 0.04, -long - 0.05, z, 0.05],
        ]));
        pieces.push(sphere([0.14, 0.2, 0.14], [x + 0.02, -long - 0.2, z], Paint::Glow));
    }
    pieces.push(tubes(&runs, Paint::Lava, Section::POLE));
    let (x, z, long) = tips[0];
    pieces.push(
        Piece::new("cloud", [0.3, 5., 0.3], [x, -long - 2.8, z], EMBER)
            .with("puff", json!("ember"))
            .with("count", json!(2 + k))
            .with("cycle", json!(2.2))
            .with("motion", json!("fall"))
            .with("sizes", json!([0.12, 0.08]))
            .with("opacity", json!(1.0))
            .with("glow", json!(1.0)),
    );
    pieces
}

/// A steaming crack: a dark split in the floor, its lips stained with old sulphur, both lying on
/// the floor as stains, chips of basalt broken off along it, steam rising out of it. The second
/// is longer and steams in two places.
fn steaming_crack(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [3., 5.][k - 1];
    let n = 3 + k;
    let mut pieces = vec![patch(s, long + 1.2, 2., [0., 0.02, 0.], OLD_SULFUR).mark()];
    let mut points = vec![];
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let z = if i == 0 || i == n { 0. } else { s.next(-0.35, 0.35) };
        points.push([-long / 2. + f * long, z]);
    }
    for pair in points.windows(2) {
        let ([x0, z0], [x1, z1]) = (pair[0], pair[1]);
        let (dx, dz) = (x1 - x0, z1 - z0);
        let len = (dx * dx + dz * dz).sqrt();
        pieces.push(
            cuboid(
                [len + 0.2, 0.1, s.next(0.35, 0.5)],
                [(x0 + x1) / 2., 0., (z0 + z1) / 2.],
                Paint::Crust,
            )
            .turned([-dz.atan2(dx).to_degrees(), 0., 0.])
            .mark(),
        );
    }
    for _ in 0..(3 + k) {
        let x = s.next(-long / 2., long / 2.);
        let z = s.next(0.3, 0.7) * if s.next(0., 1.) > 0.5 { 1. } else { -1. };
        let c = s.next(0.15, 0.3);
        pieces.push(lump(s, c, c * 0.7, [x, z], Paint::Basalt));
    }
    pieces.push(patch(s, 0.6, 0.4, [long * 0.3, 0.03, 0.4], BLOOM).mark());
    let vents: &[f64] = if k == 1 { &[0.2] } else { &[-1.2, 0.9] };
    for &x in vents {
        pieces.push(plume([1., 4., 1.], [x, 2.2, 0.], STEAM, [0.3, 1.8], 0.35));
    }
    pieces
}

/// Brimstone lumps: rough lumps of sulphur rock, bright yellow where they broke and ochre-brown
/// where they've weathered, a few crystals on them. In the second, one lump has caught and burns
/// with a pale blue flame, melted red-brown round it.
fn brimstone_lumps(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 9][k - 1];
    let w = [1.4, 2.2][k - 1];
    let mut pieces = vec![];
    for i in 0..n {
        let at = spot(s, [w, w * 0.8], k == 1);
        let c = s.next(0.2, 0.4) * if i == 0 { 1.2 } else { 1. };
        let paint = if i % 3 == 1 { BURNT_SULFUR } else { Paint::Sulfur };
        pieces.push(lump(s, c, c * 0.75, at, paint));
        if i % 3 == 0 {
            let h = s.next(0.12, 0.18);
            pieces.push(pyramid(
                [0.1, h, 0.1],
                [at[0], c * 0.6 + h * 0.3, at[1]],
                Paint::Sulfur,
            ));
        }
    }
    if k == 2 {
        let at = [0.6, 0.2];
        pieces.push(patch(s, 0.9, 0.7, [at[0], 0.03, at[1]], MELTED_SULFUR));
        pieces.push(lump(s, 0.42, 0.28, at, MELTED_SULFUR));
        let tongues: Vec<_> = (0..3)
            .map(|i| {
                let [x, z] = round(0.08, i as f64 * 120.);
                tube(vec![
                    [at[0] + x, 0.2, at[1] + z, 0.1],
                    [at[0] + x * 0.6, 0.4, at[1] + z * 0.6, 0.07],
                    [at[0], 0.62 + wob(i as f64) * 0.08, at[1], 0.03],
                ])
            })
            .collect();
        let (packed, size, mid) = wanderdelve_edit::tube_set(&tongues, None, None);
        pieces.push(
            Piece::new("flowingSurface", size, mid, Paint::Fixed(BLUE_FIRE))
                .with("surface", json!("flame"))
                .with("dissolve", json!({"end": 0.5, "edges": 0.7}))
                .with("sway", json!({"reach": 0.04, "speed": 1.5}))
                .with("speed", json!(1.6))
                .with("tubes", json!(packed)),
        );
    }
    pieces
}

/// A melted helm: an iron helm left in the heat until it slumped, tipped on its side, its brim
/// sagging and its iron run down into a cooled puddle on a scorched floor, rust blooming on it.
fn melted_helm() -> Made {
    let mut s = Steady::named("volcanic/melted helm");
    let mut pieces = vec![
        patch(&mut s, 1.8, 1.5, [0., 0.02, 0.], Paint::Char),
        sphere([0.85, 0.62, 0.75], [0., 0.32, 0.], Paint::Worn).turned([20., 0., 28.]),
        Piece::new("cylinder", [1.0, 0.1, 0.9], [0.2, 0.1, 0.05], Paint::Worn).turned([20., 0., 22.]),
        cuboid([0.12, 0.38, 0.12], [0.32, 0.24, 0.32], Paint::Worn).turned([20., 0., 50.]),
        patch(&mut s, 1.1, 0.8, [0.45, 0.04, 0.2], Paint::Worn),
        tubes(
            &[
                tube(vec![
                    [0.1, 0.5, 0.2, 0.07],
                    [0.35, 0.25, 0.3, 0.06],
                    [0.55, 0.08, 0.3, 0.05],
                ]),
                tube(vec![
                    [-0.15, 0.45, -0.1, 0.06],
                    [0.1, 0.2, -0.3, 0.06],
                    [0.3, 0.07, -0.25, 0.05],
                ]),
                tube(vec![[0.3, 0.15, 0.4, 0.05], [0.6, 0.06, 0.55, 0.05]]),
            ],
            Paint::Worn,
            Section::POLE,
        ),
    ];
    for (x, y, z) in [(-0.15, 0.55, 0.1), (0.2, 0.42, -0.25), (0.55, 0.08, 0.05)] {
        pieces.push(sphere([0.14, 0.1, 0.12], [x, y, z], Paint::Rusty));
    }
    made("melted helm", pieces).first(&[Paint::Worn, Paint::Rusty, Paint::Char])
}

/// Charred hand bones: a hand burned to black bone reaching out of a heap of ash, its fingers
/// curled as it fell, their tips burned white, a gold ring still on one.
fn charred_hand() -> Made {
    let mut pieces = vec![
        dome([1.0, 0.25, 0.85], [-0.25, 0., 0.], Paint::Ash),
        rod(0.12, 0.55, [-0.2, 0.18, -0.04], Paint::Char, 0., 14.),
        rod(0.1, 0.5, [-0.2, 0.16, 0.06], Paint::Char, 8., 12.),
        cuboid([0.24, 0.1, 0.26], [0.17, 0.2, 0.], Paint::Char).turned([0., 0., -10.]),
    ];
    let mut fingers = vec![];
    for (i, z) in [-0.1, -0.03, 0.04, 0.11].into_iter().enumerate() {
        let reach = [0.32, 0.36, 0.34, 0.28][i];
        let x = 0.28 + reach * 0.5;
        fingers.push(tube(vec![
            [0.28, 0.2, z, 0.05],
            [x, 0.2, z * 1.2, 0.05],
            [0.28 + reach * 0.85, 0.1, z * 1.3, 0.05],
        ]));
        pieces.push(sphere(
            [0.1, 0.1, 0.1],
            [0.28 + reach * 0.9, 0.06, z * 1.3],
            Paint::Bone,
        ));
    }
    fingers.push(tube(vec![
        [0.12, 0.2, 0.14, 0.05],
        [0.2, 0.14, 0.26, 0.05],
        [0.32, 0.08, 0.3, 0.05],
    ]));
    pieces.push(sphere([0.1, 0.1, 0.1], [0.34, 0.06, 0.31], Paint::Bone));
    pieces.insert(4, tubes(&fingers, Paint::Char, Section::POLE));
    pieces.push(post(0.14, 0.1, [0.4, 0.2, 0.048], Paint::Gold).turned([0., 0., 90.]));
    made("charred hand bones", pieces).first(&[Paint::Char, Paint::Bone, Paint::Ash])
}

/// A scorched pick: a miner's pick dropped and left in the heat, its head lying on the floor
/// and its haft resting up off it, the haft burned black toward the head and the iron scaled
/// with rust, a scorch on the floor under it.
fn scorched_pick() -> Made {
    let mut s = Steady::named("volcanic/scorched pick");
    let head = 1.2;
    let pieces = vec![
        patch(&mut s, 1.6, 1.4, [head, 0.02, 0.], Paint::Char),
        tubes(
            &[tube(vec![[-1.5, 0.1, 0.1, 0.1], [0.4, 0.26, 0.03, 0.11]])],
            Paint::Wood,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![[0.4, 0.26, 0.03, 0.11], [head + 0.15, 0.32, 0., 0.11]])],
            Paint::Char,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [head, 0.1, -1.0, 0.05],
                [head, 0.26, -0.5, 0.09],
                [head, 0.32, 0., 0.12],
                [head, 0.26, 0.5, 0.09],
                [head, 0.1, 1.0, 0.05],
            ])],
            Paint::Rusty,
            Section::POLE,
        ),
        cuboid([0.3, 0.3, 0.32], [head, 0.32, 0.], Paint::Worn),
        sphere([0.12, 0.1, 0.12], [head, 0.24, 0.62], Paint::Worn),
        sphere([0.16, 0.12, 0.2], [-0.6, 0.18, 0.08], Paint::Char),
    ];
    made("scorched pick", pieces).first(&[Paint::Wood, Paint::Rusty, Paint::Worn])
}
