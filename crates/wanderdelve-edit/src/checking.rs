//! An open Land's checks run on a thread of their own, so a window needn't wait for them: a copy of
//! its records and caves, sharing its ground, with what the checks ask of the packages beside it.

use wanderdelve_source::Dungeon;
use wanderdelve_source::land::Land;
use wanderdelve_source::records::Records;
use wanderdelve_world::dungeons::PORTALS;
use wanderdelve_world::linkstones::LINKSTONES;

use crate::Editing;
use crate::catalog::Catalog;
use crate::outlines::inside;
use crate::ready::Found;
use crate::review::{HubReview, MobReview, Review};
use crate::skilling::Skilling;
use crate::zones::Zone;

/// A Land as it was when it was copied, but for its ground and what's placed on it, which are the
/// open Land's own. Only for looking at: it has nothing that changes it.
pub struct Checking {
    editing: Editing,
    catalog: Result<Catalog, String>,
}

/// A zone's review, with what a window draws of it.
#[derive(Clone, Debug)]
pub struct ZoneCheck {
    pub zone: Zone,
    /// Its levels, its own or its hubs'.
    pub levels: Option<[i64; 2]>,
    pub review: Review,
    pub hubs: Vec<HubReview>,
    pub mobs: Vec<MobReview>,
    /// The roads that go through it, [x, z] ft, each whole.
    pub roads: Vec<Vec<[f64; 2]>>,
}

impl Editing {
    /// The Land copied for checking, to take to another thread.
    pub fn checking(&self) -> Checking {
        let mut package = wanderdelve_source::Package::new(self.package.manifest.clone());
        package.records = self.package.records.clone();
        let land = self.package.lands[&self.land].clone();
        package.lands.insert(self.land.clone(), land);
        // Elsewhere, only the portals and Linkstones, which may be joined to its own.
        let joins = |records: &Records| {
            let mut out = Records::default();
            for kind in [PORTALS, LINKSTONES] {
                for (id, r) in records.of(kind) {
                    let _ = out.insert(kind, id, r.clone());
                }
            }
            out
        };
        for (key, other) in &self.package.lands {
            if let (true, Ok(mut land)) = (*key != self.land, Land::new(key)) {
                land.records = joins(&other.records);
                package.lands.insert(key.clone(), land);
            }
        }
        for (id, other) in &self.package.dungeons {
            if let Ok(mut dungeon) = Dungeon::new(id) {
                dungeon.settings = other.settings.clone();
                dungeon.records = joins(&other.records);
                package.dungeons.insert(id.clone(), dungeon);
            }
        }
        Checking {
            editing: Editing {
                folder: self.folder.clone(),
                package,
                land: self.land.clone(),
                dungeon: self.dungeon.clone(),
                flow: self.flow.clone(),
                terrain: self.terrain.clone(),
                history: Default::default(),
                stroke: None,
                surface: self.surface.as_ref().map(|s| s.for_checks()),
                rows_changed: false,
                row_edits: self.row_edits,
                plans: Default::default(),
            },
            catalog: Err("the package's records haven't been read".into()),
        }
    }
}

impl Checking {
    /// The package's records, read the first time they're asked for.
    fn read_catalog(&mut self) {
        if self.catalog.is_ok() {
            return;
        }
        self.catalog = Catalog::open(self.editing.folder());
        let set = self.editing.surface.as_ref().and_then(|s| s.set.clone());
        if let (Ok(catalog), Some(set)) = (&mut self.catalog, set) {
            catalog.use_set(set);
        }
    }

    /// What isn't ready on the Land, then in the package's lore and origins.
    pub fn not_ready(&mut self) -> Result<Vec<Found>, String> {
        self.read_catalog();
        let mut out = self.editing.not_ready()?;
        let catalog = self.catalog.as_mut().map_err(|e| e.clone())?;
        out.extend(self.editing.package_not_ready(catalog)?);
        Ok(out)
    }

    /// Zone `id`'s review.
    pub fn zone(&mut self, id: &str) -> Result<ZoneCheck, String> {
        self.read_catalog();
        let catalog = self.catalog.as_mut().map_err(|e| e.clone())?;
        let e = &mut self.editing;
        let zone = e.zone(id)?;
        let roads = e
            .roads()
            .iter()
            .map(|r| r.points.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>())
            .filter(|line| line.iter().any(|&at| inside(&zone.points, at)))
            .collect();
        Ok(ZoneCheck {
            levels: e.zone_levels(&zone),
            review: e.review(id, catalog)?,
            hubs: e.zone_hubs(id, catalog)?,
            mobs: e.zone_mobs(id)?,
            roads,
            zone,
        })
    }

    /// How each profession levels through zone `id`, which reads the whole World.
    pub fn skilling(&self, id: &str) -> Result<Skilling, String> {
        self.editing.skilling(id)
    }
}
