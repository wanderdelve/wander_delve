//! A dungeon's ground: its own structures, slabs and objects, with no terrain or water under or round
//! them. Nothing that walks gets out of its structures but by its ways: no move goes from inside them
//! to outside, where there's nothing to stand on.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_source::dungeon::DUNGEONS;
use wanderdelve_source::files::Folder;
use wanderdelve_source::placements::Placements;
use wanderdelve_world::dungeons::{Dungeon, ground_name, place_of};
use wanderdelve_world::source::Source;

use crate::structures::{PlacedStructure, place};
use crate::{Ground, LandAt, Result};

/// What a move out of a dungeon's walls runs into (`Ground::enters`).
pub const DUNGEON_EDGE: &str = "the dungeon's edge";

/// What of a dungeon its ground holds: what an editor's tool for one stage shows, or all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    /// Its masses' floors, and nothing else: no structures, slabs or objects.
    Masses,
    /// Nothing at all, for a view drawn wholly over it, as the floor plan view is.
    Bare,
    /// Its structures and slabs, empty: no objects, neither those placed nor those the structures
    /// bring, and no Linkstones.
    Structures,
    /// Everything that's played in, and no masses.
    #[default]
    Play,
}

/// The dungeon a ground is of, and where its files are.
pub(crate) struct DungeonAt {
    pub(crate) id: String,
    slug: String,
    folder: Folder,
    key: String,
    /// Its placements as they stand in an editor, in place of those saved.
    placed: Option<Arc<Placements>>,
    /// What of it the ground holds.
    pub(crate) layer: Layer,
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
            placed: None,
            layer: Layer::Play,
        })
    }

    /// Where its Land's files would be, if it had one: there's nothing there.
    pub(crate) fn no_land(&self) -> LandAt {
        LandAt {
            slug: self.slug.clone(),
            folder: self.folder.clone(),
            key: ground_name(&self.key),
        }
    }

    fn dir(&self) -> String {
        format!("{DUNGEONS}/{}/placements", self.key)
    }

    /// The chunks it has placements in, in order.
    pub(crate) fn chunks(&self) -> Vec<(i64, i64)> {
        if let Some(placed) = &self.placed {
            return placed
                .chunks()
                .map(|(x, z)| (i64::from(x), i64::from(z)))
                .collect();
        }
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

    /// Its placements in chunk (cx, cz), their kinds named with their package.
    pub(crate) fn placements(&self, cx: i32, cz: i32) -> Result<Vec<wanderdelve_source::Placement>> {
        if self.layer != Layer::Play {
            return Ok(Vec::new());
        }
        let mut placed = match &self.placed {
            Some(placed) => placed.chunk(cx, cz).to_vec(),
            None => Placements::read_chunk_in(&self.folder, &self.dir(), cx, cz)?,
        };
        for p in &mut placed {
            if wanderdelve_source::names::package_of(&p.kind).is_none() {
                p.kind = wanderdelve_source::names::qualify(&self.slug, &p.kind);
            }
        }
        Ok(placed)
    }
}

impl Ground {
    /// The ground of `dungeon`, one of the World's: an instanced Land's own, or an old dungeon's;
    /// None where the World hasn't got it.
    pub fn of_dungeon(source: Arc<Source>, dungeon: &Dungeon) -> Option<Ground> {
        if dungeon.land {
            source.land(&dungeon.id)?;
            return Some(Ground::of(source, &dungeon.id));
        }
        let at = DungeonAt::of(&source, dungeon)?;
        Some(Ground::made(source, &ground_name(&dungeon.id), Some(at)))
    }

    /// Only `layer` of `dungeon`'s ground, such as its masses for the masses tool.
    pub fn of_dungeon_layer(source: Arc<Source>, dungeon: &Dungeon, layer: Layer) -> Option<Ground> {
        let mut at = DungeonAt::of(&source, dungeon)?;
        at.layer = layer;
        Some(Ground::made(source, &ground_name(&dungeon.id), Some(at)))
    }

    /// The ground of `dungeon` with `placed` as its placements, such as an editor's that aren't
    /// saved yet, in place of those saved.
    pub fn of_dungeon_placed(source: Arc<Source>, dungeon: &Dungeon, placed: Placements) -> Option<Ground> {
        let mut at = DungeonAt::of(&source, dungeon)?;
        at.placed = Some(Arc::new(placed));
        Some(Ground::made(source, &ground_name(&dungeon.id), Some(at)))
    }

    /// The ground of the place `key`, as the game names where a character is: a copy of one of
    /// `dungeons`, the World's, or a continent.
    pub fn of_place(source: Arc<Source>, dungeons: &BTreeMap<String, Dungeon>, key: &str) -> Ground {
        dungeons
            .get(place_of(key))
            .and_then(|dungeon| Ground::of_dungeon(source.clone(), dungeon))
            .unwrap_or_else(|| Ground::of(source, key))
    }

    /// Whether there's an outside, with a sky over it and a sea round it: not in a dungeon.
    pub fn has_outside(&self) -> bool {
        self.dungeon.is_none()
    }

    /// A dungeon's structures.
    fn own_structures(&self) -> Result<Arc<Vec<PlacedStructure>>> {
        self.own_structures.get(&(), || {
            let land = self.land_placed()?;
            let mut out = Vec::new();
            for pl in &land.structures {
                if let Some(prepared) = self.structure(&pl.structure)? {
                    out.push(place(prepared, pl.at, pl.turn));
                }
            }
            Ok(Arc::new(out))
        })
    }

    /// The box round a dungeon's structures, across the ground, x0, z0, x1, z1, and the foot of the
    /// lowest; None for a Land or a dungeon with none. What's seen round it stands past it.
    pub fn dungeon_extent(&self) -> Option<[f64; 5]> {
        self.dungeon.as_ref()?;
        let own = self.own_structures().ok()?;
        let mut out: Option<[f64; 5]> = None;
        for ps in own.iter() {
            let [x0, y0, z0, x1, _, z1] = ps.prepared().bounds();
            if !(x0.is_finite() && x1.is_finite()) {
                continue;
            }
            for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
                let (wx, wz) = ps.world(x, z);
                let foot = y0 + ps.at()[1];
                let e = out.get_or_insert([wx, wz, wx, wz, foot]);
                *e = [
                    e[0].min(wx),
                    e[1].min(wz),
                    e[2].max(wx),
                    e[3].max(wz),
                    e[4].min(foot),
                ];
            }
        }
        out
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
