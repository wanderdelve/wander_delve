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
use crate::plate::{PLATE_TILES, PLATE_VERSION, read_plate};
use wanderdelve_world::source::Source;

/// A placed object's settings, as far as loot reads them.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Settings {
    text: String,
    look: String,
    #[serde(rename = "inLibrary")]
    in_library: bool,
    set: String,
    label: String,
    loot: Option<ObjectLoot>,
    secret: serde_json::Value,
}

/// A placed object with text to read, as a sign, plaque or gravestone is (worlds/readables.go).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readable {
    pub id: String,
    pub r#type: String,
    pub x: f64,
    pub z: f64,
    /// How far its edge is from its middle, feet.
    pub edge: f64,
    pub text: String,
    /// Empty for parchment.
    pub look: String,
    /// Whether reading it keeps it in the Library, and the Library set it's gathered into.
    pub in_library: bool,
    pub set: String,
    /// The short line its hover tooltip shows.
    pub label: String,
    pub secret: bool,
}

/// A placed object marked secret, with loot or text, that each character finds once
/// (worlds/secrets.go).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Secret {
    pub id: String,
    pub r#type: String,
    pub label: String,
    pub x: f64,
    pub z: f64,
    /// Its height, as in a cave or on a slab, or None on the ground.
    pub y: Option<f64>,
    /// The zone it's in, or empty.
    pub zone: String,
    /// It counts toward its zone's "found N of M".
    pub counted: bool,
    /// It has loot, so opening it finds it; otherwise reading it does.
    pub loot: bool,
}

/// A placed object's settings, or None for one with none or that can't be read.
fn settings_of(continent: &str, p: &Placement) -> Option<Settings> {
    let raw = p.settings.as_ref()?;
    match serde_json::from_str(raw) {
        Ok(s) => Some(s),
        Err(e) => {
            tracing::warn!("worlds: skipping {continent}'s {}: {e}", p.id);
            None
        }
    }
}

/// The placed objects with text on a continent, and the secrets among its placed objects, each
/// in id order (readReadables, readSecrets). A secret with neither loot nor text is left out.
pub fn read_texts(world: &World, ground: &Ground, lootables: &[Lootable]) -> (Vec<Readable>, Vec<Secret>) {
    let continent = &ground.continent;
    let (mut readables, mut secrets) = (Vec::new(), Vec::new());
    for p in ground.tile_objects() {
        if p.id.is_empty() {
            continue;
        }
        let Some(s) = settings_of(continent, &p) else {
            continue;
        };
        let (secret, counted) = secret_kind(&s.secret);
        if !s.text.is_empty() {
            readables.push(Readable {
                id: p.id.clone(),
                r#type: ground.kind_key(&p.kind),
                x: p.x,
                z: p.z,
                edge: ground.object_edge(&p),
                text: s.text.clone(),
                look: s.look.clone(),
                in_library: s.in_library,
                set: s.set.clone(),
                label: s.label.clone(),
                secret,
            });
        }
        if !secret {
            continue;
        }
        let loot = lootables.iter().any(|l| l.id == p.id);
        if !loot && s.text.is_empty() {
            tracing::warn!("worlds: secret {} on {continent} has neither loot nor text", p.id);
            continue;
        }
        let zone = world
            .zones
            .get(continent)
            .and_then(|z| wanderdelve_world::zones::zone_at(z, p.x, p.z))
            .map(|z| z.id.clone())
            .unwrap_or_default();
        secrets.push(Secret {
            id: p.id.clone(),
            r#type: ground.kind_key(&p.kind),
            label: s.label.clone(),
            x: p.x,
            z: p.z,
            y: p.absolute.then_some(p.y),
            zone,
            counted,
            loot,
        });
    }
    readables.sort_by(|a, b| a.id.cmp(&b.id));
    secrets.sort_by(|a, b| a.id.cmp(&b.id));
    (readables, secrets)
}

/// Whether a placed object's `secret` makes it one, and whether it's counted.
fn secret_kind(raw: &serde_json::Value) -> (bool, bool) {
    match raw {
        serde_json::Value::Bool(on) => (*on, *on),
        serde_json::Value::String(w) if w == "uncounted" => (true, false),
        _ => (false, false),
    }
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
        let Some(files) = self.files() else {
            return self.package_tile_objects();
        };
        let base = format!("places/continents/{}", self.continent);
        let mut out = Vec::new();
        let caves = files.list(&format!("{base}/caves")).unwrap_or_default();
        for name in caves.iter().filter(|n| n.ends_with(".objects")) {
            let slug = name.rsplit('/').next().unwrap_or("").trim_end_matches(".objects");
            let baked = files
                .read(&format!("{base}/caves/{slug}.bake"))
                .is_ok_and(|b| b.is_some());
            if !baked {
                continue; // not baked: not in the game
            }
            let read = files.read(name).map_err(|e| e.to_string()).and_then(|data| {
                let origin = self.cave_origin(slug).map_err(|e| e.to_string())?;
                read_cave_objects(&data.unwrap_or_default(), origin).map_err(|e| e.to_string())
            });
            match read {
                Ok(list) => out.extend(list.into_iter().filter(|p| p.hand || !p.id.is_empty())),
                Err(e) => tracing::warn!("worlds: skipping {name}: {e}"),
            }
        }
        let plates = files.list(&format!("{base}/plates")).unwrap_or_default();
        for name in plates.iter().filter(|n| n.ends_with(".plate")) {
            let Ok(Some(data)) = files.read(name) else {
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
            r#type: ground.kind_key(&p.kind),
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

impl Ground {
    /// A package's tile objects (tile_objects): its cave networks' in order of slug, then chunk by
    /// chunk in order.
    fn package_tile_objects(&self) -> Vec<Placement> {
        let chunks = self.package_chunks();
        let mut out = Vec::new();
        match self.cave_boxes() {
            Ok(boxes) => {
                for b in boxes.iter() {
                    match self.cave_objects_of(&b.slug) {
                        Ok(list) => out.extend(list.iter().filter(|p| p.hand || !p.id.is_empty()).cloned()),
                        Err(e) => tracing::warn!("worlds: skipping cave {}'s objects: {e}", b.slug),
                    }
                }
            }
            Err(e) => tracing::warn!("worlds: skipping {}'s caves: {e}", self.continent),
        }
        // Each chunk's placements file alone: building its plates would keep the whole Land's
        // ground for a list of objects.
        let Source::Package(package) = &**self.source() else {
            return out;
        };
        for (cx, cz) in chunks {
            let read = wanderdelve_source::placements::Placements::read_chunk(
                &package.folder,
                &self.continent,
                cx as i32,
                cz as i32,
            );
            let placed = match read {
                Ok(placed) => placed,
                Err(e) => {
                    tracing::warn!("worlds: skipping chunk {cx}_{cz}: {e}");
                    continue;
                }
            };
            // Tile by tile, as the chunk's plate holds them.
            let tile = |p: &wanderdelve_source::Placement| {
                let (i, j) = ((p.x() / 512.0).floor() as i64, (p.z() / 512.0).floor() as i64);
                (j - cz * PLATE_TILES) * PLATE_TILES + i - cx * PLATE_TILES
            };
            let mut placed: Vec<_> = placed
                .iter()
                .filter(|p| p.by_hand || p.id.as_deref().is_some_and(|id| !id.is_empty()))
                .collect();
            placed.sort_by_key(|p| tile(p));
            out.extend(placed.into_iter().map(crate::grid_tiles::placement_of));
        }
        out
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

    /// As the Go server's TestReadReadables and TestReadSecrets.
    #[test]
    fn reads_the_placed_objects_with_text_and_the_secrets() {
        let mut files = world_files("world");
        let object = |id: &str, x: f64, settings: &str| Object {
            kind: "built:b09i95cn".into(),
            x,
            z: 10.0,
            scale: 1.0,
            id: id.into(),
            settings: settings.into(),
            ..Default::default()
        };
        let objects = [
            object("obj00001", 10.0, r#"{"text":"A plain sign."}"#),
            object(
                "obj00002",
                20.0,
                r##"{"text":"# Here lies Wren","look":"stone","label":"A Grave","inLibrary":true,"set":"Graves of the Vale","secret":"uncounted"}"##,
            ),
            object(
                "obj00003",
                30.0,
                r#"{"secret":true,"loot":{"items":[{"item":"stock/oat-cake"}]}}"#,
            ),
            object("obj00004", 40.0, r#"{"secret":true}"#),
        ];
        let plate = "places/continents/main/plates/0_0.plate";
        let text = place_into(std::str::from_utf8(&files[plate]).unwrap(), &objects);
        files.insert(plate.into(), text.into_bytes());
        let (dir, g) = ground_of(&files);
        let world = World::open(dir.path()).unwrap();
        let lootables = read_lootables(&world, &g);
        let (readables, secrets) = read_texts(&world, &g, &lootables);
        let ids: Vec<&str> = readables.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["obj00001", "obj00002"]);
        let grave = &readables[1];
        assert!(grave.in_library && grave.secret && grave.edge > 0.0);
        assert_eq!(
            (grave.look.as_str(), grave.label.as_str(), grave.set.as_str()),
            ("stone", "A Grave", "Graves of the Vale")
        );
        let ids: Vec<(&str, bool, bool)> = secrets
            .iter()
            .map(|s| (s.id.as_str(), s.counted, s.loot))
            .collect();
        assert_eq!(
            ids,
            [("obj00002", false, false), ("obj00003", true, true)],
            "one with neither is left out"
        );
    }
}
