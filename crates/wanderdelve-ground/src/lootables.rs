//! The objects placed by hand or with settings in a continent's tiles and baked cave networks
//! (worlds/quests.go's tileObjects), and those with loot among them, as the game opens them
//! (worlds/lootables.go, secrets.go).

use serde::Deserialize;
use wanderdelve_world::World;
use wanderdelve_world::items::own_loot_table;
use wanderdelve_world::loot::{DEFAULT_REFILL, FixedLoot, Lootable};

use crate::Ground;
use crate::caves::read_cave_objects;
use crate::placements::Placement;
use crate::plate::{PLATE_VERSION, read_plate};

/// A placed object's settings, as far as loot reads them.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Settings {
    text: String,
    loot: Option<ObjectLoot>,
    secret: serde_json::Value,
}

/// A placed object's `loot`, as its settings have it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ObjectLoot {
    /// A loot table's id, or a table of its own.
    table: serde_json::Value,
    level: i64,
    items: Vec<FixedLoot>,
    /// Seconds, or "never" for once a character.
    refill: serde_json::Value,
}

impl Ground {
    /// The objects placed by hand or with settings in the continent's tiles, and in its baked cave
    /// networks, plates and networks in order of file name. A file it can't read is logged and
    /// left out, and a plate of another version has none.
    pub fn tile_objects(&self) -> Vec<Placement> {
        let base = format!("places/continents/{}", self.continent);
        let mut out = Vec::new();
        let caves = self.files.list(&format!("{base}/caves")).unwrap_or_default();
        for name in caves.iter().filter(|n| n.ends_with(".objects")) {
            let slug = name.rsplit('/').next().unwrap_or("").trim_end_matches(".objects");
            let baked = self
                .files
                .read(&format!("{base}/caves/{slug}.bake"))
                .is_ok_and(|b| b.is_some());
            if !baked {
                continue; // not baked: not in the game
            }
            let read = self.files.read(name).map_err(|e| e.to_string()).and_then(|data| {
                let origin = self.cave_origin(slug).map_err(|e| e.to_string())?;
                read_cave_objects(&data.unwrap_or_default(), origin).map_err(|e| e.to_string())
            });
            match read {
                Ok(list) => out.extend(list.into_iter().filter(|p| p.hand || !p.id.is_empty())),
                Err(e) => tracing::warn!("worlds: skipping {name}: {e}"),
            }
        }
        let plates = self.files.list(&format!("{base}/plates")).unwrap_or_default();
        for name in plates.iter().filter(|n| n.ends_with(".plate")) {
            let Ok(Some(data)) = self.files.read(name) else {
                continue;
            };
            let head: Vec<&str> = std::str::from_utf8(&data[..data.len().min(64)])
                .unwrap_or("")
                .lines()
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let (Some(px), Some(pz)) = (
                head.get(2).and_then(|v| v.parse::<i64>().ok()),
                head.get(3).and_then(|v| v.parse::<i64>().ok()),
            ) else {
                tracing::warn!("worlds: skipping {name}: not a plate file");
                continue;
            };
            if head.get(1).and_then(|v| v.parse::<i64>().ok()) != Some(PLATE_VERSION) {
                continue;
            }
            match read_plate(&data, px, pz) {
                Ok(tiles) => {
                    let mut indexes: Vec<&usize> = tiles.keys().collect();
                    indexes.sort();
                    for i in indexes {
                        out.extend(
                            tiles[i]
                                .placed
                                .iter()
                                .filter(|p| p.hand || !p.id.is_empty())
                                .cloned(),
                        );
                    }
                }
                Err(e) => tracing::warn!("worlds: skipping {name}: {e}"),
            }
        }
        out
    }

    /// How far a placed object's edge is from its middle: its kind's footprint's at its scale, or
    /// 0 for a kind it doesn't know (objectEdge).
    fn object_edge(&self, p: &Placement) -> f64 {
        self.kind_edge(&p.kind, p.scale)
    }

    /// How far an object of a kind's edge is from its middle at a scale, or 0 for a kind it
    /// doesn't know.
    pub fn kind_edge(&self, kind: &str, scale: f64) -> f64 {
        match self.built_kind(kind) {
            Ok(Some(k)) => k.footprint.scaled(scale).edge(),
            _ => 0.0,
        }
    }
}

/// The placed objects with loot on a continent, in id order: a table and fixed items, or only the
/// fixed items when its table isn't in the world or isn't whole; one with neither is left out.
/// One marked secret never rolls: no table, each item every time, the least of its count, filled
/// once (readLootables, readSecrets). Each problem's logged.
pub fn read_lootables(world: &World, ground: &Ground) -> Vec<Lootable> {
    let continent = &ground.continent;
    let mut out = Vec::new();
    for p in ground.tile_objects() {
        if p.id.is_empty() {
            continue;
        }
        let Some(raw) = &p.settings else { continue };
        let s: Settings = match serde_json::from_str(raw) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("worlds: skipping {continent}'s {}: {e}", p.id);
                continue;
            }
        };
        let Some(loot) = s.loot else { continue };
        let mut l = Lootable {
            id: p.id.clone(),
            r#type: p.kind.clone(),
            x: p.x,
            z: p.z,
            edge: ground.object_edge(&p),
            level: loot.level,
            refill: DEFAULT_REFILL,
            readable: !s.text.is_empty(),
            ..Lootable::default()
        };
        l.table = table_of(world, &p.id, &loot.table);
        l.items = loot
            .items
            .into_iter()
            .filter(|f| !f.item.is_empty())
            .map(|mut f| {
                f.item = world.items.item_id(&f.item).to_string();
                f
            })
            .collect();
        if l.table.is_none() && l.items.is_empty() {
            tracing::warn!(
                "worlds: object {} on {continent} has loot with nothing in it",
                p.id
            );
            continue;
        }
        (l.refill, l.never) = refill_of(&p.id, &loot.refill);
        // Zones aren't read yet, so a lootable with no level of its own rolls for level 1.
        l.level = l.level.max(1);
        if secret_of(&p.id, &s.secret) {
            l.secret = true;
            l.table = None;
            l.never = true;
            for f in &mut l.items {
                let (least, _) = f.counts();
                f.count = vec![least, least];
            }
        }
        out.push(l);
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// The table a placed object's loot names or gives, or None.
fn table_of(world: &World, object: &str, raw: &serde_json::Value) -> Option<wanderdelve_world::LootTable> {
    match raw {
        serde_json::Value::Null => None,
        serde_json::Value::String(id) => {
            let t = world.loot_tables.get(id).cloned();
            if t.is_none() {
                tracing::warn!("worlds: object {object} names loot table {id:?}, which isn't in the world");
            }
            t
        }
        own => own_loot_table(object, own, &world.items),
    }
}

/// An object's refill in seconds, DEFAULT_REFILL when it doesn't say, and whether it's "never".
fn refill_of(object: &str, raw: &serde_json::Value) -> (f64, bool) {
    match raw {
        serde_json::Value::Null => (DEFAULT_REFILL, false),
        serde_json::Value::String(w) if w == "never" => (0.0, true),
        serde_json::Value::Number(n) if n.as_f64().is_some_and(|s| s > 0.0) => {
            (n.as_f64().unwrap_or(DEFAULT_REFILL), false)
        }
        _ => {
            tracing::warn!("worlds: object {object}'s refill isn't seconds above 0 or \"never\"");
            (DEFAULT_REFILL, false)
        }
    }
}

/// Whether a placed object's `secret` makes it one.
fn secret_of(object: &str, raw: &serde_json::Value) -> bool {
    match raw {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(on) => *on,
        serde_json::Value::String(w) if w == "uncounted" => true,
        _ => {
            tracing::warn!("worlds: object {object}'s secret isn't true or \"uncounted\"");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testworld::{Object, ground_of, place_into, world_files};

    /// As the Go server's TestReadLootables, but for the zone's level, which waits on zones.
    #[test]
    fn reads_the_placed_objects_with_loot() {
        let mut files = world_files("world");
        let object = |id: &str, kind: &str, x: f64, settings: &str| Object {
            kind: kind.into(),
            x,
            z: 10.0,
            scale: 1.0,
            id: id.into(),
            settings: settings.into(),
            ..Default::default()
        };
        let objects = [
            object(
                "obj00001",
                "built:b09i95cn",
                10.0,
                r#"{"loot":{"table":"stock/crate"}}"#,
            ),
            object(
                "obj00002",
                "chest",
                500.0,
                r#"{"loot":{"table":"stock/chest","level":30,"refill":600,"items":[{"item":"oat-cake","chance":0.5,"count":[2,3]}]},"text":"A note."}"#,
            ),
            object(
                "obj00003",
                "urn",
                200.0,
                r#"{"loot":{"items":[{"item":"stock/oat-cake"}],"refill":"never"}}"#,
            ),
            object(
                "obj00004",
                "urn",
                30.0,
                r#"{"loot":{"table":{"bands":[{"from":1,"gold":3,"pools":[{"chance":1,"items":["well-water"]}]}]},"refill":"soon"}}"#,
            ),
            object("obj00005", "urn", 40.0, r#"{"loot":{"table":"nope0001"}}"#),
            object("obj00006", "urn", 41.0, "{}"),
            object(
                "obj00007",
                "urn",
                42.0,
                r#"{"secret":true,"loot":{"table":"stock/crate","items":[{"item":"oat-cake","count":[2,3]}]}}"#,
            ),
        ];
        let plate = "places/continents/main/plates/0_0.plate";
        let text = place_into(std::str::from_utf8(&files[plate]).unwrap(), &objects);
        files.insert(plate.into(), text.into_bytes());
        let (dir, g) = ground_of(&files);
        let world = World::open(dir.path()).unwrap();
        let got = read_lootables(&world, &g);
        let ids: Vec<&str> = got.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["obj00001", "obj00002", "obj00003", "obj00004", "obj00007"]
        );
        let (crate_, chest, urn, own, secret) = (&got[0], &got[1], &got[2], &got[3], &got[4]);
        assert_eq!(crate_.table, world.loot_tables.get("stock/crate").cloned());
        assert!(crate_.level == 1 && crate_.refill == DEFAULT_REFILL && !crate_.never && !crate_.readable);
        assert!(crate_.edge > 0.0, "its kind's footprint");
        assert!(chest.level == 30 && chest.refill == 600.0 && chest.readable);
        assert_eq!(chest.items[0].item, "stock/oat-cake");
        assert_eq!((chest.items[0].odds(), chest.items[0].counts()), (0.5, (2, 3)));
        assert!(urn.table.is_none() && urn.never && urn.items[0].odds() == 1.0);
        let pools = &own.table.as_ref().unwrap().bands[0].pools;
        assert_eq!(pools[0].items[0], "stock/well-water");
        assert_eq!(own.refill, DEFAULT_REFILL);
        assert!(secret.secret && secret.never && secret.table.is_none());
        assert_eq!(secret.items[0].counts(), (2, 2), "the least of its count");
    }
}
