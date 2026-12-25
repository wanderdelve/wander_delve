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

/// A pool of lava sunk a little in the floor, ringed with broken basalt, embers rising off it.
fn lava_pool(s: &mut Steady, r: f64) -> Vec<Piece> {
    let n = (r * 1.4).round() as usize + 5;
    let mut pieces = vec![
        post(r * 2. + 1.2, 0.3, [0., 0.15, 0.], Paint::Crust),
        lava_patch(r, [0., 0.32, 0.]),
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
/// crust, a few loose chips.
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
                [len + 0.3, 0.14, wide],
                [(x0 + x1) / 2., 0.07, (z0 + z1) / 2.],
                Paint::Crust,
            )
            .turned([yaw, 0., 0.]),
        );
    }
    pieces.push(lava_run(
        [long + 1., 0.2, 3.],
        [0., 0.16, 0.],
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
/// catching the light, a basalt bed at their foot.
fn obsidian_spikes(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 8][k - 1];
    let tall = [4.5, 8.][k - 1];
    let mut pieces = vec![dodecahedron(
        [tall * 1.1, 1.0, tall * 0.9],
        [0., 0.3, 0.],
        Paint::Basalt,
    )];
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

/// A sulphur vent: a low ring of yellow crust round a steaming hole, stained stones about it.
fn sulfur_vent() -> Made {
    let mut s = Steady::named("volcanic/sulfur vent");
    let mut pieces = vec![
        post(5.6, 0.25, [0., 0.12, 0.], Paint::Sulfur).tapered(0.9),
        post(3.2, 0.6, [0., 0.3, 0.], Paint::Basalt).tapered(0.7),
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

/// A heap of cinders: grey ash heaped over clinker, coals still red in its hollow, a few embers.
fn cinder_heap(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [3., 5.][k - 1];
    let mut pieces = vec![sphere([w * 1.4, w * 0.45, w * 1.2], [0., 0.1, 0.], Paint::Ash)];
    for _ in 0..(4 + k * 2) {
        let [x, z] = round(s.next(0.3, w * 0.6), s.next(0., 360.));
        let c = s.next(0.4, 0.8);
        pieces.push(
            dodecahedron([c, c * 0.7, c], [x, w * 0.2, z], Paint::Crust).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    pieces.push(sphere(
        [w * 0.5, 0.25, w * 0.4],
        [w * 0.1, w * 0.2, 0.],
        Paint::Coals,
    ));
    pieces.push(sphere(
        [w * 0.3, 0.14, w * 0.25],
        [w * 0.1, w * 0.24, 0.],
        Paint::Glow,
    ));
    pieces.push(embers([w, 2.5, w], [0., 1.6, 0.], 5));
    pieces
}
