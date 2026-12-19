//! Reading a World's dungeons, its own and those of the packages it needs.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_source::{Dungeon, Manifest, Package, PackageSet};

use crate::dungeons::{End, Way, WorldEnd, read_dungeons};
use crate::source::Source;
use crate::testworld::TestWorld;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => unreachable!(),
    }
}

const CELLAR: &str = r#"{"name": "The Cellar", "land": "main", "replaces": ["inn1"], "levels": [12, 10],
    "players": 1, "sight": 300, "ways": [{"id": "door", "kind": "portal",
    "inside": {"at": [10, 4, 20], "yaw": 1.5}, "world": {"at": [10, 4, 26]}}]}"#;

#[test]
fn reads_a_dungeon_its_ways_and_what_stands_in_it_and_is_no_continent() {
    let w = TestWorld::new("{}", &["main"])
        .record("creatures", "gobl0001", r#"{"id": "gobl0001", "name": "Goblin"}"#)
        .dungeon("cellar", CELLAR)
        .dungeon_records(
            "cellar",
            "spawns",
            r#"[{"id": "m1", "creature": "gobl0001", "at": [12, 4, 8], "levels": 11, "pack": "a"},
            {"id": "m2", "creature": "gone0001", "at": [12, 4, 8]}]"#,
        )
        .open();
    let cellar = &w.dungeons["cellar"];
    assert_eq!(
        (cellar.name.as_str(), cellar.land.as_str()),
        ("The Cellar", "main")
    );
    assert_eq!(cellar.levels, [10, 12], "lowest first");
    assert_eq!((cellar.players, cellar.sight_ft), (1, Some(300.0)));
    assert_eq!(cellar.replaces, ["inn1"]);
    assert_eq!(
        cellar.ways,
        [Way::Portal {
            id: "door".into(),
            inside: End {
                at: [10.0, 4.0, 20.0],
                yaw: 1.5
            },
            world: WorldEnd {
                land: "main".into(),
                end: End {
                    at: [10.0, 4.0, 26.0],
                    yaw: 0.0
                }
            },
        }]
    );
    assert_eq!(cellar.ways[0].id(), "door");
    let placed: Vec<_> = cellar.placed.iter().map(|p| (&*p.id, &*p.continent)).collect();
    assert_eq!(placed, [("m1", "cellar")], "a creature there isn't is left out");
    assert!(w.placed.is_empty(), "its mobs aren't out in the world");
    let continents: Vec<&str> = w.continents.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(continents, ["main"]);
}

#[test]
fn a_dungeon_that_doesnt_read_is_left_out() {
    let w = TestWorld::new("{}", &["main"])
        .dungeon("cellar", CELLAR)
        .dungeon("nowhere", r#"{"levels": [1, 2], "players": 1, "ways": []}"#)
        .dungeon(
            "odd",
            r#"{"land": "main", "levels": [1, 2], "players": 1, "ways": [{"id": "a", "kind": "chute"}]}"#,
        )
        .open();
    assert_eq!(w.dungeons.keys().collect::<Vec<_>>(), ["cellar"]);
}

#[test]
fn another_packages_dungeon_names_things_as_the_world_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let mut cellar = Dungeon::new("cellar").unwrap();
    cellar.settings = serde_json::from_str(CELLAR).unwrap();
    let spawn = json!({"id": "m1", "creature": "gobl0001", "at": [1, 2, 3]});
    cellar.records.insert("spawns", "m1", map(spawn)).unwrap();
    isles.dungeons.insert("cellar".into(), cellar);
    isles.write(&dir.path().join("isles")).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "isles".into(),
        version: Some("0.1.0".parse().unwrap()),
        hash: None,
    });
    Package::new(manifest).write(&dir.path().join("small")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "small").unwrap();
    assert!(source.dungeon("cellar").is_none());
    let dungeons = read_dungeons(&source, &|id| id == "isles:gobl0001", &|_| false);
    let cellar = &dungeons["isles:cellar"];
    assert_eq!(cellar.land, "isles:main");
    let Way::Portal { world, .. } = &cellar.ways[0];
    assert_eq!(world.land, "isles:main");
    assert_eq!(cellar.placed[0].creature, "isles:gobl0001");
    assert_eq!(cellar.placed[0].continent, "isles:cellar");
    assert!(source.dungeon_records("isles:nope", "spawns").is_empty());
}
