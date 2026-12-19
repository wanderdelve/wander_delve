//! A dungeon's ground: the terrain, water, trees and objects of the Land it stands in, with its own
//! structures, slabs and objects. Nothing that walks gets out of its structures but by its ways:
//! their openings to the outside let sight through and stop walkers, as glass does, and no move
//! goes from inside them to outside.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use wanderdelve_source::dungeon::DUNGEONS;
use wanderdelve_source::files::Folder;
use wanderdelve_source::placements::Placements;
use wanderdelve_world::dungeons::{Dungeon, place_of};
use wanderdelve_world::source::Source;

use crate::structures::{PlacedStructure, Placement, PreparedStructure, place};
use crate::{Ground, Result};

/// What a move out of a dungeon's walls runs into (`Ground::enters`).
pub const DUNGEON_EDGE: &str = "the dungeon's edge";

/// The dungeon a ground is of, and where its files are.
pub(crate) struct DungeonAt {
    pub(crate) id: String,
    slug: String,
    folder: Folder,
    key: String,
    /// The Land's placed structures that aren't there in it.
    pub(crate) replaces: HashSet<String>,
}

impl DungeonAt {
    /// Where `dungeon`'s files are; None where the World hasn't got it.
    pub(crate) fn of(source: &Source, dungeon: &Dungeon) -> Option<DungeonAt> {
        let of = source.dungeon(&dungeon.id)?;
        Some(DungeonAt {
            id: dungeon.id.clone(),
            slug: of.slug.clone(),
            folder: of.folder.clone(),
            key: of.key.clone(),
            replaces: dungeon.replaces.iter().cloned().collect(),
        })
    }

    fn dir(&self) -> String {
        format!("{DUNGEONS}/{}/placements", self.key)
    }

    /// The chunks it has placements in, in order.
    pub(crate) fn chunks(&self) -> Vec<(i64, i64)> {
        let mut out: Vec<(i64, i64)> = self
            .folder
            .files(&self.dir())
            .unwrap_or_default()
            .iter()
            .filter_map(|f| wanderdelve_source::land::chunk_coords(f.strip_suffix(".jsonl")?))
            .map(|(x, z)| (i64::from(x), i64::from(z)))
            .collect();
        out.sort_unstable();
        out
    }

    /// Its placements in chunk (cx, cz), their kinds named with their package, since the Land
    /// may be another's.
    pub(crate) fn placements(&self, cx: i32, cz: i32) -> Result<Vec<wanderdelve_source::Placement>> {
        let mut placed = Placements::read_chunk_in(&self.folder, &self.dir(), cx, cz)?;
        for p in &mut placed {
            if wanderdelve_source::names::package_of(&p.kind).is_none() {
                p.kind = wanderdelve_source::names::qualify(&self.slug, &p.kind);
            }
        }
        Ok(placed)
    }
}

impl Ground {
    /// The ground of `dungeon`, one of the World's; None where the World hasn't got it.
    pub fn of_dungeon(source: Arc<Source>, dungeon: &Dungeon) -> Option<Ground> {
        let at = DungeonAt::of(&source, dungeon)?;
        Some(Ground::made(source, &dungeon.land, Some(at)))
    }

    /// The ground of the place `key`, as the game names where a character is: a copy of one of
    /// `dungeons`, the World's, or a continent.
    pub fn of_place(source: Arc<Source>, dungeons: &BTreeMap<String, Dungeon>, key: &str) -> Ground {
        dungeons
            .get(place_of(key))
            .and_then(|dungeon| Ground::of_dungeon(source.clone(), dungeon))
            .unwrap_or_else(|| Ground::of(source, key))
    }

    /// The structure placement `pl` stands: a dungeon's own with its openings to the outside shut
    /// to walkers.
    pub(crate) fn standing_structure(&self, pl: &Placement) -> Result<Option<Arc<PreparedStructure>>> {
        if self.dungeon.is_none() || !self.land_placed()?.own.contains(&pl.id) {
            return self.structure(&pl.structure);
        }
        self.sealed.get(&pl.id, || {
            let Some(prepared) = self.structure(&pl.structure)? else {
                return Ok(None);
            };
            let here = place(prepared.clone(), pl.at, pl.turn);
            let own = self.own_structures()?;
            let within = |x: f64, z: f64| {
                let (x, z) = here.world(x, z);
                own.iter().any(|st| st.within(x, z))
            };
            Ok(Some(Arc::new(prepared.sealed(&within))))
        })
    }

    /// A dungeon's own structures, as they're planned.
    fn own_structures(&self) -> Result<Arc<Vec<PlacedStructure>>> {
        self.own_structures.get(&(), || {
            let land = self.land_placed()?;
            let mut out = Vec::new();
            for pl in land.structures.iter().filter(|pl| land.own.contains(&pl.id)) {
                if let Some(prepared) = self.structure(&pl.structure)? {
                    out.push(place(prepared, pl.at, pl.turn));
                }
            }
            Ok(Arc::new(out))
        })
    }

    /// Whether a move from a to b leaves a dungeon's structures for the outside.
    pub(crate) fn leaves_dungeon(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        if self.dungeon.is_none() {
            return Ok(false);
        }
        let own = self.own_structures()?;
        let within = |p: [f64; 3]| own.iter().any(|st| st.within(p[0], p[2]));
        Ok(within(a) && !within(b))
    }
}
