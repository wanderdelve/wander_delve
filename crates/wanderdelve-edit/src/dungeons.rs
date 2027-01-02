//! An instanced Land's dungeon settings: reading them and changing them.

use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_source::files::Folder;
use wanderdelve_world::dungeons::{DungeonSky, Scenery, SkyKind, SkyTime};

use crate::Editing;

/// A dungeon's settings, and its id.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DungeonRow {
    pub id: String,
    pub name: String,
    /// The levels it's for, lowest and highest.
    pub levels: [i64; 2],
    /// The sizes it comes in, each the most characters in one copy of that size, smallest first.
    pub sizes: Vec<i64>,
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
    /// The sizes it comes in, each the most characters in one copy of that size.
    pub sizes: Option<Vec<i64>>,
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
        if let Some(sizes) = &self.sizes {
            let mut sizes = sizes.clone();
            sizes.sort_unstable();
            sizes.dedup();
            if sizes.is_empty() || sizes[0] < 1 {
                return Err("A dungeon comes in a size or more, each for 1 player or more.".into());
            }
            settings.remove("players");
            settings.insert("sizes".into(), json!(sizes));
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
            sizes: settings
                .get("sizes")
                .and_then(|s| serde_json::from_value(s.clone()).ok())
                .unwrap_or_else(|| vec![1]),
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
    wanderdelve_source::land::sizes_from_players(&mut whole);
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

impl Editing {
    /// The name of the open Land, or its key where it has none.
    pub fn place_name(&self) -> &str {
        let name = self.package.lands[&self.land]
            .settings
            .get("name")
            .and_then(Value::as_str);
        name.unwrap_or(&self.land)
    }

    /// Whether what's placed here is played in dungeon copies: whether it's an instanced Land.
    /// Units in copies take the dungeon's respawn rather than one of their own.
    pub fn in_copies(&self) -> bool {
        self.package
            .lands
            .get(&self.land)
            .is_some_and(|l| wanderdelve_world::source::is_instanced(&l.settings))
    }

    /// The sizes the open Land comes in, smallest first: an instanced Land's own, or one for a Land
    /// that isn't, whose units have no size.
    pub fn sizes(&self) -> Vec<i64> {
        let land = &self.package.lands[&self.land];
        match land.settings.get(wanderdelve_world::source::INSTANCED) {
            Some(Value::Object(settings)) => DungeonRow::of(&self.land, settings).sizes,
            _ => vec![1],
        }
    }

    /// The size a unit of the open Land is in: its own, or the smallest where it gives none.
    pub fn size_of(&self, u: &crate::units::Unit) -> i64 {
        match u.size() {
            0 => self.sizes().first().copied().unwrap_or(1),
            n => n,
        }
    }

    /// Puts the units with ids `ids` in size `size` of the open dungeon, one it comes in. Gives
    /// them as changed.
    pub fn size_units(&mut self, ids: &[String], size: i64) -> Result<Vec<crate::units::Unit>, String> {
        let sizes = self.sizes();
        if !self.in_copies() {
            return Err(format!(
                "{} isn't a dungeon, so its units have no size",
                self.land
            ));
        }
        if !sizes.contains(&size) {
            return Err(format!(
                "the dungeon doesn't come in size {size} ({})",
                listed(&sizes)
            ));
        }
        let changes = Map::from_iter([("size".to_string(), Value::from(size))]);
        self.change_units(ids, &changes)
    }

    /// Adds size `size` to the open dungeon, with a copy of each unit in size `from`, each given
    /// an id of its own and kept in its group. Gives the copies.
    pub fn add_size(&mut self, size: i64, from: i64) -> Result<Vec<crate::units::Unit>, String> {
        let sizes = self.sizes();
        if !self.in_copies() {
            return Err(format!("{} isn't a dungeon", self.land));
        }
        if size < 1 {
            return Err("a size is 1 or more".into());
        }
        if sizes.contains(&size) {
            return Err(format!("the dungeon comes in size {size} already"));
        }
        if !sizes.contains(&from) {
            return Err(format!(
                "the dungeon doesn't come in size {from} ({})",
                listed(&sizes)
            ));
        }
        let mut taken = self.taken(crate::units::KIND);
        let mut copies = Vec::new();
        for u in self.units() {
            if self.size_of(&u) != from {
                continue;
            }
            let at = [u.at.0, u.at.1.unwrap_or(0.0), u.at.2];
            let mut copy = u.clone();
            copy.id = crate::building::new_id(u.kind(), at, &mut taken);
            copy.settings.insert("size".into(), Value::from(size));
            copies.push(copy);
        }
        self.put_units(&copies, &[])?;
        let land = self
            .package
            .lands
            .get_mut(&self.land)
            .expect("the Land being edited");
        let mut whole = land.settings.clone();
        let Some(Value::Object(settings)) = whole.get_mut(wanderdelve_world::source::INSTANCED) else {
            unreachable!("it's in copies");
        };
        let mut now = [sizes, vec![size]].concat();
        now.sort_unstable();
        settings.insert("sizes".into(), Value::from(now));
        settings.remove("players");
        let stroke = self.stroke.get_or_insert_with(Default::default);
        stroke.set_settings(&mut land.settings, whole);
        self.rows_edited();
        Ok(copies)
    }

    /// How far apart masses go by default here, feet: an instanced Land's own, or the usual.
    pub fn wall_width(&self) -> f64 {
        let land = &self.package.lands[&self.land];
        match land.settings.get(wanderdelve_world::source::INSTANCED) {
            Some(Value::Object(settings)) => DungeonRow::of(&self.land, settings).wall_width,
            _ => wanderdelve_world::masses::WALL_WIDTH_FT,
        }
    }
}

/// Sizes as a list to read: "1, 3".
fn listed(sizes: &[i64]) -> String {
    let words: Vec<String> = sizes.iter().map(i64::to_string).collect();
    words.join(", ")
}
