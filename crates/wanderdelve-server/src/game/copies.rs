//! Dungeons' copies: each a place of its own, apart from every other copy, with its own mobs, loot
//! and bodies. A copy is kept as a continent is, under a key of its own, its dungeon's id and a
//! number, so whatever tells continents apart tells copies apart. The copies of a dungeon share its
//! ground and what's read from it.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_combat::PlaceObjects;
use wanderdelve_ground::Ground;
use wanderdelve_ground::lootables::{Readable, Secret, read_lootables, read_texts};
use wanderdelve_ground::stations::{read_pools, read_stations};
use wanderdelve_world::World;

use super::Game;

/// Between a dungeon's id and its copy's number in the copy's key. No id has one.
const MARK: char = '~';

/// The place a key means: a copy's dungeon, or the continent itself. What a character keeps of a
/// place, such as a secret it's found, is kept by this.
pub fn place_of(key: &str) -> &str {
    key.split_once(MARK).map_or(key, |(dungeon, _)| dungeon)
}

/// What every copy of a dungeon has the same.
pub(crate) struct Place {
    pub(crate) ground: Arc<Ground>,
    objects: PlaceObjects,
    readables: Vec<Readable>,
    secrets: Vec<Secret>,
}

/// The World's dungeons, by id, and the copies there are of them, by key.
#[derive(Default)]
pub(crate) struct Copies {
    pub(crate) places: BTreeMap<String, Place>,
    pub(crate) list: BTreeMap<String, Copy>,
    /// The last copy's number.
    last: u64,
}

/// One copy.
pub(crate) struct Copy {
    pub(crate) dungeon: String,
}

impl Copies {
    pub(crate) fn of(world: &World) -> Copies {
        let mut out = Copies::default();
        for (id, dungeon) in &world.dungeons {
            let Some(ground) = Ground::of_dungeon(world.source.clone(), dungeon) else {
                continue;
            };
            let lootables = read_lootables(world, &ground);
            let (readables, secrets) = read_texts(world, &ground, &lootables);
            let place = Place {
                objects: PlaceObjects {
                    lootables: lootables.into_iter().map(Arc::new).collect(),
                    stations: read_stations(world, &ground),
                    pools: read_pools(world, &ground),
                },
                readables,
                secrets,
                ground: Arc::new(ground),
            };
            out.places.insert(id.clone(), place);
        }
        out
    }
}

impl Game {
    /// Makes a copy of a dungeon, giving its key; None for one the World hasn't got.
    #[cfg_attr(not(test), expect(dead_code, reason = "portals (#488) bring players in"))]
    pub(super) fn make_copy(&mut self, dungeon: &str) -> Option<String> {
        let world = self.world.clone();
        let read = world.dungeons.get(dungeon)?;
        let place = self.copies.places.get(dungeon)?;
        // Numbered by the clock, so no key comes round again, even after the server restarts, and
        // a character saved in one copy never comes back in another.
        self.copies.last = (self.copies.last + 1).max((self.seconds() * 1000.0) as u64);
        let key = format!("{dungeon}{MARK}{}", self.copies.last);
        let state = &mut self.combat.state;
        state.grounds.insert(key.clone(), place.ground.clone());
        if !place.readables.is_empty() {
            state.texts.readables.insert(key.clone(), place.readables.clone());
        }
        if !place.secrets.is_empty() {
            state.texts.secrets.insert(key.clone(), place.secrets.clone());
        }
        self.combat.add_place(&key, &place.objects);
        // The World's own mobs take their ids first.
        self.place_mobs();
        for p in &read.placed {
            let Some(c) = world.creature_of(p) else {
                continue;
            };
            let mut p = p.clone();
            p.continent = key.clone();
            self.combat.state.last_mob_id -= 1;
            let id = self.combat.state.last_mob_id;
            self.combat.add_placed(id, &p, c.clone(), None);
        }
        let copy = Copy {
            dungeon: dungeon.into(),
        };
        self.copies.list.insert(key.clone(), copy);
        Some(key)
    }

    /// Puts a player in a place, facing `yaw`.
    #[cfg_attr(not(test), expect(dead_code, reason = "portals (#488) bring players in"))]
    pub(super) fn put(&mut self, id: i64, key: &str, at: [f64; 3], yaw: f64) {
        if let Some(u) = self.combat.get_mut(id) {
            u.body.yaw = yaw;
        }
        self.combat.teleport(id, key, at);
    }

    /// Tells a player that's come to another continent or copy what's there: its graveyards,
    /// lootable and readable objects, gathering nodes and zone.
    pub(super) fn greet_place(&mut self, id: i64) {
        self.greet_graveyards(id);
        if let Some(m) = self.combat.lootables_for(id) {
            self.send(id, &m);
        }
        self.greet_texts(id);
        self.combat.send_nodes(id);
        self.check_zone(id);
    }
}
