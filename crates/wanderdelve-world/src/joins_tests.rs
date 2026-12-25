//! The World joining open ends and stones, its own and other packages'.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_source::{Dungeon, Manifest, Package, PackageSet};

use crate::dungeons::{Way, read_dungeons};
use crate::joins;
use crate::linkstones::linkstones;
use crate::source::Source;
use crate::testworld::TestWorld;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => unreachable!(),
    }
}

const CELLAR: &str = r#"{"name": "The Cellar", "levels": [1, 2], "players": 1}"#;

/// A World whose Land has a portal end and a stone, each `open` or not, that joins them as `joins`
/// says to a dungeon package's open gate and stone.
fn joined(open: bool, joins: Value) -> (tempfile::TempDir, Source) {
    let dir = tempfile::tempdir().unwrap();
    let mut castle = Package::new(Manifest::new("castle", "Castle"));
    let mut keep = Dungeon::new("keep").unwrap();
    keep.settings = serde_json::from_str(CELLAR).unwrap();
    let gate = json!({"id": "g", "name": "gate", "at": [0, 0, 0], "open": true});
    keep.records.insert("portals", "g", map(gate)).unwrap();
    let stone = json!({"id": "s", "name": "hall", "at": [0, 0, 0], "open": true});
    keep.records.insert("linkstones", "s", map(stone)).unwrap();
    castle.dungeons.insert("keep".into(), keep);
    castle.write(&dir.path().join("castle")).unwrap();

    let mut manifest = Manifest::new("town", "Town");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "castle".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    let mut town = Package::new(manifest);
    let settings = json!({"name": "Town", "joins": joins});
    town.records.insert("world", "settings", map(settings)).unwrap();
    let mut main = wanderdelve_source::Land::new("main").unwrap();
    let door = json!({"id": "d", "name": "cave", "at": [5, 0, 5], "open": open});
    main.records.insert("portals", "d", map(door)).unwrap();
    let stone = json!({"id": "s", "name": "square", "at": [9, 0, 9], "open": open});
    main.records.insert("linkstones", "s", map(stone)).unwrap();
    town.lands.insert("main".into(), main);
    town.write(&dir.path().join("town")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "town").unwrap();
    (dir, source)
}

/// What's wrong with the World's joins, as compact says it.
fn problems(source: &Source) -> Vec<String> {
    joins::problems(source).iter().map(ToString::to_string).collect()
}

fn ways(source: &Source) -> Vec<String> {
    let dungeons = read_dungeons(source, &|_| false, &|_| false);
    let keep = &dungeons["castle:keep"];
    keep.ways
        .iter()
        .map(|Way::Portal { world, .. }| world.land.clone())
        .collect()
}

fn connected(source: &Source, name: &str) -> bool {
    let stones = linkstones(source);
    let [a, b] = ["square", name].map(|n| stones.iter().find(|s| s.name == n).unwrap());
    a.connects_to(b)
}

#[test]
fn the_world_joins_its_open_end_and_stone_to_another_packages() {
    let (_dir, source) = joined(
        true,
        json!([["cave", "castle:gate"], ["castle:hall", "town:square"]]),
    );
    assert_eq!(problems(&source), Vec::<String>::new());
    assert_eq!(ways(&source), ["main"], "a portal from the Land into the keep");
    assert!(connected(&source, "castle:hall"));
}

#[test]
fn ends_and_stones_that_arent_open_arent_joined() {
    let (_dir, source) = joined(false, json!([["cave", "castle:gate"], ["square", "castle:hall"]]));
    assert!(ways(&source).is_empty());
    assert!(!connected(&source, "castle:hall"));
    assert_eq!(
        problems(&source),
        [
            "joins[0]: the portal end cave isn't open",
            "joins[1]: the Linkstone square isn't open",
        ]
    );
}

#[test]
fn whats_wrong_with_a_join_says_which() {
    let joins = json!([
        ["cave", "castle:gate"],
        ["castle:gate", "cave"],
        ["cave", "cave"],
        ["cave", "nowhere"],
        ["cave", "castle:hall"],
        ["cave"],
        "cave"
    ]);
    let (_dir, source) = joined(true, joins);
    assert_eq!(
        problems(&source),
        [
            "joins[1]: the portal end castle:gate is in another join, and an end takes one",
            "joins[1]: the portal end cave is in another join, and an end takes one",
            "joins[2]: it joins cave to itself",
            "joins[3]: no portal end or Linkstone is named nowhere",
            "joins[4]: the portal end cave is in another join, and an end takes one",
            "joins[5]: a join is two names",
            "joins[6]: a join is two names",
        ]
    );
    assert_eq!(ways(&source), ["main"], "the first join holds");
}

#[test]
fn an_end_already_joined_by_its_name_cant_be_joined_again() {
    let end = |id: &str| format!(r#"[{{"id": "{id}", "name": "door", "at": [0, 0, 0], "open": true}}]"#);
    let w = TestWorld::new(r#"{"joins": [["door", "door2"]]}"#, &["main"])
        .dungeon("cellar", CELLAR)
        .land("main", "portals", &end("a"))
        .dungeon_records("cellar", "portals", &end("b"));
    let (_dir, source) = w.source();
    assert_eq!(
        problems(&source),
        [
            "joins[0]: door is already joined, by its name",
            "joins[0]: no portal end or Linkstone is named door2",
        ]
    );
    let w = TestWorld::new(r#"{"joins": 3}"#, &["main"]);
    let (_dir, source) = w.source();
    assert_eq!(problems(&source), ["joins: it's a list of pairs of names"]);
}

#[test]
fn the_world_joins_an_open_end_to_another_packages_open_stone() {
    let (_dir, source) = joined(true, json!([["cave", "castle:hall"]]));
    assert_eq!(problems(&source), Vec::<String>::new());
    let to_stones = joins::stone_portals(&source);
    let pairs: Vec<(&str, &str)> = to_stones
        .iter()
        .map(|j| (j.end.name.as_str(), j.stone.as_str()))
        .collect();
    assert_eq!(pairs, [("cave", "castle:hall")]);
    assert!(ways(&source).is_empty(), "no portal into the keep by its gate");
    let dormant = crate::dungeons::dormant_ends(&source);
    let names: Vec<&str> = dormant.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        ["castle:gate"],
        "the cave's end isn't, joined to the stone"
    );
    let hall = linkstones(&source)
        .into_iter()
        .find(|s| s.name == "castle:hall")
        .unwrap();
    assert!(!hall.dormant, "joined to the cave's end");

    let (_dir, source) = joined(true, json!([["cave", "castle:hall"], ["cave", "castle:gate"]]));
    assert_eq!(joins::stone_portals(&source).len(), 1, "the first join holds");
    assert!(ways(&source).is_empty());
    assert_eq!(
        problems(&source),
        ["joins[1]: the portal end cave is in another join, and an end takes one"]
    );
}
