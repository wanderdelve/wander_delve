//! Flat shapes as structures draw them: outlines less what's cut from them, by Clipper, and the
//! prisms they stand as, flat tops and bottoms and sides all round.

use serde_json::Value;
use solidmesh_clipper::clipper6::{ClipType, Clipper, IntPoint, Path, PolyFillType, PolyTree, PolyType};

use crate::structures::faces::Faces;

/// Clipper's whole units in a foot.
const SCALE: f64 = 1000.0;

/// An outline and the holes in it, each a ring of [x, z] corners.
pub type Polygon = Vec<Vec<[f64; 2]>>;

fn path(points: &[[f64; 2]]) -> Path {
    points
        .iter()
        .map(|p| IntPoint::new((p[0] * SCALE).round() as i64, (p[1] * SCALE).round() as i64))
        .collect()
}

fn points(path: &Path) -> Vec<[f64; 2]> {
    path.iter()
        .map(|p| [p.x as f64 / SCALE, p.y as f64 / SCALE])
        .collect()
}

/// What of the outlines `areas` the outlines `cuts` don't cover, as polygons with their holes.
pub fn difference(areas: &[Vec<[f64; 2]>], cuts: &[Vec<[f64; 2]>]) -> Vec<Polygon> {
    clip(ClipType::Difference, areas, cuts)
}

/// What of the outlines `areas` the outlines `within` cover too, as polygons with their holes.
pub fn intersection(areas: &[Vec<[f64; 2]>], within: &[Vec<[f64; 2]>]) -> Vec<Polygon> {
    clip(ClipType::Intersection, areas, within)
}

/// Polygons' rings, outlines and holes alike, as `difference` and `intersection` take them.
pub fn rings(polygons: &[Polygon]) -> Vec<Vec<[f64; 2]>> {
    polygons.iter().flatten().cloned().collect()
}

fn clip(kind: ClipType, areas: &[Vec<[f64; 2]>], cuts: &[Vec<[f64; 2]>]) -> Vec<Polygon> {
    let mut c = Clipper::new();
    let subject: Vec<Path> = areas.iter().map(|a| path(a)).collect();
    let clip: Vec<Path> = cuts.iter().map(|a| path(a)).collect();
    let _ = c.add_paths(&subject, PolyType::Subject, true);
    let _ = c.add_paths(&clip, PolyType::Clip, true);
    let mut tree = PolyTree::new();
    let _ = c.execute_tree(kind, &mut tree, PolyFillType::NonZero, PolyFillType::NonZero);
    let mut out = Vec::new();
    fn outline(tree: &PolyTree, node: usize, out: &mut Vec<Polygon>) {
        let mut polygon = vec![points(tree.contour(node))];
        for &h in tree.childs(node) {
            polygon.push(points(tree.contour(h)));
            for &island in tree.childs(h) {
                outline(tree, island, out);
            }
        }
        out.push(polygon);
    }
    for &node in tree.childs(PolyTree::ROOT) {
        outline(&tree, node, &mut out);
    }
    out
}

/// Twice a ring's area, its sign the way round it goes.
pub fn twice_area(ring: &[[f64; 2]]) -> f64 {
    let mut area = 0.0;
    for (i, p) in ring.iter().enumerate() {
        let q = ring[(i + 1) % ring.len()];
        area += p[0] * q[1] - q[0] * p[1];
    }
    area
}

/// A polygon as triangles.
pub fn triangles(polygon: &Polygon) -> Vec<[[f64; 2]; 3]> {
    let flat: Vec<[f64; 2]> = polygon.iter().flatten().copied().collect();
    let coords: Vec<f64> = flat.iter().flat_map(|p| [p[0], p[1]]).collect();
    let mut holes = Vec::new();
    let mut start = polygon.first().map_or(0, Vec::len);
    for hole in polygon.iter().skip(1) {
        holes.push(start);
        start += hole.len();
    }
    let tris = earcutr::earcut(&coords, &holes, 2).unwrap_or_default();
    let (tris, _) = tris.as_chunks::<3>();
    tris.iter().map(|t| t.map(|n| flat[n])).collect()
}

/// Polygons from `top` down `depth`, wearing `surface`: flat top and bottom, the picture laid by
/// [x, z], and sides round the outline facing out and round each hole facing into it, laid by the
/// distance round and down from the top.
pub fn prism(faces: &mut Faces, surface: &Value, polygons: &[Polygon], top: f64, depth: f64) {
    prism_fine(faces, surface, polygons, top, depth, None);
}

/// A floor's top and a wall's sides are cut no longer than this, for their daylight,
pub const FINE_FT: f64 = 8.0;
/// where it differs this much or more across them.
pub const EVEN_DAY: f64 = 0.04;

/// Whether the day (`day_at(x, z)`) differs across the points, so a piece through them is cut
/// finer.
fn uneven(day_at: &dyn Fn(f64, f64) -> f64, points: &[[f64; 2]]) -> bool {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for &[x, z] in points {
        let d = day_at(x, z);
        (lo, hi) = (lo.min(d), hi.max(d));
    }
    hi - lo > EVEN_DAY
}

/// A triangle cut at its longest edge's middle till none is longer than FINE_FT, where the day
/// (`day_at(x, z)`) differs across it, as the old client's `finer` cuts it.
pub fn finer(tri: [[f64; 2]; 3], day_at: &dyn Fn(f64, f64) -> f64, out: &mut Vec<[[f64; 2]; 3]>) {
    let lengths = [0, 1, 2].map(|k| {
        let (a, b) = (tri[k], tri[(k + 1) % 3]);
        (b[0] - a[0]).hypot(b[1] - a[1])
    });
    // The first longest, as indexOf finds it.
    let longest = lengths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let k = lengths.iter().position(|&l| l == longest).unwrap_or(0);
    if lengths[k] <= FINE_FT {
        out.push(tri);
        return;
    }
    let centre = [
        (tri[0][0] + tri[1][0] + tri[2][0]) / 3.0,
        (tri[0][1] + tri[1][1] + tri[2][1]) / 3.0,
    ];
    let mid = |p: [f64; 2], q: [f64; 2]| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
    let looked = [
        tri[0],
        tri[1],
        tri[2],
        centre,
        mid(tri[0], tri[1]),
        mid(tri[1], tri[2]),
        mid(tri[2], tri[0]),
    ];
    if !uneven(day_at, &looked) {
        out.push(tri);
        return;
    }
    let (a, b, c) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
    let m = mid(a, b);
    finer([a, m, c], day_at, out);
    finer([m, b, c], day_at, out);
}

/// prism, its top cut finer where the day (`fine(x, z)`) differs across it.
pub fn prism_fine(
    faces: &mut Faces,
    surface: &Value,
    polygons: &[Polygon],
    top: f64,
    depth: f64,
    fine: Option<&dyn Fn(f64, f64) -> f64>,
) {
    slab_fine(faces, [surface, surface], polygons, top, depth, fine);
}

/// prism_fine, its underside wearing `under`: a floor's slab over a ceiling.
pub fn slab_fine(
    faces: &mut Faces,
    [surface, under]: [&Value; 2],
    polygons: &[Polygon],
    top: f64,
    depth: f64,
    fine: Option<&dyn Fn(f64, f64) -> f64>,
) {
    let bottom = top - depth;
    for rings in polygons {
        if rings.is_empty() || rings[0].len() < 3 {
            continue;
        }
        let tris = triangles(rings);
        // Its top and its bottom are a light face each.
        for (y, up) in [(top, 1.0), (bottom, -1.0)] {
            faces.face([0.0, y, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, up, 0.0]);
            let mut cut = Vec::new();
            for &p in &tris {
                match fine {
                    Some(day_at) if up > 0.0 => finer(p, day_at, &mut cut),
                    _ => cut.push(p),
                }
            }
            let worn = if up > 0.0 { surface } else { under };
            for p in cut {
                faces.tri(worn, p.map(|[x, z]| [x, y, z]), p, [0.0, up, 0.0]);
            }
            faces.end_face();
        }
        for (k, ring) in rings.iter().enumerate() {
            let sign = twice_area(ring).signum() * if k > 0 { -1.0 } else { 1.0 };
            let mut along = 0.0;
            for (i, &[x, z]) in ring.iter().enumerate() {
                let [nx, nz] = ring[(i + 1) % ring.len()];
                let length = (nx - x).hypot(nz - z);
                if length < 1e-9 {
                    continue;
                }
                let facing = [(nz - z) / length * sign, 0.0, -(nx - x) / length * sign];
                faces.quad(
                    surface,
                    [[x, top, z], [nx, top, nz], [nx, bottom, nz], [x, bottom, z]],
                    [
                        [along, 0.0],
                        [along + length, 0.0],
                        [along + length, -depth],
                        [along, -depth],
                    ],
                    facing,
                );
                along += length;
            }
        }
    }
}
