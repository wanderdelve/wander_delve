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
        let crafts = Arc::make_mut(&mut self.crafts.world);
        crafts.stations.insert(key.to_string(), objects.stations.clone());
        crafts.pools.insert(key.to_string(), objects.pools.clone());
    }
}
