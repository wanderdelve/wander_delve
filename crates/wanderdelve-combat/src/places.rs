//! Places that come and go as the game runs, as a dungeon's copies do: the objects on each, for
//! combat to open, craft at and fish.

use std::sync::Arc;

use wanderdelve_world::Lootable;
use wanderdelve_world::gathering::{Pool, Station};

use crate::combat::Combat;
use crate::state::CombatState;

/// The objects of a place that combat knows of.
#[derive(Debug, Clone, Default)]
pub struct PlaceObjects {
    pub lootables: Vec<Arc<Lootable>>,
    pub stations: Vec<Station>,
    pub pools: Vec<Pool>,
    /// The objects its switches turn on when they're used.
    pub levers: Vec<wanderdelve_world::quests::QuestObject>,
}

impl<S: CombatState> Combat<S> {
    /// Adds a place, its objects kept under `key` as a continent's are.
    pub fn add_place(&mut self, key: &str, objects: &PlaceObjects) {
        if !objects.lootables.is_empty() {
            self.loot
                .lootables
                .insert(key.to_string(), objects.lootables.clone());
        }
        // Not set_profession_world, which starts every gathering node over.
        if !objects.levers.is_empty() {
            self.switches.entry(key.to_string()).or_default().levers = objects.levers.clone();
        }
        let crafts = Arc::make_mut(&mut self.crafts.world);
        crafts.stations.insert(key.to_string(), objects.stations.clone());
        crafts.pools.insert(key.to_string(), objects.pools.clone());
    }

    /// Takes a place away, with what its objects held and every mob in it. No player is there.
    pub fn remove_place(&mut self, key: &str) {
        for m in self.mob_ids() {
            if self.get(m).is_some_and(|u| u.body.continent == key) {
                self.remove(m);
            }
        }
        self.loot.lootables.remove(key);
        self.loot.objects.retain(|_, o| o.continent != key);
        self.switches.remove(key);
        let crafts = Arc::make_mut(&mut self.crafts.world);
        crafts.stations.remove(key);
        crafts.pools.remove(key);
    }
}
