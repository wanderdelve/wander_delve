//! The atmospheres places name: their ambient light and fog (`wanderdelve_world::atmospheres`). A
//! zone's, a location's and its region's are set in the step, as a cave network's is by its op
//! (`caveAtmosphere`) and the World's in its settings; a Land's own is in its land.json, set straight
//! there. A biome's and a cave theme's are in their assets.

use std::path::Path;

use serde_json::{Map, Value};
use wanderdelve_source::files::Folder;
use wanderdelve_world::atmospheres::Atmosphere;

use crate::Editing;

/// Somewhere that names an atmosphere.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Zone(String),
    /// Inside a location's own outline.
    Location(String),
    /// In the rest of a location's region, round it.
    Region(String),
}

impl Place {
    /// The place `text` names: zone:ID, location:ID or region:ID.
    pub fn read(text: &str) -> Result<Place, String> {
        let wrong = || format!("{text} isn't a place: give zone:ID, location:ID or region:ID");
        let (kind, id) = text
            .split_once(':')
            .filter(|(_, id)| !id.is_empty())
            .ok_or_else(wrong)?;
        let id = id.to_string();
        match kind {
            "zone" => Ok(Place::Zone(id)),
            "location" => Ok(Place::Location(id)),
            "region" => Ok(Place::Region(id)),
            _ => Err(wrong()),
        }
    }

    fn field(&self) -> &'static str {
        match self {
            Place::Region(_) => "regionAtmosphere",
            _ => "atmosphere",
        }
    }
}

/// `atmosphere` as a setting, or that it's wrong.
fn value_of(atmosphere: Option<&Atmosphere>) -> Result<Option<Value>, String> {
    let Some(a) = atmosphere else { return Ok(None) };
    if let Some(why) = a.problem() {
        return Err(format!("that atmosphere's wrong: {why}"));
    }
    serde_json::to_value(a).map(Some).map_err(|e| e.to_string())
}

fn put(rest: &mut Map<String, Value>, field: &str, value: Option<Value>) {
    match value {
        Some(v) => rest.insert(field.into(), v),
        None => rest.remove(field),
    };
}

impl Editing {
    /// The atmosphere `place` names, None for none.
    pub fn atmosphere(&self, place: &Place) -> Result<Option<Atmosphere>, String> {
        let field = place.field();
        let setting = match place {
            Place::Zone(id) => self.zone(id)?.rest.get(field).cloned(),
            Place::Location(id) | Place::Region(id) => self.location(id)?.rest.get(field).cloned(),
        };
        Ok(Atmosphere::of(setting.as_ref()))
    }

    /// Has `place` name `atmosphere`, or None for whatever's round it.
    pub fn set_atmosphere(&mut self, place: &Place, atmosphere: Option<&Atmosphere>) -> Result<(), String> {
        let value = value_of(atmosphere)?;
        let field = place.field();
        match place {
            Place::Zone(id) => {
                let mut zone = self.zone(id)?;
                put(&mut zone.rest, field, value);
                self.put_rows(crate::zones::KIND, &[zone], &[])
            }
            Place::Location(id) | Place::Region(id) => {
                let mut location = self.location(id)?;
                put(&mut location.rest, field, value);
                self.put_rows(crate::locations::KIND, &[location], &[])
            }
        }
    }
}

/// The atmosphere Land `land`'s own settings name, in the package in source folder `folder`: an
/// instanced Land's in its instanced settings, another's over the whole continent.
pub fn land_atmosphere(folder: &Path, land: &str) -> Result<Option<Atmosphere>, String> {
    let (_, whole) = land_json(folder, land)?;
    Ok(Atmosphere::of(own(&whole).get("atmosphere")))
}

/// Has Land `land` name `atmosphere`, or None for the World's, in the package in source folder
/// `folder`.
pub fn set_land_atmosphere(folder: &Path, land: &str, atmosphere: Option<&Atmosphere>) -> Result<(), String> {
    let value = value_of(atmosphere)?;
    let (at, mut whole) = land_json(folder, land)?;
    let settings = match whole.get_mut(wanderdelve_world::source::INSTANCED) {
        Some(Value::Object(instanced)) => instanced,
        _ => &mut whole,
    };
    put(settings, "atmosphere", value);
    at.write(
        &format!("lands/{land}/land.json"),
        &wanderdelve_source::pretty(&Value::Object(whole)),
    )
    .map_err(|e| e.to_string())
}

fn own(whole: &Map<String, Value>) -> &Map<String, Value> {
    match whole.get(wanderdelve_world::source::INSTANCED) {
        Some(Value::Object(instanced)) => instanced,
        _ => whole,
    }
}

fn land_json(folder: &Path, land: &str) -> Result<(Folder, Map<String, Value>), String> {
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    let bytes = at
        .read(&format!("lands/{land}/land.json"))
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("the package has no Land {land}"))?;
    let whole = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok((at, whole))
}
