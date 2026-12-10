//! The placed objects recipes are made near and lines are cast into (worlds/stations.go,
//! pools.go): stations, by the tags recipes need and mailboxes', from built-in objects' tags or a
//! world's own objects/<id>.json, and pools, the objects of the nodes of professions that gather
//! from water.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use wanderdelve_world::World;
use wanderdelve_world::gathering::{MAILBOX_TAG, Pool, Station, builtin_tags};

use crate::Ground;

/// The stations on a ground's continent: its placed objects with a tag a recipe needs, or a
/// mailbox's.
pub fn read_stations(world: &World, ground: &Ground) -> Vec<Station> {
    let mut wanted: BTreeSet<&str> = [MAILBOX_TAG].into();
    wanted.extend(world.station_tags.iter().map(String::as_str));
    let mut own: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut tags_of = |kind: &str| -> Vec<String> {
        if let Some(tags) = ground.package_object_tags(kind) {
            return tags;
        }
        let Some(id) = kind.strip_prefix("built:") else {
            return Vec::new();
        };
        if let Some(t) = builtin_tags().get(id) {
            return t.clone();
        }
        own.entry(id.to_string())
            .or_insert_with(|| {
                #[derive(Deserialize, Default)]
                struct Object {
                    #[serde(default)]
                    tags: Vec<String>,
                }
                let path = format!("objects/{id}.json");
                let read = world
                    .source
                    .asset(&path)
                    .map(|b| serde_json::from_slice::<Object>(&b))
                    .transpose();
                match read {
                    Ok(o) => o.unwrap_or_default().tags,
                    Err(e) => {
                        tracing::warn!("worlds: reading {path} for its tags: {e}");
                        Vec::new()
                    }
                }
            })
            .clone()
    };
    let mut out = Vec::new();
    for p in ground.tile_objects() {
        let tags: Vec<String> = tags_of(&p.kind)
            .into_iter()
            .filter(|t| wanted.contains(t.as_str()))
            .collect();
        if !tags.is_empty() {
            out.push(Station {
                tags,
                x: p.x,
                z: p.z,
                edge: ground.kind_edge(&p.kind, p.scale),
            });
        }
    }
    out
}

/// The pools on a ground's continent: the placed objects of the nodes of professions that gather
/// from water.
pub fn read_pools(world: &World, ground: &Ground) -> Vec<Pool> {
    // By the key each kind's known by, so a node and a placement naming one object differently
    // still meet.
    let mut kinds: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    for (id, p) in &world.professions {
        if p.gathers_from("water") {
            for n in &p.nodes {
                if let Some(key) = ground.object_key(&n.object) {
                    kinds.insert(key, (id, &n.id));
                }
            }
        }
    }
    if kinds.is_empty() {
        return Vec::new();
    }
    ground
        .tile_objects()
        .into_iter()
        .filter_map(|p| {
            let (profession, node) = kinds.get(&ground.object_key(&p.kind)?)?;
            Some(Pool {
                profession: profession.to_string(),
                node: node.to_string(),
                x: p.x,
                z: p.z,
                edge: ground.kind_edge(&p.kind, p.scale),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testworld::{Object, ground_of, place_into, world_files};
    use wanderdelve_world::gathering::station_near;

    /// As the Go server's TestStationsAreThePlacedObjectsWithATagARecipeNeeds.
    #[test]
    fn stations_are_the_placed_objects_with_a_tag_a_recipe_needs() {
        let mut files = world_files("world");
        let mut info: serde_json::Value = serde_json::from_slice(&files["world.json"]).unwrap();
        info["professions"] = serde_json::json!({"blacksmithing": "stock"});
        files.insert("world.json".into(), info.to_string().into_bytes());
        files.insert(
            "objects/oven0001.json".into(),
            br#"{"id":"oven0001","name":"oven","tags":["anvil","oven"],"pieces":[]}"#.to_vec(),
        );
        let anvil = builtin_tags()
            .iter()
            .find(|(_, t)| t.iter().any(|t| t == "anvil"))
            .map(|(id, _)| id.clone())
            .unwrap();
        let object = |id: &str, kind: &str, x: f64, z: f64| Object {
            kind: kind.into(),
            x,
            z,
            scale: 1.0,
            id: id.into(),
            settings: "{}".into(),
            ..Default::default()
        };
        let objects = [
            object("obj00001", &format!("built:{anvil}"), 100.0, 10.0),
            object("obj00002", "built:oven0001", 10.0, 500.0),
            object("obj00003", "boulder", 10.0, 10.0),
        ];
        let plate = "places/continents/main/plates/0_0.plate";
        let text = place_into(std::str::from_utf8(&files[plate]).unwrap(), &objects);
        files.insert(plate.into(), text.into_bytes());
        let (dir, g) = ground_of(&files);
        let world = World::open(dir.path()).unwrap();
        let stations = read_stations(&world, &g);
        assert_eq!(stations.len(), 2, "{stations:?}");
        assert!(station_near(&stations, "anvil", 75.0, 10.0));
        assert!(station_near(&stations, "anvil", 10.0, 480.0));
        assert!(!station_near(&stations, "anvil", 10.0, 200.0));
        assert!(!station_near(&stations, "smelter", 100.0, 10.0));
        assert!(read_pools(&world, &g).is_empty());
    }
}
