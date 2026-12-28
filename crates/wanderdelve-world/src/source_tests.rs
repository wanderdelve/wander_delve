//! A World package's content, as the world reads it.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package, PackageSet};

use crate::source::Source;

fn write(root: &Path, path: &str, text: &str) {
    let at = root.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// The same world as a package.
fn package() -> (tempfile::TempDir, Source) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small");
    let mut p = Package::new(Manifest::new("small", "Small"));
    let put = |r: &mut wanderdelve_source::Records, kind: &str, id: &str, v: Value| {
        r.insert(kind, id, map(v)).unwrap()
    };
    put(
        &mut p.records,
        "world",
        "settings",
        json!({"name": "Small", "levelCap": 20}),
    );
    put(
        &mut p.records,
        "creatures",
        "gobl0001",
        json!({"id": "gobl0001", "name": "Goblin"}),
    );
    put(&mut p.records, "creatures", "stock/wolf", json!({"name": "Wolf"}));
    put(
        &mut p.records,
        "items",
        "mine/ring",
        json!({"id": "ring", "name": "Ring"}),
    );
    put(&mut p.records, "bodies", "tyrant", json!({"reach": 6}));
    put(
        &mut p.records,
        "factions",
        "fact0001",
        json!({"id": "fact0001", "name": "A"}),
    );
    put(
        &mut p.records,
        "factions",
        "fact0002",
        json!({"id": "fact0002", "name": "B"}),
    );
    let mut land = Land::new("main").unwrap();
    land.settings = map(json!({"name": "Main"}));
    put(&mut land.records, "quests", "q1", json!({"id": "q1"}));
    put(&mut land.records, "quests", "q2", json!({"id": "q2"}));
    put(&mut land.records, "zones", "z1", json!({"id": "z1"}));
    put(&mut land.records, "locations", "l1", json!({"id": "l1"}));
    put(
        &mut land.records,
        "cave-networks",
        "mine",
        json!({"slug": "mine"}),
    );
    p.lands.insert("main".into(), land);
    p.write(&path).unwrap();
    write(&path, "assets/lore/a.md", "lore");
    write(&path, "assets/scores/vale.json", r#"{"file": "vale.score.json"}"#);
    write(&path, "assets/scores/vale.score.json", "score");
    write(&path, "assets/scores/vale/a.mid", "piece");
    write(&path, "assets/scores/vale/a.json", r#"{"file": "a.mid"}"#);
    write(&path, "assets/lore/a.json", r#"{"file": "a.md"}"#);
    let set = Arc::new(PackageSet::open(&[path]).unwrap());
    let source = Source::package(set, "small").unwrap();
    (dir, source)
}

#[test]
fn a_package_world_answers_in_records_in_order_of_id() {
    let (_dir, package) = package();
    let ids = |records: Vec<(String, Value)>| records.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    assert_eq!(ids(package.records("creatures")), ["gobl0001", "stock/wolf"]);
    assert_eq!(ids(package.records("factions")), ["fact0001", "fact0002"]);
    assert_eq!(ids(package.land_records("main", "quests")), ["q1", "q2"]);
    assert!(package.records("classes").is_empty());
    assert!(package.land_records("main", "roads").is_empty());
    assert!(package.land_records("elsewhere", "quests").is_empty());
    assert_eq!(
        package.settings(),
        json!({"name": "Small", "levelCap": 20, "version": 2, "continents": [{"key": "main", "name": "Main"}]})
    );
    assert_eq!(package.asset("lore/a.md").as_deref(), Some(&b"lore"[..]));
}

#[test]
fn a_package_that_isnt_in_the_set_is_refused() {
    let (_dir, _) = package();
    let set = Arc::new(PackageSet::default());
    assert!(Source::package(set, "small").is_err());
}

#[test]
fn a_world_opens_from_a_package_folder() {
    let (dir, _) = package();
    let world = crate::World::open(&dir.path().join("small")).unwrap();
    assert_eq!((world.name.as_str(), world.level_cap), ("Small", 20));
    assert_eq!(
        world
            .continents
            .iter()
            .map(|c| c.key.as_str())
            .collect::<Vec<_>>(),
        ["main"]
    );
}

/// Reads a world's own score `vale`, its one piece a.mid, from `source`.
fn reads_its_own_score(source: &Source) {
    let (score, dir) = source.score("vale").unwrap();
    let piece = |f: &str| source.asset(&format!("{dir}/{f}"));
    assert_eq!(
        (score.as_slice(), piece("a.mid").unwrap().as_slice()),
        (&b"score"[..], &b"piece"[..])
    );
    assert!(piece("b.mid").is_none());
    assert!(source.score("elsewhere").is_none());
}

#[test]
fn a_worlds_own_score_reads_from_its_package() {
    reads_its_own_score(&package().1);
}

#[test]
fn a_world_opens_from_a_release_zip_as_from_its_package() {
    let (dir, folder) = package();
    let release = wanderdelve_source::release::build(&dir.path().join("small")).unwrap();
    let path = dir.path().join(release.file_name());
    std::fs::write(&path, &release.bytes).unwrap();
    let world = crate::World::open(&path).unwrap();
    assert_eq!((world.name.as_str(), world.level_cap), ("Small", 20));
    let zipped = &world.source;
    for kind in ["creatures", "items", "bodies", "factions"] {
        assert_eq!(zipped.records(kind), folder.records(kind), "{kind}");
    }
    assert_eq!(
        zipped.land_records("main", "quests"),
        folder.land_records("main", "quests")
    );
    assert_eq!(zipped.settings(), folder.settings());
    assert_eq!(zipped.asset("lore/a.md").as_deref(), Some(&b"lore"[..]));
    let (score, dir) = zipped.score("vale").unwrap();
    assert_eq!(
        (
            score.as_slice(),
            zipped.asset(&format!("{dir}/a.mid")).unwrap().as_slice()
        ),
        (&b"score"[..], &b"piece"[..])
    );
    let hash = world.source.hash().unwrap();
    assert_eq!(hash.len(), 64);
    assert_eq!(hash, zipped.hash().unwrap(), "the same each time it's read");
}

#[test]
fn a_world_package_opens_among_the_packages_it_depends_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "stock-things".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.settings = map(json!({"name": "Main"}));
    world.lands.insert("main".into(), land);
    world.write(&dir.path().join("small")).unwrap();
    let packages = dir.path().join("packages");
    Package::new(Manifest::new("stock-things", "Things"))
        .write(&packages.join("stock-things"))
        .unwrap();
    // A copy of the World among them is passed over for the one asked for.
    Package::new(Manifest::new("small", "Old small"))
        .write(&packages.join("small"))
        .unwrap();

    let path = dir.path().join("small");
    assert!(
        crate::World::open(&path).is_err(),
        "alone, it hasn't got what it needs"
    );
    let opened = crate::World::open_among(&path, &packages).unwrap();
    assert_eq!(opened.name, "Small");
    assert!(opened.source.set.get("stock-things").is_some());
}

#[test]
fn another_packages_bare_sound_is_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = Manifest::new("small", "Small");
    for slug in ["stock-sounds", "stock-things"] {
        manifest
            .dependencies
            .push(wanderdelve_source::manifest::Dependency {
                slug: slug.into(),
                version: Some("0.1".parse().unwrap()),
                hash: None,
            });
    }
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    world.write(&dir.path().join("small")).unwrap();
    let mut things = Package::new(Manifest::new("stock-things", "Things"));
    let sounds = json!([
        {"sound": "thud", "when": "impact"},
        {"sound": "stock-audio:whoosh", "when": "cast"},
        {"sound": "small:creak", "when": "cast"},
    ]);
    things
        .records
        .insert(
            "kits",
            "beast",
            map(
                json!({"id": "beast", "abilities": [{"id": "bite", "ability": {"sounds": sounds}}],
                "sound": "not-a-sound-list"}),
            ),
        )
        .unwrap();
    things.write(&dir.path().join("stock-things")).unwrap();
    Package::new(Manifest::new("stock-sounds", "Sounds"))
        .write(&dir.path().join("stock-sounds"))
        .unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "small").unwrap();

    let kits = source.others_records("kits");
    let (_, _, beast) = &kits[0];
    let names: Vec<&str> = beast["abilities"][0]["ability"]["sounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["sound"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["stock-things:thud", "stock-audio:whoosh", "creak"]);
    assert_eq!(beast["sound"], "not-a-sound-list", "only a sounds list's");
}

#[test]
fn another_packages_classes_origins_and_kits_name_its_items_as_the_world_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "stock-things".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    world.write(&dir.path().join("small")).unwrap();
    let mut things = Package::new(Manifest::new("stock-things", "Things"));
    let makes = |item: &str| json!([{"type": "makeItem", "affects": "self", "item": item}]);
    let ability = |item: &str| json!({"id": "conj", "name": "Conjure", "effects": makes(item)});
    let records = [
        (
            "classes",
            "mage",
            json!({"id": "mage", "abilities": [ability("water")]}),
        ),
        (
            "origins",
            "human",
            json!({"id": "human", "name": "Human", "body": "person", "abilities": [ability("small:bread")]}),
        ),
        (
            "kits",
            "beast",
            json!({"id": "beast", "abilities": [{"id": "conj", "ability": ability("water")}]}),
        ),
    ];
    for (kind, id, v) in records {
        things.records.insert(kind, id, map(v)).unwrap();
    }
    things.write(&dir.path().join("stock-things")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "small").unwrap();

    let classes = source.others_changed_seen("classes");
    assert_eq!(
        classes[0].1["abilities"][0]["effects"],
        makes("stock-things:water")
    );
    let origins = crate::classes::read_origins(&source);
    let made = &origins["stock-things:human"].abilities[0];
    assert_eq!(made.effects[0].item, "bread", "the World's own is bare");
    let kits = crate::kits::read_kits(&source);
    assert_eq!(
        kits["stock-things:beast"].abilities[0].ability["effects"],
        makes("stock-things:water")
    );
    let unnamed = source.others_changed("classes");
    assert_eq!(
        unnamed[0].1["abilities"][0]["effects"],
        makes("water"),
        "as its package names them"
    );
}

#[test]
fn a_world_is_played_on_the_lands_of_the_packages_it_needs_each_named_by_its_package() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let mut north = Land::new("north").unwrap();
    north.settings = map(json!({"name": "North Isle"}));
    north
        .records
        .insert("zones", "z1", map(json!({"id": "z1"})))
        .unwrap();
    isles.lands.insert("north".into(), north);
    isles.write(&dir.path().join("isles")).unwrap();
    let mut stray = Package::new(Manifest::new("stray", "Stray"));
    stray.lands.insert("lost".into(), Land::new("lost").unwrap());
    stray.write(&dir.path().join("stray")).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "isles".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    let mut main = Land::new("main").unwrap();
    main.settings = map(json!({"name": "Main"}));
    world.lands.insert("main".into(), main);
    world.write(&dir.path().join("small")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "small").unwrap();
    assert_eq!(
        source.settings()["continents"],
        json!([{"key": "isles:north", "name": "North Isle"}, {"key": "main", "name": "Main"}])
    );
    let land = source.land("isles:north").unwrap();
    assert_eq!((land.slug.as_str(), land.key.as_str()), ("isles", "north"));
    assert_eq!(source.land_records("isles:north", "zones").len(), 1);
    assert!(source.land("north").is_none());
    assert!(
        source.land("stray:lost").is_none(),
        "a package it doesn't need adds no Land"
    );
}

#[test]
fn another_packages_land_records_name_things_as_the_world_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let mut north = Land::new("north").unwrap();
    let quest = json!({"id": "q2", "zone": "z1", "after": ["q1"], "next": "stock-quests:q9",
        "giver": "aldo", "turnIn": "south/bea", "name": "q1"});
    north.records.insert("quests", "q2", map(quest)).unwrap();
    isles.lands.insert("north".into(), north);
    isles.write(&dir.path().join("isles")).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "isles".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    world.write(&dir.path().join("small")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "small").unwrap();
    let quests = source.land_records("isles:north", "quests");
    assert_eq!(
        quests[0].1,
        json!({"id": "isles:q2", "zone": "z1", "after": ["isles:q1"], "next": "stock-quests:q9",
            "giver": "aldo", "turnIn": "isles:south/bea", "name": "q1"})
    );
}

#[test]
fn a_land_package_brings_its_own_npcs_dialogues_factions_graveyards_and_scores() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let put = |r: &mut wanderdelve_source::Records, kind: &str, id: &str, v: Value| {
        r.insert(kind, id, map(v)).unwrap()
    };
    put(
        &mut isles.records,
        "npcs",
        "fisher",
        json!({"id": "fisher", "name": "Fisher", "faction": "fact0001"}),
    );
    put(
        &mut isles.records,
        "dialogues",
        "talk",
        json!({"id": "talk", "start": "hi", "lines": {"hi": {"text": "Hi."}}}),
    );
    put(
        &mut isles.records,
        "factions",
        "fact0001",
        json!({"id": "fact0001", "name": "Isle Folk"}),
    );
    let mut north = Land::new("north").unwrap();
    north.settings = map(json!({"name": "North", "score": "isle-song"}));
    put(
        &mut north.records,
        "graveyards",
        "gy1",
        json!({"id": "gy1", "name": "Shore", "at": [5, 6]}),
    );
    put(
        &mut north.records,
        "spawns",
        "tam",
        json!({"id": "tam", "npc": "fisher", "dialogue": "talk", "at": [10, null, 10],
            "trains": {"profession": "fishing", "upTo": "Journeyman"}}),
    );
    isles.lands.insert("north".into(), north);
    isles.write(&dir.path().join("isles")).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "isles".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    put(
        &mut world.records,
        "world",
        "settings",
        json!({"name": "Small", "levelCap": 20}),
    );
    world.write(&dir.path().join("small")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set.clone(), "small").unwrap();
    let spawn = &source.land_records("isles:north", "spawns")[0].1;
    assert_eq!(
        (&spawn["npc"], &spawn["dialogue"], &spawn["trains"]["profession"]),
        (&json!("isles:fisher"), &json!("isles:talk"), &json!("fishing"))
    );

    let world = crate::World::read_package(set, "small").unwrap();
    let fisher = world.npc("isles:fisher").expect("the Land's NPC");
    assert_eq!(fisher.faction, "isles:fact0001");
    assert!(world.dialogues.contains_key("isles:talk"));
    assert!(world.faction("isles:fact0001").is_some());
    let shore = &world.graveyards[0];
    assert_eq!(
        (shore.id.as_str(), shore.continent.as_str()),
        ("isles:gy1", "isles:north")
    );
    assert_eq!(
        world.source.settings()["continents"][0]["score"],
        "isles:isle-song"
    );
}
