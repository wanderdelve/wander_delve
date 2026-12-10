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

/// Polygons from `top` down `depth`, wearing `surface`: flat top and bottom, the picture laid by
/// [x, z], and sides round the outline facing out and round each hole facing into it, laid by the
/// distance round and down from the top.
pub fn prism(faces: &mut Faces, surface: &Value, polygons: &[Polygon], top: f64, depth: f64) {
    let bottom = top - depth;
    for rings in polygons {
        if rings.is_empty() || rings[0].len() < 3 {
            continue;
        }
        let flat: Vec<[f64; 2]> = rings.iter().flatten().copied().collect();
        let coords: Vec<f64> = flat.iter().flat_map(|p| [p[0], p[1]]).collect();
        let mut holes = Vec::new();
        let mut start = rings[0].len();
        for hole in &rings[1..] {
            holes.push(start);
            start += hole.len();
        }
        let tris = earcutr::earcut(&coords, &holes, 2).unwrap_or_default();
        // Its top and its bottom are a light face each.
        for (y, up) in [(top, 1.0), (bottom, -1.0)] {
            faces.face([0.0, y, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, up, 0.0]);
            for t in tris.as_chunks::<3>().0 {
                let p = [flat[t[0]], flat[t[1]], flat[t[2]]];
                faces.tri(surface, p.map(|[x, z]| [x, y, z]), p, [0.0, up, 0.0]);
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
