//! Clutter's shapes, as the old client's `render/clutterMeshes.js` makes them: each about 1 ft
//! tall, or 1 ft across for flat ones, standing on y = 0, which each instance scales, turns and
//! colours. Some shapes have several variants. Ferns' fronds wear a picture of leaflets
//! (`frond_picture`), cut out where it's clear. Vines are drawn upward, as they're turned to hang.

use std::f64::consts::{PI, TAU};

use glam::{DQuat, DVec3};

use crate::objects::primitives::{Triangles, cylinder, dodecahedron, icosahedron, polyhedron};

/// A shape's triangles, three corners each, with each corner's normal, and where it is on the
/// frond picture, or [-1, -1] for shapes that don't wear it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
}

impl Shape {
    /// Triangles, each corner with its face's normal.
    fn flat(t: &Triangles) -> Shape {
        let mut shape = Shape::default();
        for [a, b, c] in t {
            let n = (*c - *b).cross(*a - *b).normalize_or_zero();
            for p in [a, b, c] {
                shape.push(*p, n, [-1.0, -1.0]);
            }
        }
        shape
    }

    /// Triangles, each corner's normal worked out from it by `normal`.
    fn smooth(t: &Triangles, normal: impl Fn(DVec3) -> DVec3) -> Shape {
        let mut shape = Shape::default();
        for p in t.iter().flatten() {
            shape.push(*p, normal(*p), [-1.0, -1.0]);
        }
        shape
    }

    fn push(&mut self, p: DVec3, n: DVec3, uv: [f32; 2]) {
        self.positions.push(p.as_vec3().to_array());
        self.normals.push(n.as_vec3().to_array());
        self.uvs.push(uv);
    }

    fn join(shapes: impl IntoIterator<Item = Shape>) -> Shape {
        let mut out = Shape::default();
        for s in shapes {
            out.positions.extend(s.positions);
            out.normals.extend(s.normals);
            out.uvs.extend(s.uvs);
        }
        out
    }
}

/// A steady random sequence, as the old client's `random(seed)`.
fn random(seed: u32) -> impl FnMut() -> f64 {
    let mut s = f64::from(seed) * 9301.0 + 49297.0;
    move || {
        s = (s * 9301.0 + 49297.0) % 233_280.0;
        s / 233_280.0
    }
}

fn moved(t: Triangles, f: impl Fn(DVec3) -> DVec3) -> Triangles {
    t.into_iter().map(|c| c.map(&f)).collect()
}

/// A cylinder `height` tall, as three.js's CylinderGeometry makes it.
fn tube(top: f64, bottom: f64, height: f64, sides: usize) -> Triangles {
    moved(cylinder(top, bottom, sides), |p| {
        DVec3::new(p.x, p.y * height, p.z)
    })
}

/// Blades fanned out round a point: `count` of them, each `width` wide at its foot, reaching a
/// height in `height`, leaning out by `lean`, bent over in `segments`.
#[allow(clippy::too_many_arguments)]
fn blades(
    count: usize,
    width: f64,
    height: [f64; 2],
    lean: f64,
    segments: usize,
    spread: f64,
    seed: u32,
) -> Triangles {
    let mut rand = random(seed);
    let mut out = Vec::new();
    for b in 0..count {
        let angle = b as f64 / count as f64 * TAU + rand() * 0.8;
        let top = height[0] + (height[1] - height[0]) * rand();
        let (dx, dz) = (angle.cos(), angle.sin());
        let (sx, sz) = (-dz * width * 0.5, dx * width * 0.5);
        let base = DVec3::new(dx * spread * rand(), 0.0, dz * spread * rand());
        let side = DVec3::new(sx, 0.0, sz);
        let (mut left, mut right) = (base - side, base + side);
        for s in 1..=segments {
            let t = s as f64 / segments as f64;
            let out_by = lean * t * t * top;
            let narrow = 1.0 - t;
            let c = DVec3::new(base.x + dx * out_by, top * t, base.z + dz * out_by);
            let (next_left, next_right) = (c - side * narrow, c + side * narrow);
            out.push([left, right, next_right]);
            out.push([left, next_right, next_left]);
            (left, right) = (next_left, next_right);
        }
    }
    out
}

/// A fern: `count` fronds round a point, each a strip rising at a slant and drooping toward its
/// tip, wearing the leaflets picture: fronds about 1 long, standing about 0.6 tall.
fn fronds(count: usize, seed: u32) -> Shape {
    const SEGMENTS: usize = 6;
    let mut rand = random(seed);
    let mut out = Shape::default();
    for f in 0..count {
        let angle = f as f64 / count as f64 * TAU + rand() * 0.6;
        let (dx, dz) = (angle.cos(), angle.sin());
        let length = 0.65 + 0.35 * rand();
        let rise = 1.3 - 0.25 * rand();
        let droop = 0.9 + 0.4 * rand();
        let half = 0.17 * length;
        let mut corners = Vec::new();
        let mut uvs = Vec::new();
        let mut at = DVec3::new(dx * 0.03, 0.0, dz * 0.03);
        for s in 0..=SEGMENTS {
            let t = s as f64 / SEGMENTS as f64;
            corners.push(at + DVec3::new(-dz * half, 0.0, dx * half));
            corners.push(at + DVec3::new(dz * half, 0.0, -dx * half));
            uvs.extend([[0.0, t as f32], [1.0, t as f32]]);
            let pitch = rise - droop * t;
            let step = length / SEGMENTS as f64;
            at += DVec3::new(
                dx * pitch.cos() * step,
                pitch.sin() * step,
                dz * pitch.cos() * step,
            );
        }
        let mut index = Vec::new();
        for s in 0..SEGMENTS {
            let v = s * 2;
            index.extend([v, v + 1, v + 2, v + 1, v + 3, v + 2]);
        }
        // Each corner's normal, its faces' summed, as three.js's computeVertexNormals.
        let mut normals = vec![DVec3::ZERO; corners.len()];
        for t in index.chunks(3) {
            let (a, b, c) = (corners[t[0]], corners[t[1]], corners[t[2]]);
            let n = (c - b).cross(a - b);
            for &k in t {
                normals[k] += n;
            }
        }
        for &k in &index {
            out.push(corners[k], normals[k].normalize_or_zero(), uvs[k]);
        }
    }
    out
}

/// three.js's SphereGeometry(radius, across, down, 0, 2π, 0, π/2): the top half.
fn dome(radius: f64, across: usize, down: usize) -> Triangles {
    let theta_end = PI / 2.0;
    let grid: Vec<Vec<DVec3>> = (0..=down)
        .map(|iy| {
            let v = iy as f64 / down as f64;
            (0..=across)
                .map(|ix| {
                    let u = ix as f64 / across as f64;
                    let (phi, theta) = (u * TAU, v * theta_end);
                    DVec3::new(
                        -radius * phi.cos() * theta.sin(),
                        radius * theta.cos(),
                        radius * phi.sin() * theta.sin(),
                    )
                })
                .collect()
        })
        .collect();
    let mut out = Vec::new();
    for iy in 0..down {
        for ix in 0..across {
            let (a, b) = (grid[iy][ix + 1], grid[iy][ix]);
            let (c, d) = (grid[iy + 1][ix], grid[iy + 1][ix + 1]);
            if iy != 0 {
                out.push([a, b, d]);
            }
            out.push([b, c, d]);
        }
    }
    out
}

/// A ragged flat ring of `sides` points lying on y = `lift`, filled from its middle.
fn patch(sides: usize, lift: f64, seed: u32) -> Triangles {
    let mut rand = random(seed);
    let ring: Vec<DVec3> = (0..sides)
        .map(|i| {
            let a = i as f64 / sides as f64 * TAU;
            let r = 0.5 * (0.7 + 0.3 * rand());
            // Drawn in x and y, then laid flat: y becomes -z.
            DVec3::new(a.cos() * r, lift, -(a.sin() * r))
        })
        .collect();
    let middle = DVec3::new(0.0, lift, 0.0);
    (0..sides)
        .map(|i| [middle, ring[i], ring[(i + 1) % sides]])
        .collect()
}

/// A thin cone from `a` to `b`, `radius` at its foot.
fn cylinder_between(a: DVec3, b: DVec3, radius: f64) -> Triangles {
    let length = a.distance(b);
    let turn = DQuat::from_rotation_arc(DVec3::Y, (b - a).normalize());
    moved(tube(radius * 0.3, radius, length, 4), |p| {
        turn * (p + DVec3::new(0.0, length / 2.0, 0.0)) + a
    })
}

/// The point `t` (0 to 1) along a centripetal Catmull-Rom curve through `points`, its ends carried
/// on straight, as three.js's CatmullRomCurve3 has it.
fn catmull_rom(points: &[DVec3], t: f64) -> DVec3 {
    let n = points.len();
    let at = t * (n - 1) as f64;
    let i = (at.floor() as usize).min(n - 2);
    let w = at - i as f64;
    let p1 = points[i];
    let p2 = points[i + 1];
    let p0 = if i > 0 { points[i - 1] } else { p1 * 2.0 - p2 };
    let p3 = if i + 2 < n { points[i + 2] } else { p2 * 2.0 - p1 };
    let gap = |a: DVec3, b: DVec3| {
        let d = a.distance_squared(b).powf(0.25);
        if d < 1e-4 { 1.0 } else { d }
    };
    let (mut d0, d1, mut d2) = (gap(p0, p1), gap(p1, p2), gap(p2, p3));
    if d1 < 1e-4 {
        d0 = 1.0;
        d2 = 1.0;
    }
    // Hermite tangents scaled to the middle span.
    let t1 = ((p1 - p0) / d0 - (p2 - p0) / (d0 + d1) + (p2 - p1) / d1) * d1;
    let t2 = ((p2 - p1) / d1 - (p3 - p1) / (d1 + d2) + (p3 - p2) / d2) * d1;
    let (w2, w3) = (w * w, w * w * w);
    p1 * (2.0 * w3 - 3.0 * w2 + 1.0) + t1 * (w3 - 2.0 * w2 + w) + p2 * (-2.0 * w3 + 3.0 * w2) + t2 * (w3 - w2)
}

/// A vine along `points`, about 1 ft long: a thin stem with small leaves along it, turned every
/// which way.
fn vine_along(points: &[DVec3], seed: u32) -> Shape {
    const SEGMENTS: usize = 16;
    const SIDES: usize = 4;
    const RADIUS: f64 = 0.012;
    let along: Vec<DVec3> = (0..=SEGMENTS)
        .map(|k| catmull_rom(points, k as f64 / SEGMENTS as f64))
        .collect();
    // A ring round each point, square to the stem, its sides' normals pointing out.
    let rings: Vec<Vec<(DVec3, DVec3)>> = (0..=SEGMENTS)
        .map(|k| {
            let ahead = (along[(k + 1).min(SEGMENTS)] - along[k.saturating_sub(1)]).normalize_or(DVec3::Y);
            let side = ahead.any_orthonormal_vector();
            let other = ahead.cross(side);
            (0..=SIDES)
                .map(|s| {
                    let a = s as f64 / SIDES as f64 * TAU;
                    let n = side * a.cos() + other * a.sin();
                    (along[k] + n * RADIUS, n)
                })
                .collect()
        })
        .collect();
    let mut stem = Shape::default();
    for k in 0..SEGMENTS {
        for s in 0..SIDES {
            let [a, b, c, d] = [rings[k][s], rings[k + 1][s], rings[k + 1][s + 1], rings[k][s + 1]];
            for (p, n) in [a, b, d, b, c, d] {
                stem.push(p, n, [-1.0, -1.0]);
            }
        }
    }
    let mut rand = random(seed);
    let mut leaves: Triangles = Vec::new();
    let mut t = 0.04;
    while t < 1.0 {
        let (x, y, z) = (rand() * PI, rand() * TAU, rand() * PI);
        let turn = DQuat::from_rotation_z(z) * DQuat::from_rotation_y(y) * DQuat::from_rotation_x(x);
        let middle = catmull_rom(points, t);
        let (w, h) = (0.03, 0.02);
        let corner = |cx: f64, cy: f64| turn * DVec3::new(cx, cy, 0.0) + middle;
        let [a, b, c, d] = [corner(-w, -h), corner(w, -h), corner(w, h), corner(-w, h)];
        leaves.push([a, b, c]);
        leaves.push([a, c, d]);
        t += 0.05 + rand() * 0.04;
    }
    Shape::join([stem, Shape::flat(&leaves)])
}

/// A vine hanging in a loop between two points 1 ft apart, drawn upward, as it's turned to hang.
fn vine_loop(seed: u32) -> Shape {
    let mut rand = random(seed);
    let sag = 0.4 + rand() * 0.3;
    let points: Vec<DVec3> = [-0.5, -0.25, 0.0, 0.25, 0.5]
        .map(|x: f64| DVec3::new(x, sag * (1.0 - 4.0 * x * x), (rand() - 0.5) * 0.12))
        .to_vec();
    vine_along(&points, seed)
}

/// A strand of vine 1 ft long, swaying a little, drawn upward, as it's turned to hang.
fn vine_strand(seed: u32) -> Shape {
    let mut rand = random(seed);
    let points: Vec<DVec3> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .map(|y: f64| DVec3::new((rand() - 0.5) * 0.12 * y, y, (rand() - 0.5) * 0.12 * y))
        .to_vec();
    vine_along(&points, seed)
}

/// Copies of `t` at each point, scaled by each's size.
fn at(t: &Triangles, points: &[[f64; 4]]) -> Triangles {
    points
        .iter()
        .flat_map(|&[x, y, z, s]| moved(t.clone(), |p| p * s + DVec3::new(x, y, z)))
        .collect()
}

const STALK_TOPS: [[f64; 4]; 3] = [
    [0.0, 0.55, 0.0, 1.0],
    [0.15, 0.4, 0.08, 0.8],
    [-0.1, 0.32, -0.12, 0.7],
];
const REED_TOPS: [[f64; 4]; 2] = [[0.05, 0.92, 0.02, 1.0], [-0.08, 0.85, 0.06, 1.0]];

fn thistle_tips() -> Vec<[f64; 4]> {
    [0.2f64, 1.9, 3.6, 5.2]
        .iter()
        .enumerate()
        .map(|(i, a)| [a.cos() * 0.25, 0.75 + 0.08 * i as f64, a.sin() * 0.25, 1.0])
        .collect()
}

fn stems() -> Triangles {
    blades(3, 0.04, [0.75, 1.0], 0.15, 2, 0.08, 2)
}

/// A shape's variants, or none for one it doesn't make.
pub fn variants(name: &str) -> Vec<Shape> {
    let ico = |r: f64, detail: usize| polyhedron(&icosahedron(), r, detail);
    let dodeca = |r: f64| polyhedron(&dodecahedron(), r, 0);
    let scaled = |t: Triangles, s: DVec3, lift: f64| moved(t, move |p| p * s + DVec3::new(0.0, lift, 0.0));
    let flat = |t: Triangles| vec![Shape::flat(&t)];
    match name {
        "tuft" => flat(blades(9, 0.12, [0.7, 1.0], 0.3, 2, 0.12, 1)),
        "stems" => flat(stems()),
        "blooms" => {
            // A flower head on the tip of each stem: each blade's last corner.
            let s = stems();
            let tips: Vec<[f64; 4]> = (0..3)
                .map(|b| {
                    let tip = s[(b + 1) * 4 - 1][2];
                    [tip.x, tip.y, tip.z, 1.0]
                })
                .collect();
            flat(at(&ico(0.09, 0), &tips))
        }
        "pebble" => flat(scaled(ico(0.5, 0), DVec3::new(1.0, 0.45, 0.8), 0.12)),
        "stone" => flat(scaled(dodeca(0.55), DVec3::new(1.0, 0.9, 0.8), 0.35)),
        "crag" => vec![
            Shape::flat(&moved(dodeca(0.5), |p| {
                DQuat::from_rotation_y(0.4) * (p * DVec3::new(1.0, 0.6, 0.75)) + DVec3::new(0.0, 0.12, 0.0)
            })),
            Shape::flat(&scaled(ico(0.5, 0), DVec3::new(0.8, 0.75, 0.6), 0.15)),
        ],
        "bush" => {
            let s = DVec3::new(1.0, 0.8, 1.0);
            let t = ico(0.5, 1);
            // Its normals are its corners' own, out from its middle, scaled with it.
            let normals: Vec<DVec3> = t
                .iter()
                .flatten()
                .map(|p| (p.normalize() / s).normalize())
                .collect();
            let mut shape = Shape::smooth(&scaled(t, s, 0.38), |_| DVec3::Y);
            shape.normals = normals.iter().map(|n| n.as_vec3().to_array()).collect();
            vec![shape]
        }
        "fern" => [3, 4, 5, 6]
            .map(|seed| fronds(6 + (seed % 3) as usize, seed))
            .to_vec(),
        "stalks" => flat(
            STALK_TOPS
                .iter()
                .flat_map(|&[x, y, z, s]| {
                    moved(tube(0.035, 0.05, y, 5), move |p| {
                        DVec3::new((p.x + x) * s, p.y + y / 2.0, (p.z + z) * s)
                    })
                })
                .collect(),
        ),
        "caps" => {
            let tops: Vec<[f64; 4]> = STALK_TOPS
                .iter()
                .map(|&[x, y, z, s]| [x * s, y, z * s, s])
                .collect();
            let mut shapes = Vec::new();
            for &[x, y, z, s] in &tops {
                let half = moved(dome(0.16, 8, 4), |p| p * s + DVec3::new(x, y, z));
                let middle = DVec3::new(x, y, z);
                shapes.push(Shape::smooth(&half, |p| (p - middle).normalize_or_zero()));
            }
            vec![Shape::join(shapes)]
        }
        "patch" => flat(patch(9, 0.04, 4)),
        "twig" => flat(moved(tube(0.025, 0.035, 1.0, 4), |p| {
            DQuat::from_rotation_z(PI / 2.0) * p + DVec3::new(0.0, 0.04, 0.0)
        })),
        "thistle" => flat(
            thistle_tips()
                .iter()
                .flat_map(|&[x, y, z, _]| cylinder_between(DVec3::ZERO, DVec3::new(x, y, z), 0.04))
                .collect(),
        ),
        "thistleDots" => flat(at(&ico(0.07, 0), &thistle_tips())),
        "reeds" => flat(blades(8, 0.05, [0.6, 1.0], 0.12, 3, 0.15, 5)),
        "cattails" => flat(at(&tube(0.035, 0.035, 0.14, 6), &REED_TOPS)),
        "lily" => {
            let (start, sweep, segments) = (0.3, TAU - 0.6, 12);
            let point = |s: usize| {
                let a = start + s as f64 / segments as f64 * sweep;
                DVec3::new(0.5 * a.cos(), 0.05, -(0.5 * a.sin()))
            };
            let middle = DVec3::new(0.0, 0.05, 0.0);
            flat((1..=segments).map(|i| [point(i - 1), point(i), middle]).collect())
        }
        "lilyFlower" => flat(moved(tube(0.0, 0.1, 0.1, 6), |p| p + DVec3::new(0.1, 0.1, 0.05))),
        "shell" => flat(moved(tube(0.0, 0.5, 0.3, 7), |p| {
            p * DVec3::new(1.0, 1.0, 0.7) + DVec3::new(0.0, 0.1, 0.0)
        })),
        "log" => flat(moved(tube(0.1, 0.13, 1.0, 6), |p| {
            DQuat::from_rotation_z(PI / 2.0) * p + DVec3::new(0.0, 0.1, 0.0)
        })),
        "weed" => flat(blades(5, 0.1, [0.6, 1.0], 0.25, 4, 0.2, 6)),
        "vineLoop" => [7, 8, 9].map(vine_loop).to_vec(),
        "vine" => [10, 11, 12].map(vine_strand).to_vec(),
        _ => Vec::new(),
    }
}

/// Whether a shape's drawn faceted, as stones are.
pub fn solid(name: &str) -> bool {
    matches!(name, "stone" | "pebble" | "crag")
}

/// The frond picture's size.
pub const FROND_W: u32 = 128;
pub const FROND_H: u32 = 512;

/// A fern frond's leaflets, white on clear so each instance's colour tints them, RGBA, row by
/// row from the top: a stem up the middle and pairs of narrow leaflets angled toward the tip,
/// longest a third of the way up, as the old client paints them. Across the picture is across
/// the frond; its foot is at the bottom.
pub fn frond_picture() -> Vec<u8> {
    let (w, h) = (f64::from(FROND_W), f64::from(FROND_H));
    let mut pixels = vec![0u8; (FROND_W * FROND_H * 4) as usize];
    let mut fill = |polygon: &[(f64, f64)], shade: u8| {
        for y in 0..FROND_H {
            let py = f64::from(y) + 0.5;
            // Where the polygon's edges cross this row, filled between pairs.
            let mut cross: Vec<f64> = Vec::new();
            for k in 0..polygon.len() {
                let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
                if (a.1 <= py) != (b.1 <= py) {
                    cross.push(a.0 + (py - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            cross.sort_by(f64::total_cmp);
            for pair in cross.chunks(2) {
                let [from, to] = [pair[0], pair[pair.len() - 1]];
                for x in 0..FROND_W {
                    let px = f64::from(x) + 0.5;
                    if px >= from && px < to {
                        let k = ((y * FROND_W + x) * 4) as usize;
                        pixels[k..k + 4].copy_from_slice(&[shade, shade, shade, 255]);
                    }
                }
            }
        }
    };
    let mid = w / 2.0;
    fill(
        &[(mid - 2.0, 4.0), (mid + 2.0, 4.0), (mid + 2.0, h), (mid - 2.0, h)],
        0xd8,
    );
    let curve = |from: (f64, f64), via: (f64, f64), to: (f64, f64), out: &mut Vec<(f64, f64)>| {
        for s in 1..=16 {
            let t = f64::from(s) / 16.0;
            let u = 1.0 - t;
            out.push((
                u * u * from.0 + 2.0 * u * t * via.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * via.1 + t * t * to.1,
            ));
        }
    };
    let mut rand = random(11);
    const PAIRS: usize = 22;
    for p in 0..PAIRS {
        let t = (p as f64 + 0.5) / PAIRS as f64;
        let y = h * (1.0 - t);
        let reach = (w / 2.0 - 4.0) * (1.6 * (PI * (t * 1.25 + 0.05).min(1.0)).sin()).min(1.0);
        for side in [-1.0, 1.0] {
            let shade = 200 + (rand() * 55.0).floor() as u8;
            let tip = (mid + side * reach, y - reach * 0.45);
            let width = 5.0 + 4.0 * (1.0 - t);
            let start = (mid, y + width);
            let mut polygon = vec![start];
            curve(
                start,
                (mid + side * reach * 0.5, y - reach * 0.1 + width),
                tip,
                &mut polygon,
            );
            curve(
                tip,
                (mid + side * reach * 0.5, y - reach * 0.3 - width),
                (mid, y - width),
                &mut polygon,
            );
            fill(&polygon, shade);
        }
    }
    pixels
}
