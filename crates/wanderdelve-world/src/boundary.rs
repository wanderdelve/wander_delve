//! An instanced Land's boundary: the outline nothing gets past, with a fog line drawn inside it
//! and sight fog thickening between the two.

use crate::areas::in_polygon;

/// How far inside the boundary its fog line is drawn, in feet.
pub const FOG_LINE_FT: f64 = 10.0;

/// How far you see at the boundary itself, in feet: barely at all.
pub const SIGHT_AT_EDGE_FT: f64 = 12.0;

/// An outline, `[x, z]` points in feet, that what's inside it can't leave.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Boundary {
    pub points: Vec<[f64; 2]>,
}

/// The boundary of a Land with settings `settings`, its `land.json`, where it's instanced and has
/// one.
pub fn of_land(settings: &serde_json::Map<String, serde_json::Value>) -> Option<Boundary> {
    let points = settings.get(crate::source::INSTANCED)?.get("boundary")?;
    Boundary::of(serde_json::from_value(points.clone()).ok()?)
}

impl Boundary {
    /// The outline of `points`, or None for fewer than three, which outline nothing.
    pub fn of(points: Vec<[f64; 2]>) -> Option<Boundary> {
        (points.len() >= 3).then_some(Boundary { points })
    }

    /// Whether (x, z) is inside it.
    pub fn holds(&self, x: f64, z: f64) -> bool {
        in_polygon(&self.points, [x, z])
    }

    /// Whether a move from a to b, each [x, y, z], goes from inside it to out.
    pub fn leaves(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.holds(a[0], a[2]) && !self.holds(b[0], b[2])
    }

    /// How far (x, z) is inside it, to its nearest edge, in feet; 0 or less outside.
    pub fn depth(&self, x: f64, z: f64) -> f64 {
        let near = self
            .edges()
            .map(|(a, b)| to_segment(a, b, [x, z]))
            .fold(f64::INFINITY, f64::min);
        match self.holds(x, z) {
            true => near,
            false => -near,
        }
    }

    /// How far you see at (x, z), in feet, where the boundary's fog cuts your sight short: past
    /// the fog line it thickens hard, down to `SIGHT_AT_EDGE_FT` at the boundary. None where it
    /// doesn't, short of the fog line.
    pub fn sight_ft(&self, x: f64, z: f64) -> Option<f64> {
        let depth = self.depth(x, z);
        if depth >= FOG_LINE_FT {
            return None;
        }
        // A hundredfold across the fog band, so the fog line itself barely shows in the sight.
        let share = (depth / FOG_LINE_FT).max(0.0);
        Some(SIGHT_AT_EDGE_FT * 100f64.powf(share))
    }

    /// The fog line: each edge moved in by `FOG_LINE_FT`, from and to, [x, z].
    pub fn fog_line(&self) -> Vec<([f64; 2], [f64; 2])> {
        // Inward is to the left of an edge for a polygon wound anticlockwise, seen with x right
        // and z up, and to its right wound the other way.
        let turn = if self.area() > 0.0 { 1.0 } else { -1.0 };
        self.edges()
            .filter_map(|(a, b)| {
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let long = dx.hypot(dz);
                if long < 1e-9 {
                    return None;
                }
                let (nx, nz) = (-dz / long * turn * FOG_LINE_FT, dx / long * turn * FOG_LINE_FT);
                Some(([a[0] + nx, a[1] + nz], [b[0] + nx, b[1] + nz]))
            })
            .collect()
    }

    /// The box round it: x0, z0, x1, z1.
    pub fn bounds(&self) -> [f64; 4] {
        let mut out = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in &self.points {
            out = [
                out[0].min(p[0]),
                out[1].min(p[1]),
                out[2].max(p[0]),
                out[3].max(p[1]),
            ];
        }
        out
    }

    /// Its edges, from each point to the next and from the last back to the first.
    fn edges(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        let n = self.points.len();
        (0..n).map(move |i| (self.points[i], self.points[(i + 1) % n]))
    }

    /// Its area, by the shoelace formula: over 0 wound anticlockwise with x right and z up.
    fn area(&self) -> f64 {
        self.edges().map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.0
    }
}

/// How far p is from the segment from a to b.
fn to_segment(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let long2 = dx * dx + dz * dz;
    let t = match long2 > 0.0 {
        true => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / long2).clamp(0.0, 1.0),
        false => 0.0,
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dz)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square 100 ft on a side, its corner at the origin, wound either way.
    fn square(anticlockwise: bool) -> Boundary {
        let mut points = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        if !anticlockwise {
            points.reverse();
        }
        Boundary::of(points).unwrap()
    }

    #[test]
    fn fewer_than_three_points_outline_nothing() {
        assert!(Boundary::of(vec![[0.0, 0.0], [1.0, 1.0]]).is_none());
    }

    #[test]
    fn a_move_out_of_it_leaves_it_and_one_in_or_along_doesnt() {
        let b = square(true);
        assert!(b.leaves([50.0, 0.0, 50.0], [101.0, 0.0, 50.0]));
        assert!(!b.leaves([101.0, 0.0, 50.0], [50.0, 0.0, 50.0]), "coming in");
        assert!(!b.leaves([50.0, 0.0, 50.0], [60.0, 0.0, 50.0]));
    }

    #[test]
    fn depth_is_to_the_nearest_edge_and_below_0_outside() {
        let b = square(false);
        assert_eq!(b.depth(50.0, 50.0), 50.0);
        assert_eq!(b.depth(3.0, 40.0), 3.0);
        assert_eq!(b.depth(-4.0, 40.0), -4.0);
    }

    #[test]
    fn sight_thickens_from_the_fog_line_to_barely_anything_at_the_edge() {
        let b = square(true);
        assert_eq!(b.sight_ft(50.0, 50.0), None, "well inside");
        assert_eq!(b.sight_ft(FOG_LINE_FT, 50.0), None, "at the fog line");
        let half = b.sight_ft(FOG_LINE_FT / 2.0, 50.0).unwrap();
        assert!((half - SIGHT_AT_EDGE_FT * 10.0).abs() < 1e-9, "{half}");
        assert_eq!(b.sight_ft(0.0, 50.0), Some(SIGHT_AT_EDGE_FT));
        assert_eq!(b.sight_ft(-5.0, 50.0), Some(SIGHT_AT_EDGE_FT), "past it");
    }

    #[test]
    fn the_fog_line_is_each_edge_moved_in_whichever_way_its_wound() {
        for anticlockwise in [true, false] {
            let b = square(anticlockwise);
            let line = b.fog_line();
            assert_eq!(line.len(), 4);
            for (a, c) in line {
                let mid = [(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0];
                assert!(
                    (b.depth(mid[0], mid[1]) - FOG_LINE_FT).abs() < 1e-9,
                    "{anticlockwise}: {mid:?}"
                );
            }
        }
    }

    #[test]
    fn a_lands_boundary_is_in_its_instanced_settings() {
        let settings = |v: serde_json::Value| v.as_object().unwrap().clone();
        let fen = settings(serde_json::json!({"instanced": {"boundary": [[0, 0], [9, 0], [9, 9]]}}));
        assert_eq!(of_land(&fen).unwrap().points.len(), 3);
        let open = settings(serde_json::json!({"instanced": {}, "boundary": [[0, 0], [9, 0], [9, 9]]}));
        assert!(of_land(&open).is_none());
    }

    #[test]
    fn its_bounds_are_the_box_round_its_points() {
        assert_eq!(square(true).bounds(), [0.0, 0.0, 100.0, 100.0]);
    }
}
