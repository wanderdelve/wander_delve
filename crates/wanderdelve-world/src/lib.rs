//! A World as the game reads it, from its package and the packages it's played among (`source`).
//! Read once and never changed, so the server shares it by `Arc`.
//!
//! It reads the World's settings: its continents, the origins characters are made as, with where each
//! starts, its training dummies, the graveyards its Lands keep, the world's classes and origins (`classes`), its
//! creatures, kinds of NPC, kits and the mobs placed on its continents (`creatures`, `kits`,
//! `bodies`), and its items, loot tables and what its professions add to loot (`items`,
//! `professions`).

pub mod achievements;
pub mod areas;
pub mod atmospheres;
#[cfg(test)]
mod atmospheres_tests;
pub mod bodies;
pub mod bodybase;
pub mod boundary;
pub mod classes;
pub mod creatures;
pub mod dialogues;
pub mod dungeons;
#[cfg(test)]
mod dungeons_tests;
pub mod factions;
pub mod flags;
pub mod gathering;
pub mod groups;
#[cfg(test)]
mod groups_tests;
pub mod hirelings;
#[cfg(test)]
mod hirelings_tests;
pub mod items;
pub mod joins;
#[cfg(test)]
mod joins_tests;
pub mod kits;
pub mod linkstones;
pub mod loot;
pub mod masses;
#[cfg(test)]
mod masses_tests;
pub mod names;
#[cfg(test)]
mod names_tests;
mod objectkinds;
pub mod person_look;
#[cfg(test)]
mod person_look_tests;
pub mod professions;
pub mod quests;
#[cfg(test)]
mod quests_tests;
mod recipesources;
pub mod references;
pub mod source;
#[cfg(test)]
mod source_tests;
pub mod switches;
#[cfg(test)]
mod switches_tests;
#[cfg(test)]
mod testworld;
pub mod upgrades;
pub mod zones;

pub use bodies::body_reach;
pub use classes::{Origin, class_as};
pub use creatures::{
    Attack, Creature, Layer, Leash, Levels, Loot, LootItem, PACK_FT, PHASE_LEAST_SECONDS, Patrol, Phase,
    Placed, ROOM_FEATURES, SOLO_TAG, SPOT_FAMILIES, Span, Spot, StandingChange, Tactics, Trains, Triggers,
    Vendor, is_spot_family, spot_family,
};
pub use kits::{AbilityPick, Kit, Kits};
pub use loot::{DropFrom, FixedLoot, LootBand, LootPool, LootTable, Lootable, ProfessionDrop};
use std::collections::BTreeMap;
use wanderdelve_rules::combat::{Ability, Class, Status};
use wanderdelve_rules::items::Library;

use serde::Deserialize;
use source::Source;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the package: {0}")]
    Package(String),
    #[error("{0}: {1}")]
    Json(String, serde_json::Error),
    #[error("this is a version {0} world; the server reads version 2")]
    Version(i64),
}

/// The highest level the game has; a world's level cap is at most this.
pub const MAX_LEVEL: i64 = 60;

/// The hour UTC daily quests open again, when the settings don't say.
pub const DEFAULT_DAILY_RESET: u32 = 10;

/// How near an innkeeper with no rest area of its own you rest, in feet.
pub const INN_RADIUS_FT: f64 = 15.0;

/// A world, read.
#[derive(Clone)]
pub struct World {
    pub name: String,
    /// The continents' keys, in the settings' order.
    pub continents: Vec<Continent>,
    /// The origins the world offers, in the settings' order. Spawns on continents the world hasn't
    /// got are left out.
    pub origins: Vec<OfferedOrigin>,
    pub level_cap: i64,
    /// The training dummies, in the settings' order.
    pub dummies: Vec<Dummy>,
    /// Its own classes, then the other packages' it lists, each with what every class has.
    pub classes: Vec<Arc<Class>>,
    /// Every origin its packages have, its own and the others', by id.
    pub all_origins: BTreeMap<String, Origin>,
    /// Its own abilities and statuses, from abilities/ and statuses/, in order of id, for its
    /// creatures to pick from.
    pub abilities: Vec<Ability>,
    pub statuses: Vec<Status>,
    /// Its creatures, its own and the stock ones, and its kinds of NPC, each in order of id.
    pub creatures: Vec<Arc<Creature>>,
    pub npcs: Vec<Arc<Creature>>,
    /// The mobs and NPCs placed by hand, continent by continent in the settings' order.
    pub placed: Vec<Placed>,
    /// Its dungeons, its own and the other packages', by id, each with what's placed in it.
    pub dungeons: BTreeMap<String, dungeons::Dungeon>,
    /// The open ends of portals nothing's joined to: drawn, dark, and walked into like a wall.
    pub dormant: Vec<dungeons::PortalEnd>,
    /// The portal ends joined to Linkstones, each bringing you out beside its stone.
    pub stone_portals: Vec<joins::StonePortal>,
    /// Where ghosts go, each with a spirit healer, in the settings' order.
    pub graveyards: Vec<Graveyard>,
    /// Its items and templates, its own collections and its professions' before the stock ones.
    pub items: Arc<Library>,
    /// The loot tables lootable objects roll, stock and its own, by id.
    pub loot_tables: BTreeMap<String, LootTable>,
    /// Every origin's names, for the people the game makes, such as hirelings.
    pub names: names::Names,
    /// What each of its professions adds to what mobs drop, by profession id, its items by full id.
    pub profession_drops: BTreeMap<String, Vec<ProfessionDrop>>,
    /// Its package's content, shared with each continent's ground.
    pub source: Arc<Source>,
    /// Each continent's areas, from its regions.json.
    pub areas: BTreeMap<String, Vec<areas::Area>>,
    /// Reputation factions, from factions.json, in order.
    pub factions: Vec<factions::Faction>,
    /// What the game can remember of a character, by id.
    pub flags: BTreeMap<String, flags::Flag>,
    /// From dialogues/, by id.
    pub dialogues: BTreeMap<String, dialogues::Dialogue>,
    /// Each continent's quests, and where they're given and handed in.
    pub quests: quests::Quests,
    /// Its professions, by id, with the recipes it has the makings of.
    pub professions: BTreeMap<String, Arc<professions::Profession>>,
    /// The recipes left out of its professions, by profession id, since it hasn't their makings
    /// or nothing needs what they make.
    pub left_out: BTreeMap<String, Vec<professions::Recipe>>,
    /// The station tags its professions' recipes need, before those it hasn't the makings of
    /// are left out, as stations are read.
    pub station_tags: std::collections::BTreeSet<String>,
    /// Each continent's zones, by continent.
    pub zones: BTreeMap<String, Vec<zones::Zone>>,
    /// Each continent's named locations, by continent.
    pub locations: BTreeMap<String, Vec<zones::Location>>,
    /// Each continent's gathering points, by continent.
    pub gathering: BTreeMap<String, gathering::Gathering>,
    /// The hour UTC daily quests open again: the settings' dailyReset, or 10.
    pub daily_reset: u32,
    /// Its achievements, its own and the stock ones it doesn't turn off.
    pub achievements: achievements::Achievements,
    /// What each release of each of its packages changed the ids of, in order of package and
    /// version.
    pub upgrades: Vec<upgrades::Upgrades>,
}

/// Where a character that lets go of its body goes as a ghost, and where its spirit healer stands:
/// a place on a continent, in feet, `[x, z]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Graveyard {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub continent: String,
    pub at: [f64; 2],
}

/// The graveyards each Land keeps in its `graveyards` records, `{id, name, at}`, on its
/// continent; another package's Land's ids are `<slug>:<id>`. One that doesn't read is left out.
fn land_graveyards(source: &Source) -> Vec<Graveyard> {
    #[derive(Deserialize)]
    struct Kept {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
        at: [f64; 2],
    }
    let mut out = Vec::new();
    for land in &source.lands {
        for (id, v) in source.land_records(&land.continent, "graveyards") {
            match serde_json::from_value::<Kept>(v) {
                Ok(g) => out.push(Graveyard {
                    id: source.as_seen(&land.slug, if g.id.is_empty() { &id } else { &g.id }),
                    name: g.name,
                    continent: land.continent.clone(),
                    at: g.at,
                }),
                Err(e) => tracing::warn!("worlds: skipping {}'s graveyard {id}: {e}", land.continent),
            }
        }
    }
    out
}

/// A training dummy placed on a continent, at a place on it in feet, `[x, z]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Dummy {
    #[serde(default)]
    pub id: String,
    pub continent: String,
    pub at: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Continent {
    pub key: String,
    #[serde(default)]
    pub name: String,
}

/// An origin the world offers: its id, the world's own or another package's, `<slug>:<id>`, and
/// where its characters start.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OfferedOrigin {
    pub origin: String,
    /// The arrivals it starts characters at, by id, another package's Land's as `<slug>:<id>`.
    #[serde(default)]
    pub arrivals: Vec<String>,
    /// Those arrivals, as the Lands keep them, in that order, leaving out any there isn't.
    #[serde(skip)]
    pub starts: Vec<Arrival>,
    /// The classes its characters can take; every class when empty.
    #[serde(default)]
    pub classes: Vec<String>,
}

/// A world's origins: those it offers, in the settings' order, and every one its packages have, by
/// id.
#[derive(Debug, Clone, Default)]
pub struct Origins {
    pub offered: Vec<OfferedOrigin>,
    pub all: BTreeMap<String, Origin>,
}

impl Origins {
    /// The origin a character made as `origin` plays as, as `World::made_as` says.
    pub fn made_as(&self, origin: &str) -> Option<Origin> {
        made_as(&self.offered, &self.all, origin)
    }
}

/// The origin a character made as `origin` plays as: that one, or the first offered for one made
/// before characters had one, from every origin there is. None when it isn't offered.
fn made_as(offered: &[OfferedOrigin], all: &BTreeMap<String, Origin>, origin: &str) -> Option<Origin> {
    let origin = if origin.is_empty() {
        offered.first().map_or(origin, |o| o.origin.as_str())
    } else {
        origin
    };
    if !offered.iter().any(|o| o.origin == origin) {
        return None;
    }
    all.get(origin).cloned()
}

/// How far from a spawn characters arriving at it land, in feet, so they don't stand in each other.
pub const SPAWN_SPREAD_FT: f64 = 20.0;
/// How far from a graveyard or a home characters arriving at it land.
pub const PLACE_SPREAD_FT: f64 = 12.0;

/// Where characters start: a continent, a place on it, in feet, `[x, z]`, the way they face, and
/// its name, if it has one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Arrival {
    pub continent: String,
    pub at: [f64; 2],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub name: String,
}

/// The arrivals each Land keeps in its `arrivals` records, `{id, name, at, yaw}`, by id as the
/// World sees it: another package's Land's as `<slug>:<id>`. One that doesn't read is left out.
fn land_arrivals(source: &Source) -> BTreeMap<String, Arrival> {
    #[derive(Deserialize)]
    struct Kept {
        #[serde(default)]
        name: String,
        at: [f64; 2],
        #[serde(default)]
        yaw: f64,
    }
    let mut out = BTreeMap::new();
    for land in &source.lands {
        for (id, v) in source.land_records(&land.continent, "arrivals") {
            match serde_json::from_value::<Kept>(v) {
                Ok(a) => {
                    let spawn = Arrival {
                        continent: land.continent.clone(),
                        at: a.at,
                        yaw: a.yaw,
                        name: a.name,
                    };
                    out.insert(source.as_seen(&land.slug, &id), spawn);
                }
                Err(e) => tracing::warn!("worlds: skipping {}'s arrival {id}: {e}", land.continent),
            }
        }
    }
    out
}

/// Gives each origin the arrivals it names as where its characters start, in the order it names
/// them, leaving out any there isn't.
fn arrive(source: &Source, origins: &mut [OfferedOrigin]) {
    if origins.iter().all(|o| o.arrivals.is_empty()) {
        return;
    }
    let arrivals = land_arrivals(source);
    for o in origins.iter_mut() {
        o.starts = o
            .arrivals
            .iter()
            .filter_map(|id| {
                let found = arrivals.get(id).cloned();
                if found.is_none() {
                    tracing::warn!("worlds: origin {} names an arrival there isn't: {id}", o.origin);
                }
                found
            })
            .collect();
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(default)]
    version: i64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    continents: Vec<Continent>,
    #[serde(default)]
    origins: Option<Vec<OfferedOrigin>>,
    #[serde(default)]
    level_cap: i64,
    #[serde(default)]
    dummies: Option<Vec<Dummy>>,
    /// The other packages' classes it has, `<slug>:<id>`, beside its own.
    #[serde(default)]
    classes: Option<Vec<String>>,
    daily_reset: Option<i64>,
    /// The files of the world's items and templates, by collection id.
    #[serde(default)]
    item_collections: Option<BTreeMap<String, String>>,
    #[serde(default)]
    item_template_collections: Option<BTreeMap<String, String>>,
    /// Its professions by name, each another package's, `<slug>:<id>`, or its own, by id.
    #[serde(default)]
    professions: Option<BTreeMap<String, String>>,
}

impl World {
    /// Reads the World package in a folder or release zip, alone: one that needs no other package.
    pub fn open(path: &Path) -> Result<Self, Error> {
        Self::open_in(path, &[])
    }

    /// Reads the world at `path` as `open` does, a World package among the packages in folder
    /// `packages` it needs (`PackageSet::among`): the newest of each that meets what's needed. No
    /// other package there is played.
    pub fn open_among(path: &Path, packages: &Path) -> Result<Self, Error> {
        Self::open_in(path, &[packages.to_path_buf()])
    }

    /// Reads the World package at `path` among what it needs of the packages in folders `dirs`.
    fn open_in(path: &Path, dirs: &[std::path::PathBuf]) -> Result<Self, Error> {
        if !wanderdelve_source::files::is_package(path) {
            return Err(Error::Package(format!("{} isn't a package", path.display())));
        }
        let package = |e: wanderdelve_source::Error| Error::Package(e.to_string());
        let own = wanderdelve_source::Manifest::read(
            &wanderdelve_source::files::Folder::open(path).map_err(package)?,
        )
        .map_err(package)?;
        let set = wanderdelve_source::PackageSet::among(path, dirs).map_err(package)?;
        Self::read_package(Arc::new(set), &own.slug)
    }

    /// Just the classes of the world in `files`, as `read` reads them, for what shows their
    /// abilities and statuses by name: none where its settings don't read.
    pub fn classes_in(source: &Source) -> Vec<Arc<Class>> {
        match settings_of(source) {
            Ok(info) => classes::read_classes(source, &info.classes.unwrap_or_default()),
            _ => Vec::new(),
        }
    }

    /// One continent's zones and named locations, as `read` reads them, for a client's map.
    pub fn zones_in(source: &Source, continent: &str) -> (Vec<zones::Zone>, Vec<zones::Location>) {
        let keys = [continent.to_string()];
        let mut zones = zones::read_zones(source, &keys);
        let mut locations = zones::read_locations(source, &keys);
        (
            zones.remove(continent).unwrap_or_default(),
            locations.remove(continent).unwrap_or_default(),
        )
    }

    /// The world's dialogues by id, as `read` reads them, for a client that walks an NPC's talk
    /// itself.
    pub fn dialogues_in(source: &Source) -> BTreeMap<String, dialogues::Dialogue> {
        dialogues::read_dialogues(source)
    }

    /// The origins a world offers and every one there is, read from its files alone, for a client that reads
    /// a character's class as the server does without opening the whole world.
    pub fn origins_in(source: &Source) -> Origins {
        let mut offered = match settings_of(source) {
            Ok(info) => info.origins.unwrap_or_default(),
            _ => Vec::new(),
        };
        arrive(source, &mut offered);
        Origins {
            offered,
            all: classes::read_origins(source),
        }
    }

    /// The class each creature, NPC and usable item casts with, as JSON, as the game plays them
    /// (`creatures/<id>` and `items/<id>`), for what reads more of them than the game plays, such
    /// as how their abilities and statuses look.
    pub fn caster_jsons_in(source: &Source) -> Vec<serde_json::Value> {
        let Ok(info) = settings_of(source) else {
            return Vec::new();
        };
        let mut professions = professions::read_professions(source, &info.professions.unwrap_or_default());
        let library = items::read_items(
            source,
            &info.item_collections.unwrap_or_default(),
            &info.item_template_collections.unwrap_or_default(),
            professions::profession_items(&mut professions),
        );
        let mut out = creatures::class_jsons(source);
        out.extend(items::item_class_jsons(&library));
        out
    }

    /// The JSON of each origin the world offers, its own or another package's, for what reads
    /// more of them than the game plays, such as how their abilities look. Those it can't read are
    /// left out.
    pub fn origin_jsons_in(source: &Source) -> Vec<serde_json::Value> {
        let Ok(info) = settings_of(source) else {
            return Vec::new();
        };
        let mut all = classes::origin_jsons(source);
        info.origins
            .unwrap_or_default()
            .iter()
            .filter_map(|o| all.remove(&o.origin))
            .collect()
    }

    /// The JSON of each of the world's classes, as `classes_in` reads them, for what reads more
    /// of them than the game plays, such as how abilities look. Those that aren't JSON are left out.
    pub fn class_jsons_in(source: &Source) -> Vec<serde_json::Value> {
        let Ok(info) = settings_of(source) else {
            return Vec::new();
        };
        classes::class_sources(source, &info.classes.unwrap_or_default())
            .into_iter()
            .filter_map(|(_, raw)| serde_json::from_slice(&raw).ok())
            .collect()
    }

    /// Reads World package `slug` of `set`.
    pub fn read_package(set: Arc<wanderdelve_source::PackageSet>, slug: &str) -> Result<Self, Error> {
        Self::read(Source::package(set, slug).map_err(|e| Error::Package(e.to_string()))?)
    }

    /// Reads the World of `source`.
    pub fn read(source: Source) -> Result<Self, Error> {
        let source = Arc::new(source);
        let info = settings_of(&source)?;
        if info.version != 2 {
            return Err(Error::Version(info.version));
        }
        let mut origins = info.origins.unwrap_or_default();
        arrive(&source, &mut origins);
        for o in &mut origins {
            o.starts
                .retain(|s| info.continents.iter().any(|c| c.key == s.continent));
        }
        let level_cap = if info.level_cap > 0 {
            info.level_cap.min(MAX_LEVEL)
        } else {
            MAX_LEVEL
        };
        // A package with no World record, such as a Land or a System read alone, has every class
        // and profession its packages have and its own, each profession by its own id.
        let bare = source.records("world").is_empty();
        let classes = info.classes.unwrap_or_else(|| match bare {
            true => source
                .others_ids("classes")
                .into_iter()
                .map(|(slug, id)| source.as_seen(slug, id))
                .collect(),
            false => Vec::new(),
        });
        let classes = classes::read_classes(&source, &classes);
        let all_origins = classes::read_origins(&source);
        let picked = info.professions.unwrap_or_else(|| match bare {
            true => source
                .others_records("professions")
                .iter()
                .filter(|(_, _, v)| v.get(source::OVERRIDES).is_none())
                .map(|(slug, id, _)| (id.clone(), source.as_seen(slug, id)))
                .chain(
                    source
                        .own_records("professions")
                        .into_iter()
                        .map(|(id, _)| (id.clone(), id)),
                )
                .collect(),
            false => BTreeMap::new(),
        });
        let mut professions = professions::read_professions(&source, &picked);
        let mut library = items::read_items(
            &source,
            &info.item_collections.unwrap_or_default(),
            &info.item_template_collections.unwrap_or_default(),
            professions::profession_items(&mut professions),
        );
        // Each class gets what the items you can use carry (ItemClasses).
        let carried = items::item_classes(&library);
        let carried: Vec<&Class> = carried.iter().collect();
        let sizes = bodies::BodySizes::read(&source);
        let classes: Vec<Arc<Class>> = classes
            .into_iter()
            .map(|c| {
                let mut c = Arc::unwrap_or_clone(c);
                c.with_items(&carried);
                for u in c.units.iter_mut().filter(|u| u.reach <= 0.0) {
                    let look = u.look.as_ref().and_then(|l| serde_json::from_str(l.get()).ok());
                    u.reach = sizes.reach_of(&look.unwrap_or_default());
                }
                Arc::new(c)
            })
            .collect();
        let mut profession_drops: BTreeMap<String, Vec<loot::ProfessionDrop>> = professions
            .iter_mut()
            .map(|(id, p)| (id.clone(), full_drop_ids(std::mem::take(&mut p.drops), &library)))
            .collect();
        let loot_tables = items::read_loot_tables(&source);
        let abilities = creatures::read_game_data(&source, "abilities", |a: &Ability| a.id.as_str());
        let statuses = creatures::read_game_data(&source, "statuses", |s: &Status| s.id.as_str());
        let kits = kits::read_kits(&source);
        let mut creatures = creatures::read_creatures(&source);
        let mut npcs = creatures::read_npcs(&source);
        for c in creatures.iter_mut().chain(npcs.iter_mut()) {
            c.kit = creatures::kit_of(c, &abilities, &statuses, &kits);
        }
        {
            let mut all: Vec<&mut Creature> = creatures.iter_mut().chain(npcs.iter_mut()).collect();
            bodies::own_reaches(&source, &mut all);
            sizes.give_reaches(&mut all);
        }
        let creatures: Vec<Arc<Creature>> = creatures.into_iter().map(Arc::new).collect();
        let npcs: Vec<Arc<Creature>> = npcs.into_iter().map(Arc::new).collect();
        let keys: Vec<String> = info.continents.iter().map(|c| c.key.clone()).collect();
        let placed =
            creatures::read_placed_mobs(&source, &keys, &|id| find(&creatures, id).is_some(), &|id| {
                find(&npcs, id).is_some()
            });
        let dungeons = dungeons::read_dungeons(&source, &|id| find(&creatures, id).is_some(), &|id| {
            find(&npcs, id).is_some()
        });
        let station_tags = professions
            .values()
            .flat_map(|p| p.recipes.iter().map(|r| r.station.clone()))
            .filter(|s| !s.is_empty())
            .collect();
        let zones = zones::read_zones(&source, &keys);
        let areas = areas::read_areas(&source, &keys);
        let mut quests = quests::read_quests(&source, &keys);
        objectkinds::key_object_kinds(&source, &mut professions, &mut library, &mut quests);
        let gathering = gathering::read_gathering(&source, &keys, &professions);
        // A package read alone isn't a world with vendors and creatures to give what recipes use,
        // so it keeps every recipe, unless it's asked to be judged as one.
        let mut left_out = BTreeMap::new();
        if !bare || source.alone {
            let creature = |id: &str| find(&creatures, id).map(|c| c.as_ref());
            let givers = recipesources::Givers {
                placed: &placed,
                creature: &creature,
                drops: &profession_drops.clone(),
                gathering: &gathering,
                zones: &zones,
                quests: &quests,
            };
            left_out = recipesources::keep_recipes_with_sources(
                &mut professions,
                &mut library,
                &mut profession_drops,
                &givers,
            );
        }
        let mut w = World {
            name: info.name,
            continents: info.continents,
            origins,
            level_cap,
            dummies: info.dummies.unwrap_or_default(),
            classes,
            all_origins,
            abilities,
            statuses,
            creatures,
            npcs,
            placed,
            dungeons,
            dormant: dungeons::dormant_ends(&source),
            stone_portals: joins::stone_portals(&source),
            graveyards: land_graveyards(&source),
            items: Arc::new(library),
            loot_tables,
            names: names::read_names(&source),
            profession_drops,
            locations: zones::read_locations(&source, &keys),
            areas,
            factions: factions::read_factions(&source),
            flags: flags::read_flags(&source),
            dialogues: dialogues::read_dialogues(&source),
            quests,
            professions: professions.into_iter().map(|(k, p)| (k, Arc::new(p))).collect(),
            left_out,
            station_tags,
            zones,
            gathering,
            daily_reset: info
                .daily_reset
                .filter(|h| (0..24).contains(h))
                .map_or(DEFAULT_DAILY_RESET, |h| h as u32),
            source: source.clone(),
            achievements: achievements::Achievements::default(),
            upgrades: upgrades::read_upgrades(&source),
        };
        w.achievements = achievements::read_achievements(&w, &source);
        for i in 0..w.placed.len() {
            let p = &w.placed[i];
            if !p.innkeeper || p.rest_area.is_empty() || !p.rest.is_empty() {
                continue;
            }
            match w.area(&p.continent, &p.rest_area).map(|a| a.points.clone()) {
                Some(points) => w.placed[i].rest = points,
                None => tracing::warn!(
                    "innkeeper {} points at a rest area there isn't: {}",
                    p.id,
                    p.rest_area
                ),
            }
        }
        let mut refilling = std::collections::BTreeSet::new();
        let lands: std::collections::BTreeSet<String> =
            w.placed.iter().map(|p| p.continent.clone()).collect();
        for c in &lands {
            for (id, r) in source.land_records(c, "spawn-areas") {
                if r.get("refill").and_then(serde_json::Value::as_bool) == Some(true) {
                    refilling.insert((c.clone(), id));
                }
            }
        }
        for p in &mut w.placed {
            p.refill =
                !p.spawn_area.is_empty() && refilling.contains(&(p.continent.clone(), p.spawn_area.clone()));
        }
        Ok(w)
    }

    /// Whether a place on a continent is in an innkeeper's rest area: inside its outline, or near
    /// it when it has none.
    pub fn resting(&self, continent: &str, x: f64, z: f64) -> bool {
        self.placed
            .iter()
            .filter(|p| p.innkeeper && p.continent == continent)
            .any(|p| {
                if p.rest.len() >= 3 {
                    areas::in_polygon(&p.rest, [x, z])
                } else {
                    (x - p.at.0[0]).hypot(z - p.at.0[2]) <= INN_RADIUS_FT
                }
            })
    }

    /// The class with that id, if the world has it.
    pub fn class(&self, id: &str) -> Option<&Arc<Class>> {
        self.classes.iter().find(|c| c.id == id)
    }

    /// The creature with that id, or None.
    pub fn creature(&self, id: &str) -> Option<&Arc<Creature>> {
        find(&self.creatures, id)
    }

    /// The area with that id on a continent, or None.
    pub fn area(&self, continent: &str, id: &str) -> Option<&areas::Area> {
        self.areas.get(continent)?.iter().find(|a| a.id == id)
    }

    /// The faction with that id, or None.
    pub fn faction(&self, id: &str) -> Option<&factions::Faction> {
        self.factions.iter().find(|f| f.id == id)
    }

    /// The kind of NPC with that id, or None.
    pub fn npc(&self, id: &str) -> Option<&Arc<Creature>> {
        find(&self.npcs, id)
    }

    /// What a placed mob is: its creature, or for an NPC its kind.
    pub fn creature_of(&self, p: &Placed) -> Option<&Arc<Creature>> {
        if p.creature.is_empty() {
            self.npc(&p.npc)
        } else {
            self.creature(&p.creature)
        }
    }

    /// One of the origins its packages have, by id.
    pub fn origin(&self, id: &str) -> Option<Origin> {
        self.all_origins.get(id).cloned()
    }

    /// The origin a character made as `origin` plays as: that one, or the world's first for one
    /// made before characters had one. None when the world offers neither.
    pub fn made_as(&self, origin: &str) -> Option<Origin> {
        made_as(&self.origins, &self.all_origins, origin)
    }

    /// The class a character of a class and origin plays: the class with its origin's abilities,
    /// statuses and passives after its own (Go's World.ClassAs).
    pub fn class_as(&self, class: &str, origin: &str) -> Option<Arc<Class>> {
        let class = self.class(class)?;
        Some(class_as(class, self.made_as(origin).as_ref()))
    }

    pub fn has_continent(&self, key: &str) -> bool {
        self.continents.iter().any(|c| c.key == key)
    }

    /// Whether the world offers an origin, by id.
    pub fn offers(&self, origin: &str) -> bool {
        self.origins.iter().any(|o| o.origin == origin)
    }

    /// Whether a character made as `origin` can take `class` here: one its origin lists, or any when
    /// it lists none. A character made before characters had an origin (`""`) is the world's first.
    pub fn allows(&self, origin: &str, class: &str) -> bool {
        let origin = self.played_as(origin);
        match self.origins.iter().find(|o| o.origin == origin) {
            Some(o) => o.classes.is_empty() || o.classes.iter().any(|c| c == class),
            None => self.origins.is_empty(),
        }
    }

    /// Where a character of an origin starts: the spawn `start` names, by its place in the origin's
    /// list, or the first. A character with no origin starts at the first origin's first spawn. None
    /// when the world doesn't offer the origin or hasn't that spawn.
    pub fn spawn_of(&self, origin: &str, start: Option<i64>) -> Option<&Arrival> {
        if origin.is_empty() {
            return self.origins.iter().find_map(|o| o.starts.first());
        }
        let o = self.origins.iter().find(|o| o.origin == origin)?;
        let i = usize::try_from(start.unwrap_or(0)).ok()?;
        o.starts.get(i)
    }

    fn played_as<'a>(&'a self, origin: &'a str) -> &'a str {
        if origin.is_empty() {
            self.origins.first().map_or(origin, |o| o.origin.as_str())
        } else {
            origin
        }
    }
}

/// Drops with their items' full ids (fullItemIDs).
fn full_drop_ids(mut drops: Vec<ProfessionDrop>, lib: &Library) -> Vec<ProfessionDrop> {
    for d in &mut drops {
        if !d.item.is_empty() {
            d.item = lib.item_id(&d.item).to_string();
        }
        for t in &mut d.tiered {
            *t = lib.item_id(t).to_string();
        }
    }
    drops
}

/// The creature with that id in a list in order of id.
fn find<'a>(list: &'a [Arc<Creature>], id: &str) -> Option<&'a Arc<Creature>> {
    list.binary_search_by(|c| c.id.as_str().cmp(id))
        .ok()
        .map(|i| &list[i])
}

#[cfg(test)]
mod creatures_tests;

/// The World's settings, as its source has them.
fn settings_of(source: &Source) -> Result<Settings, Error> {
    serde_json::from_value(source.settings()).map_err(|e| Error::Json("settings".into(), e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testworld::TestWorld;
    use wanderdelve_source::testing;

    /// Settings that don't read as a world's.
    const BAD_SETTINGS: &str = r#"{"origins": 5, "classes": 5}"#;

    /// The content of a World with settings `json` and no Lands.
    fn source(json: &str) -> (tempfile::TempDir, Source) {
        TestWorld::new(json, &[]).source()
    }

    const TWO_ORIGINS: &str = r#"{"name": "Test", "levelCap": 99,
        "origins": [
            {"origin": "stock-gameplay:human", "arrivals": ["m1", "gone", "i1"], "classes": ["stock-gameplay:warrior"]},
            {"origin": "stock-gameplay:elf", "arrivals": ["i2"]}
        ]}"#;

    /// A World of TWO_ORIGINS, Lands main and isle, and the arrivals they pick.
    fn two_origins() -> TestWorld {
        TestWorld::new(TWO_ORIGINS, &["main", "isle"])
            .land("main", "arrivals", r#"[{"id": "m1", "at": [1, 2]}]"#)
            .land(
                "isle",
                "arrivals",
                r#"[{"id": "i1", "at": [3, 4]}, {"id": "i2", "at": [5, 6], "yaw": 1.5}]"#,
            )
    }

    #[test]
    fn reads_just_a_worlds_classes() {
        let settings = r#"{"name": "Test", "classes": ["stock-gameplay:warrior"]}"#;
        let (_dir, files) = source(settings);
        let ids: Vec<String> = World::classes_in(&files).iter().map(|c| c.id.clone()).collect();
        let whole: Vec<String> = TestWorld::new(settings, &[])
            .open()
            .classes
            .iter()
            .map(|c| c.id.clone())
            .collect();
        assert!(!ids.is_empty());
        assert_eq!(ids, whole);
        let jsons = World::class_jsons_in(&files);
        assert_eq!(jsons.len(), ids.len());
        assert_eq!(jsons[0]["id"], ids[0].as_str());
        let (_dir, bad) = source(BAD_SETTINGS);
        assert!(World::classes_in(&bad).is_empty());
        assert!(World::class_jsons_in(&bad).is_empty());
    }

    #[test]
    fn reads_what_creatures_and_items_cast_with_as_the_game_names_it() {
        let files = Source::package(testing::fixture_set(), testing::FIXTURE).unwrap();
        let casters = World::caster_jsons_in(&files);
        let find = |id: &str| {
            casters
                .iter()
                .find(|c| c["id"] == id)
                .unwrap_or_else(|| panic!("{id}"))
        };
        // A creature's kit abilities, with their params set and their sounds, and its kits' statuses.
        let bear = find("creatures/stock-gameplay:bear");
        let ids: Vec<&str> = bear["abilities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["stock-gameplay:beast/bite", "stock-gameplay:beast/hide"]);
        assert!(
            bear["abilities"][0]["sounds"]
                .as_array()
                .is_some_and(|s| !s.is_empty())
        );
        assert!(!bear["statuses"].as_array().unwrap().is_empty());
        let kit = kits::read_kits(&files);
        let pick = kits::AbilityPick {
            id: "stock-gameplay:beast/bite".into(),
            ..Default::default()
        };
        let typed = kits::kit_ability(&kit, &pick).unwrap();
        let json = kits::kit_ability_json(&kit, &pick).unwrap();
        assert_eq!(json["id"], typed.id.as_str());
        // An item's use, and its statuses, under the ids play gives them.
        let bomb = find("items/stock-gameplay:copper-bomb");
        assert_eq!(bomb["abilities"][0]["id"], "item:stock-gameplay:copper-bomb");
        let status = bomb["statuses"][0]["id"].as_str().unwrap();
        assert!(status.starts_with("item:stock-gameplay:copper-bomb#"), "{status}");
        assert!(World::caster_jsons_in(&source(BAD_SETTINGS).1).is_empty());
    }

    #[test]
    fn a_creature_casts_with_the_worlds_abilities_its_on_death_and_its_stealths_kit() {
        let mut world = TestWorld::new(r#"{"name": "T"}"#, &[]).record(
            "creatures",
            "lurk0001",
            r#"{"id": "lurk0001", "name": "Lurker", "abilities": [{"id": "gnaw"}, {"id": "gnaw"}, {"id": "missing"}, {"id": "swamp/spit"}],
                "onDeath": "burst", "stealthed": "stock-gameplay:beast/hide"}"#,
        );
        for (id, sound) in [("gnaw", "crunch"), ("burst", "pop")] {
            world = world.record(
                "abilities",
                id,
                &format!(r#"{{"id": "{id}", "sounds": [{{"sound": "{sound}", "when": "impact"}}]}}"#),
            );
        }
        let (_dir, source) = world
            .record("statuses", "wet", r#"{"id": "wet"}"#)
            .record(
                "kits",
                "swamp",
                r#"{"id": "swamp", "abilities": [{"id": "spit", "ability": {"name": "Spit", "target": "enemy"}}],
                "statuses": [{"id": "slimed"}]}"#,
            )
            // A world's kit can't stand in for one the game ships.
            .record(
                "kits",
                "beast",
                r#"{"id": "beast", "abilities": [], "statuses": []}"#,
            )
            .source();
        let casters = World::caster_jsons_in(&source);
        let lurker = casters.iter().find(|c| c["id"] == "creatures/lurk0001").unwrap();
        let ids: Vec<&str> = lurker["abilities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["gnaw", "swamp/spit", "burst"]);
        let statuses: Vec<&str> = lurker["statuses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["id"].as_str().unwrap())
            .collect();
        assert_eq!(statuses[..2], ["wet", "slimed"]);
        assert!(statuses.len() > 1, "the beast kit's statuses: {statuses:?}");
    }

    #[test]
    fn reads_the_json_of_the_origins_offered_as_the_world_changes_them() {
        let (_dir, files) = two_origins()
            .record(
                "origins",
                "our-elf",
                r#"{"$overrides": "stock-gameplay:elf", "name": "Our elf"}"#,
            )
            .source();
        let jsons = World::origin_jsons_in(&files);
        assert_eq!(jsons.len(), 2);
        assert!(jsons[0]["abilities"].as_array().is_some_and(|a| !a.is_empty()));
        assert_eq!(jsons[1]["name"], "Our elf");
        assert!(World::origin_jsons_in(&source(BAD_SETTINGS).1).is_empty());
    }

    #[test]
    fn reads_settings_of() {
        let w = two_origins().open();
        assert_eq!(w.name, "Test");
        assert_eq!(w.level_cap, MAX_LEVEL);
        assert!(w.has_continent("isle"));
        assert!(!w.has_continent("gone"));
        assert_eq!(
            w.origins[0].starts.len(),
            2,
            "the arrival there isn't is left out"
        );
    }

    #[test]
    fn finds_where_characters_start() {
        let w = two_origins().open();
        assert_eq!(w.spawn_of("stock-gameplay:human", None).unwrap().at, [1.0, 2.0]);
        assert_eq!(
            w.spawn_of("stock-gameplay:human", Some(1)).unwrap().at,
            [3.0, 4.0]
        );
        assert_eq!(w.spawn_of("stock-gameplay:human", Some(2)), None);
        assert_eq!(w.spawn_of("stock-gameplay:human", Some(-1)), None);
        assert_eq!(w.spawn_of("stock-gameplay:elf", None).unwrap().continent, "isle");
        assert_eq!(w.spawn_of("stock-gameplay:elf", None).unwrap().yaw, 1.5);
        assert_eq!(
            w.spawn_of("stock-gameplay:human", None).unwrap().yaw,
            0.0,
            "facing +z by default"
        );
        assert_eq!(w.spawn_of("stock/orc", None), None);
        assert_eq!(w.spawn_of("", None).unwrap().at, [1.0, 2.0]);
    }

    #[test]
    fn reads_just_a_worlds_origins_and_plays_them_as_the_world_does() {
        let (_dir, files) = two_origins().source();
        let origins = World::origins_in(&files);
        let w = two_origins().open();
        for origin in ["stock-gameplay:elf", "stock-gameplay:human", "", "stock/orc"] {
            let id = |o: Option<Origin>| o.map(|o| o.id);
            assert_eq!(id(origins.made_as(origin)), id(w.made_as(origin)), "{origin}");
        }
        assert_eq!(
            origins.made_as("").map(|o| o.id),
            Some("stock-gameplay:human".into())
        );
        assert_eq!(origins.made_as("stock/orc").map(|o| o.id), None);
    }

    #[test]
    fn says_which_origins_and_classes_it_allows() {
        let w = two_origins().open();
        assert!(w.offers("stock-gameplay:elf"));
        assert!(!w.offers("stock/orc"));
        assert!(w.allows("stock-gameplay:human", "stock-gameplay:warrior"));
        assert!(!w.allows("stock-gameplay:human", "stock-gameplay:paladin"));
        assert!(w.allows("stock-gameplay:elf", "stock-gameplay:paladin"));
        assert!(
            !w.allows("", "stock-gameplay:paladin"),
            "no origin plays as the first"
        );
        assert!(!w.allows("stock/orc", "stock-gameplay:warrior"));
    }

    #[test]
    fn a_world_with_no_origins_allows_any_class() {
        let w = TestWorld::new(r#"{"levelCap": 20}"#, &["main"]).open();
        assert!(w.allows("", "stock-gameplay:warrior"));
        assert_eq!(w.spawn_of("", None), None);
        assert_eq!(w.level_cap, 20);
    }

    #[test]
    fn a_folder_of_items_no_collection_names_is_a_collection_of_its_name() {
        let w = TestWorld::new(r#"{}"#, &["main"])
            .record("items", "stash/ring", r#"{"id": "ring", "name": "Ring"}"#)
            .open();
        assert!(w.items.item("stash/ring").is_some());
    }

    #[test]
    fn a_package_with_no_world_record_has_every_class_and_profession_its_packages_have() {
        let mut land = testing::bare();
        land.records = wanderdelve_source::Records::default();
        let (_dir, _path, set) = testing::set_with(&mut land);
        let w = World::read_package(set, "bare").unwrap();
        assert!(w.class("stock-gameplay:warrior").is_some());
        assert!(w.professions.contains_key("mining"));
    }

    #[test]
    fn origins_start_at_the_arrivals_they_pick_from_the_lands() {
        let w = TestWorld::new(
            r#"{"origins": [
                {"origin": "stock-gameplay:human", "arrivals": ["dock", "gate", "gone"]},
                {"origin": "stock-gameplay:elf", "arrivals": ["cove"]}]}"#,
            &["main", "isle"],
        )
        .land(
            "main",
            "arrivals",
            r#"[{"id": "gate", "name": "North Gate", "at": [10, 20], "yaw": 90}]"#,
        )
        .land(
            "isle",
            "arrivals",
            r#"[{"id": "dock", "at": [5, 6]}, {"id": "cove", "at": [7, 8]}]"#,
        )
        .open();
        let human = &w.origins[0].starts;
        let picked: Vec<(&str, [f64; 2], &str)> = human
            .iter()
            .map(|s| (s.continent.as_str(), s.at, s.name.as_str()))
            .collect();
        assert_eq!(
            picked,
            [("isle", [5.0, 6.0], ""), ("main", [10.0, 20.0], "North Gate")]
        );
        assert_eq!(human[1].yaw, 90.0);
        assert_eq!(
            w.spawn_of("stock-gameplay:human", Some(1)).unwrap().name,
            "North Gate"
        );
        assert_eq!(w.origins[1].starts[0].at, [7.0, 8.0]);
    }

    #[test]
    fn reads_classes_origins_and_dummies() {
        let w = TestWorld::new(
            r#"{"origins": [{"origin": "stock-gameplay:human", "arrivals": ["start"]}],
                "classes": ["stock-gameplay:warrior", "stock/nope", "stock-gameplay:warrior"],
                "dummies": [{"id": "d1", "continent": "main", "at": [10, 20]}],
                "professions": {"tailoring": "stock-gameplay:tailoring"}}"#,
            &["main"],
        )
        .record(
            "classes",
            "mine",
            r#"{"id": "mine", "name": "Mine", "abilities": [{"id": "jab", "name": "Jab"}]}"#,
        )
        .record("classes", "bad", r#"{"id": "bad", "abilities": "none"}"#)
        .land(
            "main",
            "graveyards",
            r#"[{"id": "g2", "name": "Hill", "at": [7, 8]}]"#,
        )
        .open();
        let ids: Vec<&str> = w.classes.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["mine", "stock-gameplay:warrior"]);
        let mine = w.class("mine").unwrap();
        assert!(mine.ability("homeward").is_some(), "with what every class has");
        assert_eq!(w.dummies[0].at, [10.0, 20.0]);
        assert_eq!(w.graveyards.len(), 1, "only the Land's");
        let hill = &w.graveyards[0];
        assert_eq!(
            (
                hill.id.as_str(),
                hill.name.as_str(),
                hill.continent.as_str(),
                hill.at
            ),
            ("g2", "Hill", "main", [7.0, 8.0])
        );
        let cloth = &w.profession_drops["tailoring"][0];
        assert!(
            cloth.tiered[0].starts_with("stock-gameplay:tailoring/")
                || cloth.tiered[0].starts_with("stock-gameplay:")
        );
        assert!(w.items.item("stock-gameplay:oat-cake").is_some());
        assert!(
            w.items
                .items
                .keys()
                .any(|id| id.starts_with("stock-gameplay:tailoring/"))
        );
        assert_eq!(
            w.origin("stock-gameplay:human").unwrap().id,
            "stock-gameplay:human"
        );
        let played = w.class_as("mine", "stock-gameplay:human").unwrap();
        assert!(played.ability("ohsprint").is_some(), "with its origin's");
        assert!(
            w.class_as("mine", "stock/orc")
                .unwrap()
                .ability("ohsprint")
                .is_none()
        );
        assert!(w.class_as("gone", "stock-gameplay:human").is_none());
    }

    #[test]
    fn refuses_other_versions_and_what_isnt_a_package() {
        let mut world = wanderdelve_source::testing::bare();
        world.manifest.dependencies.clear();
        wanderdelve_source::testing::set_setting(&mut world, "version", serde_json::json!(1));
        let (_dir, path, _set) = wanderdelve_source::testing::set_with(&mut world);
        assert!(matches!(World::open(&path), Err(Error::Version(1))));

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), r#"{"version": 2}"#).unwrap();
        assert!(matches!(World::open(dir.path()), Err(Error::Package(..))));
    }
}
