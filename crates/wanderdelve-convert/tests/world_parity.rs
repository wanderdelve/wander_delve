//! A world reads the same from its files as from the records the converter makes of them.

use std::path::Path;
use std::sync::Arc;

use wanderdelve_source::land::Land;
use wanderdelve_source::{Kind, Manifest, Package, PackageSet};
use wanderdelve_world::World;

/// What of a world the game plays, as text, to compare.
fn summary(w: &World) -> Vec<String> {
    let ids = |v: Vec<&str>| v.join(",");
    vec![
        format!("name {}", w.name),
        format!(
            "continents {:?}",
            w.continents.iter().map(|c| &c.key).collect::<Vec<_>>()
        ),
        format!("level cap {} daily reset {}", w.level_cap, w.daily_reset),
        format!("offered {:?}", w.origins),
        format!("dummies {:?}", w.dummies),
        format!("graveyards {:?}", w.graveyards),
        format!("achievements {:?}", w.achievements),
        format!(
            "classes {}",
            ids(w.classes.iter().map(|c| c.id.as_str()).collect())
        ),
        format!("origins {:?}", w.own_origins.keys().collect::<Vec<_>>()),
        format!(
            "abilities {}",
            ids(w.abilities.iter().map(|a| a.id.as_str()).collect())
        ),
        format!(
            "statuses {}",
            ids(w.statuses.iter().map(|a| a.id.as_str()).collect())
        ),
        format!("creatures {:?}", w.creatures),
        format!("npcs {:?}", w.npcs),
        format!("placed {:?}", w.placed),
        format!(
            "items {:?}",
            w.items.items.iter().collect::<std::collections::BTreeMap<_, _>>()
        ),
        format!(
            "templates {:?}",
            w.items
                .templates
                .iter()
                .collect::<std::collections::BTreeMap<_, _>>()
        ),
        format!("loot tables {:?}", w.loot_tables),
        format!("profession drops {:?}", w.profession_drops),
        format!("areas {:?}", w.areas),
        format!("factions {:?}", w.factions),
        format!("dialogues {:?}", w.dialogues),
        format!("quests {:?}", w.quests),
        format!("professions {:?}", w.professions),
        format!("station tags {:?}", w.station_tags),
        format!("zones {:?}", w.zones),
        format!("locations {:?}", w.locations),
        format!("gathering {:?}", w.gathering),
    ]
}

/// The records the converter makes of the world in `root`, as a package in `out`, without its
/// ground, which the world's reading leaves to the ground.
fn records_package(root: &Path, out: &Path) {
    let read = wanderdelve_convert::records::read_world(root).unwrap();
    let mut p = Package::new(Manifest::new("parity", Kind::World, &read.name));
    p.records = read.records;
    p.records.insert("world", "settings", read.settings).unwrap();
    for (key, settings, records) in read.lands {
        let mut land = Land::new(&key).unwrap();
        land.settings = settings;
        land.records = records;
        p.lands.insert(key, land);
    }
    p.write(out).unwrap();
    for asset in &read.assets {
        let to = out.join("assets").join(asset);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(root.join(asset), &to).unwrap();
    }
}

fn same_both_ways(root: &Path) {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("parity");
    records_package(root, &out);
    let set = Arc::new(PackageSet::open(&[out]).unwrap());
    let from_files = summary(&World::open(root).unwrap());
    let from_package = summary(&World::read_package(set, "parity").unwrap());
    for (a, b) in from_files.iter().zip(&from_package) {
        assert!(
            a == b,
            "{}\n  files:   {}\n  package: {}",
            root.display(),
            cut(a),
            cut(b)
        );
    }
}

/// Where two long lines first differ, and a little after.
fn cut(s: &str) -> &str {
    &s[..s.len().min(400)]
}

fn write(root: &Path, path: &str, text: &str) {
    let at = root.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

#[test]
fn a_small_world_reads_the_same_from_its_package() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "world.json",
        r#"{"version": 2, "name": "Small", "levelCap": 20, "dailyReset": 4,
            "continents": [{"key": "main", "name": "Main", "score": "x"}],
            "itemCollections": {"mine": "items/mine.json"},
            "professions": {"mining": "stock", "smithing": "professions/smithing.json"}}"#,
    );
    write(
        root,
        "creatures/gobl0001.json",
        r#"{"id": "gobl0001", "name": "Goblin", "levels": [2, 3]}"#,
    );
    write(
        root,
        "creatures/stock/wolf.json",
        r#"{"id": "stock/wolf", "name": "Grey Wolf"}"#,
    );
    write(
        root,
        "npcs/keep0001.json",
        r#"{"id": "keep0001", "name": "Keeper"}"#,
    );
    write(
        root,
        "dialogues/talk0001.json",
        r#"{"id": "talk0001", "start": "a", "lines": {"a": {"text": "Hello"}}}"#,
    );
    write(
        root,
        "items/mine.json",
        r#"{"items": [{"id": "ring", "name": "Ring"}, {"id": "cap", "name": "Cap"}]}"#,
    );
    write(
        root,
        "professions/smithing.json",
        r#"{"id": "smithing", "name": "Smithing"}"#,
    );
    write(
        root,
        "places/continents/main/quests.json",
        r#"{"version": 1, "quests": [{"id": "ques0002", "name": "Two", "giver": "keep0001", "zone": "zone0001"},
            {"id": "ques0001", "name": "One", "giver": "keep0001"}]}"#,
    );
    write(
        root,
        "places/continents/main/layout.json",
        r#"{"version": 2, "zones": [{"id": "zone0001", "name": "Glen", "points": [[0,0],[100,0],[100,100]]}],
            "hubs": [{"id": "hub00001", "at": [10, 10], "levels": [1, 4]}],
            "locations": [{"id": "loca0001", "name": "Mill", "area": "area0001"}]}"#,
    );
    write(
        root,
        "places/continents/main/regions.json",
        r#"{"version": 1, "areas": [{"id": "area0001", "points": [[0,0],[10,0],[10,10]]}]}"#,
    );
    write(
        root,
        "places/continents/main/spawns.json",
        r#"{"version": 1, "spawnAreas": [], "placed": [{"id": "mob00001", "npc": "keep0001", "at": [5, null, 5]}]}"#,
    );
    same_both_ways(root);
}

/// Real worlds, by their folders in WORLDS, a `:` between them.
#[test]
#[ignore]
fn real_worlds_read_the_same_from_their_packages() {
    let worlds = std::env::var("WORLDS").expect("WORLDS names the world folders");
    for w in worlds.split(':') {
        same_both_ways(Path::new(w));
    }
}
