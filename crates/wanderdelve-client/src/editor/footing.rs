//! What you walk on in the Land being edited, as play's ground is: the ground and its
//! water, slabs, structures and caves, and the trees and objects in your way, as they stand, saved or
//! not.

use std::collections::HashMap;
use std::sync::Arc;

use wanderdelve_edit::drawn_caves::DrawnCave;
use wanderdelve_edit::growing::Objects;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_ground::joins;
use wanderdelve_ground::{
    NetSpan, PlacedStructure, PreparedStructure, SLAB_REACH_FT, Sample, Slab, Standing, Structure, TILE_FT,
    Thing, max_climb, place, prepare,
};
use wanderdelve_source::placements::Placement;

use super::builder::BuildGround;
use crate::walker::WalkGround;

/// How far round you structures and slabs are kept ready, feet, and how far you go before it looks
/// again.
const NEAR_FT: f64 = 600.0;
const MOVED_FT: f64 = 100.0;
/// How much farther than that trees and objects are looked for, so big ones that far off count where
/// they reach you.
const THING_REACH_FT: f64 = 100.0;
/// The heights over your feet a wall stops you at, as play has them.
const BODY_HEIGHTS: [f64; 3] = [2.0, 3.5, 5.0];
/// How far over the ground a cave's floor can be, smoothed at its mouth, and still be stood on.
const OVER_FT: f64 = 2.0;
/// How far past its box a cave's rock can be, feet.
const PAST_FT: f64 = 16.0;

/// The trees and objects in tile (tx, tz) of `terrain` where `near` has them, on the ground and in
/// caves, as they stand in play: of the kinds in `objects`, bare ones those of package `slug`.
pub fn things_in(
    terrain: &Terrain,
    objects: &Objects,
    slug: &str,
    (tx, tz): (i64, i64),
    near: impl Fn(f64, f64) -> bool,
) -> Vec<Thing> {
    let ground = |x: f64, z: f64| Ok(terrain.standing_height(x, z));
    let stand = |p: &Placement, in_cave: bool| {
        let (of, id) = wanderdelve_source::names::split(slug, &p.kind);
        let kind = objects.entry(&format!("{of}:{id}"))?;
        Thing::standing_on(p, kind, &ground, in_cave).ok()
    };
    let in_sight = |placed: Vec<Placement>, in_cave: bool| -> Vec<Thing> {
        let placed = placed.iter().filter(|p| near(p.x(), p.z()));
        placed.filter_map(|p| stand(p, in_cave)).collect()
    };
    let mut out = in_sight(terrain.placed_in(tx, tz), false);
    out.extend(in_sight(terrain.cave_objects_in(tx, tz), true));
    out
}

/// The ground near where you are.
pub struct Footing {
    terrain: Arc<Terrain>,
    /// The objects the packages have, None where they couldn't be read, and the package being
    /// edited.
    objects: Option<Arc<Objects>>,
    slug: String,
    /// Where it was looked at round, and the Land's edits then.
    looked: Option<([f64; 2], u64)>,
    structures: Vec<PlacedStructure>,
    /// The joins with open ends, with where they stand bare of the ground.
    bare: Vec<wanderdelve_ground::joins::Piece>,
    slabs: Vec<Slab>,
    /// The trees and objects near you, structures' own among them.
    things: Standing,
    /// Structures made ready, by name, with the plan each was made from.
    ready: HashMap<String, (Arc<Structure>, Arc<PreparedStructure>)>,
}

impl Footing {
    /// The ground `terrain` of a Land in package `slug`, with what's placed on it sized as
    /// `objects` has it.
    pub fn new(terrain: Arc<Terrain>, objects: Option<Arc<Objects>>, slug: &str) -> Footing {
        Footing {
            terrain,
            objects,
            slug: slug.to_string(),
            looked: None,
            structures: Vec::new(),
            bare: Vec::new(),
            slabs: Vec::new(),
            things: Standing::default(),
            ready: HashMap::new(),
        }
    }

    /// Whether it's the ground of `terrain`, with its objects as `objects` has them.
    pub fn is_of(&self, terrain: &Arc<Terrain>, objects: Option<&Arc<Objects>>) -> bool {
        let same = match (&self.objects, objects) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && Arc::ptr_eq(&self.terrain, terrain)
    }

    /// The caves' air over (x, z), through their joins, and the heights of the joins' blocks there.
    fn caves_air(&self, x: f64, z: f64) -> (Vec<NetSpan>, Vec<f64>) {
        self.terrain.joined_air(x, z, |cave| {
            if !beside(cave, x, z) {
                return Vec::new();
            }
            match cave.baked() {
                Some(bake) => bake.column(x, z).iter().map(|s| [s.floor, s.ceiling]).collect(),
                None => {
                    let dug = cave.air.spans_at(x, z);
                    dug.iter().map(|s| [s.floor as f64, s.ceiling as f64]).collect()
                }
            }
        })
    }

    /// The air of the cave (x, y, z) is in, its floor and roof.
    fn air_at(&self, [x, y, z]: [f64; 3]) -> Option<[f64; 2]> {
        let (air, _) = self.caves_air(x, z);
        let spans = air.iter().map(|s| [s.span.floor, s.span.ceiling]);
        spans.into_iter().find(|[floor, roof]| *floor <= y && y < *roof)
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
        self.bare = self.terrain.bare_joins();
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
        self.things = Standing::new(self.things_round(x, z));
    }

    /// The trees and objects standing near (x, z), on the ground, in caves and in structures.
    fn things_round(&self, x: f64, z: f64) -> Vec<Thing> {
        let reach = MOVED_FT + THING_REACH_FT;
        let near = |a: f64, b: f64| (a - x).abs() <= reach && (b - z).abs() <= reach;
        let mut out: Vec<Thing> = self.structures.iter().flat_map(|s| s.objects()).collect();
        out.retain(|t| near(t.x, t.z));
        let Some(objects) = &self.objects else {
            return out;
        };
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        for tz in tile(z - reach)..=tile(z + reach) {
            for tx in tile(x - reach)..=tile(x + reach) {
                out.extend(things_in(&self.terrain, objects, &self.slug, (tx, tz), near));
            }
        }
        out
    }

    /// Whether (x, y, z) is in some cave's rock: under the ground and in no cave's air.
    fn in_rock(&self, [x, y, z]: [f64; 3]) -> bool {
        if self
            .terrain
            .standing_height(x, z)
            .is_none_or(|ground| y >= ground)
        {
            return false;
        }
        let near = self.terrain.caves().iter().any(|c| beside(c, x, z))
            || self
                .terrain
                .cave_joins()
                .iter()
                .any(|j| j.piece.block_at(x, z).is_some());
        // Inside a structure, such as in its cellar, there's no ground; one buried in a cave clears
        // it only as high as its top.
        let inside = |st: &PlacedStructure| {
            let b = st.prepared().bounds();
            let (lowest, top) = (b[1] + st.at()[1], b[4] + st.at()[1]);
            st.in_footprint(x, z) && y >= lowest && (y <= top || !self.buried_structure(st))
        };
        let over_bare = |p: &wanderdelve_ground::joins::Piece| {
            p.bare_at(x, z) && p.block_at(x, z).is_some_and(|[_, top]| y >= top)
        };
        near && self.air_at([x, y, z]).is_none()
            && !self.structures.iter().any(inside)
            && !self.bare.iter().any(over_bare)
    }

    /// Whether `st` is buried in a cave, its ground floor BURIED_FT or more under the ground.
    fn buried_structure(&self, st: &PlacedStructure) -> bool {
        let at = st.at();
        st.buried(self.terrain.standing_height(at[0], at[2]))
    }
}

/// Whether `cave`'s rock may reach (x, z).
fn beside(cave: &DrawnCave, x: f64, z: f64) -> bool {
    let b = cave.air.bounds.map(|v| v as f64);
    let beside = |v: f64, lo: f64, hi: f64| (lo - PAST_FT..=hi + PAST_FT).contains(&v);
    beside(x, b[0], b[3]) && beside(z, b[2], b[5])
}

impl BuildGround for Footing {
    fn buried(&self, at: [f64; 3]) -> bool {
        let ground = self.terrain.standing_height(at[0], at[2]);
        ground.is_some_and(|ground| at[1] < ground) && self.air_at(at).is_none()
    }

    /// Where the cave's air opens over the ground, at its mouth, there's no roof.
    fn roof(&self, at: [f64; 3]) -> Option<f64> {
        let ground = self.terrain.standing_height(at[0], at[2])?;
        let [_, roof] = self.air_at(at).filter(|_| at[1] < ground)?;
        (roof <= ground).then_some(roof)
    }
}

impl WalkGround for Footing {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        let (ground, steep) = self.terrain.standing_face(x, z)?;
        let mut s = Sample {
            ground,
            steep,
            water: self.terrain.water_at(x, z).unwrap_or(f64::NAN),
            ..Sample::default()
        };
        let mut floors: Vec<(f64, f64)> = Vec::new();
        for cave in self.terrain.caves().iter().filter(|c| beside(c, x, z)) {
            s.pools.extend_from_slice(cave.pools.at(x, z));
            match cave.baked() {
                Some(bake) => floors.extend(bake.floors_at(x, z).iter().map(|f| (f.height, f.slope))),
                None => floors.extend(cave.air.spans_at(x, z).iter().map(|s| (s.floor as f64, 0.0))),
            }
        }
        let joins = self.terrain.cave_joins();
        let pieces: Vec<_> = joins.iter().map(|j| j.piece.clone()).collect();
        if pieces.iter().any(|p| p.block_at(x, z).is_some()) {
            floors = joins::floors(floors, &self.caves_air(x, z), &pieces, x, z);
        }
        floors.retain(|f| f.0 <= ground + OVER_FT);
        floors.sort_by(|a, b| a.0.total_cmp(&b.0));
        s.open = !floors.is_empty() && self.terrain.in_mouth(x, z);
        (s.floors, s.floor_slopes) = floors.into_iter().unzip();
        s.pools.sort_by(|a, b| a.bottom.total_cmp(&b.bottom));
        let lava = wanderdelve_ground::lava_holds(&s);
        s.footholds.extend(lava);
        let climb = max_climb() + 1e-9;
        for slab in self.slabs.iter().filter(|s| s.near(x, z, 0.0)) {
            s.footholds.extend(slab.footholds(x, z, climb));
        }
        for st in &self.structures {
            s.footholds.extend(st.footholds(x, z, climb));
            s.hulls.extend(st.hull_floor(x, z));
            // Inside a structure the ground isn't there to stand on: its floors are, and the floors
            // of caves under it. One buried in a cave leaves it be.
            if st.in_footprint(x, z) && !self.buried_structure(st) {
                s.ground = wanderdelve_ground::EMPTY_FT;
                s.open = false;
            }
        }
        // Nor where a join's block stands bare of it, by an open end: the block's top is.
        for piece in self.bare.iter().filter(|p| p.bare_at(x, z)) {
            s.ground = wanderdelve_ground::EMPTY_FT;
            s.open = false;
            s.footholds.extend(piece.block_at(x, z).map(|[_, top]| top));
        }
        Some(s)
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let walls = BODY_HEIGHTS.iter().any(|up| {
            let [from, to] = [a, b].map(|p| [p[0], p[1] + up, p[2]]);
            !self.in_rock(from) && self.in_rock(to)
                || self.slabs.iter().any(|s| s.enters(from, to))
                || self
                    .structures
                    .iter()
                    .any(|s| s.enters(from, to, wanderdelve_ground::Through::Walking))
        });
        walls || self.things.stops(a, b).is_some()
    }

    fn passes(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let into_rock = !self.in_rock(a) && {
            let steps = (length(a, b) / 0.5).ceil().max(1.0) as usize;
            (1..=steps).any(|n| {
                let u = n as f64 / steps as f64;
                self.in_rock([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u))
            })
        };
        !into_rock
            && !self.slabs.iter().any(|s| s.enters(a, b))
            && !self
                .structures
                .iter()
                .any(|s| s.enters(a, b, wanderdelve_ground::Through::Walking))
            && self.things.stops(a, b).is_none()
    }
}

fn length(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}
