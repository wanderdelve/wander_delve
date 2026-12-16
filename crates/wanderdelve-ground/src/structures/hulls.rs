//! Ship hulls, as client/src/world/structures/hulls.js has them: the hull shapes a ship is built
//! in, offsets tables a package's `hulls` assets keep, and a hull's skin as flat triangles, walked
//! against as thick plates its planking's thickness deep.

use std::sync::Arc;

use serde::Deserialize;

use super::StructureLooks;
use crate::geom::{Vec3, cross3, dot3, sub3};

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct HullStation {
    x: f64,
    rake: f64,
    /// [y, half-width].
    points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct HullShape {
    id: String,
    name: String,
    scale: [f64; 2],
    pub(super) thickness: f64,
    stations: Vec<HullStation>,
}

/// A ship's hull: a shape at a scale, naming a hull shape among its looks, which it's given as
/// it's read. A ship whose shape isn't there has no hull.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureHull {
    pub shape: String,
    pub scale: Option<f64>,
    #[serde(skip)]
    pub(crate) found: Option<Arc<HullShape>>,
}

impl StructureHull {
    fn shape(&self) -> Option<&HullShape> {
        self.found.as_deref()
    }
}

/// How thick a hull's planking is: its shape's, or none for a shape this game hasn't got.
pub fn hull_thickness(h: &StructureHull) -> f64 {
    h.shape().map_or(0.0, |s| s.thickness)
}

/// How far under its anchor a hull's keel reaches, ft, a negative number: none for a shape this
/// game hasn't got.
pub fn hull_keel(h: &StructureHull) -> f64 {
    hull_stations(h)
        .into_iter()
        .flatten()
        .flatten()
        .map(|p| p[1])
        .fold(0.0, f64::min)
}

/// How big a hull is at its scale, ft: its keel and the top of its sheer are from its waterline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullSize {
    pub length: f64,
    pub beam: f64,
    pub keel: f64,
    pub top: f64,
}

impl StructureLooks {
    /// The hull shapes there are, each by its id and its name.
    pub fn hull_shapes(&self) -> impl Iterator<Item = (&str, &str)> {
        self.hulls.iter().map(|(id, h)| {
            let name = if h.name.is_empty() { id } else { &h.name };
            (id.as_str(), name.as_str())
        })
    }

    /// Hull shape `shape` at `scale`, held to the shape's bounds, or None for one there isn't.
    pub fn hull(&self, shape: &str, scale: f64) -> Option<StructureHull> {
        let found = self.hulls.get(shape)?.clone();
        let [lo, hi] = found.scale;
        Some(StructureHull {
            shape: shape.to_owned(),
            scale: Some(scale.max(lo).min(hi)),
            found: Some(found),
        })
    }
}

impl StructureHull {
    /// The least and the most its shape can be scaled.
    pub fn scales(&self) -> [f64; 2] {
        self.shape().map_or([1.0; 2], |s| s.scale)
    }

    pub fn size(&self) -> Option<HullSize> {
        let points: Vec<Vec3> = hull_stations(self)?.into_iter().flatten().collect();
        let most = |k: usize| points.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        let least = |k: usize| points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        (!points.is_empty()).then(|| HullSize {
            length: most(0) - least(0),
            beam: 2.0 * most(2),
            keel: least(1),
            top: most(1),
        })
    }

    /// Where a new ship's main deck goes: 5 ft under its sheer amidships, but a foot over its keel in
    /// a boat too small for that, on the whole foot.
    pub fn main_deck(&self) -> Option<f64> {
        let stations = hull_stations(self)?;
        let off = |s: &&Vec<Vec3>| s.first().map_or(f64::INFINITY, |p| p[0].abs());
        let middle = stations.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let sheer = middle.last()?[1];
        Some((self.size()?.keel + 1.0).max(sheer - 5.0).round() + 0.0)
    }

    /// A rectangle [x0, z0, x1, z1] on the foot round the whole of its shape at its biggest, for a
    /// deck to be cut from at any scale.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        let biggest = StructureHull {
            scale: Some(self.scales()[1]),
            ..self.clone()
        };
        let points: Vec<Vec3> = hull_stations(&biggest)?.into_iter().flatten().collect();
        let x0 = points.iter().map(|p| p[0]).reduce(f64::min)?.floor();
        let x1 = points.iter().map(|p| p[0]).reduce(f64::max)?.ceil();
        let wide = points.iter().map(|p| p[2]).reduce(f64::max)?.ceil();
        Some([x0, -wide, x1, wide])
    }

    /// Its inside at height `y` seen from above, as rings half its planking in from its skin, so a
    /// deck's edge meets the planking with no gap. There's more than one where its sheer dips under
    /// `y` between raised ends, and none over it or under its keel.
    pub fn outline(&self, y: f64) -> Vec<Vec<[f64; 2]>> {
        let inset = hull_thickness(self) / 2.0;
        let rings = starboard(self, y).into_iter().map(|run| {
            let side: Vec<[f64; 2]> = run.iter().map(|p| [p[0], (p[1] - inset).max(0.0)]).collect();
            let port = side.iter().rev().map(|p| [p[0], -p[1]]);
            let mut ring: Vec<[f64; 2]> = side.iter().copied().chain(port).collect();
            ring.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) <= 1e-6);
            ring
        });
        rings.filter(|r| r.len() >= 3).collect()
    }
}

/// A hull's starboard side cut at height `y`, as runs of [x, half-width] from stern to bow.
fn starboard(h: &StructureHull, y: f64) -> Vec<Vec<[f64; 2]>> {
    // Off any waterline, so the plane never runs through a corner.
    let y = y + 1e-7;
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-4;
    let stations = hull_stations(h).unwrap_or_default();
    let mut cuts: Vec<[[f64; 2]; 2]> = Vec::new();
    for (a, b) in stations.iter().zip(stations.iter().skip(1)) {
        for i in 0..a.len().min(b.len()).saturating_sub(1) {
            for tri in [[a[i], b[i], b[i + 1]], [a[i], b[i + 1], a[i + 1]]] {
                let ends: Vec<[f64; 2]> = (0..3)
                    .map(|k| (tri[k], tri[(k + 1) % 3]))
                    .filter(|(p, q)| (p[1] - y) * (q[1] - y) < 0.0)
                    .map(|(p, q)| {
                        let t = (y - p[1]) / (q[1] - p[1]);
                        [p[0] + t * (q[0] - p[0]), p[2] + t * (q[2] - p[2])]
                    })
                    .collect();
                if let [p, q] = ends[..]
                    && !near(p, q)
                {
                    cuts.push(if p[0] <= q[0] { [p, q] } else { [q, p] });
                }
            }
        }
    }
    let mut starts: Vec<usize> = (0..cuts.len())
        .filter(|&k| !cuts.iter().any(|c| near(c[1], cuts[k][0])))
        .collect();
    starts.sort_by(|&a, &b| cuts[a][0][0].total_cmp(&cuts[b][0][0]));
    let mut used = vec![false; cuts.len()];
    let mut runs = Vec::new();
    for start in starts {
        let mut run = vec![cuts[start][0]];
        let mut at = Some(start);
        while let Some(k) = at {
            used[k] = true;
            run.push(cuts[k][1]);
            at = (0..cuts.len()).find(|&n| !used[n] && near(cuts[n][0], cuts[k][1]));
        }
        runs.push(run);
    }
    runs
}

/// A hull's stations at its scale, held to its shape's bounds, each point [x, y, half-width] leaning
/// with its station's rake.
fn hull_stations(h: &StructureHull) -> Option<Vec<Vec<Vec3>>> {
    let shape = h.shape()?;
    let k = shape.scale[1].min(shape.scale[0].max(h.scale.unwrap_or(1.0)));
    Some(
        shape
            .stations
            .iter()
            .map(|s| {
                s.points
                    .iter()
                    .map(|p| [(s.x + s.rake * (p[0] - s.points[0][0])) * k, p[0] * k, p[1] * k])
                    .collect()
            })
            .collect(),
    )
}

/// A triangle wound so its front faces out, or None where it has no area.
fn facing(tri: [Vec3; 3], out: Vec3) -> Option<[Vec3; 3]> {
    let n = cross3(sub3(tri[1], tri[0]), sub3(tri[2], tri[0]));
    if dot3(n, n).sqrt() < 1e-6 {
        return None;
    }
    if dot3(n, out) < 0.0 {
        return Some([tri[0], tri[2], tri[1]]);
    }
    Some(tri)
}

/// A hull's skin as triangles facing out: its sides, its bottom and its transoms.
pub fn hull_facets(h: &StructureHull) -> Vec<[Vec3; 3]> {
    let Some(st) = hull_stations(h) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut add = |tri: [Vec3; 3], dir: Vec3| {
        if let Some(t) = facing(tri, dir) {
            out.push(t);
        }
    };
    for s in [1.0, -1.0] {
        let p = |q: Vec3| [q[0], q[1], s * q[2]];
        for k in 0..st.len().saturating_sub(1) {
            let (a, b) = (&st[k], &st[k + 1]);
            for i in 0..a.len().saturating_sub(1) {
                let (p0, p1, p2, p3) = (p(a[i]), p(b[i]), p(b[i + 1]), p(a[i + 1]));
                add([p0, p1, p2], [0.0, 0.0, s]);
                add([p0, p2, p3], [0.0, 0.0, s]);
            }
        }
    }
    for k in 0..st.len().saturating_sub(1) {
        let (a, b) = (st[k][0], st[k + 1][0]);
        add([[a[0], a[1], -a[2]], [b[0], b[1], -b[2]], b], [0.0, -1.0, 0.0]);
        add([[a[0], a[1], -a[2]], b, a], [0.0, -1.0, 0.0]);
    }
    for (end, dir) in [(&st[0], -1.0), (&st[st.len() - 1], 1.0)] {
        let mut ring = end.clone();
        ring.extend(end.iter().rev().map(|q| [q[0], q[1], -q[2]]));
        let (lo, hi) = (end[0], end[end.len() - 1]);
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, 0.0];
        for i in 0..ring.len() {
            add([mid, ring[i], ring[(i + 1) % ring.len()]], [dir, 0.0, 0.0]);
        }
    }
    out
}

/// One of a hull's facets as a solid: a plate half either side of points, the facet moved in half
/// its planking's thickness, facing n, in box [x0, y0, z0, x1, y1, z1].
#[derive(Debug, Clone)]
pub(super) struct PlanFacet {
    pub(super) points: [Vec3; 3],
    pub(super) n: Vec3,
    pub(super) half: f64,
    pub(super) box_: [f64; 6],
}

impl PlanFacet {
    pub(super) fn new(tri: [Vec3; 3], thickness: f64) -> PlanFacet {
        let n = cross3(sub3(tri[1], tri[0]), sub3(tri[2], tri[0]));
        let l = dot3(n, n).sqrt();
        let n = [n[0] / l, n[1] / l, n[2] / l];
        let half = thickness / 2.0;
        let mut f = PlanFacet {
            points: [[0.0; 3]; 3],
            n,
            half,
            box_: [
                f64::INFINITY,
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
        };
        for (k, p) in tri.iter().enumerate() {
            f.points[k] = [p[0] - n[0] * half, p[1] - n[1] * half, p[2] - n[2] * half];
            for i in 0..3 {
                f.box_[i] = f.box_[i].min(f.points[k][i] - half);
                f.box_[i + 3] = f.box_[i + 3].max(f.points[k][i] + half);
            }
        }
        f
    }

    /// How near the facet's solid comes to the upright line at (x, z) from ground to top, in feet
    /// across, or None where none of it is that high.
    pub(super) fn gap(&self, x: f64, z: f64, ground: f64, top: f64) -> Option<f64> {
        let part = clip_y(&self.points, ground - self.half, top + self.half);
        if part.is_empty() {
            return None;
        }
        let flat: Vec<[f64; 2]> = part.iter().map(|p| [p[0], p[2]]).collect();
        Some(0f64.max(gap_to_polygon(&flat, x, z) - self.half))
    }

    /// The top of the facet's solid over (x, z), where it's no steeper than steepest and over it.
    pub(super) fn top(&self, x: f64, z: f64, steepest: f64) -> Option<f64> {
        let [nx, ny, nz] = self.n;
        if ny.abs() < 1e-9 || nx.hypot(nz) / ny.abs() > steepest + 1e-9 {
            return None;
        }
        let p = &self.points;
        let flat = [[p[0][0], p[0][2]], [p[1][0], p[1][2]], [p[2][0], p[2][2]]];
        if gap_to_polygon(&flat, x, z) > 0.0 {
            return None;
        }
        let a = p[0];
        Some(a[1] - (nx * (x - a[0]) + nz * (z - a[2])) / ny + self.half / ny.abs())
    }

    /// Whether a point is inside the facet's solid.
    pub(super) fn holds(&self, p: Vec3) -> bool {
        let [a, b, c] = self.points;
        let d = dot3(self.n, sub3(p, a));
        if d.abs() > self.half {
            return false;
        }
        let q = [p[0] - self.n[0] * d, p[1] - self.n[1] * d, p[2] - self.n[2] * d];
        for e in [[a, b], [b, c], [c, a]] {
            if dot3(cross3(sub3(e[1], e[0]), sub3(q, e[0])), self.n) < -1e-9 {
                return false;
            }
        }
        true
    }
}

/// A polygon cut to the part from lo up to hi.
fn clip_y(poly: &[Vec3], lo: f64, hi: f64) -> Vec<Vec3> {
    fn keep(pts: &[Vec3], inside: impl Fn(Vec3) -> bool, at: f64) -> Vec<Vec3> {
        let mut out = Vec::new();
        for (i, &p) in pts.iter().enumerate() {
            let q = pts[(i + 1) % pts.len()];
            if inside(p) {
                out.push(p);
            }
            if inside(p) != inside(q) {
                let t = (at - p[1]) / (q[1] - p[1]);
                out.push([p[0] + t * (q[0] - p[0]), at, p[2] + t * (q[2] - p[2])]);
            }
        }
        out
    }
    let above = keep(poly, |p| p[1] >= lo, lo);
    if above.is_empty() {
        return Vec::new();
    }
    keep(&above, |p| p[1] <= hi, hi)
}

/// How far (x, z) is from a convex polygon seen from above: 0 inside it.
fn gap_to_polygon(poly: &[[f64; 2]], x: f64, z: f64) -> f64 {
    let (mut area, mut pos, mut neg) = (0.0, false, false);
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        area += a[0] * b[1] - b[0] * a[1];
        let c = (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
        pos = pos || c > 1e-12;
        neg = neg || c < -1e-12;
    }
    if f64::abs(area) > 1e-9 && (!pos || !neg) {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let (mut t, l) = (0.0, dx * dx + dz * dz);
        if l > 0.0 {
            t = 0f64.max(1f64.min(((x - a[0]) * dx + (z - a[1]) * dz) / l));
        }
        best = best.min((x - a[0] - t * dx).hypot(z - a[1] - t * dz));
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hull_facets_match_the_clients() {
        // The client's hullFacets gives the carrack at scale 1 as many triangles (hulls.test.js).
        const CARRACK_FACETS: usize = 483;
        let hull = StructureHull {
            shape: "carrack".into(),
            scale: Some(1.0),
            found: crate::structures::StructureLooks::stock()
                .hulls
                .get("carrack")
                .cloned(),
        };
        assert_eq!(hull_facets(&hull).len(), CARRACK_FACETS);
    }
}

#[cfg(test)]
mod keel_tests {
    use super::{StructureHull, hull_keel};
    use crate::structures::StructureLooks;

    fn hull(shape: &str, scale: f64) -> StructureHull {
        StructureHull {
            shape: shape.to_string(),
            scale: Some(scale),
            found: StructureLooks::stock().hulls.get(shape).cloned(),
        }
    }

    #[test]
    fn a_hulls_keel_reaches_under_its_anchor_by_its_scale() {
        assert_eq!(hull_keel(&hull("carrack", 1.0)), -14.0);
        assert!((hull_keel(&hull("carrack", 1.5)) + 21.0).abs() < 1e-9);
        assert_eq!(hull_keel(&hull("nothing", 1.0)), 0.0);
    }
}
