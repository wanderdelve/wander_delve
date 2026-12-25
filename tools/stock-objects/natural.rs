//! Cave formations and roots: stalactites and stalagmites, columns, flowstone, rubble, and roots
//! hanging from a cave's roof. Each keeps its old height and spread, as worlds place them. A
//! formation is pale limestone, lighter where it's wet at its tips and rims, under a cap of the
//! cave's grey rock where it meets the roof.

use crate::kit::*;

const NAME: &str = "natural";

/// Every height and spread here is the old one's, so a placed one still fits its cave.
pub fn build() -> Vec<Made> {
    let mut all = vec![
        cave_column(),
        cave_rubble(),
        flowstone(),
        hanging_roots(),
        hanging(&mut Steady::named("natural/stalactites"), 8.6, [3.5, 3.], 5),
        standing(&mut Steady::named("natural/stalagmites"), 8., [4.8, 3.8], 3),
    ];
    all[4].name = "stalactites".into();
    all[5].name = "stalagmites".into();
    const HUNG: [([f64; 2], usize); 5] = [
        ([2.4, 2.4], 3),
        ([3.5, 3.9], 4),
        ([3., 3.9], 5),
        ([2.4, 2.6], 3),
        ([3.1, 1.9], 4),
    ];
    all.extend(set(NAME, "stalactites", 5, |r, k| {
        let (spread, n) = HUNG[k - 1];
        hanging(r, 10.4, spread, n).pieces
    }));
    const STOOD: [(f64, [f64; 2], usize); 6] = [
        (7.7, [5., 3.8], 3),
        (8.72, [2.8, 5.2], 2),
        (7.17, [4.5, 2.5], 2),
        (7.23, [2.8, 3.9], 2),
        (5.69, [3., 2.8], 2),
        (6.84, [3.5, 2.1], 2),
    ];
    all.extend(set(NAME, "stalagmites", 6, |r, k| {
        let (high, spread, n) = STOOD[k - 1];
        standing(r, high, spread, n).pieces
    }));
    all.into_iter().map(|m| m.varying([0.9, 1.1], 0.1)).collect()
}

/// Where a formation's `k`th of `n` stands in a spread `w` by `d`: the first in the middle, the
/// rest round it.
fn spot(r: &mut Steady, k: usize, n: usize, [w, d]: [f64; 2]) -> [f64; 2] {
    if k == 0 {
        return [r.next(-0.1, 0.1) * w, r.next(-0.1, 0.1) * d];
    }
    let a = (k as f64 / n.max(2) as f64 + r.next(-0.08, 0.08)) * std::f64::consts::TAU;
    let out = r.next(0.55, 0.8);
    [a.cos() * w / 2. * out, a.sin() * d / 2. * out]
}

/// Stalactites hanging from a rock cap at `top`: `n` cones in a spread, the first the longest,
/// each with a wet tip and the longest with a ring where it leaves the roof.
fn hanging(r: &mut Steady, top: f64, spread: [f64; 2], n: usize) -> Made {
    let mut pieces = vec![];
    let long = top * r.next(0.5, 0.6);
    let thick = (spread[0].min(spread[1]) * 0.55).clamp(1.4, 2.3);
    let roof = top - 0.5;
    for k in 0..n {
        let [x, z] = spot(r, k, n, spread);
        let share = if k == 0 { 1. } else { r.next(0.35, 0.7) };
        let (l, d) = (long * share, thick * share.sqrt());
        let lean = [r.next(0., 360.), 0., r.next(-4., 4.)];
        let body =
            cone([d, l, d], [x, roof - l / 2., z], Paint::Limestone).turned([lean[0], 0., 180. + lean[2]]);
        pieces.push(if k == 0 {
            body.wearing(Material::Rock, 3.)
        } else {
            body
        });
        let tip = (l * 0.28).max(0.3);
        pieces.push(
            cone(
                [d * 0.3, tip, d * 0.3],
                [x, roof - l + tip / 2. + 0.05, z],
                Paint::WetStone,
            )
            .turned([0., 0., 180.]),
        );
    }
    let ring = thick * 1.12;
    pieces.push(
        post(
            ring,
            0.4,
            [pieces[0].at[0], roof - 0.5, pieces[0].at[2]],
            Paint::Limestone,
        )
        .tapered(0.85),
    );
    let cap = [spread[0] * 1.15, 1., spread[1] * 1.15];
    pieces.push(
        dodecahedron(cap, [0., top - 0.5, 0.], Paint::Rock)
            .turned([r.next(0., 360.), 0., 0.])
            .wearing(Material::Rock, 3.),
    );
    made("stalactites", pieces)
}

/// Stalagmites rising `high` from a low hump of the floor they grow from: `n` in a spread, the
/// first the tallest in two or three tiers, each blunt and rounded on top, wet where the drip
/// lands, their feet sunk into the hump.
fn standing(r: &mut Steady, high: f64, spread: [f64; 2], n: usize) -> Made {
    let mut pieces = vec![];
    let thick = (spread[0].min(spread[1]) * 0.6).clamp(1.5, 2.6);
    for k in 0..n {
        let [x, z] = spot(r, k, n, spread);
        let share = if k == 0 { 1. } else { r.next(0.4, 0.7) };
        let (h, d) = (high * share, thick * share.sqrt());
        let tiers = if k == 0 { 2 + usize::from(h > 7.5) } else { 1 };
        let dome = (d * 0.55).max(0.5);
        let mut y = -SUNK;
        let each = (h + SUNK - dome * 0.5) / tiers as f64;
        for t in 0..tiers {
            let wide = d * (1. - 0.2 * t as f64);
            let body = post(wide, each, [x, y + each / 2., z], Paint::Limestone).tapered(0.72);
            pieces.push(if t == 0 {
                body.wearing(Material::Rock, 3.)
            } else {
                body
            });
            y += each;
        }
        let last = d * (1. - 0.2 * (tiers - 1) as f64) * 0.72;
        pieces.push(sphere(
            [last * 1.05, dome, last * 1.05],
            [x, y, z],
            Paint::WetStone,
        ));
    }
    // Sunk so its sides meet the floor low and shallow, with no rim.
    let hump = [spread[0] * 1.3, 1.2, spread[1] * 1.3];
    pieces.push(sphere(hump, [0., -0.35, 0.], Paint::Limestone).ground());
    made("stalagmites", pieces)
}

/// How far a stalagmite's foot sinks below the floor, feet.
const SUNK: f64 = 0.3;

/// A column where a stalactite met a stalagmite, 30 ft floor to roof: flared at both ends, waisted
/// between, ringed where it grew in bursts.
fn cave_column() -> Made {
    let p = |d: f64, h: f64, y: f64| post(d, h, [0., y, 0.], Paint::Limestone);
    made(
        "cave column",
        vec![
            p(4.6, 7., 3.5).tapered(0.48).wearing(Material::Rock, 3.),
            p(2.4, 16., 15.).tapered(0.92).wearing(Material::Rock, 3.),
            p(4.2, 7., 26.)
                .tapered(0.5)
                .turned([0., 180., 0.])
                .wearing(Material::Rock, 3.),
            p(2.9, 0.6, 10.).tapered(0.9),
            p(2.8, 0.5, 18.5).tapered(0.9),
            post(3., 0.5, [0., 8.5, 0.], Paint::WetStone).tapered(0.9),
            sphere([5.2, 1.3, 5.], [0., 0.3, 0.], Paint::Limestone).wearing(Material::Rock, 3.),
            dodecahedron([5.6, 1.2, 5.4], [0., 29.4, 0.], Paint::Rock)
                .turned([20., 0., 0.])
                .wearing(Material::Rock, 3.),
        ],
    )
}

/// Broken blocks fallen from a cave's roof: a big one, some smaller round it, one fresh break
/// lighter than the rest.
fn cave_rubble() -> Made {
    let r = &mut Steady::named("natural/cave rubble");
    let mut pieces = vec![
        dodecahedron([2.3, 1.45, 1.8], [0., 0.62, 0.], Paint::Rock)
            .turned([20., 8., 5.])
            .wearing(Material::Rock, 3.),
    ];
    for (k, [x, z, s]) in [
        [1.7, 0.8, 1.],
        [-1.5, 0.6, 0.9],
        [0.6, -1.3, 0.8],
        [-0.7, -1., 0.6],
        [2.1, -0.6, 0.5],
    ]
    .into_iter()
    .enumerate()
    {
        let paint = if k == 2 { Paint::LightStone } else { Paint::Rock };
        let size = [1.5 * s, 1. * s, 1.25 * s];
        let at = [x, size[1] * 0.42, z];
        let piece =
            dodecahedron(size, at, paint).turned([r.next(0., 360.), r.next(-15., 15.), r.next(-15., 15.)]);
        pieces.push(if s > 0.75 {
            piece.wearing(Material::Rock, 3.)
        } else {
            piece
        });
    }
    made("cave rubble", pieces).first(&[Paint::Rock, Paint::LightStone])
}

/// Flowstone: lobes of stone poured down in terraces, each with a pale wet rim, the lowest sunk
/// in the floor with its foot fading into it, a wet film spread round it.
fn flowstone() -> Made {
    let mut pieces = vec![sphere([6.4, 0.1, 5.6], [0.3, 0., 0.], Paint::WetStone).mark()];
    for (k, [w, h, d, y, x]) in [
        [5.3, 2., 4.7, 0.2, 0.],
        [3.9, 1.4, 3.4, 1.3, 0.2],
        [2.7, 1.2, 2.4, 2.1, 0.3],
        [1.5, 1., 1.3, 2.8, 0.4],
    ]
    .into_iter()
    .enumerate()
    {
        let lobe = sphere([w, h, d], [x, y, k as f64 * 0.08], Paint::Limestone);
        let lobe = if k == 0 { lobe.blend(0.4) } else { lobe };
        pieces.push(if k < 2 {
            lobe.wearing(Material::Rock, 3.)
        } else {
            lobe
        });
        if k < 3 {
            let rim = [w * 0.97, 0.2, d * 0.97];
            pieces.push(Piece::new(
                "cylinder",
                rim,
                [x, y + 0.05, k as f64 * 0.08],
                Paint::WetStone,
            ));
        }
    }
    made("flowstone", pieces)
}

/// Roots grown down through a cave's roof: a clod of earth, thick crooked roots out of it, and
/// fine pale ones between.
fn hanging_roots() -> Made {
    let thick: Vec<_> = (0..5)
        .map(|k| {
            let a = k as f64 * 1.3;
            let (x, z) = (a.cos() * 0.7, a.sin() * 0.6);
            let low = 1.4 + k as f64 * 0.55;
            let mut line = wavering([x, 6.9, z], [x * 1.4, low, z * 1.4], 5, 0.25, 0.17, k as f64 * 7.);
            let n = line.len() as f64;
            for (i, p) in line.iter_mut().enumerate() {
                p[3] = 0.17 - 0.12 * i as f64 / (n - 1.);
            }
            tube(line)
        })
        .collect();
    let fine: Vec<_> = (0..4)
        .map(|k| {
            let a = k as f64 * 1.9 + 0.6;
            let (x, z) = (a.cos() * 0.5, a.sin() * 0.45);
            tube(wavering(
                [x, 6.8, z],
                [x * 1.6, 3.4 + k as f64 * 0.5, z * 1.6],
                4,
                0.2,
                0.06,
                40. + k as f64 * 5.,
            ))
        })
        .collect();
    made(
        "hanging roots",
        vec![
            tubes(&thick, Paint::Bark, Section::POLE),
            tubes(&fine, Paint::PaleWood, Section::POLE),
            sphere([3., 0.9, 2.6], [0., 7.0, 0.], Paint::Soil),
        ],
    )
    .see_through()
}
