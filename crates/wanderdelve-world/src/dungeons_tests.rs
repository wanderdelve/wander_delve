//! Reading a World's dungeons, its own and those of the packages it needs.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_source::{Manifest, Package, PackageSet};

use crate::dungeons::{Color, End, Pattern, Way, WorldEnd, portal_ends, read_dungeons};
use crate::source::Source;
use crate::testworld::TestWorld;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => unreachable!(),
    }
}

const CELLAR: &str = r#"{"name": "The Cellar", "levels": [12, 10],
    "sizes": [1], "sight": 300}"#;

/// The cellar's end of its door, and the one out in the world.
const INSIDE: &str = r#"[{"id": "p1", "name": "door", "at": [10, 4, 20], "yaw": 1.5, "width": 6}]"#;
const OUTSIDE: &str = r#"[{"id": "p1", "name": "door", "at": [10, 4, 26]}]"#;

/// A World of one Land and the cellar, their portals `outside` and `inside`.
fn with_portals(outside: &str, inside: &str) -> TestWorld {
    TestWorld::new("{}", &["main"])
        .dungeon("cellar", CELLAR)
        .land("main", "portals", outside)
        .dungeon_records("cellar", "portals", inside)
}

#[test]
fn reads_a_dungeon_its_ways_and_what_stands_in_it_and_is_no_continent() {
    let w = with_portals(OUTSIDE, INSIDE)
        .record("creatures", "gobl0001", r#"{"id": "gobl0001", "name": "Goblin"}"#)
        .dungeon_records(
            "cellar",
            "spawns",
            r#"[{"id": "m1", "creature": "gobl0001", "at": [12, 4, 8], "levels": 11, "pack": "a"},
            {"id": "m2", "creature": "gone0001", "at": [12, 4, 8]}]"#,
        )
        .open();
    let cellar = &w.dungeons["cellar"];
    assert_eq!(cellar.name, "The Cellar");
    assert_eq!(cellar.levels, [10, 12], "lowest first");
    assert_eq!((cellar.players(), cellar.sight_ft), (1, Some(300.0)));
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
        .dungeon("nowhere", r#"{"levels": [1], "sizes": [1]}"#)
        .dungeon("odd", r#"{"levels": [1, 2]}"#)
        .open();
    assert_eq!(w.dungeons.keys().collect::<Vec<_>>(), ["cellar"]);
}

#[test]
fn another_packages_dungeon_names_things_as_the_world_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let mut cellar = crate::testworld::instanced("cellar", CELLAR);
    let spawn = json!({"id": "m1", "creature": "gobl0001", "at": [1, 2, 3]});
    cellar.records.insert("spawns", "m1", map(spawn)).unwrap();
    let portal = |json: &str| {
        serde_json::from_str::<Vec<Map<String, Value>>>(json)
            .unwrap()
            .remove(0)
    };
    cellar.records.insert("portals", "p1", portal(INSIDE)).unwrap();
    isles.lands.insert("cellar".into(), cellar);
    let mut main = wanderdelve_source::Land::new("main").unwrap();
    main.records.insert("portals", "p1", portal(OUTSIDE)).unwrap();
    isles.lands.insert("main".into(), main);
    isles.write(&dir.path().join("isles")).unwrap();
    let mut manifest = Manifest::new("small", "Small");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "isles".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    Package::new(manifest).write(&dir.path().join("small")).unwrap();
    let set = Arc::new(PackageSet::in_folder(dir.path()).unwrap());
    let source = Source::package(set, "small").unwrap();
    let dungeons = read_dungeons(&source, &|id| id == "isles:gobl0001", &|_| false);
    let cellar = &dungeons["isles:cellar"];
    let Way::Portal { id, world, .. } = &cellar.ways[0];
    assert_eq!((&**id, &*world.land), ("isles:door", "isles:main"));
    assert_eq!(cellar.placed[0].creature, "isles:gobl0001");
    assert_eq!(cellar.placed[0].continent, "isles:cellar");
    assert!(source.land_records("isles:nope", "spawns").is_empty());
}

#[test]
fn a_portal_is_gone_into_from_its_front_or_back_between_its_sides() {
    let end = End::new([100.0, 10.0, 50.0], 0.0);
    let goes = |from: [f64; 3], to: [f64; 3]| end.goes_in(from, to);
    assert!(goes([100.0, 10.0, 52.0], [100.0, 10.0, 50.5]), "into it");
    assert!(
        goes([103.0, 12.0, 52.0], [103.0, 12.0, 48.0]),
        "at its side, in the air"
    );
    assert!(goes([100.0, 10.0, 48.0], [100.0, 10.0, 52.0]), "from behind");
    assert!(
        !goes([100.0, 10.0, 49.5], [100.0, 10.0, 52.0]),
        "already past its back"
    );
    assert!(
        !goes([105.0, 10.0, 48.0], [105.0, 10.0, 52.0]),
        "beside it, from behind"
    );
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
    assert!(
        turned.goes_in([97.0, 10.0, 50.0], [103.0, 10.0, 50.0]),
        "from behind"
    );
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
    let behind = end.stops([10.0, 4.0, 18.0], [10.0, 4.0, 22.0]).unwrap();
    assert!(
        behind[0] == 10.0 && (behind[2] - 18.95).abs() < 1e-9,
        "at its back: {behind:?}"
    );
    assert!(
        end.stops(behind, [10.0, 4.0, 19.5]).is_some(),
        "still held from behind"
    );
    assert_eq!(
        end.stops(behind, [10.0, 4.0, 17.0]),
        None,
        "free to back off behind"
    );
}

#[test]
fn ends_are_joined_in_pairs_one_on_a_land_and_one_in_a_dungeon() {
    let named = |names: &[&str]| {
        let ends: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(n, name)| json!({"id": format!("p{n}"), "name": name, "at": [n, 0, 0]}))
            .collect();
        Value::Array(ends).to_string()
    };
    let outside = named(&["door", "alone", "thrice", "thrice", "twins", "twins"]);
    let w = with_portals(&outside, &named(&["thrice", "door", "well"])).open();
    let ways: Vec<&str> = w.dungeons["cellar"].ways.iter().map(Way::id).collect();
    assert_eq!(ways, ["door"]);
    assert_eq!(
        portal_ends(&w.source).len(),
        9,
        "those not joined are there to be found"
    );
}

#[test]
fn a_portal_has_a_pattern_and_a_color_or_the_other_ends_or_its_dungeons_usual_ones() {
    let look = |outside: &str, inside: &str| {
        let end = |look: &str| format!(r#"[{{"id": "a", "name": "a", "at": [0, 0, 0]{look}}}]"#);
        let w = with_portals(&end(outside), &end(inside)).open();
        w.dungeons["cellar"].ways.first().map(|way| {
            let Way::Portal { pattern, color, .. } = way;
            (*pattern, *color)
        })
    };
    let orange = r##", "pattern": "ink-veins", "color": "#ff8000""##;
    let want = Some((Pattern::InkVeins, Some(Color([255, 128, 0]))));
    assert_eq!(look(orange, ""), want);
    assert_eq!(look("", orange), want, "the other end's");
    assert_eq!(
        look(orange, r#", "pattern": "pool-rings""#),
        want,
        "its own first"
    );
    assert_eq!(look("", ""), Some((Pattern::DeepWell, None)));
    for (pattern, name) in Pattern::ALL {
        let read: Pattern = serde_json::from_value(name.into()).unwrap();
        assert_eq!(read, pattern);
    }
    for bad in [
        r#", "pattern": "plaid""#,
        r#", "color": "red""#,
        r##", "color": "#+12345""##,
    ] {
        assert_eq!(look(bad, ""), None, "{bad}");
    }
    let w = with_portals("[]", "[]").open();
    let mut cellar = w.dungeons["cellar"].clone();
    let mut usual = |players| {
        cellar.sizes = vec![1, players];
        cellar.color().0
    };
    let (solo, party, raid) = (usual(1), usual(5), usual(6));
    assert_eq!(usual(2), party);
    assert!(solo[1] > solo[0] && party[2] > party[1] && raid[0] > raid[2]);
}

#[test]
fn a_step_stopped_at_a_portal_s_surface_or_standing_there_touches_it() {
    let end = End::new([100.0, 10.0, 50.0], 0.0);
    let stopped = end.stops([100.0, 10.0, 60.0], [100.0, 10.0, 40.0]).unwrap();
    assert!(
        end.touches([100.0, 10.0, 60.0], stopped),
        "walked into, however far the step"
    );
    assert!(end.touches(stopped, stopped), "standing there");
    assert!(end.touches([100.0, 10.0, 52.0], [100.0, 10.0, 50.5]), "gone into");
    assert!(!end.touches(stopped, [100.0, 10.0, 53.0]), "backing off");
    assert!(
        !end.touches([100.0, 10.0, 54.0], [100.0, 10.0, 52.0]),
        "short of it"
    );
    assert!(
        !end.touches([105.0, 10.0, 52.0], [105.0, 10.0, 51.1]),
        "beside it"
    );
    assert!(
        end.touches([100.0, 10.0, 48.0], [100.0, 10.0, 51.1]),
        "from behind"
    );
    let behind = end.stops([100.0, 10.0, 40.0], [100.0, 10.0, 60.0]).unwrap();
    assert!(end.touches(behind, behind), "standing at its back");
    assert!(
        !end.touches([100.0, 10.0, 46.0], [100.0, 10.0, 48.0]),
        "short of its back"
    );
    assert!(!end.touches([100.0, 30.0, 52.0], [100.0, 30.0, 51.1]), "over it");
}

#[test]
fn a_dungeons_sky_is_plain_in_the_afternoon_over_a_plain_unless_it_says_and_a_name_unknown_is_the_usual() {
    use crate::dungeons::{DungeonSky, Scenery, SkyKind, SkyTime, dungeons_in};
    let sky_of = |sky: Option<Value>| {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let land = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        let dungeon = land.settings["instanced"].as_object_mut().unwrap();
        if let Some(sky) = sky {
            dungeon.insert("sky".into(), sky);
        }
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        dungeons_in(&source).into_values().next().unwrap().sky
    };
    let sky = |kind, time| DungeonSky {
        kind,
        time,
        scenery: Scenery::Plain,
    };
    assert_eq!(sky_of(None), sky(SkyKind::Normal, SkyTime::Afternoon));
    assert_eq!(
        sky_of(Some(json!({"scenery": "pine-mountains"}))).scenery,
        Scenery::PineMountains
    );
    assert_eq!(
        sky_of(Some(json!({"scenery": "volcano"}))).scenery,
        Scenery::Plain
    );
    for (scenery, name) in Scenery::ALL {
        assert_eq!(scenery.name(), name);
    }
    assert_eq!(sky_of(Some(json!({"kind": "overcast"}))).kind, SkyKind::Overcast);
    assert_eq!(
        sky_of(Some(json!({"kind": "plain"}))).kind,
        SkyKind::Normal,
        "as older packages call it"
    );
    for (kind, name) in SkyKind::ALL {
        assert_eq!(kind.name(), name);
    }
    assert_eq!(
        sky_of(Some(json!({"kind": "black", "time": "dusk"}))),
        sky(SkyKind::Black, SkyTime::Dusk)
    );
    assert_eq!(
        sky_of(Some(json!({"time": "world"}))),
        sky(SkyKind::Normal, SkyTime::World)
    );
    assert_eq!(
        sky_of(Some(json!({"kind": "astral", "time": "teatime"}))),
        sky(SkyKind::Normal, SkyTime::Afternoon),
        "one from a newer game"
    );
    for (kind, name) in SkyKind::ALL {
        assert_eq!(kind.name(), name);
    }
    for (time, name) in SkyTime::ALL {
        assert_eq!(time.name(), name);
    }
}

#[test]
fn a_dungeons_copies_can_be_reset_unless_it_says() {
    let resettable = |said: Option<bool>| {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let land = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        let dungeon = land.settings["instanced"].as_object_mut().unwrap();
        if let Some(said) = said {
            dungeon.insert("resettable".into(), said.into());
        }
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        crate::dungeons::dungeons_in(&source)
            .into_values()
            .next()
            .unwrap()
            .resettable
    };
    assert!(resettable(None) && resettable(Some(true)));
    assert!(!resettable(Some(false)));
}

/// The fen's `land.json`: an instanced Land.
const FEN: &str = r#"{"name": "The Hydra Fen", "climate": "temperate",
    "instanced": {"levels": [20, 18], "sizes": [1], "sight": 900, "sky": {"time": "dusk"},
        "resettable": false, "boundary": [[0, 0], [200, 0], [200, 200]]}}"#;

#[test]
fn an_instanced_land_is_a_dungeon_with_its_lands_name_and_no_continent() {
    let w = TestWorld::new("{}", &["main", "fen"])
        .land_settings("fen", FEN)
        .record("creatures", "gobl0001", r#"{"id": "gobl0001", "name": "Goblin"}"#)
        .land(
            "fen",
            "spawns",
            r#"[{"id": "m1", "creature": "gobl0001", "at": [12, 4, 8], "levels": 19, "pack": "a", "group": "g1", "appears": "gate"}]"#,
        )
        .land(
            "fen",
            "switches",
            r#"[{"id": "gate", "when": {"groupDead": "g1"}}, {"id": "odd", "when": {"lit": "x"}}]"#,
        )
        .open();
    let fen = &w.dungeons["fen"];
    let switches: Vec<_> = fen.switches.iter().map(|s| (&*s.id, &s.when)).collect();
    assert_eq!(
        switches,
        [("gate", &crate::switches::Condition::GroupDead("g1".into()))],
        "one that doesn't read is left out"
    );
    assert_eq!((&*fen.placed[0].group, &*fen.placed[0].appears), ("g1", "gate"));
    assert_eq!(fen.name, "The Hydra Fen");
    assert_eq!(fen.levels, [18, 20], "lowest first");
    assert_eq!(
        (fen.players(), fen.sight_ft, fen.resettable),
        (1, Some(900.0), false)
    );
    assert_eq!(fen.sky.time, crate::dungeons::SkyTime::Dusk);
    let boundary = fen.boundary.as_ref().expect("its boundary");
    assert_eq!(boundary.points, [[0.0, 0.0], [200.0, 0.0], [200.0, 200.0]]);
    assert!(w.dungeons.get("cellar").is_none_or(|d| d.boundary.is_none()));
    let placed: Vec<_> = fen.placed.iter().map(|p| (&*p.id, &*p.continent)).collect();
    assert_eq!(placed, [("m1", "fen")]);
    assert!(w.placed.is_empty(), "its mobs aren't out in the world");
    let continents: Vec<&str> = w.continents.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(continents, ["main"]);
}

#[test]
fn a_land_is_instanced_only_by_an_instanced_object_and_one_that_doesnt_read_is_left_out() {
    let w = TestWorld::new("{}", &["main", "flagged", "odd"])
        .land_settings("flagged", r#"{"instanced": true}"#)
        .land_settings("odd", r#"{"instanced": {"levels": [1, 2]}}"#)
        .open();
    assert!(w.dungeons.is_empty());
    let continents: Vec<&str> = w.continents.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(continents, ["flagged", "main"], "an odd one is still instanced");
}

#[test]
fn portals_and_linkstones_on_an_instanced_land_stand_in_it_as_in_a_dungeon() {
    use crate::dungeons::Place;
    let stone = r#"[{"id": "s1", "name": "deep", "at": [1, 2, 3], "links": ["town"]}]"#;
    let town = r#"[{"id": "s2", "name": "town", "at": [5, 2, 3]}]"#;
    let w = TestWorld::new("{}", &["main", "fen"])
        .land_settings("fen", FEN)
        .land("main", "portals", OUTSIDE)
        .land("fen", "portals", INSIDE)
        .land("fen", "linkstones", stone)
        .land("main", "linkstones", town)
        .open();
    let fen = &w.dungeons["fen"];
    assert_eq!(fen.ways.len(), 1, "the door joins the Land to the fen");
    let Way::Portal { world, .. } = &fen.ways[0];
    assert_eq!(world.land, "main");
    let stones = crate::linkstones::linkstones(&w.source);
    let place = |name: &str| stones.iter().find(|s| s.name == name).unwrap().place.clone();
    assert_eq!(place("deep"), Place::Dungeon("fen".into()));
    assert_eq!(place("town"), Place::Land("main".into()));
    assert_eq!(Place::of_land(&w.source, "fen"), Place::Dungeon("fen".into()));
    assert_eq!(Place::of_land(&w.source, "main"), Place::Land("main".into()));
}

#[test]
fn a_copy_of_a_size_has_that_sizes_units_and_the_smallest_those_given_none() {
    let mut w = with_portals("[]", "[]").open();
    let cellar = w.dungeons.get_mut("cellar").unwrap();
    cellar.sizes = vec![1, 3];
    let unit = |id: &str, size: i64| crate::Placed {
        id: id.into(),
        size,
        ..Default::default()
    };
    cellar.placed = vec![unit("a", 0), unit("b", 1), unit("c", 3)];
    let ids = |size| -> Vec<String> { cellar.placed_in(size).into_iter().map(|p| p.id).collect() };
    assert_eq!(ids(1), ["a", "b"]);
    assert_eq!(ids(3), ["c"]);
    assert!(ids(5).is_empty());
    assert_eq!((cellar.smallest(), cellar.players()), (1, 3));
    let sizes: Vec<i64> = (1..=5).map(|n| cellar.size_for(n)).collect();
    assert_eq!(
        sizes,
        [1, 3, 3, 3, 3],
        "the smallest that holds it, else the largest"
    );
}
