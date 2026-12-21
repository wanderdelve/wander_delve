//! What a Land keeps of its automatic biomes: its climate and its picks, in `land.json`, and its
//! climate areas, as records of kind `climates`.
//!
//! `land.json`'s `climate` is the Land's climate where no area says another, and `biomePicks`
//! gives each climate's biome for each kind of ground, by name: `{"cold": {"flat":
//! "stock-objects:snowfield", ...}, ...}`. A pick is made once, at random among the biomes tagged
//! with both the climate and the kind, and kept, so adding a package changes nothing already
//! picked.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};
use wanderdelve_ground::biome_assets::BiomeAsset;
use wanderdelve_source::records::Records;

use super::bake::Automatic;
use super::climate::{Area, Climate};
use super::kinds::Kind;
use crate::noise::hash2;

/// The record kind climate areas are kept as.
pub const AREAS: &str = "climates";
const PICKS: &str = "biomePicks";
const CLIMATE: &str = "climate";

/// The Land's climate where no area says another: temperate unless `land.json` says.
pub fn climate(settings: &Map<String, Value>) -> Climate {
    settings
        .get(CLIMATE)
        .and_then(Value::as_str)
        .and_then(Climate::named)
        .unwrap_or(Climate::Temperate)
}

/// The biome picked for `climate` and `kind`, by name.
pub fn pick(settings: &Map<String, Value>, climate: Climate, kind: Kind) -> Option<&str> {
    settings
        .get(PICKS)?
        .get(climate.name())?
        .get(kind.name())?
        .as_str()
}

/// Sets the biome picked for `climate` and `kind`.
pub fn set_pick(settings: &mut Map<String, Value>, climate: Climate, kind: Kind, biome: &str) {
    let picks = settings.entry(PICKS).or_insert_with(|| json!({}));
    if !picks.is_object() {
        *picks = json!({});
    }
    let theirs = picks
        .as_object_mut()
        .expect("made an object")
        .entry(climate.name())
        .or_insert_with(|| json!({}));
    if !theirs.is_object() {
        *theirs = json!({});
    }
    theirs
        .as_object_mut()
        .expect("made an object")
        .insert(kind.name().to_string(), json!(biome));
}

/// The biomes among `assets` tagged with both `climate` and `kind`, by name.
pub fn fitting(assets: &[BiomeAsset], climate: Climate, kind: Kind) -> Vec<&str> {
    assets
        .iter()
        .filter(|a| {
            let tags = tags(&a.definition);
            tags.contains(&climate.name()) && tags.contains(&kind.name())
        })
        .map(|a| a.name.as_str())
        .collect()
}

fn tags(definition: &Value) -> Vec<&str> {
    definition
        .get("tags")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// Picks a biome for each climate and kind of ground that has none yet, at random among those of
/// `assets` that fit, fixed by the Land's `key`. Gives whether it picked any.
pub fn pick_missing(settings: &mut Map<String, Value>, key: &str, assets: &[BiomeAsset]) -> bool {
    let seed = key
        .bytes()
        .fold(0x5eed_i32, |h, b| h.wrapping_mul(31).wrapping_add(i32::from(b)));
    let mut any = false;
    for climate in Climate::ALL {
        for kind in Kind::ALL {
            if pick(settings, climate, kind).is_some() {
                continue;
            }
            let fit = fitting(assets, climate, kind);
            if fit.is_empty() {
                continue;
            }
            let roll = hash2(climate.index() as i32, kind as i32, seed);
            let chosen = fit[((roll * fit.len() as f64) as usize).min(fit.len() - 1)];
            set_pick(settings, climate, kind, chosen);
            any = true;
        }
    }
    any
}

/// The Land's climate areas, in order of id; a record that isn't one is passed over.
pub fn areas(records: &Records) -> Vec<Area> {
    records
        .of(AREAS)
        .filter_map(|(_, r)| {
            let climate = Climate::named(r.get(CLIMATE)?.as_str()?)?;
            let points = r
                .get("points")?
                .as_array()?
                .iter()
                .map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?)))
                .collect::<Option<Vec<_>>>()?;
            Some(Area { climate, points })
        })
        .collect()
}

/// A climate area's record.
pub fn area_record(area: &Area) -> Map<String, Value> {
    let points: Vec<Value> = area.points.iter().map(|&(x, z)| json!([x, z])).collect();
    let mut out = Map::new();
    out.insert(CLIMATE.to_string(), json!(area.climate.name()));
    out.insert("points".to_string(), Value::Array(points));
    out
}

/// What ground nobody painted takes, from the Land's settings and records, its biomes listed by
/// `list`, the Land's `biomes.json`, as definitions among `assets`. A picked biome the list hasn't
/// is put at its end.
pub fn automatic(
    settings: &Map<String, Value>,
    records: &Records,
    list: &mut Vec<Option<String>>,
    assets: &[BiomeAsset],
) -> Automatic {
    let mut codes = HashMap::new();
    for climate in Climate::ALL {
        for kind in Kind::ALL {
            let Some(name) = pick(settings, climate, kind) else {
                continue;
            };
            let place = match list.iter().position(|n| n.as_deref() == Some(name)) {
                Some(p) => p,
                None => {
                    list.push(Some(name.to_string()));
                    list.len() - 1
                }
            };
            codes.insert((climate, kind), (place * 16) as u16);
        }
    }
    let mut widths = HashMap::new();
    let mut sparse = HashSet::new();
    for (place, name) in list.iter().enumerate() {
        let Some(asset) = name.as_deref().and_then(|n| assets.iter().find(|a| a.name == n)) else {
            continue;
        };
        let code = (place * 16) as u16;
        if let Some(ft) = asset.definition.get("border").and_then(Value::as_f64) {
            widths.insert(code, ft);
        }
        let subs = asset.definition.get("subBiomes").and_then(Value::as_array);
        for sub in subs.into_iter().flatten() {
            let named_sparse = sub.get("name").and_then(Value::as_str) == Some("sparse");
            if let (true, Some(id)) = (named_sparse, sub.get("id").and_then(Value::as_u64)) {
                sparse.insert(code + id as u16);
            }
        }
    }
    Automatic {
        climate: Some(climate(settings)),
        areas: areas(records),
        codes,
        widths,
        sparse,
    }
}
