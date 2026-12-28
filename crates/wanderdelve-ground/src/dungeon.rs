//! The ground of a place as the game names it: a copy of an instanced Land, or a continent.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_source::placements::Placements;
use wanderdelve_world::dungeons::{Dungeon, place_of};
use wanderdelve_world::source::Source;

use crate::Ground;

impl Ground {
    /// The ground of `dungeon`, one of the World's instanced Lands; None where the World hasn't
    /// got it.
    pub fn of_dungeon(source: Arc<Source>, dungeon: &Dungeon) -> Option<Ground> {
        source.land(&dungeon.id)?;
        Some(Ground::of(source, &dungeon.id))
    }

    /// The ground of Land `continent` with `placed` as its placements, such as an editor's that
    /// aren't saved yet, in place of those saved.
    pub fn of_placed(source: Arc<Source>, continent: &str, placed: Placements) -> Ground {
        let mut ground = Ground::of(source, continent);
        ground.placed = Some(Arc::new(placed));
        ground
    }

    /// The ground of the place `key`, as the game names where a character is: a copy of one of
    /// `dungeons`, the World's, or a continent.
    pub fn of_place(source: Arc<Source>, dungeons: &BTreeMap<String, Dungeon>, key: &str) -> Ground {
        dungeons
            .get(place_of(key))
            .and_then(|dungeon| Ground::of_dungeon(source.clone(), dungeon))
            .unwrap_or_else(|| Ground::of(source, key))
    }
}
