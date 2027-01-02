use wanderdelve_source::testing::{self, DUNGEON};

use crate::Editing;
use crate::portals::PortalChange;

/// The test dungeon, open, with what `edit` does to its package first.
fn cellar(edit: impl FnOnce(&mut wanderdelve_source::Package)) -> (tempfile::TempDir, Editing) {
    let mut package = testing::dungeon_world();
    edit(&mut package);
    let (dir, path, _) = testing::set_with(&mut package);
    let mut e = Editing::open(&path, Some(DUNGEON)).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    (dir, e)
}

/// What isn't ready in the place that's open, but for mobs near where you arrive; the test World has no
/// origins. Its way out stands 2 ft off its doorway, which portal_doorways_tests judge.
fn whys(e: &Editing) -> Vec<(&'static str, String, String)> {
    let found = e.checking().not_ready().unwrap();
    let other = |f: &crate::ready::Found| f.kind == "origin" || f.why == "arrival" || f.why == "offdoor";
    let here = found.into_iter().filter(|f| !other(f));
    let mut out: Vec<_> = here.map(|f| (f.kind, f.id, f.why)).collect();
    out.sort();
    out
}

fn is(list: &[(&'static str, &str, &str)]) -> Vec<(&'static str, String, String)> {
    let own = |&(kind, id, why): &(&'static str, &str, &str)| (kind, id.to_string(), why.to_string());
    list.iter().map(own).collect()
}

#[test]
fn a_dungeon_you_can_walk_all_of_is_ready() {
    let (_dir, e) = cellar(|_| {});
    assert_eq!(whys(&e), []);
}

#[test]
fn a_room_walled_off_and_the_mobs_in_it_arent() {
    let (_dir, e) = cellar(|package| {
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        plan["floors"][0]["walls"][4]["openings"] = serde_json::json!([]);
        package.records.insert("structures", "cellar", plan).unwrap();
    });
    let unit = |id| ("unit", id, "unreached");
    let room = ("room", "rooms", "unreached");
    assert_eq!(
        whys(&e),
        is(&[room, unit("goblin0"), unit("goblin1"), unit("goblin2")])
    );
}

#[test]
fn a_room_walled_off_goes_by_the_name_the_plan_gives_it() {
    let name = |named: bool| {
        let (_dir, e) = cellar(|package| {
            let mut plan = package.records.get("structures", "cellar").unwrap().clone();
            plan["floors"][0]["walls"][4]["openings"] = serde_json::json!([]);
            if named {
                let all = [[-500.0, -500.0], [500.0, -500.0], [500.0, 500.0], [-500.0, 500.0]];
                plan["floors"][0]["rooms"] = serde_json::json!([{"name": "Store", "outline": all}]);
            }
            plan["name"] = serde_json::json!("Cellar");
            package.records.insert("structures", "cellar", plan).unwrap();
        });
        let found = e.checking().not_ready().unwrap();
        found.into_iter().find(|f| f.kind == "room").unwrap().name
    };
    assert_eq!(name(false), "a room in Cellar");
    assert_eq!(name(true), "Store in Cellar");
}

#[test]
fn portals_joined_to_nothing_or_to_too_many_and_a_dungeon_with_no_way_in_arent() {
    let (_dir, mut e) = cellar(|_| {});
    let inside = PortalChange {
        y: Some(10.0),
        ..Default::default()
    };
    let spare = e.add_portal("well", [120.0, 110.0], &inside).unwrap();
    assert_eq!(whys(&e), is(&[("portal", &spare.id, "unjoined")]));
    e.remove_portal(&spare.id).unwrap();

    let second = e.add_portal("door", [120.0, 110.0], &inside).unwrap();
    let found = whys(&e);
    let mut ids = ["door", &second.id];
    ids.sort();
    let cellar = ("dungeon", DUNGEON, "no-way-in");
    assert_eq!(
        found,
        is(&[
            cellar,
            ("portal", ids[0], "crowded"),
            ("portal", ids[1], "crowded")
        ])
    );
}

#[test]
fn a_lands_portal_joined_to_nothing_isnt_ready() {
    let mut package = testing::dungeon_world();
    let (_dir, path, _) = testing::set_with(&mut package);
    let mut e = Editing::open(&path, Some("main")).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    let portals = |e: &Editing| {
        let mut all = whys(e);
        all.retain(|f| f.0 == "portal");
        all
    };
    assert_eq!(portals(&e), [], "its other end's in the dungeon");
    let well = e
        .add_portal("well", [40.0, 40.0], &PortalChange::default())
        .unwrap();
    assert_eq!(portals(&e), is(&[("portal", &well.id, "unjoined")]));
}

#[test]
fn a_dungeon_reached_only_by_a_linkstone_is_ready_once_its_connected_to_one_elsewhere() {
    use crate::linkstones::LinkstoneChange;
    let (dir, mut e) = cellar(|package| {
        let inside = package.lands.get_mut(DUNGEON).unwrap();
        inside.records.remove("portals", "door");
        let land = package.lands.get_mut("main").unwrap();
        land.records.remove("portals", "door");
        let town = serde_json::json!({"id": "town", "name": "town", "at": [40.0, 10.0, 40.0]});
        land.records
            .insert("linkstones", "town", town.as_object().unwrap().clone())
            .unwrap();
    });
    let no_way_in = ("dungeon", DUNGEON, "no-way-in");
    assert_eq!(whys(&e), is(&[no_way_in]));
    let inside = LinkstoneChange {
        y: Some(10.0),
        ..Default::default()
    };
    let stone = e.add_linkstone("cellar", [112.0, 108.0], &inside).unwrap();
    let alone = ("linkstone", &*stone.id, "unjoined");
    assert_eq!(whys(&e), is(&[no_way_in, alone]));
    let near = e.add_linkstone("near", [112.0, 124.0], &inside).unwrap();
    e.connect_linkstone(&stone.id, "near").unwrap();
    assert_eq!(whys(&e), is(&[no_way_in]), "both are in here");
    e.remove_linkstone(&near.id).unwrap();
    e.connect_linkstone(&stone.id, "town").unwrap();
    assert_eq!(whys(&e), [], "every room and mob can be walked to from it");

    e.save().unwrap();
    let folder = e.folder().to_path_buf();
    let mut e = Editing::open(&folder, Some("main")).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    let stones = |e: &Editing| {
        let mut all = whys(e);
        all.retain(|f| f.0 == "linkstone");
        all
    };
    assert_eq!(stones(&e), [], "it's joined from the other end");
    e.remove_linkstone("town").unwrap();
    e.save().unwrap();
    let e = Editing::open(&folder, Some(DUNGEON)).unwrap();
    let found = e.linkstones_not_ready();
    assert_eq!((found.len(), &*found[0].why), (1, "missing"));
    drop(dir);
}

#[test]
fn a_flat_roof_over_the_rooms_isnt_a_room_you_cant_walk_to() {
    let (_dir, e) = cellar(|package| {
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        let outline = serde_json::json!([[0, 0], [64, 0], [64, 32], [0, 32]]);
        plan.insert(
            "roofs".into(),
            serde_json::json!([{"outline": outline, "y": 13, "style": "flat"}]),
        );
        package.records.insert("structures", "cellar", plan).unwrap();
    });
    assert_eq!(whys(&e), []);
}

#[test]
fn a_room_up_a_flight_of_stairs_is_walked_to() {
    let (_dir, e) = cellar(|package| {
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        plan["floors"].as_array_mut().unwrap().push(serde_json::json!({
            "id": "loft", "y": 13, "height": 10, "areas": [[[0, 0], [32, 0], [32, 32], [0, 32]]],
            "walls": [{"from": [0, 0], "to": [32, 0]}, {"from": [32, 0], "to": [32, 32]},
                {"from": [32, 32], "to": [0, 32]}, {"from": [0, 32], "to": [0, 0]}]}));
        let stairs = serde_json::json!([{"kind": "stairs", "lower": "ground", "upper": "loft",
            "foot": [12, 26], "head": [12, 8], "width": 5, "rail": true}]);
        plan.insert("connections".into(), stairs);
        package.records.insert("structures", "cellar", plan).unwrap();
    });
    assert_eq!(whys(&e), []);
}

#[test]
fn an_object_placed_across_the_inner_wall_shuts_off_the_room_past_it_before_its_saved() {
    let (_dir, mut e) = cellar(|package| {
        let solid =
            serde_json::json!([{"type": "box", "size": [4, 12, 32], "at": [0, 6, 0], "turn": [0, 0, 0]}]);
        let block = serde_json::json!({"footprint": {"rect": [4, 32]}, "height": 12, "sink": 0,
            "solid": {"pieces": solid}});
        testing::own_kind(package, "block001", block);
    });
    let mut block = wanderdelve_source::Placement::new("block001", 132.0, 116.0);
    block.at = vec![132.0, 10.0, 116.0];
    let placed = e.place_object(block).unwrap();
    let unit = |id| ("unit", id, "unreached");
    let room = ("room", "rooms", "unreached");
    assert_eq!(
        whys(&e),
        is(&[room, unit("goblin0"), unit("goblin1"), unit("goblin2")])
    );
    e.remove_objects(&[placed]).unwrap();
    assert_eq!(whys(&e), []);
}

/// The cellar with a loft up stairs over its west room, and goblin `goblin0` patrolling `points`.
fn patrolled(points: serde_json::Value) -> (tempfile::TempDir, Editing) {
    cellar(|package| {
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        plan["floors"].as_array_mut().unwrap().push(serde_json::json!({
            "id": "loft", "y": 13, "height": 10, "areas": [[[0, 0], [32, 0], [32, 32], [0, 32]]],
            "walls": [{"from": [0, 0], "to": [32, 0]}, {"from": [32, 0], "to": [32, 32]},
                {"from": [32, 32], "to": [0, 32]}, {"from": [0, 32], "to": [0, 0]}]}));
        let stairs = serde_json::json!([{"kind": "stairs", "lower": "ground", "upper": "loft",
            "foot": [12, 26], "head": [12, 8], "width": 5, "rail": true}]);
        plan.insert("connections".into(), stairs);
        package.records.insert("structures", "cellar", plan).unwrap();
        let records = &mut package.lands.get_mut(DUNGEON).unwrap().records;
        let mut goblin = records.get("spawns", "goblin0").unwrap().clone();
        goblin.insert("at".into(), serde_json::json!([112, 10, 130]));
        goblin.insert("patrol".into(), serde_json::json!({ "points": points }));
        records.insert("spawns", "goblin0", goblin).unwrap();
    })
}

#[test]
fn a_patrol_up_the_stairs_is_walked_on_the_floors_it_goes_by() {
    let (_dir, e) = patrolled(serde_json::json!([[112, 130], [112, 104], [104, 104]]));
    let u = e.units().into_iter().find(|u| u.id == "goblin0").unwrap();
    let walked = e.patrol_walked(&u).unwrap().unwrap();
    let heights: Vec<f64> = walked.points.iter().map(|p| p[1].round()).collect();
    assert_eq!(heights, [10.0, 23.0, 23.0]);
    assert_eq!(walked.blocked, Vec::<usize>::new());
    assert_eq!(whys(&e), []);
}

#[test]
fn a_patrol_through_a_wall_isnt_ready() {
    let (_dir, e) = patrolled(serde_json::json!([[112, 130], [124, 130], [124, 90]]));
    let u = e.units().into_iter().find(|u| u.id == "goblin0").unwrap();
    assert_eq!(e.patrol_walked(&u).unwrap().unwrap().blocked, [1]);
    assert_eq!(whys(&e), is(&[("unit", "goblin0", "patrol")]));
}

#[test]
fn a_dungeon_whose_only_way_in_is_an_open_end_or_stone_is_ready() {
    for kind in ["portals", "linkstones"] {
        let (_dir, e) = cellar(|package| {
            let inside = package.lands.get_mut(DUNGEON).unwrap();
            let mut gate = inside.records.get("portals", "door").unwrap().clone();
            inside.records.remove("portals", "door");
            package
                .lands
                .get_mut("main")
                .unwrap()
                .records
                .remove("portals", "door");
            gate.insert("name".into(), "gate".into());
            gate.insert("open".into(), true.into());
            let inside = package.lands.get_mut(DUNGEON).unwrap();
            inside.records.insert(kind, "gate", gate).unwrap();
        });
        assert_eq!(whys(&e), [], "an open one of the {kind}");
    }
}

/// The cellar with its door's ends named `outside` and `inside`, both open, and the World's `joins`.
fn joined(outside: &str, inside: &str, joins: serde_json::Value) -> (tempfile::TempDir, Editing) {
    let (outside, inside) = (outside.to_string(), inside.to_string());
    cellar(move |package| {
        let mut world = package
            .records
            .get("world", "settings")
            .cloned()
            .unwrap_or_default();
        world.insert("joins".into(), joins);
        package.records.insert("world", "settings", world).unwrap();
        for (key, name) in [("main", outside), (DUNGEON, inside)] {
            let records = &mut package.lands.get_mut(key).unwrap().records;
            let door = records.get_mut("portals", "door").unwrap();
            door.insert("name".into(), name.into());
            door.insert("open".into(), true.into());
        }
    })
}

#[test]
fn a_dungeon_reached_by_a_worlds_join_is_ready_and_a_join_that_cant_be_isnt() {
    let (_dir, e) = joined("slot", "gate", serde_json::json!([["slot", "gate"]]));
    assert_eq!(whys(&e), []);
    let (_dir, e) = joined("door", "door", serde_json::json!([["door", "nowhere"]]));
    let found = e.checking().not_ready().unwrap();
    let joins: Vec<_> = found.iter().filter(|f| f.kind == "join").collect();
    let says: Vec<&str> = joins.iter().map(|f| f.say.as_str()).collect();
    assert_eq!(
        says,
        [
            "door is already joined, by its name",
            "no portal end or Linkstone is named nowhere"
        ]
    );
    assert_eq!(joins[0].name, "the join of door and nowhere");
}

/// The test World with an end on its Land named `name`, beside a castle package whose keep has an
/// open gate, opened on its Land among both.
fn beside_castle(name: &str) -> (tempfile::TempDir, Editing) {
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let mut castle = wanderdelve_source::Package::new(wanderdelve_source::Manifest::new("castle", "Castle"));
    let mut keep = wanderdelve_source::Land::new("keep").unwrap();
    keep.settings.insert("name".into(), json!("The Keep"));
    let instanced = json!({"levels": [1, 2], "players": 1});
    keep.settings.insert("instanced".into(), instanced);
    let gate = json!({"id": "g", "name": "gate", "at": [0, 0, 0], "open": true});
    keep.records
        .insert("portals", "g", gate.as_object().unwrap().clone())
        .unwrap();
    castle.lands.insert("keep".into(), keep);
    castle.write(&dir.path().join("castle")).unwrap();

    let mut package = testing::dungeon_world();
    package
        .manifest
        .dependencies
        .push(wanderdelve_source::Dependency {
            slug: "castle".into(),
            version: Some("0.1".parse().unwrap()),
            hash: None,
        });
    let end = json!({"id": "c", "name": name, "at": [20, 0, 20]});
    let land = package.lands.get_mut("main").unwrap();
    land.records
        .insert("portals", "c", end.as_object().unwrap().clone())
        .unwrap();
    let path = dir.path().join(&package.manifest.slug);
    package.write(&path).unwrap();
    let mut e = Editing::open(&path, Some("main")).unwrap();
    e.read_biomes(&[testing::folder(), testing::stock_folder(), dir.path().into()])
        .unwrap();
    (dir, e)
}

#[test]
fn an_end_named_for_another_packages_open_end_is_joined_to_it() {
    let portals = |e: &Editing| {
        let found = e.checking().not_ready().unwrap();
        let ends = found.into_iter().filter(|f| f.kind == "portal");
        ends.map(|f| (f.id, f.why)).collect::<Vec<_>>()
    };
    let (_dir, e) = beside_castle("castle:gate");
    assert_eq!(portals(&e), []);
    let (_dir, e) = beside_castle("castle:nowhere");
    assert_eq!(portals(&e), [("c".to_string(), "unjoined".to_string())]);
}

#[test]
fn a_mob_on_a_ledge_is_reached_by_a_ladder_up_to_it() {
    // A 10 ft cube at (300, 300) with a goblin on top, and a ladder to its top 7 ft south of it.
    let ledge = |ladder: bool| {
        cellar(|package| {
            let rung = serde_json::json!({"type": "box", "size": [3, 0.4, 0.4], "at": [0, 1, 0], "turn": [0, 0, 0],
                "repeat": "each"});
            testing::own_kind(
                package,
                "ladder",
                serde_json::json!({"footprint": {"radius": 1.5}, "height": 2, "step": [0, 2, 0],
                    "solid": {"pieces": [rung]}, "ladder": {"foot": [0, 0, 2.5], "top": [0, 0, -2]}}),
            );
            let block =
                serde_json::json!({"type": "box", "size": [10, 10, 10], "at": [0, 5, 0], "turn": [0, 0, 0]});
            testing::own_kind(
                package,
                "block",
                serde_json::json!({"footprint": {"outlines": [[[-5, -5], [5, -5], [5, 5], [-5, 5]]]}, "height": 10,
                    "solid": {"pieces": [block]}}),
            );
            let cellar = package.lands.get_mut(DUNGEON).unwrap();
            let mut cube = wanderdelve_source::Placement::new("block", 300.0, 300.0);
            cube.by_hand = true;
            cellar.placements.add(cube).unwrap();
            if ladder {
                let mut p = wanderdelve_source::Placement::new("ladder", 300.0, 307.0);
                (p.segments, p.tilt, p.by_hand) = (5, -5.7, true);
                cellar.placements.add(p).unwrap();
            }
            let spawn = serde_json::json!({"id": "goblin3", "creature": "stock-gameplay:goblin", "at": [300, 20, 300],
                "levels": 2, "pack": "b"});
            cellar
                .records
                .insert("spawns", "goblin3", spawn.as_object().unwrap().clone())
                .unwrap();
        })
    };
    let (_dir, e) = ledge(false);
    assert_eq!(whys(&e), is(&[("unit", "goblin3", "unreached")]));
    let (_dir, e) = ledge(true);
    assert_eq!(whys(&e), []);
}

/// A long way through a dungeon is found a room at a time: each place got to is a place to go on
/// from, though no one search reaches from the way in to the far end.
#[test]
fn a_long_way_in_is_walked_a_room_at_a_time() {
    let hop = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[2] - b[2]) <= 100.0;
    let way_in = [[0.0, 0.0, 0.0]];
    // Given far end first, so it's got to only once the rooms before it are.
    let rooms = [
        [400.0, 0.0, 0.0],
        [300.0, 0.0, 0.0],
        [200.0, 0.0, 0.0],
        [100.0, 0.0, 0.0],
    ];
    let cut_off = [5000.0, 0.0, 0.0];
    let mut targets = rooms.to_vec();
    targets.push(cut_off);
    assert_eq!(
        crate::dungeon_ways::reached(&way_in, &targets, hop),
        [true, true, true, true, false]
    );
}

#[test]
fn a_path_goes_in_at_the_door_and_through_to_the_goblins_but_not_through_a_wall() {
    let outside = [116.0, 10.0, 140.0];
    let goblin = [144.0, 10.0, 108.0];
    let (_dir, e) = cellar(|_| {});
    let probe = e.path_between(outside, goblin).unwrap();
    assert_eq!((probe.from, probe.to), (outside, goblin));
    let way = probe.way.expect("a way through the doorways");
    assert_eq!(way.last(), Some(&goblin));
    assert!(probe.length.unwrap() > crate::dungeon_ways_tests::straight(outside, goblin));
    let (_dir, e) = cellar(|package| {
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        plan["floors"][0]["walls"][4]["openings"] = serde_json::json!([]);
        package.records.insert("structures", "cellar", plan).unwrap();
    });
    let probe = e.path_between(outside, goblin).unwrap();
    assert_eq!((probe.way, probe.length), (None, None));
}

#[test]
fn a_path_stands_each_end_on_the_floor_within_a_step_of_it() {
    let (_dir, e) = cellar(|_| {});
    let probe = e.path_between([116.0, 12.0, 140.0], [144.0, 8.5, 108.0]).unwrap();
    assert_eq!((probe.from[1], probe.to[1]), (10.0, 10.0));
    let far = e
        .path_between([9000.0, 10.0, 9000.0], [144.0, 10.0, 108.0])
        .unwrap();
    assert_eq!(far.way, None, "no way from off the Land");
}

fn straight(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
