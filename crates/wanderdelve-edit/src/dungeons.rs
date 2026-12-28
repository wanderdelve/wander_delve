//! A package's dungeons: making one, changing its settings and taking one away, and opening one to
//! place things in. An open dungeon is held as a Land with no ground, so all that places, moves and
//! undoes things on a Land does it in a dungeon too, each at a height of its own.

use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_source::dungeon::{DUNGEONS, Dungeon};
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::Land;
use wanderdelve_world::dungeons::{DungeonSky, Scenery, SkyKind, SkyTime, ground_name};

use crate::Editing;
use crate::packages::slug_for;

/// The kinds of records a dungeon keeps.
const KINDS: [&str; 12] = [
    crate::building::KIND,
    crate::templates::SLABS,
    crate::units::KIND,
    crate::portals::KIND,
    crate::linkstones::KIND,
    crate::graph::SECTIONS,
    crate::graph::SPACES,
    crate::graph::PATHS,
    crate::graph::ROUTES,
    crate::masses::MASSES,
    crate::masses::MARKS,
    crate::groups::GROUPS,
];

/// A dungeon's settings, and its id.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DungeonRow {
    pub id: String,
    pub name: String,
    /// The levels it's for, lowest and highest.
    pub levels: [i64; 2],
    /// The most characters in one copy of it.
    pub players: i64,
    /// How far you see in it, ft, where it's less than your own setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sight: Option<f64>,
    /// What's seen over it and round it.
    pub sky: DungeonSky,
    /// Whether players can reset their copies of it.
    pub resettable: bool,
    /// How long its mobs stay dead, in seconds, where a mob doesn't say.
    pub respawn: f64,
    /// How far apart its masses are put by default, ft. Nothing has to keep to it.
    #[serde(rename = "wallWidth")]
    pub wall_width: f64,
}

/// What to set of a dungeon: each part given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DungeonChange {
    pub name: Option<String>,
    pub levels: Option<[i64; 2]>,
    pub players: Option<i64>,
    /// None in it goes back to seeing as far as your own setting.
    pub sight: Option<Option<f64>>,
    /// Its kind of sky, time of day and scenery.
    pub sky_kind: Option<SkyKind>,
    pub time: Option<SkyTime>,
    pub scenery: Option<Scenery>,
    pub resettable: Option<bool>,
    /// How long its mobs stay dead, in seconds, where a mob doesn't say.
    pub respawn: Option<f64>,
    /// How far apart its masses are put by default, ft.
    pub wall_width: Option<f64>,
}

impl DungeonChange {
    fn set(&self, settings: &mut Map<String, Value>) -> Result<(), String> {
        if let Some(name) = &self.name {
            let name = name.trim();
            if name.is_empty() {
                return Err("A dungeon needs a name.".into());
            }
            settings.insert("name".into(), name.into());
        }
        if let Some([low, high]) = self.levels {
            if low < 1 || high < low {
                return Err("A dungeon's levels go from 1 or more, lowest first.".into());
            }
            settings.insert("levels".into(), json!([low, high]));
        }
        if let Some(players) = self.players {
            if players < 1 {
                return Err("A dungeon is for 1 player or more.".into());
            }
            settings.insert("players".into(), players.into());
        }
        match self.sight {
            None => {}
            Some(None) => {
                settings.remove("sight");
            }
            Some(Some(ft)) if ft.is_finite() && ft > 0.0 => {
                settings.insert("sight".into(), json!(ft));
            }
            Some(_) => return Err("You see over 0 ft in a dungeon.".into()),
        }
        if self.sky_kind.is_some() || self.time.is_some() || self.scenery.is_some() {
            let mut sky = sky_of(settings);
            sky.kind = self.sky_kind.unwrap_or(sky.kind);
            sky.time = self.time.unwrap_or(sky.time);
            sky.scenery = self.scenery.unwrap_or(sky.scenery);
            // As it is unless it says is left unsaid.
            if sky == DungeonSky::default() {
                settings.remove("sky");
            } else {
                settings.insert("sky".into(), json!(sky));
            }
        }
        if let Some(ft) = self.wall_width {
            if !(ft.is_finite() && ft > 0.0) {
                return Err("A dungeon's wall width is over 0 ft.".into());
            }
            // As it is unless it says is left unsaid.
            match ft == wanderdelve_world::masses::WALL_WIDTH_FT {
                true => settings.remove("wallWidth"),
                false => settings.insert("wallWidth".into(), ft.into()),
            };
        }
        if let Some(seconds) = self.respawn {
            if !(seconds.is_finite() && seconds > 0.0) {
                return Err("A dungeon's mobs stay dead for over 0 seconds.".into());
            }
            // As it is unless it says is left unsaid.
            match seconds == wanderdelve_world::dungeons::RESPAWN {
                true => settings.remove("respawn"),
                false => settings.insert("respawn".into(), seconds.into()),
            };
        }
        match self.resettable {
            None => {}
            // As it is unless it says is left unsaid.
            Some(true) => {
                settings.remove("resettable");
            }
            Some(false) => {
                settings.insert("resettable".into(), false.into());
            }
        }
        Ok(())
    }
}

impl DungeonRow {
    pub(crate) fn of(id: &str, settings: &Map<String, Value>) -> DungeonRow {
        let levels = settings.get("levels").cloned().unwrap_or_default();
        DungeonRow {
            id: id.into(),
            name: settings
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            levels: serde_json::from_value(levels).unwrap_or([1, 1]),
            players: settings.get("players").and_then(Value::as_i64).unwrap_or(1),
            sight: settings.get("sight").and_then(Value::as_f64),
            sky: sky_of(settings),
            resettable: settings
                .get("resettable")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            respawn: settings
                .get("respawn")
                .and_then(Value::as_f64)
                .unwrap_or(wanderdelve_world::dungeons::RESPAWN),
            wall_width: settings
                .get("wallWidth")
                .and_then(Value::as_f64)
                .unwrap_or(wanderdelve_world::masses::WALL_WIDTH_FT),
        }
    }
}

/// What a dungeon's settings say is seen over it and round it.
fn sky_of(settings: &Map<String, Value>) -> DungeonSky {
    settings
        .get("sky")
        .and_then(|s| serde_json::from_value(s.clone()).ok())
        .unwrap_or_default()
}

/// Dungeon `id`'s settings, or that there's none.
fn settings(folder: &Folder, id: &str) -> Result<Map<String, Value>, String> {
    let all = folder.folders(DUNGEONS).map_err(|e| e.to_string())?;
    if !all.iter().any(|d| d == id) {
        return Err(format!("the package has no dungeon {id}"));
    }
    Dungeon::settings(folder, id).map_err(|e| e.to_string())
}

/// The dungeons of the package in source folder `folder`, in order of id.
pub fn dungeons(folder: &Path) -> Result<Vec<DungeonRow>, String> {
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    let ids = at.folders(DUNGEONS).map_err(|e| e.to_string())?;
    ids.iter()
        .map(|id| Ok(DungeonRow::of(id, &settings(&at, id)?)))
        .collect()
}

/// Gives the package in source folder `folder` a dungeon called `name` with nothing in it yet, for
/// one player of level 1 but for what `change` sets. Gives it as made, its id from its name.
pub fn new_dungeon(folder: &Path, name: &str, change: &DungeonChange) -> Result<DungeonRow, String> {
    let id = slug_for(name.trim());
    if id.is_empty() {
        return Err("A dungeon's name needs a letter from a to z.".into());
    }
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    for (dir, what) in [(DUNGEONS, "dungeon"), ("lands", "Land")] {
        if at.folders(dir).map_err(|e| e.to_string())?.contains(&id) {
            return Err(format!("There's already a {what} {id}."));
        }
    }
    let mut dungeon = Dungeon::new(&id).map_err(|e| e.to_string())?;
    let usual = DungeonChange {
        name: Some(name.into()),
        levels: Some([1, 1]),
        players: Some(1),
        ..Default::default()
    };
    usual.set(&mut dungeon.settings)?;
    change.set(&mut dungeon.settings)?;
    dungeon.write(&at).map_err(|e| e.to_string())?;
    Ok(DungeonRow::of(&id, &dungeon.settings))
}

/// Sets what `change` gives of dungeon `id` of the package in source folder `folder`. Gives it as
/// set.
pub fn change_dungeon(folder: &Path, id: &str, change: &DungeonChange) -> Result<DungeonRow, String> {
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    let mut settings = settings(&at, id)?;
    change.set(&mut settings)?;
    let out = DungeonRow::of(id, &settings);
    let path = format!("{DUNGEONS}/{id}/dungeon.json");
    at.write(&path, &wanderdelve_source::pretty(&Value::Object(settings)))
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Sets what `change` gives of instanced Land `land`'s settings, in the package in source folder
/// `folder`. Its name is the Land's own, so `change` can't give one. Gives them as changed.
pub fn change_instanced(folder: &Path, land: &str, change: &DungeonChange) -> Result<DungeonRow, String> {
    if change.name.is_some() {
        return Err("An instanced Land's name is the Land's own.".into());
    }
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    let path = format!("lands/{land}/land.json");
    let bytes = at
        .read(&path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("the package has no Land {land}"))?;
    let mut whole: Map<String, Value> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let Some(Value::Object(settings)) = whole.get_mut(wanderdelve_world::source::INSTANCED) else {
        return Err(format!("{land} isn't an instanced Land"));
    };
    change.set(settings)?;
    let mut out = DungeonRow::of(land, settings);
    out.name = whole
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .into();
    at.write(&path, &wanderdelve_source::pretty(&Value::Object(whole)))
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Takes dungeon `id` away from the package in source folder `folder`, with all that's in it.
pub fn remove_dungeon(folder: &Path, id: &str) -> Result<(), String> {
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    settings(&at, id)?;
    at.remove_folder(&format!("{DUNGEONS}/{id}"))
        .map_err(|e| e.to_string())
}

impl Editing {
    /// Opens dungeon `id` of the package in source folder `folder`.
    pub fn open_dungeon(folder: &Path, id: &str) -> Result<Editing, String> {
        let mut package = crate::read_package(folder)?;
        let dungeon = package
            .dungeons
            .remove(id)
            .ok_or_else(|| format!("{} has no dungeon {id}", folder.display()))?;
        let key = ground_name(id);
        let land = Land {
            key: key.clone(),
            settings: dungeon.settings,
            records: dungeon.records,
            ground: Default::default(),
            placements: dungeon.placements,
            caves: Default::default(),
        };
        package.lands.insert(key.clone(), land);
        Editing::of(folder, package, key, Some(id.into()))
    }

    /// The name of the Land or dungeon that's open, or its key where it has none.
    pub fn place_name(&self) -> &str {
        let name = self.package.lands[&self.land]
            .settings
            .get("name")
            .and_then(Value::as_str);
        name.unwrap_or(self.dungeon().unwrap_or(&self.land))
    }

    /// The dungeon that's open, by id, when it isn't a Land.
    pub fn dungeon(&self) -> Option<&str> {
        self.dungeon.as_deref()
    }

    /// Whether what's placed here is played in dungeon copies: an old dungeon, or an instanced
    /// Land. Units in copies take the dungeon's respawn rather than one of their own.
    pub fn in_copies(&self) -> bool {
        self.dungeon.is_some()
            || self
                .package
                .lands
                .get(&self.land)
                .is_some_and(|l| wanderdelve_world::source::is_instanced(&l.settings))
    }

    /// Refuses what a dungeon hasn't got, `what`, while one's open.
    pub(crate) fn needs_land(&self, what: &str) -> Result<(), String> {
        match &self.dungeon {
            Some(_) => Err(format!("a dungeon has no {what}")),
            None => Ok(()),
        }
    }

    /// Refuses records of kind `kind` while a dungeon that can't keep them is open.
    pub(crate) fn keeps(&self, kind: &str) -> Result<(), String> {
        match KINDS.contains(&kind) {
            true => Ok(()),
            false => self.needs_land(&kind.replace('-', " ")),
        }
    }

    /// Refuses a thing at (x, z) with no height of its own where there's no ground to stand it on,
    /// and in a dungeon, whose things all have one.
    pub(crate) fn stands_at(&self, [x, z]: [f64; 2], y: Option<f64>) -> Result<(), String> {
        if self.dungeon.is_some() {
            return match y {
                Some(y) if x.is_finite() && y.is_finite() && z.is_finite() => Ok(()),
                _ => Err(format!(
                    "a dungeon has no ground at {x},{z} to stand on: give a height"
                )),
            };
        }
        self.on_ground([x, z])
    }
}

/// Writes `land`, dungeon `id` held as a Land, to the package's folder.
pub(crate) fn write(folder: &Folder, id: &str, land: &mut Land) -> Result<(), String> {
    let mut dungeon = Dungeon::new(id).map_err(|e| e.to_string())?;
    dungeon.settings = land.settings.clone();
    std::mem::swap(&mut dungeon.records, &mut land.records);
    std::mem::swap(&mut dungeon.placements, &mut land.placements);
    let written = dungeon.write(folder);
    std::mem::swap(&mut dungeon.records, &mut land.records);
    std::mem::swap(&mut dungeon.placements, &mut land.placements);
    written.map_err(|e| e.to_string())
}
