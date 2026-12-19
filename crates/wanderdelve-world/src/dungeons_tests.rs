//! Reading a World's dungeons, its own and those of the packages it needs.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_source::{Dungeon, Manifest, Package, PackageSet};

use crate::dungeons::{Color, End, Pattern, Way, WorldEnd, read_dungeons};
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
    "inside": {"at": [10, 4, 20], "yaw": 1.5, "width": 6}, "world": {"at": [10, 4, 26]}}]}"#;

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
                width: 6.0,
                ..End::new([10.0, 4.0, 20.0], 1.5)
            },
            world: WorldEnd {
                land: "main".into(),
                end: End::new([10.0, 4.0, 26.0], 0.0)
            },
            pattern: Pattern::DeepWell,
            color: None,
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

#[test]
fn a_portal_is_gone_into_from_its_front_between_its_sides() {
    let end = End::new([100.0, 10.0, 50.0], 0.0);
    let goes = |from: [f64; 3], to: [f64; 3]| end.goes_in(from, to);
    assert!(goes([100.0, 10.0, 52.0], [100.0, 10.0, 50.5]), "into it");
    assert!(
        goes([103.0, 12.0, 52.0], [103.0, 12.0, 48.0]),
        "at its side, in the air"
    );
    assert!(!goes([100.0, 10.0, 48.0], [100.0, 10.0, 52.0]), "from behind");
    assert!(
        !goes([100.0, 10.0, 50.5], [100.0, 10.0, 49.0]),
        "already past its front"
    );
    assert!(!goes([100.0, 10.0, 54.0], [100.0, 10.0, 52.0]), "short of it");
    assert!(!goes([105.0, 10.0, 52.0], [105.0, 10.0, 48.0]), "beside it");
    assert!(
        goes([106.0, 10.0, 53.0], [102.0, 10.0, 49.0]),
        "slanting in at its edge"
    );
    assert!(
        !goes([107.0, 10.0, 53.0], [103.0, 10.0, 49.0]),
        "slanting past its edge"
    );
    assert!(!goes([100.0, 30.0, 52.0], [100.0, 30.0, 48.0]), "over it");
    assert!(!goes([100.0, 0.0, 52.0], [100.0, 0.0, 48.0]), "under it");
    // Turned, its front faces another way; you come out that way, clear of it.
    let turned = End::new([100.0, 10.0, 50.0], std::f64::consts::FRAC_PI_2);
    assert!(turned.goes_in([103.0, 10.0, 50.0], [100.0, 10.0, 50.0]));
    assert!(!turned.goes_in([97.0, 10.0, 50.0], [103.0, 10.0, 50.0]));
    let out = turned.clear();
    assert!(
        (out[0] - 104.0).abs() < 1e-9 && (out[2] - 50.0).abs() < 1e-9,
        "{out:?}"
    );
    assert!(!turned.goes_in(out, [102.0, 10.0, 50.0]));
}

#[test]
fn a_step_into_a_shut_portal_stops_at_its_surface_and_slides_along_it() {
    let end = End::new([10.0, 4.0, 20.0], 0.0);
    let at = end.stops([10.0, 4.0, 22.0], [11.0, 4.0, 19.0]).unwrap();
    assert!(at[0] == 11.0 && (at[2] - 21.05).abs() < 1e-9, "{at:?}");
    let on = end.stops(at, [12.0, 4.0, 20.5]).unwrap();
    assert!(
        on[0] == 12.0 && (on[2] - 21.05).abs() < 1e-9,
        "still held: {on:?}"
    );
    assert_eq!(end.stops(at, [11.0, 4.0, 23.0]), None, "free to back off");
    assert_eq!(
        end.stops([10.0, 4.0, 18.0], [10.0, 4.0, 22.0]),
        None,
        "from behind"
    );
}

#[test]
fn a_portal_has_a_pattern_and_a_color_or_its_dungeons_usual_ones() {
    let read = |look: &str| {
        let way = format!(
            r#"{{"id": "a", "kind": "portal", "inside": {{"at": [0, 0, 0]}}, "world": {{"at": [0, 0, 0]}}{look}}}"#
        );
        serde_json::from_str::<Way>(&way)
    };
    let Way::Portal { pattern, color, .. } =
        read(r##", "pattern": "ink-veins", "color": "#ff8000""##).unwrap();
    assert_eq!((pattern, color), (Pattern::InkVeins, Some(Color([255, 128, 0]))));
    for (pattern, name) in Pattern::ALL {
        let read: Pattern = serde_json::from_value(name.into()).unwrap();
        assert_eq!(read, pattern);
    }
    for bad in [
        r#", "pattern": "plaid""#,
        r#", "color": "red""#,
        r##", "color": "#+12345""##,
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
    let w = TestWorld::new("{}", &["main"]).dungeon("cellar", CELLAR).open();
    let mut cellar = w.dungeons["cellar"].clone();
    let mut usual = |players| {
        cellar.players = players;
        cellar.color().0
    };
    let (solo, party, raid) = (usual(1), usual(5), usual(6));
    assert_eq!(usual(2), party);
    assert!(solo[1] > solo[0] && party[2] > party[1] && raid[0] > raid[2]);
}
