//! Flat outlines: what of some the others cut away or cover, by Clipper, and which way round a ring
//! goes and what it holds. Structures are drawn from them, and floors drafted and shaped by them.

use solidmesh_clipper::clipper6::{ClipType, Clipper, IntPoint, Path, PolyFillType, PolyTree, PolyType};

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

/// Whether a point is inside a ring of corners.
pub fn in_polygon(points: &[[f64; 2]], [x, z]: [f64; 2]) -> bool {
    let mut inside = false;
    let mut m = points.len().wrapping_sub(1);
    for (n, &[ax, az]) in points.iter().enumerate() {
        let [bx, bz] = points[m];
        if (az > z) != (bz > z) && x < ax + (z - az) * (bx - ax) / (bz - az) {
            inside = !inside;
        }
        m = n;
    }
    inside
}

/// The way a quarter turn left of [dx, dz].
pub fn left_of([dx, dz]: [f64; 2]) -> [f64; 2] {
    [dz, -dx]
}
