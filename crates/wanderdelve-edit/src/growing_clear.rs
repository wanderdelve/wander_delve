//! What a fill keeps clear of besides what stands: the ground the Land's structures stand over, and
//! its roads, so nothing grows through a wall or across a path.

use std::sync::Arc;

use wanderdelve_ground::{PlacedStructure, footprint_areas, place, prepare};

use crate::Editing;
use crate::slab_shapes::in_polygon;

/// How far past a structure's footprint a fill keeps, ft: past its plinth and eaves' drip.
pub const STRUCTURE_GAP_FT: f64 = 3.0;
/// How far past a road's edge.
pub const ROAD_GAP_FT: f64 = 1.0;

/// The structures and roads a fill keeps clear of.
#[derive(Default)]
pub struct KeepClear {
    /// Each structure as placed, with the outlines it stands over, in its own feet.
    structures: Vec<(PlacedStructure, Vec<Vec<[f64; 2]>>)>,
    /// Each road's line, [x, z] a point, and half its width.
    roads: Vec<(Vec<[f64; 2]>, f64)>,
}

/// How far (x, z) is from the segment a to b.
fn to_segment([x, z]: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dz * dz;
    let t = if length > 0.0 {
        (((x - a[0]) * dx + (z - a[1]) * dz) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - a[0] - t * dx).hypot(z - a[1] - t * dz)
}

/// Whether (x, z) is inside `ring` or within `by` ft of it.
fn near_ring(ring: &[[f64; 2]], p: [f64; 2], by: f64) -> bool {
    in_polygon(ring, p) || (0..ring.len()).any(|k| to_segment(p, ring[k], ring[(k + 1) % ring.len()]) < by)
}

impl KeepClear {
    /// The Land's structures and roads. A structure whose plan can't be read is left out.
    pub fn of(editing: &mut Editing) -> KeepClear {
        let mut structures = Vec::new();
        for p in editing.structures() {
            let Ok(plan) = editing.plan(&p.structure) else {
                continue;
            };
            let rings: Vec<Vec<[f64; 2]>> = footprint_areas(&plan)
                .iter()
                .map(|ring| ring.iter().map(|q| [q[0], q[1]]).collect())
                .collect();
            if !rings.is_empty() {
                structures.push((place(Arc::new(prepare(&plan)), p.at, p.turn), rings));
            }
        }
        let roads = editing
            .roads()
            .iter()
            .map(|r| (r.points.iter().map(|q| [q[0], q[1]]).collect(), r.width() / 2.0))
            .collect();
        KeepClear { structures, roads }
    }

    /// Whether something reaching `reach` ft round (x, z) would stand in a structure or on a road.
    pub fn blocks(&self, x: f64, z: f64, reach: f64) -> bool {
        let on_road = self.roads.iter().any(|(line, half)| {
            line.windows(2)
                .any(|w| to_segment([x, z], w[0], w[1]) < half + ROAD_GAP_FT + reach)
        });
        on_road
            || self.structures.iter().any(|(placed, rings)| {
                let [lx, _, lz] = placed.local3([x, 0.0, z]);
                rings
                    .iter()
                    .any(|ring| near_ring(ring, [lx, lz], STRUCTURE_GAP_FT + reach))
            })
    }
}
