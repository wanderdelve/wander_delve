//! Kinds: the sizes of built objects, which the game server can't work out from their pieces, as
//! a package's object definitions keep them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde::Deserialize;

use crate::own::own_roll;
use crate::solids::{ObjectSolid, SolidRecipe};
use crate::things::Footprint;

/// What a copy's size is picked with, apart from what else is picked by where it stands.
const SIZE_SALT: u32 = 0x3c6ef372;

/// A kind's footprint and height at scale 1, blocks_sight false for one you see through, and its
/// solid's recipe, None in an older kinds file.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindEntry {
    #[serde(default)]
    pub footprint: Footprint,
    #[serde(default)]
    pub height: f64,
    pub blocks_sight: Option<bool>,
    pub solid: Option<SolidRecipe>,
    /// The least and most each copy's size is times its placement's, picked by where it stands.
    pub size: Option<[f64; 2]>,
    /// For a repeating kind, feet from one segment to the next.
    pub step: Option<[f64; 3]>,
    /// For a ladder, where it puts you at each end unless a placement says otherwise.
    pub ladder: Option<wanderdelve_source::placements::Spots>,
    /// The solid its recipe gives, worked out the first time it's asked for.
    #[serde(skip)]
    worked: OnceLock<Option<Arc<ObjectSolid>>>,
    /// Its solids of more than one segment, by how many, each worked out the first time it's asked
    /// for.
    #[serde(skip)]
    repeats: Mutex<HashMap<u16, Option<Arc<ObjectSolid>>>>,
}

impl KindEntry {
    /// Whether you see through it: blocks_sight is false.
    pub fn seen(&self) -> bool {
        self.blocks_sight == Some(false)
    }

    /// How much bigger a copy standing at (x, z) is than its placement says: somewhere in its
    /// size range, picked by where it stands, or 1 for a kind without one.
    pub fn size_at(&self, x: f64, z: f64) -> f64 {
        self.size.map_or(1.0, |[least, most]| {
            least + (most - least) * own_roll(x, z, SIZE_SALT)
        })
    }

    /// The solid its recipe gives, None for one without.
    pub fn solid(&self) -> Option<Arc<ObjectSolid>> {
        self.worked
            .get_or_init(|| self.solid.as_ref().map(|r| Arc::new(ObjectSolid::from_recipe(r))))
            .clone()
    }

    /// Its step, for a kind that repeats with `segments` more than one.
    fn stepped(&self, segments: u16) -> Option<[f64; 3]> {
        self.step.filter(|_| segments > 1)
    }

    /// The solid a copy of `segments` segments has, None for one without.
    pub fn solid_of(&self, segments: u16) -> Option<Arc<ObjectSolid>> {
        let Some(step) = self.stepped(segments) else {
            return self.solid();
        };
        let mut repeats = self
            .repeats
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        repeats
            .entry(segments)
            .or_insert_with(|| {
                let recipe = self.solid.as_ref()?.repeated(step, segments);
                Some(Arc::new(ObjectSolid::from_recipe(&recipe)))
            })
            .clone()
    }

    /// The footprint a copy of `segments` segments has at scale 1.
    pub fn footprint_of(&self, segments: u16) -> Footprint {
        match self.stepped(segments) {
            Some(step) => self.footprint.repeated(step, segments),
            None => self.footprint.clone(),
        }
    }

    /// How tall a copy of `segments` segments is at scale 1: taller by each step up past the first.
    pub fn height_of(&self, segments: u16) -> f64 {
        let up = self.stepped(segments).map_or(0.0, |[_, y, _]| y.max(0.0));
        self.height + up * f64::from(segments.max(1) - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every stock kind's solid comes out of its recipe, the way the client's does.
    #[test]
    fn stock_solids() {
        let set = wanderdelve_source::testing::fixture_set();
        let mut parts = 0;
        let member = set.get("stock-objects").unwrap();
        let assets = wanderdelve_source::assets::Assets::read_kinds(&member.folder, &["objects"]).unwrap();
        for (id, asset) in assets.of("objects") {
            let entry: KindEntry = serde_json::from_slice(&asset.bytes).unwrap();
            let Some(solid) = entry.solid() else {
                continue;
            };
            assert!(solid.planes_finite(), "{id} has a plane that isn't a number");
            parts += solid.part_count();
        }
        assert!(parts >= 1000, "only {parts} parts");
    }

    /// A kind's size range scales each copy by where it stands: its footprint, height and solid.
    #[test]
    fn a_kinds_size_range_scales_each_copy_by_where_it_stands() {
        use crate::testworld::{Object, fixture, ground_with, height_at_fixture, own_kind, place};
        let mut world = fixture();
        for (kind, size) in [("ranged", Some([2.0, 3.0])), ("steady", None)] {
            own_kind(
                &mut world,
                kind,
                serde_json::json!({"footprint": {"rect": [1.0, 1.0]}, "height": 2.0, "size": size}),
            );
        }
        let spots: Vec<(f64, f64)> = (0..6).map(|i| (400.0 + 7.3 * f64::from(i), 420.0)).collect();
        let objects: Vec<Object> = ["ranged", "steady"]
            .iter()
            .flat_map(|kind| {
                spots.iter().map(move |&(x, z)| Object {
                    kind: kind.to_string(),
                    x,
                    z: if *kind == "steady" { z + 20.0 } else { z },
                    y: Some(height_at_fixture(x, z)),
                    scale: 0.5,
                    ..Default::default()
                })
            })
            .collect();
        place(&mut world, &objects);
        let (_dir, ground) = ground_with(&mut world);
        let things = |kind: &str| -> Vec<(f64, f64)> {
            let mut out: Vec<(f64, f64)> = ground
                .things_between(420.0, 430.0, 60.0, -1000.0, 1000.0)
                .unwrap()
                .iter()
                .filter(|t| t.kind == kind)
                .map(|t| (t.scale, t.height))
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out
        };
        let ranged = things("ranged");
        assert_eq!(ranged.len(), spots.len());
        for (scale, height) in &ranged {
            assert!((1.0..=1.5).contains(scale), "{scale}: 0.5 times 2 to 3");
            assert!((height - 2.0 * scale).abs() < 1e-9);
        }
        assert!(ranged.first() != ranged.last(), "copies differ");
        assert_eq!(things("ranged"), ranged, "steady from one read to the next");
        assert!(
            things("steady").iter().all(|(s, _)| *s == 0.5),
            "as placed without one"
        );
    }

    /// Linkstones' holders are kinds the game has itself, as tall as they're drawn. Each blocks
    /// where it and its stone are, and not past them.
    #[test]
    fn linkstones_holders_stand_at_their_size_and_stop_you() {
        use wanderdelve_source::Chunk;
        use wanderdelve_world::linkstones::{Holder, MIDDLE_FT, RADIUS_FT};
        let mut package = wanderdelve_source::testing::bare();
        let land = package.lands.get_mut("main").unwrap();
        land.ground.insert(0, 0, Chunk::flat(40));
        let at = |n: usize| 10.0 + 9.0 * n as f64;
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = wanderdelve_world::source::Source::package(set, "bare").unwrap();
        let ground = crate::Ground::of(Arc::new(source), "main");
        for (n, (holder, name)) in Holder::ALL.into_iter().enumerate() {
            let x = at(n);
            let place = crate::placements::Placement {
                kind: holder.kind().into(),
                x,
                z: 20.0,
                scale: 1.0,
                ..Default::default()
            };
            let thing = ground.stood(&place).unwrap().expect(name);
            let tall = thing.height;
            assert!(
                (MIDDLE_FT + RADIUS_FT - 0.01..9.0).contains(&tall),
                "{name}: {tall}"
            );
            let stops = |from: f64, to: f64| thing.stops(thing.bottom, [x, 10.0, from], [x, 10.0, to]);
            assert!(stops(25.0, 20.0), "{name} stops you");
            assert!(!stops(25.0, 22.0), "{name} doesn't reach 2 ft in front");
        }
    }

    /// A Linkstone stands where its record says, on a Land or in a dungeon, and nowhere else.
    #[test]
    fn linkstones_stand_where_they_re_kept() {
        use wanderdelve_world::linkstones::{Holder, LINKSTONES};
        let mut package = wanderdelve_source::testing::dungeon_world();
        let stone = |at: [f64; 3]| {
            let record = serde_json::json!({"id": "a", "name": "a", "at": at, "holder": "iron-claws"});
            record.as_object().unwrap().clone()
        };
        let land = package.lands.get_mut("main").unwrap();
        land.records
            .insert(LINKSTONES, "a", stone([30.0, 12.0, 40.0]))
            .unwrap();
        let cellar = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        cellar
            .records
            .insert(LINKSTONES, "a", stone([110.0, 10.0, 110.0]))
            .unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = wanderdelve_world::source::Source::package(set, &package.manifest.slug).unwrap();
        let source = Arc::new(source);
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let land = crate::Ground::of(source.clone(), "main");
        let cellar = crate::Ground::of_dungeon(source, dungeons.values().next().unwrap()).unwrap();
        let claws = Holder::IronClaws.kind();
        for (ground, at, other) in [
            (&land, [30.0, 12.0, 40.0], [110.0, 110.0]),
            (&cellar, [110.0, 10.0, 110.0], [30.0, 40.0]),
        ] {
            let thing = ground.placed_at(at[0], at[2]).unwrap().unwrap();
            assert_eq!((thing.kind.as_str(), thing.bottom), (claws, at[1]));
            assert!(ground.placed_at(other[0], other[1]).unwrap().is_none());
        }
    }

    /// A structure buried under the ground, as in a cavern, leaves the ground over it, where one
    /// standing on it takes the ground away round its footprint.
    #[test]
    fn a_buried_structure_leaves_the_ground_over_it() {
        let ground_at = |y: f64| {
            let mut package = wanderdelve_source::testing::dungeon_world();
            let cellar = package
                .lands
                .get_mut(wanderdelve_source::testing::DUNGEON)
                .unwrap();
            let placed =
                serde_json::json!({"id": "rooms", "structure": "cellar", "at": [100, y, 100], "turn": 0});
            cellar
                .records
                .insert("placed-structures", "rooms", placed.as_object().unwrap().clone())
                .unwrap();
            let id = cellar.key.clone();
            let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
            let source = wanderdelve_world::source::Source::package(set, &package.manifest.slug).unwrap();
            let source = Arc::new(source);
            let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
            let cellar = crate::Ground::of_dungeon(source, &dungeons[&id]).unwrap();
            let s = cellar.at(110.0, 110.0).unwrap();
            (s.ground, s.footholds)
        };
        let (standing, floors) = ground_at(10.0);
        assert!(
            standing <= crate::EMPTY_FT,
            "no ground in its footprint: {standing}"
        );
        assert!(floors.contains(&10.0));
        let (buried, floors) = ground_at(-30.0);
        assert_eq!(buried, 10.0, "the ground's there over it");
        assert!(floors.contains(&-30.0), "and its floor's under it: {floors:?}");
    }

    /// A Linkstone kept on an instanced Land stands on its ground, as one in a dungeon does.
    #[test]
    fn a_linkstone_on_an_instanced_land_stands_on_its_ground() {
        use wanderdelve_world::linkstones::{Holder, LINKSTONES};
        let mut package = wanderdelve_source::testing::dungeon_world();
        let stone =
            serde_json::json!({"id": "a", "name": "a", "at": [110.0, 10.0, 110.0], "holder": "iron-claws"});
        let cellar = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        cellar
            .records
            .insert(LINKSTONES, "a", stone.as_object().unwrap().clone())
            .unwrap();
        let id = cellar.key.clone();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = wanderdelve_world::source::Source::package(set, &package.manifest.slug).unwrap();
        let source = Arc::new(source);
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let cellar = crate::Ground::of_dungeon(source, &dungeons[&id]).unwrap();
        let thing = cellar.placed_at(110.0, 110.0).unwrap().unwrap();
        assert_eq!(thing.kind.as_str(), Holder::IronClaws.kind());
    }

    /// A stone hung in chains hangs from the ceiling over it, and from nothing out of doors.
    #[test]
    fn a_hung_linkstones_chain_reaches_the_ceiling() {
        use wanderdelve_world::linkstones::{CHAIN, CHAIN_FROM_FT, CHAIN_FT, LINKSTONES};
        let mut package = wanderdelve_source::testing::dungeon_world();
        // A floor over the cellar, for a ceiling.
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        let mut upper = plan["floors"][0].clone();
        (upper["id"], upper["y"]) = ("upper".into(), 14.into());
        plan["floors"].as_array_mut().unwrap().push(upper);
        package.records.insert("structures", "cellar", plan).unwrap();
        let stone = |at: [f64; 3]| {
            let record = serde_json::json!({"id": "a", "name": "a", "at": at, "holder": "chains"});
            record.as_object().unwrap().clone()
        };
        let land = package.lands.get_mut("main").unwrap();
        land.records
            .insert(LINKSTONES, "a", stone([30.0, 10.0, 40.0]))
            .unwrap();
        let cellar = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        cellar
            .records
            .insert(LINKSTONES, "a", stone([110.0, 10.0, 110.0]))
            .unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = wanderdelve_world::source::Source::package(set, &package.manifest.slug).unwrap();
        let source = Arc::new(source);
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let outside = crate::Ground::of(source.clone(), "main");
        let cellar = crate::Ground::of_dungeon(source, dungeons.values().next().unwrap()).unwrap();
        let lengths = |ground: &crate::Ground| {
            let things = ground.things_in_tile(0, 0).unwrap().into_iter();
            let mut at: Vec<f64> = things.filter(|t| t.kind == CHAIN).map(|t| t.bottom).collect();
            at.sort_by(f64::total_cmp);
            at
        };
        assert!(lengths(&outside).is_empty(), "there's only sky over it");
        let ring = 10.0 + CHAIN_FROM_FT;
        let ceiling = cellar.ceiling_over([110.0, ring, 110.0], 60.0).unwrap().unwrap();
        assert!((20.0..30.0).contains(&ceiling), "{ceiling}");
        let chain = lengths(&cellar);
        assert!((chain[0] - ring).abs() < 0.01, "from the ring: {chain:?}");
        let top = chain.last().unwrap() + CHAIN_FT;
        assert!((top - ceiling).abs() < 0.01, "to the ceiling: {top}");
        assert!(
            chain.windows(2).all(|w| w[1] - w[0] <= CHAIN_FT + 0.01),
            "with no gaps"
        );
    }
}
