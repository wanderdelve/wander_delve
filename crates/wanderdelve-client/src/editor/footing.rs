//! What you walk on as you walk about the Land being edited, as play's ground is: the ground and its
//! water, slabs, structures and caves as they stand, saved or not. Trees and objects aren't in it, so
//! they don't stop you.

use std::collections::HashMap;
use std::sync::Arc;

use wanderdelve_edit::terrain::Terrain;
use wanderdelve_ground::{
    CaveBake, PlacedStructure, PreparedStructure, SLAB_REACH_FT, Sample, Slab, Structure, max_climb, place,
    prepare,
};

use crate::walker::WalkGround;

/// How far round you structures and slabs are kept ready, feet, and how far you go before it looks
/// again.
const NEAR_FT: f64 = 600.0;
const MOVED_FT: f64 = 100.0;
/// The heights over your feet a wall stops you at, as play has them.
const BODY_HEIGHTS: [f64; 3] = [2.0, 3.5, 5.0];
/// How far over the ground a cave's floor can be, smoothed at its mouth, and still be stood on.
const OVER_FT: f64 = 2.0;
/// How far past its box a cave's rock can be, feet.
const PAST_FT: f64 = 16.0;

/// The ground near where you are.
pub struct Footing {
    terrain: Arc<Terrain>,
    /// Where it was looked at round, and the Land's edits then.
    looked: Option<([f64; 2], u64)>,
    structures: Vec<PlacedStructure>,
    slabs: Vec<Slab>,
    /// Structures made ready, by name, with the plan each was made from.
    ready: HashMap<String, (Arc<Structure>, Arc<PreparedStructure>)>,
}

impl Footing {
    pub fn new(terrain: Arc<Terrain>) -> Footing {
        Footing {
            terrain,
            looked: None,
            structures: Vec::new(),
            slabs: Vec::new(),
            ready: HashMap::new(),
        }
    }

    /// Looks round (x, z) again if you've gone far enough, or the Land's changed.
    pub fn look_round(&mut self, x: f64, z: f64) {
        let edits = self.terrain.edits();
        if let Some(([a, b], of)) = self.looked
            && of == edits
            && (a - x).hypot(b - z) < MOVED_FT
        {
            return;
        }
        self.looked = Some(([x, z], edits));
        self.structures.clear();
        for (placed, plan) in self.terrain.structures() {
            if (placed.at[0] - x).hypot(placed.at[2] - z) > NEAR_FT {
                continue;
            }
            let ready = match self.ready.get(&placed.structure) {
                Some((of, ready)) if Arc::ptr_eq(of, &plan) => ready.clone(),
                _ => {
                    let ready = Arc::new(prepare(&plan));
                    self.ready.insert(placed.structure.clone(), (plan, ready.clone()));
                    ready
                }
            };
            self.structures.push(place(ready, placed.at, placed.turn));
        }
        let plate = |v: f64| (v / wanderdelve_ground::PLATE_FT).floor() as i64;
        let reach = SLAB_REACH_FT + MOVED_FT;
        self.slabs.clear();
        for pz in plate(z - reach)..=plate(z + reach) {
            for px in plate(x - reach)..=plate(x + reach) {
                let here = self.terrain.plate_slabs(px, pz);
                self.slabs
                    .extend(here.into_iter().filter(|s| s.near(x, z, reach)));
            }
        }
    }

    /// Runs `f` on each cave whose rock may reach (x, z), with its rock where that's been baked.
    fn each_cave(
        &self,
        x: f64,
        z: f64,
        mut f: impl FnMut(&wanderdelve_edit::drawn_caves::DrawnCave, Option<&CaveBake>),
    ) {
        for cave in self.terrain.caves().iter() {
            let b = cave.air.bounds.map(|v| v as f64);
            let beside = |v: f64, lo: f64, hi: f64| (lo - PAST_FT..=hi + PAST_FT).contains(&v);
            if beside(x, b[0], b[3]) && beside(z, b[2], b[5]) {
                f(cave, cave.baked());
            }
        }
    }

    /// Whether (x, y, z) is in some cave's rock: under the ground and in no cave's air.
    fn in_rock(&self, [x, y, z]: [f64; 3]) -> bool {
        if self.terrain.height_at(x, z).is_none_or(|ground| y >= ground) {
            return false;
        }
        let (mut near, mut air) = (false, false);
        self.each_cave(x, z, |cave, baked| {
            near = true;
            air |= match baked {
                Some(bake) => bake.column(x, z).iter().any(|s| s.floor <= y && y < s.ceiling),
                None => cave
                    .air
                    .spans_at(x, z)
                    .iter()
                    .any(|s| s.floor as f64 <= y && y < s.ceiling as f64),
            };
        });
        near && !air
    }
}

impl WalkGround for Footing {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        let (ground, steep) = self.terrain.face_at(x, z)?;
        let mut s = Sample {
            ground,
            steep,
            water: self.terrain.water_at(x, z).unwrap_or(f64::NAN),
            ..Sample::default()
        };
        let mut floors: Vec<(f64, f64)> = Vec::new();
        self.each_cave(x, z, |cave, baked| match baked {
            Some(bake) => floors.extend(bake.floors_at(x, z).iter().map(|f| (f.height, f.slope))),
            None => floors.extend(cave.air.spans_at(x, z).iter().map(|s| (s.floor as f64, 0.0))),
        });
        floors.retain(|f| f.0 <= ground + OVER_FT);
        floors.sort_by(|a, b| a.0.total_cmp(&b.0));
        s.open = !floors.is_empty() && self.terrain.in_mouth(x, z);
        (s.floors, s.floor_slopes) = floors.into_iter().unzip();
        let climb = max_climb() + 1e-9;
        for slab in self.slabs.iter().filter(|s| s.near(x, z, 0.0)) {
            s.footholds.extend(slab.footholds(x, z, climb));
        }
        for st in &self.structures {
            s.footholds.extend(st.footholds(x, z, climb));
            s.hulls.extend(st.hull_floor(x, z));
            // Inside a structure the ground isn't there to stand on: its floors are.
            if st.in_footprint(x, z) {
                s.ground = wanderdelve_ground::EMPTY_FT;
                (s.floors, s.floor_slopes, s.open) = Default::default();
            }
        }
        Some(s)
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        BODY_HEIGHTS.iter().any(|up| {
            let [from, to] = [a, b].map(|p| [p[0], p[1] + up, p[2]]);
            !self.in_rock(from) && self.in_rock(to)
                || self.slabs.iter().any(|s| s.enters(from, to))
                || self.structures.iter().any(|s| s.enters(from, to, false))
        })
    }
}
