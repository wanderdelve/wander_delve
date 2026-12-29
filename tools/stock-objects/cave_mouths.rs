//! The pieces a cave or mine mouth is built from: weathered rock for a lintel over it, for its
//! sides and for boulders before it, with moss on a lintel's top and a boulder's crown and scree at their feet, and
//! timber mine portals of two posts and a cap, set on sills, wedged and strapped at their
//! joints. Each keeps its old shape and size. And the newer pieces, each sized to the 4 ft grid
//! caves are carved on: overhangs, slabs of rock jutting out over a mouth, its lip of low rocks
//! curving along its rim, and spreads of rubble fallen before it.

use crate::kit::*;

const STONE: Paint = Paint::Fixed("#8c949c");
const SHADE: Paint = Paint::Fixed("#6c737a");
const TIMBER: Paint = Paint::Fixed("#6a5038");

/// One old rock: whether it's a box, then its size, place and turn.
type Stone = (bool, [f64; 9]);

/// One old mine portal: its posts' height, how far out they stand and how they lean, its cap's
/// length, where it sits and how it's turned, and whether knee braces hold it.
struct Portal {
    post: [f64; 3],
    cap: [f64; 4],
    braced: bool,
}

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for (k, p) in PORTALS.iter().enumerate() {
        all.push(portal(&format!("mine portal {}", k + 1), p));
    }
    for (base, table, moss, scree) in [
        ("mouth boulders", &BOULDERS, 1, 3),
        ("mouth lintel", &LINTELS, 0, 0),
        ("mouth side rock", &SIDE_ROCKS, 0, 3),
    ] {
        for (k, stones) in table.iter().enumerate() {
            all.push(rocks(&format!("{base} {}", k + 1), stones, moss, scree));
        }
    }
    let tags = &["cave", "mouth", "natural"];
    let kit = |m: Made| m.first(&[STONE]).tagged(tags);
    all.extend(set(NAME, "mouth overhang", 3, overhang).into_iter().map(kit));
    all.extend(set(NAME, "mouth lip", 3, lip).into_iter().map(kit));
    all.extend(set(NAME, "mouth rubble", 3, rubble).into_iter().map(kit));
    all
}

const NAME: &str = "cave-mouths";

/// An overhang's width, 8, 12 or 16 ft for the first, second and third: a slab of weathered rock
/// 2-3 ft thick jutting 6 ft out over a mouth, its back where it's anchored, lumps over it, moss
/// along its top and drips of darker stone under its edge.
fn overhang(steady: &mut Steady, k: usize) -> Vec<Piece> {
    let wide = 4.0 + 4.0 * k as f64;
    let thick = steady.next(2.2, 3.0);
    let mut pieces = vec![
        dodecahedron([wide, thick, 6.0], [0.0, thick / 2.0, 3.0], STONE)
            .turned([steady.next(-4.0, 4.0), 0.0, steady.next(-3.0, 3.0)])
            .wearing(Material::Rock, 3.0),
    ];
    // Lumps riding on it, set back from its edge.
    let lumps = 1 + k;
    for n in 0..lumps {
        let across = (n as f64 + 0.5) / lumps as f64 - 0.5;
        let s = steady.next(1.6, 2.6);
        pieces.push(
            dodecahedron(
                [s * 1.3, s * 0.8, s],
                [across * wide * 0.7, thick * 0.85 + s * 0.2, steady.next(2.2, 3.6)],
                STONE,
            )
            .turned([steady.next(0.0, 360.0), 0.0, 0.0])
            .wearing(Material::Rock, 1.5),
        );
    }
    pieces.push(sphere(
        [wide * 0.45, 0.3, 2.4],
        [0.0, thick * 0.92, 2.4],
        Paint::Moss,
    ));
    // Darker stone hanging under its front edge, where water drips from it.
    for n in 0..k + 1 {
        let across = (n as f64 + 0.5) / (k + 1) as f64 - 0.5;
        pieces.push(dodecahedron(
            [0.7, 0.9, 0.6],
            [across * wide * 0.7, 0.1, 5.4],
            SHADE,
        ));
    }
    pieces
}

/// A mouth's lip: weathered rocks along 8 ft of its rim, never in step: one or two big ones among
/// smaller, spaced unevenly with a gap or two, each sunk and tilted its own way and off the line of
/// a bend that's lopsided, moss on some and chips at the feet of others.
fn lip(steady: &mut Steady, k: usize) -> Vec<Piece> {
    let bow = steady.next(0.6, 1.8);
    // Where the bend is deepest, off its middle.
    let deep = steady.next(-0.25, 0.25);
    let big = [steady.next(0.0, 1.0), steady.next(0.0, 1.0)];
    let mut pieces = vec![];
    let mut x = -4.0;
    while x < 4.0 && pieces.len() < 28 {
        let t = (x + 4.0) / 8.0;
        let near_big = big.iter().take(1 + k % 2).any(|b| (b - t).abs() < 0.12);
        let long = if near_big {
            steady.next(2.4, 3.4)
        } else {
            steady.next(0.7, 1.9)
        };
        let cx = x + long / 2.0;
        let u = (cx / 4.0 - deep).clamp(-1.0, 1.0);
        let z = bow * (1.0 - u * u) + steady.next(-0.6, 0.6);
        let high = long * steady.next(0.45, 0.9);
        let sunk = steady.next(0.25, 0.55);
        pieces.push(
            dodecahedron(
                [long, high, long * steady.next(0.6, 1.1)],
                [cx, high * (0.5 - sunk), z],
                STONE,
            )
            .turned([
                steady.next(0.0, 360.0),
                steady.next(-18.0, 18.0),
                steady.next(-14.0, 14.0),
            ])
            .wearing(Material::Rock, (long / 2.0).clamp(0.6, 1.6)),
        );
        let top = high * (1.0 - sunk);
        if steady.next(0.0, 1.0) < 0.4 {
            pieces.push(sphere(
                [long * steady.next(0.35, 0.6), 0.25, long * 0.45],
                [cx + steady.next(-0.2, 0.2) * long, top * 0.9, z],
                Paint::Moss,
            ));
        }
        if steady.next(0.0, 1.0) < 0.45 {
            let c = steady.next(0.25, 0.5);
            let side = if steady.next(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
            pieces.push(
                dodecahedron(
                    [c, c * 0.6, c * 0.8],
                    [
                        cx + steady.next(-0.4, 0.4) * long,
                        c * 0.15,
                        z + side * long * 0.5,
                    ],
                    SHADE,
                )
                .turned([steady.next(0.0, 360.0), 0.0, 0.0]),
            );
        }
        // On to the next, close or with a gap; now and then they crowd and overlap.
        let gap = match steady.next(0.0, 1.0) {
            g if g < 0.2 => steady.next(0.5, 1.2),
            g if g < 0.45 => -long * 0.25,
            _ => steady.next(0.0, 0.3),
        };
        x += long + gap;
    }
    pieces
}

/// Rubble fallen before a mouth: a spread of broken stones over 8 ft, heaped in its middle and
/// thinning out to its edge, the biggest 1-1.5 ft across and most under a foot, pale and dark.
fn rubble(steady: &mut Steady, k: usize) -> Vec<Piece> {
    let count = 20 + 4 * k;
    (0..count)
        .map(|n| {
            // Most lie near its middle, thinning out to its edge.
            let r = steady.next(0.0, 1.0).powf(1.4) * 3.8;
            let a = steady.next(0.0, std::f64::consts::TAU);
            let s = if n < 4 {
                steady.next(1.1, 1.6)
            } else {
                steady.next(0.45, 1.0) * (1.0 - r / 7.0)
            };
            // Heaped in its middle: the stones there lie on others.
            let heap = (1.0 - r / 2.0).max(0.0) * steady.next(0.0, 0.7);
            let paint = if n % 3 == 0 { SHADE } else { STONE };
            dodecahedron(
                [s, s * 0.6, s * 0.85],
                [r * a.cos(), s * 0.22 + heap, r * a.sin()],
                paint,
            )
            .turned([steady.next(0.0, 360.0), steady.next(-20.0, 20.0), 0.0])
        })
        .collect()
}

/// Weathered rocks in their old places, moss on the `moss` highest of them and along the top of
/// any slab, `scree` loose stones at the feet of the biggest.
fn rocks(name: &str, stones: &[Stone], moss: usize, scree: usize) -> Made {
    let mut pieces: Vec<Piece> = stones
        .iter()
        .map(|&(boxy, v)| {
            let size = [v[0], v[1], v[2]];
            let every = (v[0].max(v[1]).max(v[2]) / 6.).clamp(2., 5.);
            let at = [v[3], v[4], v[5]];
            let rock = if boxy {
                cuboid(size, at, STONE)
            } else {
                dodecahedron(size, at, STONE)
            };
            rock.turned([v[6], v[7], v[8]]).wearing(Material::Rock, every)
        })
        .collect();
    let top = |v: &[f64; 9]| v[4] + v[1] / 2.;
    let mut high: Vec<&[f64; 9]> = stones.iter().filter(|s| !s.0).map(|s| &s.1).collect();
    high.sort_by(|a, b| top(b).total_cmp(&top(a)));
    for v in high.iter().take(moss) {
        pieces.push(sphere(
            [v[0] * 0.55, 0.35, v[2] * 0.55],
            [v[3], v[4] + v[1] * 0.36, v[5]],
            Paint::Moss,
        ));
    }
    for (_, v) in stones.iter().filter(|s| s.0) {
        let top = v[4] + v[1] / 2.;
        for (dx, w) in [(-0.22, 0.3), (0.2, 0.25)] {
            pieces.push(
                sphere(
                    [v[0] * w, 0.4, v[2] * 0.7],
                    [v[3] + dx * v[0], top - 0.08, v[5]],
                    Paint::Moss,
                )
                .turned([v[6], 0., v[8]]),
            );
        }
    }
    let mut big: Vec<&[f64; 9]> = stones.iter().map(|s| &s.1).collect();
    big.sort_by(|a, b| (b[0] * b[2]).total_cmp(&(a[0] * a[2])));
    let mut steady = Steady::named(name);
    for v in big.iter().take(scree) {
        let s = steady.next(0.45, 0.75);
        let side = steady.next(-0.3, 0.3);
        pieces.push(
            dodecahedron(
                [s, s * 0.6, s * 0.85],
                [v[3] + side * v[0], s * 0.2, v[5] + v[2] * 0.42],
                SHADE,
            )
            .turned([steady.next(0., 360.), 0., 0.]),
        );
    }
    made(name, pieces).first(&[STONE])
}

/// A mine portal: two leaning posts on mud sills carrying a cap, corbels and wedges where they
/// meet, iron straps over the joints, and knee braces if it had them.
fn portal(name: &str, p: &Portal) -> Made {
    let [h, x, lean] = p.post;
    let [long, cx, cy, yaw] = p.cap;
    let mut pieces = vec![];
    for s in [-1., 1.] {
        let px = s * x;
        pieces.extend([
            cuboid([1.1, h, 1.1], [px, h / 2., 0.], TIMBER)
                .turned([0., 0., -s * lean])
                .wearing(Material::Grain, 1.2),
            cuboid([1.1, 0.35, 1.1], [px, 0.17, 0.], Paint::DarkWood).wearing(Material::Grain, 0.8),
            cuboid([0.6, 0.9, 0.9], [px - s * 0.82, cy - 1.05, 0.], TIMBER).wearing(Material::Grain, 0.6),
            wedge([0.55, 0.3, 0.9], [px - s * 0.82, cy - 0.5, 0.], Paint::PaleWood).turned([0., 0., 180.]),
            cuboid([1.18, 0.2, 1.18], [px, cy - 1.0, 0.], Paint::Iron),
            cuboid([0.2, 1.5, 1.34], [px, cy - 0.1, 0.], Paint::Iron),
        ]);
        if p.braced {
            pieces.push(
                cuboid([0.6, 4., 0.6], [s * 6.5, 10.79, 0.], TIMBER)
                    .turned([0., 0., s * 45.])
                    .wearing(Material::Grain, 0.8),
            );
        }
    }
    pieces.push(
        cuboid([long, 1.3, 1.3], [cx, cy, 0.], TIMBER)
            .turned([yaw, 0., 0.])
            .wearing(Material::Grain, 1.5),
    );
    pieces.push(cuboid([long * 0.9, 0.15, 0.1], [cx, cy - 0.2, 0.66], Paint::DarkWood).turned([yaw, 0., 0.]));
    made(name, pieces).first(&[TIMBER])
}
/// The old mouth boulders rocks: whether a box, then size, place and turn.
const BOULDERS: [&[Stone]; 3] = [
    &[
        (false, [3.81, 3.279, 3.688, 0., 1.097, 0., 23.683, -4.107, 13.983]),
        (
            false,
            [2.981, 2.222, 3.059, 0.533, 0.742, 0.116, 301.763, 15.075, -11.728],
        ),
        (
            false,
            [
                2.561, 1.877, 2.629, -0.787, 0.685, 0.332, 268.197, -35.076, -29.887,
            ],
        ),
        (
            false,
            [2.745, 2.003, 2.677, 3.107, 0.552, -0.609, 275.047, -3.765, 5.832],
        ),
        (
            false,
            [
                1.782, 1.308, 1.682, 3.567, 0.531, -0.614, 284.774, -28.331, 15.402,
            ],
        ),
        (
            false,
            [1.71, 1.145, 1.358, -2.612, 0.107, -0.771, 199.845, -8.199, -2.338],
        ),
        (
            false,
            [
                1.225, 0.705, 1.009, -2.896, 0.062, -0.791, 230.255, 31.312, -14.303,
            ],
        ),
    ],
    &[
        (
            false,
            [4.224, 3.242, 3.507, 0., 1.09, 0., 265.282, 2.572, -12.007],
        ),
        (
            false,
            [
                2.673, 1.605, 2.263, -0.441, 1.122, -0.37, 319.165, -12.221, -26.257,
            ],
        ),
        (
            false,
            [2.803, 1.915, 2.373, 0.032, 0.655, 0.259, 346.738, -18.542, 25.967],
        ),
        (
            false,
            [2.831, 2.01, 2.445, 3.065, 0.59, -0.009, 87.504, 8.326, 14.639],
        ),
        (
            false,
            [1.846, 1.102, 1.612, 3.06, 0.32, 0.225, 27.12, -11.444, -29.068],
        ),
        (
            false,
            [1.515, 1.221, 1.375, -2.862, 0.158, 0.898, 99.842, -3.774, -4.017],
        ),
        (
            false,
            [1.188, 0.859, 1.181, -3.001, 0.075, 0.996, 23.73, 1.37, 31.815],
        ),
    ],
    &[
        (
            false,
            [3.941, 3.222, 3.255, 0., 1.099, 0., 35.049, -0.777, 13.243],
        ),
        (
            false,
            [2.918, 2.056, 2.445, 0.64, 0.708, 0.32, 132.537, -0.402, -31.921],
        ),
        (
            false,
            [2.835, 2.099, 2.375, -0.862, 0.509, 0.296, 317.053, -30.966, 3.487],
        ),
        (
            false,
            [2.643, 2.21, 2.554, 3.455, 0.609, 0.607, 107.546, 14.591, 8.037],
        ),
        (
            false,
            [1.845, 1.388, 1.832, 3.83, 0.268, 0.021, 169.594, 16.198, 9.026],
        ),
        (
            false,
            [1.873, 1.266, 1.799, -3.05, 0.19, -0.122, 236.328, 0.334, 7.149],
        ),
        (
            false,
            [1.483, 0.806, 1.288, -3.53, 0.085, 0.196, 350.487, 10.599, 15.392],
        ),
    ],
];
/// The old mouth lintel rocks: whether a box, then size, place and turn.
const LINTELS: [&[Stone]; 3] = [
    &[
        (true, [17.927, 2.473, 3.335, 0., 1.6, 0., -1.373, 0., -0.544]),
        (
            false,
            [6.993, 3.793, 3.543, -7.794, 0.852, -0.177, 348.992, 7.557, 4.194],
        ),
        (
            false,
            [5.395, 2.262, 2.841, -9.226, 0.343, 0.224, 91.162, -8.392, -9.259],
        ),
        (
            false,
            [6.864, 3.321, 3.156, -3.897, 1.132, -0.15, 52.437, 6.212, -3.131],
        ),
        (
            false,
            [5.432, 2.824, 2.733, -2.302, 1.175, 0.48, 83.189, -36.14, 2.29],
        ),
        (
            false,
            [5.656, 2.486, 3.299, 0., 1.211, 0.067, 14.022, -10.503, 14.247],
        ),
        (
            false,
            [4.581, 1.927, 2.652, -1.232, 1.122, 0.783, 121.141, 4.94, 36.306],
        ),
        (
            false,
            [6.444, 3.524, 3.51, 3.897, 1.133, -0.279, 353.351, 6.361, 0.82],
        ),
        (
            false,
            [4.627, 2.444, 2.658, 4.8, 1.217, -0.141, 96.703, 19.515, 20.014],
        ),
        (
            false,
            [6.53, 3.744, 3.729, 7.794, 0.771, -0.086, 248.396, 7.886, -12.475],
        ),
        (
            false,
            [5.218, 2.19, 2.945, 8.43, 0.409, 0.455, 314.375, 32.8, 20.481],
        ),
    ],
    &[
        (true, [17.538, 2.498, 3.567, 0., 1.6, 0., -0.489, 0., 1.576]),
        (
            false,
            [5.07, 4.256, 3.472, -7.943, 0.973, 0.097, 227.932, 6.132, -6.028],
        ),
        (
            false,
            [4.048, 3.099, 2.974, -6.91, 0.566, -0.494, 202.628, -0.395, 15.333],
        ),
        (
            false,
            [5.125, 3.543, 4.106, -4.766, 0.976, 0.253, 255.314, -7.607, -12.11],
        ),
        (
            false,
            [3.525, 2.188, 2.767, -4.437, 0.618, 0.469, 207.161, 15.942, 25.85],
        ),
        (
            false,
            [5.903, 2.959, 3.844, -1.589, 1.209, -0.066, 31.229, 7.082, 2.743],
        ),
        (
            false,
            [4.677, 2.002, 3.135, -0.375, 0.99, -0.818, 175.6, -5.164, 37.78],
        ),
        (
            false,
            [4.937, 2.794, 3.67, 1.589, 1.112, 0.133, 189.011, 3.659, 13.047],
        ),
        (
            false,
            [3.898, 2.027, 2.634, 1.757, 0.766, 0.584, 55.028, -14.843, 5.001],
        ),
        (
            false,
            [5.261, 3.718, 3.297, 4.766, 1.112, 0.178, 283.766, -7.001, -10.49],
        ),
        (
            false,
            [3.444, 1.769, 2.104, 4.302, 1.195, -0.289, 41.778, 34.031, 3.891],
        ),
        (
            false,
            [5.34, 4.11, 3.408, 7.943, 0.827, 0.231, 243.351, -7.624, -10.446],
        ),
        (
            false,
            [4.484, 2.865, 2.868, 9.019, 0.744, 0.37, 235.431, 27.138, -32.396],
        ),
    ],
    &[
        (true, [19.093, 2.519, 3.019, 0., 1.6, 0., 2.97, 0., -0.696]),
        (
            false,
            [7.295, 3.66, 3.576, -8.301, 0.83, -0.141, 106.757, -6.337, -0.402],
        ),
        (
            false,
            [5.966, 2.337, 2.843, -6.866, 0.655, 0.196, 193.254, 13.886, 31.834],
        ),
        (
            false,
            [6.457, 3.506, 3.893, -4.151, 1.112, 0.134, 169.887, 8.153, -12.501],
        ),
        (
            false,
            [5.3, 2.36, 3.055, -4.577, 1.058, -0.096, 300.273, -16.564, -11.881],
        ),
        (
            false,
            [6.191, 2.431, 4.134, 0., 1.179, 0.254, 112.166, -14.837, -11.605],
        ),
        (
            false,
            [4.921, 1.833, 2.967, 0.201, 1.176, 0.925, 81.991, 11.903, -2.493],
        ),
        (
            false,
            [6.683, 3.296, 3.78, 4.151, 0.991, -0.211, 266.691, 8.412, 10.78],
        ),
        (
            false,
            [5.744, 2.023, 3.017, 3.802, 1.006, -0.378, 326.14, 2.743, 37.327],
        ),
        (
            false,
            [7.106, 3.884, 3.912, 8.301, 0.809, 0.183, 181.555, 7.148, -4.796],
        ),
        (
            false,
            [
                4.453, 2.225, 2.351, 6.931, 0.401, -0.201, 326.091, -34.887, -10.358,
            ],
        ),
    ],
];
/// The old mouth side rock rocks: whether a box, then size, place and turn.
const SIDE_ROCKS: [&[Stone]; 3] = [
    &[
        (false, [4.575, 6.46, 4.286, 0., 2.996, 0., 83.009, 14.093, 6.485]),
        (
            false,
            [3.318, 4.233, 3.268, -0.811, 2.561, -0.457, 2.961, 28.122, -28.894],
        ),
        (
            false,
            [3.087, 4.017, 3.041, -0.646, 2.112, 0.838, 96.085, 34.172, 19.375],
        ),
        (
            false,
            [2.745, 3.038, 3.163, 1.976, 1.348, -0.142, 221.705, 12.593, 4.349],
        ),
        (
            false,
            [1.754, 1.352, 2.016, 1.755, 1.234, 0.408, 19.356, 1.807, -30.121],
        ),
    ],
    &[
        (false, [3.681, 8.058, 4.111, 0., 3.63, 0., 243.991, -2.01, 2.923]),
        (
            false,
            [
                2.344, 3.475, 2.474, 0.696, 2.97, -0.193, 252.387, -35.792, -16.144,
            ],
        ),
        (
            false,
            [2.57, 4.726, 2.713, -0.276, 3.071, 0.449, 111.662, 37.311, -3.524],
        ),
        (
            false,
            [2.134, 3.693, 2.673, 1.658, 1.634, 0.413, 83.31, 5.113, -6.94],
        ),
        (
            false,
            [1.428, 2.235, 1.759, 2.005, 1.481, 0.064, 71.467, 7.999, 32.239],
        ),
    ],
    &[
        (false, [4.808, 7.858, 3.924, 0., 3.51, 0., 97.668, 4.923, -8.262]),
        (
            false,
            [3.89, 5.759, 3.013, 0.221, 2.468, -0.031, 337.856, 4.524, 11.358],
        ),
        (
            false,
            [3.104, 3.594, 2.405, -0.809, 2.896, 0.158, 30.936, 25.452, 16.026],
        ),
        (
            false,
            [2.854, 3.344, 2.612, 2.545, 1.58, -0.108, 202.043, -8.86, -5.246],
        ),
        (
            false,
            [2.121, 2.257, 1.917, 2.127, 1.001, -0.035, 222.306, 10.43, 19.114],
        ),
    ],
];
/// The old mine portals: post size, post x, post lean, cap size, cap x, cap turn.
const PORTALS: [Portal; 3] = [
    Portal {
        post: [12.133, 8.764, -1.242],
        cap: [19.059, -0.144, 12.783, 0.101],
        braced: false,
    },
    Portal {
        post: [11.742, 8.827, 0.919],
        cap: [19.312, -0.292, 12.392, -1.303],
        braced: false,
    },
    Portal {
        post: [12.195, 8.449, 0.747],
        cap: [19.119, 0.276, 12.845, -1.195],
        braced: true,
    },
];
