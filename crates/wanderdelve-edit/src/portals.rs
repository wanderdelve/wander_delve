//! A dungeon's portals, its ways in and out, kept in its `dungeon.json`. Each has two ends, one in
//! the world and one in the dungeon, and walking into one brings you out at the other.

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_source::Dungeon;
use wanderdelve_source::dungeon::DUNGEONS;
use wanderdelve_source::files::Folder;
use wanderdelve_source::records::is_word;

/// What to set of an end of a portal: each part given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EndChange {
    /// The middle of its foot, [x, y, z] ft.
    pub at: Option<[f64; 3]>,
    /// The way you face coming out of it, radians.
    pub yaw: Option<f64>,
    /// How wide and how high it is, ft.
    pub size: Option<[f64; 2]>,
}

/// A portal, as its dungeon holds it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Portal {
    pub dungeon: String,
    #[serde(flatten)]
    pub way: Value,
}

fn settings(folder: &Folder, dungeon: &str) -> Result<Map<String, Value>, String> {
    let dungeons = folder.folders(DUNGEONS).map_err(|e| e.to_string())?;
    if !dungeons.iter().any(|d| d == dungeon) {
        return Err(format!("the package has no dungeon {dungeon}"));
    }
    Dungeon::settings(folder, dungeon).map_err(|e| e.to_string())
}

fn ways(settings: &Map<String, Value>) -> Vec<Value> {
    let ways = settings.get("ways").and_then(Value::as_array);
    ways.cloned().unwrap_or_default()
}

fn save(
    folder: &Folder,
    dungeon: &str,
    mut settings: Map<String, Value>,
    ways: Vec<Value>,
) -> Result<(), String> {
    settings.insert("ways".into(), ways.into());
    let path = format!("{DUNGEONS}/{dungeon}/dungeon.json");
    folder
        .write(&path, &wanderdelve_source::pretty(&Value::Object(settings)))
        .map_err(|e| e.to_string())
}

/// The portals of the package in `folder`, or of `dungeon` alone.
pub fn portals(folder: &Folder, dungeon: Option<&str>) -> Result<Vec<Portal>, String> {
    let dungeons = match dungeon {
        Some(id) => vec![id.to_string()],
        None => folder.folders(DUNGEONS).map_err(|e| e.to_string())?,
    };
    let mut out = Vec::new();
    for dungeon in dungeons {
        for way in ways(&settings(folder, &dungeon)?) {
            if way["kind"] == "portal" {
                let dungeon = dungeon.clone();
                out.push(Portal { dungeon, way });
            }
        }
    }
    Ok(out)
}

/// Sets portal `id` of `dungeon`, its end in the dungeon and its end in the world, on Land `land`
/// when that's given, adding it when there's none of that id. Gives it as set.
pub fn set_portal(
    folder: &Folder,
    dungeon: &str,
    id: &str,
    inside: &EndChange,
    world: &EndChange,
    land: Option<&str>,
) -> Result<Portal, String> {
    let settings = settings(folder, dungeon)?;
    let mut ways = ways(&settings);
    let at = ways.iter().position(|w| w["id"] == id);
    let mut way = match at {
        Some(n) if ways[n]["kind"] != "portal" => return Err(format!("{id} isn't a portal")),
        Some(n) => ways[n].clone(),
        None if !is_word(id) => return Err(format!("{id} can't be an id")),
        None if inside.at.is_none() || world.at.is_none() => {
            return Err(format!(
                "there's no portal {id}: to add it, say where both its ends are"
            ));
        }
        None => json!({"id": id, "kind": "portal", "inside": {}, "world": {}}),
    };
    set_end(&mut way["inside"], inside)?;
    set_end(&mut way["world"], world)?;
    if let Some(land) = land {
        // One of another package's is checked as the package is compacted.
        let lands = folder.folders("lands").map_err(|e| e.to_string())?;
        if !land.contains(':') && !lands.iter().any(|l| l == land) {
            return Err(format!("the package has no Land {land}"));
        }
        way["world"]["land"] = land.into();
    }
    match at {
        Some(n) => ways[n] = way.clone(),
        None => ways.push(way.clone()),
    }
    save(folder, dungeon, settings, ways)?;
    Ok(Portal {
        dungeon: dungeon.into(),
        way,
    })
}

fn set_end(end: &mut Value, change: &EndChange) -> Result<(), String> {
    if let Some(at) = change.at {
        end["at"] = json!(at);
    }
    if let Some(yaw) = change.yaw {
        if !yaw.is_finite() {
            return Err("a yaw is a number of radians".into());
        }
        end["yaw"] = json!(yaw.rem_euclid(std::f64::consts::TAU));
    }
    if let Some([width, height]) = change.size {
        if width <= 0.0 || height <= 0.0 {
            return Err("a portal is over 0 ft wide and high".into());
        }
        end["width"] = json!(width);
        end["height"] = json!(height);
    }
    Ok(())
}

/// Takes portal `id` away from `dungeon`.
pub fn remove_portal(folder: &Folder, dungeon: &str, id: &str) -> Result<(), String> {
    let settings = settings(folder, dungeon)?;
    let mut ways = ways(&settings);
    let before = ways.len();
    ways.retain(|w| w["id"] != id || w["kind"] != "portal");
    if ways.len() == before {
        return Err(format!("there's no portal {id}"));
    }
    save(folder, dungeon, settings, ways)
}
