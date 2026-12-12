//! Whether placed structures overlap, as client/src/world/structures/overlap.js has it: judged
//! from above, by the ground their floors cover, every floor's areas less its holes, roofs left
//! out. They may meet at an edge; overlapping by more than OVERLAP_SQFT is too much. Two that both
//! say `overlaps`, such as a wall's pieces, may overlap each other.

use solidmesh_clipper::clipper6::{IntPoint, Paths, area, orientation, point_in_polygon};

use super::foundations::outline_points;
use super::plan::Structure;
use crate::navmesh::{NAV_SCALE, nav_difference, nav_intersection, nav_path, nav_union};

/// How much two placed structures may overlap, square feet.
pub const OVERLAP_SQFT: f64 = 1.0;

/// The ground a placed structure's floors cover, and the box round it, west, north, east, south.
#[derive(Clone, Debug)]
pub struct Cover {
    paths: Paths,
    pub bounds: [f64; 4],
    /// It may overlap others that may.
    pub overlaps: bool,
}

impl Cover {
    /// Whether (x, z) is on the ground it covers: inside its outlines and out of their holes.
    pub fn contains(&self, x: f64, z: f64) -> bool {
        if x < self.bounds[0] || x > self.bounds[2] || z < self.bounds[1] || z > self.bounds[3] {
            return false;
        }
        let pt = IntPoint::new((x * NAV_SCALE).round() as i64, (z * NAV_SCALE).round() as i64);
        let wound: i32 = self
            .paths
            .iter()
            .filter(|p| point_in_polygon(pt, p) != 0)
            .map(|p| if orientation(p) { 1 } else { -1 })
            .sum();
        wound > 0
    }
}

/// The ground structure `s` covers placed with its anchor at `at` and turned `turn` degrees, or
/// None where its floors have no areas.
pub fn cover(s: &Structure, at: [f64; 3], turn: f64) -> Option<Cover> {
    let (c, si) = (turn.to_radians().cos(), turn.to_radians().sin());
    let ring = |outline: &[Vec<f64>]| {
        let points: Vec<[f64; 2]> = outline_points(outline)
            .into_iter()
            .map(|[x, z]| [at[0] + x * c - z * si, at[2] + x * si + z * c])
            .collect();
        nav_path(&points)
    };
    let mut floors = Paths::new();
    for f in s.floors.iter().filter(|f| !f.areas.is_empty()) {
        let areas: Paths = f.areas.iter().map(|a| ring(a)).collect();
        let holes: Paths = f.holes.iter().map(|h| ring(h)).collect();
        floors.extend(nav_difference(&nav_union(&areas), &holes));
    }
    let paths = nav_union(&floors);
    let points = paths.iter().flatten();
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in points {
        let (x, z) = (p.x as f64 / NAV_SCALE, p.y as f64 / NAV_SCALE);
        b = [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)];
    }
    (!paths.is_empty()).then_some(Cover {
        paths,
        bounds: b,
        overlaps: s.overlaps,
    })
}

/// How much two placed structures' covers overlap, square feet: 0 where both may overlap.
pub fn overlap(a: &Cover, b: &Cover) -> f64 {
    if a.overlaps && b.overlaps {
        return 0.0;
    }
    let (x, y) = (a.bounds, b.bounds);
    if x[2] <= y[0] || y[2] <= x[0] || x[3] <= y[1] || y[3] <= x[1] {
        return 0.0;
    }
    let shared = nav_intersection(&a.paths, &b.paths);
    shared.iter().map(|p| area(p)).sum::<f64>() / (NAV_SCALE * NAV_SCALE)
}

#[cfg(test)]
mod tests {
    use super::{cover, overlap};
    use crate::structures::plan::Structure;

    /// A structure of one floor, a square `side` ft from its anchor out, with a hole if asked.
    fn square(side: f64, hole: bool, overlaps: bool) -> Structure {
        let ring = |a: f64, b: f64| vec![vec![a, a], vec![b, a], vec![b, b], vec![a, b]];
        let holes = if hole {
            vec![ring(side / 4.0, side * 3.0 / 4.0)]
        } else {
            vec![]
        };
        serde_json::from_value(serde_json::json!({
            "overlaps": overlaps,
            "floors": [{"id": "g", "y": 0, "height": 10, "areas": [ring(0.0, side)], "holes": holes}]
        }))
        .unwrap()
    }

    #[test]
    fn structures_overlap_by_the_ground_their_floors_cover_less_holes() {
        let s = square(20.0, false, false);
        let a = cover(&s, [0.0, 0.0, 0.0], 0.0).unwrap();
        assert_eq!(a.bounds, [0.0, 0.0, 20.0, 20.0]);
        let b = cover(&s, [10.0, 0.0, 0.0], 0.0).unwrap();
        assert!((overlap(&a, &b) - 200.0).abs() < 1e-6);
        let edge = cover(&s, [20.0, 0.0, 0.0], 0.0).unwrap();
        assert_eq!(overlap(&a, &edge), 0.0, "meeting at an edge");
        // Turned a quarter about its anchor, it covers the square west of it.
        let turned = cover(&s, [0.0, 0.0, 0.0], 90.0).unwrap();
        assert!((turned.bounds[0] + 20.0).abs() < 1e-6 && turned.bounds[2].abs() < 1e-6);
        assert!(overlap(&a, &turned) < 1e-6);
        // One inside another's hole doesn't overlap it.
        let ring = cover(&square(40.0, true, false), [-10.0, 0.0, -10.0], 0.0).unwrap();
        let small = cover(&square(10.0, false, false), [5.0, 0.0, 5.0], 0.0).unwrap();
        assert_eq!(overlap(&ring, &small), 0.0);
        assert!(ring.contains(-5.0, 0.0) && !ring.contains(10.0, 10.0) && !ring.contains(40.0, 0.0));
        let walls = square(20.0, false, true);
        let (w1, w2) = (
            cover(&walls, [0.0; 3], 0.0).unwrap(),
            cover(&walls, [5.0, 0.0, 0.0], 0.0).unwrap(),
        );
        assert_eq!(overlap(&w1, &w2), 0.0, "both may overlap");
        assert!(overlap(&w1, &b) > 1.0, "but not with one that may not");
    }
}
