use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};

use crate::Editing;
use crate::catalog::Catalog;
use crate::cave_ops_tests::{dig, entrance, hill};
use crate::ops::Op;
use crate::ready::Found;
use crate::roads::RoadRoute;
use crate::testing::{fields, hills, opened};
use crate::units::Who;

/// A World with one Land, flat at 40 ft, and a creature of the water.
fn open() -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let shark = json!({"name": "Shark", "water": "aquatic"});
    let records = &mut package.records;
    records.insert("creatures", "shark", fields(shark)).unwrap();
    records
        .insert("world", "settings", fields(json!({"name": "Hills"})))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(160));
    opened(package, land)
}

fn whys(found: &[Found]) -> Vec<(&str, &str)> {
    found.iter().map(|f| (f.kind, f.why.as_str())).collect()
}

#[test]
fn a_land_thats_ready_lists_nothing() {
    let (_dir, mut e) = open();
    assert_eq!(e.not_ready().unwrap(), []);
}

#[test]
fn a_road_in_trouble_is_listed_once_with_each_stretch() {
    let (_dir, mut e) = open();
    let pins = vec![[600.0, 600.0], [1400.0, 600.0]];
    let way = RoadRoute {
        pins,
        ..RoadRoute::default()
    };
    let (road, _) = e.route_road(&way).unwrap();
    assert_eq!(e.not_ready().unwrap(), []);
    let hill = Op::Raise {
        at: [1000.0, 600.0],
        radius: 60.0,
        height: 40.0,
    };
    e.apply(&hill).unwrap();
    let found = e.not_ready().unwrap();
    // Either side of the hill is a fall longer than a trail bridges, and its top is too steep.
    assert_eq!(whys(&found), [("road", "wide")]);
    let f = &found[0];
    assert_eq!((f.id.as_str(), f.name.as_str()), (road.id.as_str(), "a trail"));
    assert!(
        f.lines.len() >= 2 && f.lines.iter().all(|l| l.len() >= 2),
        "{f:?}"
    );
    for at in f.lines.iter().flatten() {
        assert!((850.0..1150.0).contains(&at[0]), "by a hill: {at:?}");
    }
}

#[test]
fn a_units_troubles_are_one_line_and_its_zones_levels_arent_among_them() {
    let (_dir, mut e) = open();
    let shark = Who::Creature("shark".into());
    let unit = e.place_unit(&shark, &[100.0, 100.0], 0.0).unwrap();
    let patrol = json!({"levels": [30, 30], "patrol": {"points": [[200, 100], [200, -50]]}});
    e.change_units(std::slice::from_ref(&unit.id), &fields(patrol))
        .unwrap();
    e.add_zone("Vale", &[[0.0, 0.0], [900.0, 0.0], [900.0, 900.0], [0.0, 900.0]])
        .map(|_| ())
        .unwrap();
    let found = e.not_ready().unwrap();
    assert_eq!(whys(&found), [("unit", "landed"), ("zone", "nolocations")]);
    assert_eq!(found[0].name, "Shark");
    assert!(
        found[0].say.contains("; its patrol can't walk"),
        "{}",
        found[0].say
    );
    let zone = &found[1];
    assert_eq!((zone.name.as_str(), zone.at), ("Vale", Some([450.0, 450.0])));
    assert_eq!(zone.lines[0].first(), zone.lines[0].last(), "a closed line");
    let spot = [[400.0, 400.0], [500.0, 400.0], [500.0, 500.0], [400.0, 500.0]];
    e.add_location("Mill", &spot).unwrap();
    assert_eq!(whys(&e.not_ready().unwrap()), [("unit", "landed")]);
}

#[test]
fn a_cave_with_a_part_cut_off_is_listed_and_units_on_its_floor_are_fine() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.0));
    dig(
        &mut e,
        json!({"op": "cavePassage", "from": "e1", "to": [920, 8, 800], "id": "p1"}),
    );
    let ways = e.cave_ways("den").unwrap();
    assert!(ways.spots > 20, "{}", ways.spots);
    assert_eq!((ways.stuck.len(), ways.unreached.len()), (0, 0));
    assert!(e.cave_ways("nowhere").is_none());
    assert!(!e.not_ready().unwrap().iter().any(|f| f.kind == "cave"));

    // A hollow off by itself in the same network.
    let hollow = json!({"op": "caveBrush", "net": "den", "work": "carve", "shape": "box",
        "at": [1000, 16, 900], "size": [24, 16, 24]});
    dig(&mut e, hollow);
    let found = e.not_ready().unwrap();
    let apart = found
        .iter()
        .find(|f| f.why == "unreached")
        .expect("a part cut off");
    assert_eq!((apart.kind, apart.id.as_str()), ("cave", "den"));
    assert!(apart.spots.iter().all(|s| s[0] > 980.0), "{:?}", apart.spots);

    let [x, y, z] = apart.spots[0];
    let buried = |e: &mut Editing, y: f64| {
        let unit = json!({"id": "shark1", "creature": "shark", "at": [x, y, z]});
        let problems = e.unit_problems(&serde_json::from_value(unit).unwrap());
        problems.iter().any(|p| p.code == "buried")
    };
    assert!(!buried(&mut e, y), "on its floor");
    assert!(buried(&mut e, y + 8.0), "off its floor");
    assert!(!e.on_cave_floor([0.0, y, 0.0]), "outside the cave's box");
}

#[test]
fn a_cave_with_no_mouth_is_reached_by_a_portal_end_on_its_floor() {
    let (_dir, mut e) = hill();
    let caverns = json!([{"id": "a", "shape": "dome", "at": [900, 8, 800], "size": [40, 20, 40]},
        {"id": "b", "shape": "dome", "at": [1000, 8, 900], "size": [40, 20, 40]}]);
    dig(
        &mut e,
        json!({"op": "caveRoughOut", "net": "deep", "caverns": caverns, "connections": []}),
    );
    let floor = e.cave_ways("deep").unwrap().unreached;
    assert!(!floor.is_empty(), "one hollow is cut off from the other");

    let on_floor = crate::portals::PortalChange {
        y: Some(8.0),
        open: Some(true),
        ..Default::default()
    };
    e.add_portal("way-in", [1000.0, 900.0], &on_floor).unwrap();
    let unreached = e.cave_ways("deep").unwrap().unreached;
    assert!(
        !unreached.is_empty() && unreached.iter().all(|s| s[0] < 920.0),
        "{unreached:?}"
    );
    let found = e.caves_not_ready();
    assert!(
        found.iter().all(|f| f.spots.iter().all(|s| s[0] < 920.0)),
        "{found:?}"
    );

    for (at, size) in [([950, 14, 800], [116, 12, 16]), ([1000, 14, 850], [16, 12, 116])] {
        let way = json!({"op": "caveBrush", "net": "deep", "work": "carve", "shape": "box",
            "at": at, "size": size});
        dig(&mut e, way);
    }
    assert_eq!(e.cave_ways("deep").unwrap().unreached, Vec::<[f64; 3]>::new());
}

#[test]
fn lore_that_isnt_there_or_has_changed_is_listed_and_a_world_needs_origins() {
    let (dir, mut e) = open();
    let mut c = Catalog::open(dir.path()).unwrap();
    let sea = fields(json!({"name": "Sea", "text": "[[salt]] and [[lost]]"}));
    c.put_lore("sea", &sea, true).unwrap();
    c.put_lore("salt", &fields(json!({"name": "Salt", "text": "[[salt]]"})), true)
        .unwrap();
    let old = json!({"name": "Old", "status": "dropped", "text": "[[gone]]"});
    c.put_lore("old", &fields(old), true).unwrap();
    // Not saved, in the open Land's records.
    let note = fields(json!({"people": "tall-folk", "text": ["See [[sea]] and [[drowned]]"]}));
    e.change_note("zones/vale", Some(&note)).unwrap();
    let shown = json!({"name": "Old tide", "level": 1, "objectives": [],
        "lore": [{"entry": "sea", "checked": "00000000"}, {"entry": "never", "checked": "00000000"}]});
    e.edit_quest("tide", Some(fields(shown))).unwrap();
    let found = e.package_not_ready(&mut c).unwrap();
    let mut lore: Vec<_> = found
        .iter()
        .filter(|f| f.kind == "lore")
        .map(|f| (f.why.as_str(), f.id.as_str(), f.name.as_str()))
        .collect();
    lore.sort_unstable();
    assert_eq!(
        lore,
        [
            ("missing", "drowned", "zones/vale"),
            ("missing", "lost", "Sea"),
            ("missing", "never", "Old tide"),
            ("missing", "tall-folk", "zones/vale"),
            ("recheck", "sea", "Old tide"),
        ]
    );
    let origins = |found: &[Found]| -> Vec<(String, String)> {
        let of = found.iter().filter(|f| f.kind == "origin");
        of.map(|f| (f.name.clone(), f.why.clone())).collect()
    };
    assert_eq!(origins(&found), [("the World".into(), "none".into())]);
    let id = c.add_origin("Hillfolk").unwrap();
    let mut world = c.get("world", "settings").unwrap().clone();
    world.insert(
        "origins".into(),
        json!([{"origin": id, "arrivals": []}, {"origin": "lost", "arrivals": ["gone"]}]),
    );
    c.set_record("world", "settings", Some(world)).unwrap();
    let found = c.not_ready().unwrap();
    assert_eq!(
        origins(&found),
        [
            ("Hillfolk".into(), "offer".into()),
            ("lost".into(), "offer".into())
        ]
    );
    assert!(found.last().unwrap().say.contains("; "), "every problem");
}

#[test]
fn an_instanced_land_with_an_unusually_big_boundary_is_noted() {
    let noted = |instanced: serde_json::Value| {
        let mut land = crate::testing::flat(1);
        land.settings = fields(json!({"name": "Fen", "instanced": instanced}));
        let (_dir, mut e) = opened(hills(), land);
        e.noted()
    };
    let small = json!([[0, 0], [4000, 0], [4000, 4000], [0, 4000]]);
    assert_eq!(
        noted(json!({"levels": [1, 2], "sizes": [1], "boundary": small})),
        []
    );
    let big = json!([[0, 0], [5000, 0], [5000, 300]]);
    let big = noted(json!({"levels": [1, 2], "sizes": [1], "boundary": big}));
    assert_eq!(whys(&big), [("boundary", "big")]);
    assert_eq!(big[0].say, "it's 5000 by 300 ft, bigger than most dungeons need");
    assert_eq!(big[0].lines[0].len(), 4, "its outline, closed");
    let (_dir, mut e) = open();
    assert_eq!(e.noted(), [], "a Land that isn't instanced");
}

#[test]
fn an_instanced_land_whose_mobs_are_mostly_not_elite_is_noted() {
    let mut package = hills();
    for c in [
        json!({"id": "lizard", "name": "Lizard"}),
        json!({"id": "brute", "name": "Brute", "classification": "elite"}),
        json!({"id": "king", "name": "King", "classification": "boss"}),
        json!({"id": "frog", "name": "Frog", "reaction": "neutral"}),
    ] {
        let id = c["id"].as_str().unwrap().to_string();
        package.records.insert("creatures", &id, fields(c)).unwrap();
    }
    let mut land = crate::testing::flat(1);
    let square = json!([[0, 0], [4000, 0], [4000, 4000], [0, 4000]]);
    land.settings =
        fields(json!({"name": "Fen", "instanced": {"levels": [1, 2], "sizes": [1], "boundary": square}}));
    let (_dir, mut e) = opened(package, land);
    let mut put = |kind: &str, x: f64| {
        e.place_unit(&Who::Creature(kind.into()), &[x, 100.0], 0.0)
            .unwrap()
    };
    let lizards: Vec<_> = (0..3).map(|k| put("lizard", 100.0 + 50.0 * k as f64)).collect();
    put("brute", 400.0);
    put("king", 500.0);
    put("frog", 600.0);
    let noted = e.noted();
    assert_eq!(whys(&noted), [("dungeon", "few-elites")]);
    assert_eq!(
        noted[0].say,
        "only 1 of its 4 mobs that come for players are elite: a dungeon's pulls are elite, and the mobs \
         that aren't only dress it"
    );
    assert_eq!(noted[0].spots.len(), 3, "the lizards ringed");
    let ids: Vec<String> = lizards[..2].iter().map(|u| u.id.clone()).collect();
    e.change_units(&ids, &fields(json!({"classification": "elite"})))
        .unwrap();
    assert_eq!(e.noted(), [], "3 of 4 elite");
}

#[test]
fn an_elite_off_a_dungeon_is_noted_till_its_a_solo_pull_and_a_boss_cant_be_one() {
    let mut package = hills();
    for c in [
        json!({"id": "ogre", "name": "Ogre", "classification": "elite"}),
        json!({"id": "king", "name": "King", "classification": "boss"}),
    ] {
        let id = c["id"].as_str().unwrap().to_string();
        package.records.insert("creatures", &id, fields(c)).unwrap();
    }
    let (_dir, mut e) = opened(package, crate::testing::flat(1));
    let ogre = e
        .place_unit(&Who::Creature("ogre".into()), &[100.0, 100.0], 0.0)
        .unwrap();
    let king = e
        .place_unit(&Who::Creature("king".into()), &[300.0, 100.0], 0.0)
        .unwrap();
    let noted = e.noted();
    assert_eq!(whys(&noted), [("unit", "not-solo-pull")]);
    assert_eq!(noted[0].id, ogre.id);
    e.change_units(std::slice::from_ref(&ogre.id), &fields(json!({"soloPull": true})))
        .unwrap();
    assert_eq!(e.noted(), []);
    let refused = e.change_units(std::slice::from_ref(&king.id), &fields(json!({"soloPull": true})));
    assert!(
        refused
            .unwrap_err()
            .contains("is a boss, which can't be a solo pull")
    );
}

#[test]
fn a_cave_is_judged_stuck_on_the_floors_the_game_bakes() {
    let (_dir, mut e) = hill();
    // A hill 150 ft high, for the cave to run well under, saved as the game walks only that.
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 600);
        }
    }
    e.save().unwrap();
    e.read_biomes(&[
        wanderdelve_source::testing::folder(),
        wanderdelve_source::testing::stock_folder(),
    ])
    .unwrap();
    dig(&mut e, entrance("den", "e1", 800.0));
    dig(
        &mut e,
        json!({"op": "cavePassage", "from": "e1", "to": [920, 8, 800], "id": "p1"}),
    );
    assert_eq!(e.cave_stuck_on_floors().unwrap().get("den"), Some(&vec![]));
    // A room off its end with its floor 16 ft down, sheer.
    let pit = json!({"op": "caveBrush", "net": "den", "work": "carve", "shape": "box",
        "at": [936, 5, 800], "size": [16, 26, 16]});
    dig(&mut e, pit);
    let floors = e.cave_stuck_on_floors().unwrap();
    assert_eq!(floors["den"].len(), 1, "one place you drop in: {floors:?}");
    let found = e.caves_not_ready();
    let stuck = found.iter().find(|f| f.why == "stuck").expect("the pit's found");
    let place = &floors["den"][0];
    assert_eq!(stuck.spots, vec![place.at]);
    assert_eq!(
        stuck.lines,
        vec![vec![[place.from[0], place.from[2]], [place.at[0], place.at[2]]]]
    );
    assert!(place.from[1] > place.at[1], "got into going down: {place:?}");
    assert!(
        stuck
            .say
            .starts_with(&format!("a place of {} sq ft you get into from ", place.area)),
        "{}",
        stuck.say
    );

    // With the ground changed and not saved, the floors aren't judged.
    e.set_height((101, 90), 610);
    assert_eq!(e.cave_stuck_on_floors(), None);
}
