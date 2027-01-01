//! The primitives a built object's pieces are made of, each filling the box from -0.5 to 0.5 on
//! every axis, as triangles: the old client's (`render/builtMeshes.js` PRIMITIVES), made as
//! three.js makes them, corner for corner, so the two draw the same mesh. Round ones have 8 sides,
//! the play look's `facet`; `crude` ones, for far off, 6 and a sphere of 20 faces. An icosahedron
//! is always 20 faces, faceted, for pebbles, crags and flower heads. A dome is the top half of a
//! sphere on a flat floor, drawn smooth (`dome_normal`), for mushroom caps. A polygon is an outline
//! lying flat across the box's middle (`polygon`), for patches and lily pads. A rounded box is a box
//! whose edges and corners are rounded to a radius in feet (`rounded_box`), drawn smooth, for
//! cushions and mats.

use glam::DVec3;

/// Triangles, three corners each.
pub type Triangles = Vec<[DVec3; 3]>;

/// How many sides round pieces have, the play look's `facet`.
const SIDES: usize = 8;
/// And built crude, for far off.
const CRUDE_SIDES: usize = 6;

/// The kinds of piece that are primitives.
pub const TYPES: [&str; 11] = [
    "box",
    "wedge",
    "cylinder",
    "cone",
    "sphere",
    "pyramid",
    "tetrahedron",
    "dodecahedron",
    "icosahedron",
    "dome",
    "roundedBox",
];

/// How many sides a dome has round, and rows up.
const DOME_SIDES: usize = 8;
const DOME_ROWS: usize = 3;

/// How many facets a rounded box's rounded edges have, and built crude.
const ROUND_FACETS: usize = 2;
const CRUDE_ROUND_FACETS: usize = 1;

/// A type's primitive filling a unit box, a cylinder's top `taper` times its bottom, or None for
/// a type that isn't one. `crude` builds a round one with fewer faces. A rounded box is its plain
/// box here, since its rounding needs its size: `rounded_box` builds it.
pub fn primitive(kind: &str, taper: f64, crude: bool) -> Option<Triangles> {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    Some(match (kind, crude) {
        ("box" | "roundedBox", _) => cuboid(),
        ("wedge", _) => wedge(),
        ("cylinder", false) => cylinder(0.5 * taper, 0.5, SIDES),
        ("cylinder", true) => fitted(cylinder(0.5 * taper, 0.5, CRUDE_SIDES)),
        ("cone", false) => cylinder(0.0, 0.5, SIDES),
        ("cone", true) => fitted(cylinder(0.0, 0.5, CRUDE_SIDES)),
        ("sphere", false) => polyhedron(&icosahedron(), 0.5, 1),
        ("sphere", true) => fitted(polyhedron(&icosahedron(), 0.5, 0)),
        ("pyramid", _) => {
            let turn = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
            map(cylinder(0.0, half, 4), |p| turn * p)
        }
        ("tetrahedron", _) => {
            let k = DVec3::new(1.0 / (0.5 * 3f64.sqrt()), 1.0, 1.0 / 0.75);
            map(cylinder(0.0, 0.5, 3), |p| (p + DVec3::new(0.0, 0.0, -0.125)) * k)
        }
        ("dodecahedron", _) => fitted(polyhedron(&dodecahedron(), 0.5, 0)),
        ("icosahedron", _) => fitted(polyhedron(&icosahedron(), 0.5, 0)),
        ("dome", _) => dome(),
        _ => return None,
    })
}

fn map(t: Triangles, f: impl Fn(DVec3) -> DVec3) -> Triangles {
    t.into_iter().map(|tri| tri.map(&f)).collect()
}

/// Triangles from corners and the indices of each triangle's.
fn indexed(corners: &[DVec3], index: &[usize]) -> Triangles {
    index
        .chunks(3)
        .map(|t| [corners[t[0]], corners[t[1]], corners[t[2]]])
        .collect()
}

/// Scaled and moved to fill the box from -0.5 to 0.5 on every axis.
fn fitted(t: Triangles) -> Triangles {
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for p in t.iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let middle = (lo + hi) / 2.0;
    map(t, |p| (p - middle) / (hi - lo))
}

/// three.js's BoxGeometry(1, 1, 1): each face's two triangles, +x, -x, +y, -y, +z, -z.
fn cuboid() -> Triangles {
    let mut out = Vec::new();
    // u, v and w as axes, their directions, and which way w faces.
    let planes: [(usize, usize, usize, f64, f64, f64); 6] = [
        (2, 1, 0, -1.0, -1.0, 0.5),
        (2, 1, 0, 1.0, -1.0, -0.5),
        (0, 2, 1, 1.0, 1.0, 0.5),
        (0, 2, 1, 1.0, -1.0, -0.5),
        (0, 1, 2, 1.0, -1.0, 0.5),
        (0, 1, 2, -1.0, -1.0, -0.5),
    ];
    for (u, v, w, udir, vdir, depth) in planes {
        let mut corners = Vec::new();
        for iy in 0..2 {
            for ix in 0..2 {
                let mut c = [0.0; 3];
                c[u] = (ix as f64 - 0.5) * udir;
                c[v] = (iy as f64 - 0.5) * vdir;
                c[w] = depth;
                corners.push(DVec3::from_array(c));
            }
        }
        out.extend(indexed(&corners, &[0, 2, 1, 2, 3, 1]));
    }
    out
}

/// A triangular prism along x: full height at the back (-z), sloping down to the front (+z).
fn wedge() -> Triangles {
    let (b, f, t) = ([-0.5, -0.5], [-0.5, 0.5], [0.5, -0.5]);
    let v = |x: f64, [y, z]: [f64; 2]| DVec3::new(x, y, z);
    let (l, r) = (-0.5, 0.5);
    vec![
        [v(l, b), v(l, f), v(l, t)],
        [v(r, b), v(r, t), v(r, f)],
        [v(l, b), v(r, b), v(r, f)],
        [v(l, b), v(r, f), v(l, f)],
        [v(l, b), v(l, t), v(r, t)],
        [v(l, b), v(r, t), v(r, b)],
        [v(l, f), v(r, f), v(r, t)],
        [v(l, f), v(r, t), v(l, t)],
    ]
}

/// The top half of a sphere filling the unit box, its rim on the floor: DOME_ROWS rows of
/// DOME_SIDES up to a point at the top, and a flat floor under it.
fn dome() -> Triangles {
    let point = |side: usize, row: usize| {
        let (a, up) = (
            side as f64 / DOME_SIDES as f64 * std::f64::consts::TAU,
            row as f64 / DOME_ROWS as f64 * std::f64::consts::FRAC_PI_2,
        );
        DVec3::new(0.5 * up.cos() * a.sin(), up.sin() - 0.5, 0.5 * up.cos() * a.cos())
    };
    let mut out = Vec::new();
    for side in 0..DOME_SIDES {
        let next = side + 1;
        for row in 0..DOME_ROWS {
            let (a, b) = (point(side, row), point(next, row));
            let (c, d) = (point(side, row + 1), point(next, row + 1));
            out.push([a, b, d]);
            if row + 1 < DOME_ROWS {
                out.push([a, d, c]);
            }
        }
        out.push([point(next, 0), point(side, 0), DVec3::new(0.0, -0.5, 0.0)]);
    }
    out
}

/// A dome's corner's own normal, with the dome sized to `size`: square to its curve, or None on
/// its flat floor, whose triangles have all three corners on it.
pub fn dome_normal(corner: DVec3, triangle: &[DVec3; 3], size: DVec3) -> Option<DVec3> {
    if triangle.iter().all(|p| (p.y + 0.5).abs() < 1e-9) {
        return None;
    }
    // Out from the floor's middle, an ellipsoid's radii 0.5, 1 and 0.5 times the size.
    let radii = DVec3::new(0.5, 1.0, 0.5) * size;
    let from = (corner + DVec3::new(0.0, 0.5, 0.0)) * size;
    Some((from / (radii * radii)).normalize_or_zero())
}

/// A box `size` with its edges and corners rounded to `radius` feet, as triangles filling the unit
/// box: each corner pushed out `radius` from a box that much smaller, along its direction from it.
/// Each face is a grid whose rows run round its rounded edges in `ROUND_FACETS` steps, or
/// `CRUDE_ROUND_FACETS` built crude, either side of a flat middle. The radius is held to half the
/// smallest side; a radius of none is the plain box.
pub fn rounded_box(size: DVec3, radius: f64, crude: bool) -> Triangles {
    let radius = radius.min(size.min_element() / 2.0);
    if radius <= 0.0 || size.min_element() <= 0.0 {
        return cuboid();
    }
    let facets = if crude { CRUDE_ROUND_FACETS } else { ROUND_FACETS };
    let inner = size / 2.0 - radius;
    // Along a face, each row's place on a cube from -1 to 1 and which side of the flat middle it's
    // on: round the low edge, then round the high one.
    let rows: Vec<(f64, f64)> = (0..=facets)
        .map(|k| (k as f64 / facets as f64 - 1.0, -1.0))
        .chain((0..=facets).map(|k| (k as f64 / facets as f64, 1.0)))
        .collect();
    let corner = |axes: [usize; 3], w: f64, (cu, su): (f64, f64), (cv, sv): (f64, f64)| {
        let (mut on_cube, mut side) = ([0.0; 3], [0.0; 3]);
        (on_cube[axes[0]], side[axes[0]]) = (cu, su);
        (on_cube[axes[1]], side[axes[1]]) = (cv, sv);
        (on_cube[axes[2]], side[axes[2]]) = (w, w);
        let out = DVec3::from_array(on_cube).normalize();
        (DVec3::from_array(side) * inner + out * radius) / size
    };
    let mut out = Vec::new();
    // Each face's axes across and up it, and the one it faces along, right-handed out.
    for (axes, w) in [
        ([1, 2, 0], 1.0),
        ([2, 1, 0], -1.0),
        ([2, 0, 1], 1.0),
        ([0, 2, 1], -1.0),
        ([0, 1, 2], 1.0),
        ([1, 0, 2], -1.0),
    ] {
        for i in 0..rows.len() - 1 {
            for j in 0..rows.len() - 1 {
                let at = |a: usize, b: usize| corner(axes, w, rows[a], rows[b]);
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                out.push([a, b, c]);
                out.push([a, c, d]);
            }
        }
    }
    // A side no longer than twice the radius has no flat middle: its rows there meet.
    out.retain(|t| (t[1] - t[0]).cross(t[2] - t[0]).length_squared() > 1e-18);
    out
}

/// A rounded box's corner's own normal, the box sized to `size` with edges rounded to `radius`:
/// out from the nearest point of the box that much smaller, so square to its flat faces and
/// turning smoothly round its edges. None for the plain box a radius of none makes.
pub fn rounded_box_normal(corner: DVec3, size: DVec3, radius: f64) -> Option<DVec3> {
    let radius = radius.min(size.min_element() / 2.0);
    if radius <= 0.0 {
        return None;
    }
    let inner = size / 2.0 - radius;
    let p = corner * size;
    (p - p.clamp(-inner, inner)).try_normalize()
}

/// A flat outline lying across the unit box's middle, facing up: its corners in order either way
/// round, each [x, z] a share of the box's width and depth, filled by clipping off its corners one
/// at a time, so it may be any shape that doesn't cross itself. None for fewer than 3 corners.
pub fn polygon(outline: &[[f64; 2]]) -> Option<Triangles> {
    if outline.len() < 3 {
        return None;
    }
    // Seen from above, x east and z south: (x, -z) runs anticlockwise for a face up.
    let flat = |i: usize| glam::DVec2::new(outline[i][0], -outline[i][1]);
    let turn = |o: glam::DVec2, a: glam::DVec2, b: glam::DVec2| (a - o).perp_dot(b - o);
    let area: f64 = (0..outline.len())
        .map(|i| flat(i).perp_dot(flat((i + 1) % outline.len())))
        .sum();
    let mut left: Vec<usize> = (0..outline.len()).collect();
    if area < 0.0 {
        left.reverse();
    }
    let corner = |i: usize| DVec3::new(outline[i][0], 0.0, outline[i][1]);
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&k| {
            let (a, b, c) = (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
            let (pa, pb, pc) = (flat(a), flat(b), flat(c));
            turn(pa, pb, pc) > 1e-12
                && !left.iter().any(|&o| {
                    o != a
                        && o != b
                        && o != c
                        && turn(pa, pb, flat(o)) >= 0.0
                        && turn(pb, pc, flat(o)) >= 0.0
                        && turn(pc, pa, flat(o)) >= 0.0
                })
        });
        // An outline that crosses itself has no ear left: what's left is cut off as it is.
        let k = ear.unwrap_or(0);
        out.push([left[(k + n - 1) % n], left[k], left[(k + 1) % n]].map(corner));
        left.remove(k);
    }
    out.push([left[0], left[1], left[2]].map(corner));
    Some(out)
}

/// three.js's CylinderGeometry(top, bottom, 1, sides), closed: its side, then its top, then its
/// bottom, each cap only where its radius is over nothing.
pub(crate) fn cylinder(top: f64, bottom: f64, sides: usize) -> Triangles {
    let ring = |radius: f64, y: f64| -> Vec<DVec3> {
        (0..=sides)
            .map(|x| {
                let theta = x as f64 / sides as f64 * std::f64::consts::TAU;
                DVec3::new(radius * theta.sin(), y, radius * theta.cos())
            })
            .collect()
    };
    let mut corners = ring(top, 0.5);
    corners.extend(ring(bottom, -0.5));
    let row = sides + 1;
    let mut index = Vec::new();
    for x in 0..sides {
        let (a, b, c, d) = (x, row + x, row + x + 1, x + 1);
        if top > 0.0 {
            index.extend([a, b, d]);
        }
        if bottom > 0.0 {
            index.extend([b, c, d]);
        }
    }
    for (radius, sign) in [(top, 1.0), (bottom, -1.0)] {
        if radius <= 0.0 {
            continue;
        }
        let centre = corners.len();
        corners.extend((0..sides).map(|_| DVec3::new(0.0, 0.5 * sign, 0.0)));
        let edge = corners.len();
        corners.extend(ring(radius, 0.5 * sign));
        for x in 0..sides {
            let (c, i) = (centre + x, edge + x);
            if sign > 0.0 {
                index.extend([i, i + 1, c]);
            } else {
                index.extend([i + 1, i, c]);
            }
        }
    }
    indexed(&corners, &index)
}

/// three.js's PolyhedronGeometry: each face cut into `detail + 1` rows of triangles, every corner
/// pushed out to `radius`.
pub(crate) fn polyhedron(
    (corners, index): &(Vec<DVec3>, Vec<usize>),
    radius: f64,
    detail: usize,
) -> Triangles {
    let cols = detail + 1;
    let mut out = Vec::new();
    for t in index.chunks(3) {
        let (a, b, c) = (corners[t[0]], corners[t[1]], corners[t[2]]);
        let mut v: Vec<Vec<DVec3>> = Vec::new();
        for i in 0..=cols {
            let aj = a.lerp(c, i as f64 / cols as f64);
            let bj = b.lerp(c, i as f64 / cols as f64);
            let rows = cols - i;
            v.push(
                (0..=rows)
                    .map(|j| {
                        if j == 0 && i == cols {
                            aj
                        } else {
                            aj.lerp(bj, j as f64 / rows as f64)
                        }
                    })
                    .collect(),
            );
        }
        for i in 0..cols {
            for j in 0..2 * (cols - i) - 1 {
                let k = j / 2;
                out.push(if j % 2 == 0 {
                    [v[i][k + 1], v[i + 1][k], v[i][k]]
                } else {
                    [v[i][k + 1], v[i + 1][k + 1], v[i + 1][k]]
                });
            }
        }
    }
    map(out, |p| p.normalize() * radius)
}

pub(crate) fn icosahedron() -> (Vec<DVec3>, Vec<usize>) {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let c = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let index = vec![
        0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3,
        9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
    ];
    (c.iter().map(|p| DVec3::from_array(*p)).collect(), index)
}

pub(crate) fn dodecahedron() -> (Vec<DVec3>, Vec<usize>) {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let r = 1.0 / t;
    let c = [
        [-1.0, -1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, -1.0],
        [1.0, 1.0, 1.0],
        [0.0, -r, -t],
        [0.0, -r, t],
        [0.0, r, -t],
        [0.0, r, t],
        [-r, -t, 0.0],
        [-r, t, 0.0],
        [r, -t, 0.0],
        [r, t, 0.0],
        [-t, 0.0, -r],
        [t, 0.0, -r],
        [-t, 0.0, r],
        [t, 0.0, r],
    ];
    let index = vec![
        3, 11, 7, 3, 7, 15, 3, 15, 13, 7, 19, 17, 7, 17, 6, 7, 6, 15, 17, 4, 8, 17, 8, 10, 17, 10, 6, 8, 0,
        16, 8, 16, 2, 8, 2, 10, 0, 12, 1, 0, 1, 18, 0, 18, 16, 6, 10, 2, 6, 2, 13, 6, 13, 15, 2, 16, 18, 2,
        18, 3, 2, 3, 13, 18, 1, 9, 18, 9, 11, 18, 11, 3, 4, 14, 12, 4, 12, 0, 4, 0, 8, 11, 9, 5, 11, 5, 19,
        11, 19, 7, 19, 5, 14, 19, 14, 4, 19, 4, 17, 1, 12, 14, 1, 14, 5, 1, 5, 9,
    ];
    (c.iter().map(|p| DVec3::from_array(*p)).collect(), index)
}
