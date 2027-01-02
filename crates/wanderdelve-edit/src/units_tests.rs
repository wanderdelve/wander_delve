use serde_json::{Value, json};
use wanderdelve_source::Package;

use crate::Editing;
use crate::testing::{fields, flat, hills, opened};
use crate::units::{KIND, UnitFilter, Who};

/// A Land of two flat chunks at 10 ft, a zone of levels 1-3 over its west half, a quest given by
/// unit "keeper01", and creatures wolf (levels 2-6), hydra (a boss of phases) and shark (aquatic),
/// and NPC kind townsman.
fn open() -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let r = &mut package.records;
    r.insert(
        "creatures",
        "wolf",
        fields(
            json!({"id": "wolf", "name": "Wolf", "levels": [2, 4], "look": {"body": "wolf"}, "variants": 3}),
        ),
    )
    .unwrap();
    r.insert(
        "creatures",
        "hydra",
        fields(json!({"id": "hydra", "name": "Hydra", "levels": [2, 4],
            "phases": [{"starts": {"healthBelow": 50}, "spot": "pool", "away": true},
                {"starts": {"healthBelow": 25}}],
            "intermissions": [{"starts": {"fightSeconds": 30}, "ends": {"addsDead": true},
                "spot": "nest", "away": true}]})),
    )
    .unwrap();
    r.insert(
        "creatures",
        "shark",
        fields(json!({"id": "shark", "name": "Shark", "water": "aquatic"})),
    )
    .unwrap();
    r.insert(
        "npcs",
        "townsman",
        fields(json!({"id": "townsman", "name": "Townsman"})),
    )
    .unwrap();
    let mut land = flat(2);
    let zone = json!({"id": "zone0001", "name": "West", "points": [[0, 0], [1000, 0], [1000, 4000], [0, 4000]], "levels": [1, 3]});
    land.records.insert("zones", "zone0001", fields(zone)).unwrap();
    opened(package, land)
}

fn wolf() -> Who {
    Who::Creature("wolf".into())
}

#[test]
fn a_mob_stands_on_the_ground_at_its_creatures_suggested_levels_and_undoes() {
    let (dir, mut editing) = open();
    let placed = editing.place_unit(&wolf(), &[100.0, 200.0], 90.0).unwrap();
    assert_eq!(placed.at, (100.0, None, 200.0));
    assert_eq!(placed.own_levels(), None);
    assert_eq!(editing.unit_levels(&placed), [2, 4]);
    assert_eq!(placed.settings["respawn"], 300.0);
    assert_eq!(placed.yaw, 90.0);
    let npc = editing
        .place_unit(&Who::Npc("townsman".into()), &[120.0, 30.0, 200.0], 0.0)
        .unwrap();
    assert_eq!(npc.at.1, Some(30.0));
    assert!(
        editing
            .place_unit(&Who::Creature("dragon".into()), &[100.0, 100.0], 0.0)
            .is_err()
    );
    assert!(
        editing.place_unit(&wolf(), &[9000.0, 100.0], 0.0).is_err(),
        "off the ground"
    );
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    let saved = read.lands["main"].records.get(KIND, &placed.id).unwrap();
    assert_eq!(saved["at"], json!([100.0, null, 200.0]));
    assert_eq!(saved["creature"], "wolf");
    editing.undo();
    assert!(editing.units().is_empty());
    editing.redo();
    assert_eq!(editing.units().len(), 2);
}

#[test]
fn changes_that_cant_be_are_refused_saying_why() {
    let (_dir, mut editing) = open();
    let u = editing.place_unit(&wolf(), &[100.0, 200.0], 0.0).unwrap();
    let ids = vec![u.id.clone()];
    let set = fields;
    let why = editing
        .change_units(&ids, &set(json!({"levels": [0, 3]})))
        .unwrap_err();
    assert!(why.contains("needs levels from 1 up"), "{why}");
    // Levels outside those its creature suggests are its own to set.
    let [own] = editing
        .change_units(&ids, &set(json!({"levels": [1, 9]})))
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(editing.unit_levels(&own), [1, 9]);
    let [back] = editing
        .change_units(&ids, &set(json!({"levels": null})))
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!((back.own_levels(), editing.unit_levels(&back)), (None, [2, 4]));
    let why = editing
        .change_units(&ids, &set(json!({"title": "the Hungry"})))
        .unwrap_err();
    assert!(why.contains("is a creature, so has no title"), "{why}");
    let [named] = editing
        .change_units(&ids, &set(json!({"name": "Fang"})))
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(
        named.settings["name"], "Fang",
        "a placed creature takes a name of its own"
    );
    editing.change_units(&ids, &set(json!({"name": null}))).unwrap();
    let why = editing
        .change_units(&ids, &set(json!({"respawn": -5})))
        .unwrap_err();
    assert!(why.contains("respawn of more than 0"), "{why}");
    assert!(editing.change_units(&ids, &set(json!({"id": "other"}))).is_err());
    let [changed] = editing
        .change_units(&ids, &set(json!({"levels": [3, 5], "wander": 40, "pack": "den"})))
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(changed.own_levels(), Some([3, 5]));
    let [cleared] = editing
        .change_units(&ids, &set(json!({"wander": null})))
        .unwrap()
        .try_into()
        .unwrap();
    assert!(!cleared.settings.contains_key("wander"));
    let [swapped] = editing
        .change_units(
            &ids,
            &set(json!({"npc": "townsman", "name": "Old Tom", "levels": 1})),
        )
        .unwrap()
        .try_into()
        .unwrap();
    assert!(swapped.is_npc() && swapped.creature.is_empty());
}

#[test]
fn an_npc_sells_trains_and_keeps_an_inn_with_a_rest_area() {
    let (_dir, mut editing) = open();
    let u = editing
        .place_unit(&Who::Npc("townsman".into()), &[100.0, 200.0], 0.0)
        .unwrap();
    let ids = vec![u.id.clone()];
    let settings = fields(json!({
        "name": "Mara", "title": "Innkeeper", "innkeeper": true, "mail": true,
        "vendor": {"sells": ["bread"]}, "trains": {"profession": "cooking", "upTo": "Journeyman"},
        "rest": [[90, 190], [110, 190], [110, 210], [90, 210]]
    }));
    let [mara] = editing.change_units(&ids, &settings).unwrap().try_into().unwrap();
    assert_eq!(mara.rest().len(), 4);
    assert!(
        editing.unit_problems(&mara).is_empty(),
        "{:?}",
        editing.unit_problems(&mara)
    );
    let bad = fields(json!({"rest": [[0, 0], [10, 10]]}));
    assert!(
        editing
            .change_units(&ids, &bad)
            .unwrap_err()
            .contains("rest area")
    );
    let [moved] = editing
        .move_units(&ids, [50.0, 0.0, 0.0], 0.0)
        .unwrap()
        .try_into()
        .unwrap();
    let codes: Vec<&str> = editing.unit_problems(&moved).iter().map(|p| p.code).collect();
    assert_eq!(codes, ["outside"], "the rest area stays where the inn is");
}

#[test]
fn a_mobs_leash_is_a_shape_with_heights_the_right_way_up_and_stays_put_when_it_moves() {
    let (_dir, mut editing) = open();
    let u = editing.place_unit(&wolf(), &[100.0, 200.0], 0.0).unwrap();
    let ids = vec![u.id.clone()];
    let leash = fields(
        json!({"leash": {"corners": [[80, 180], [120, 180], [120, 220], [80, 220]], "heights": [0, 30]}}),
    );
    let [held] = editing.change_units(&ids, &leash).unwrap().try_into().unwrap();
    assert_eq!(held.leash().unwrap().corners.len(), 4);
    assert!(
        editing.unit_problems(&held).is_empty(),
        "{:?}",
        editing.unit_problems(&held)
    );
    for (bad, says) in [
        (json!({"leash": {"corners": [[0, 0], [10, 10]]}}), "isn't a shape"),
        (
            json!({"leash": {"corners": [[80, 180], [120, 180], [100, 220]], "heights": [30, 0]}}),
            "lowest height",
        ),
    ] {
        let err = editing.change_units(&ids, &fields(bad)).unwrap_err();
        assert!(err.contains(says), "{err}");
    }
    let [moved] = editing
        .move_units(&ids, [50.0, 0.0, 0.0], 0.0)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(moved.leash(), held.leash(), "the leash stays where the room is");
    let codes: Vec<&str> = editing.unit_problems(&moved).iter().map(|p| p.code).collect();
    assert_eq!(codes, ["leash"]);
    let low = fields(
        json!({"leash": {"corners": [[130, 180], [170, 180], [170, 220], [130, 220]], "heights": [-20, 0]}}),
    );
    let [low] = editing.change_units(&ids, &low).unwrap().try_into().unwrap();
    let codes: Vec<&str> = editing.unit_problems(&low).iter().map(|p| p.code).collect();
    assert_eq!(codes, ["leash"], "standing on ground over its heights");
}

/// A boss on a cave's floor 40 ft under the ground is held by heights round that floor, and not by
/// heights round the ground over it.
#[test]
fn a_leash_holds_a_boss_on_a_caves_floor_by_its_heights() {
    let (_dir, mut editing) = open();
    crate::cave_ops_tests::dig(
        &mut editing,
        json!({"op": "caveRoughOut", "net": "den", "connections": [], "caverns": [
            {"id": "hall", "shape": "dome", "at": [200, -30, 200], "size": [64, 24, 64]}]}),
    );
    let floor = -30.0;
    assert!(editing.on_cave_floor([200.0, floor, 200.0]));
    let u = editing.place_unit(&wolf(), &[200.0, floor, 200.0], 0.0).unwrap();
    let ids = vec![u.id.clone()];
    let codes = |e: &mut Editing, heights: [f64; 2]| -> Vec<&'static str> {
        let leash = fields(
            json!({"leash": {"corners": [[170, 170], [230, 170], [230, 230], [170, 230]],
            "heights": heights}}),
        );
        let [held] = e.change_units(&ids, &leash).unwrap().try_into().unwrap();
        e.unit_problems(&held).iter().map(|p| p.code).collect()
    };
    assert!(codes(&mut editing, [floor - 4.0, floor + 12.0]).is_empty());
    assert_eq!(
        codes(&mut editing, [0.0, 30.0]),
        ["leash"],
        "held to the ground over it"
    );
}

#[test]
fn a_bosss_phases_need_their_spots_inside_its_leash_and_a_way_back_into_reach() {
    let (_dir, mut editing) = open();
    let u = editing
        .place_unit(&Who::Creature("hydra".into()), &[200.0, 200.0], 0.0)
        .unwrap();
    let ids = vec![u.id.clone()];
    let says = |e: &mut Editing, change: Value| -> Vec<String> {
        let [held] = e.change_units(&ids, &fields(change)).unwrap().try_into().unwrap();
        e.unit_problems(&held)
            .iter()
            .filter(|p| p.code == "spot" || p.code == "away")
            .map(|p| format!("{}: {}", p.code, p.say))
            .collect()
    };
    let got = says(&mut editing, json!({}));
    assert!(
        got.iter().any(|s| s.contains("spot pool, which it hasn't")),
        "{got:?}"
    );
    assert!(
        got.iter().any(|s| s.contains("spot nest, which it hasn't")),
        "{got:?}"
    );
    assert!(
        got.iter().any(|s| s.starts_with("away: its phase 1")),
        "only health starts the phase after the away one: {got:?}"
    );
    assert!(
        !got.iter().any(|s| s.contains("intermission 1 has")),
        "its adds dying end it"
    );
    assert_eq!(
        editing.unit_spots(&u),
        [("nest".to_string(), None), ("pool".to_string(), None)],
        "the spots its phases name, none placed"
    );
    let got = says(
        &mut editing,
        json!({"spots": {"pool": [210, 0, 210], "nest": [400, 0, 400]},
            "leash": {"corners": [[150, 150], [250, 150], [250, 250], [150, 250]]}}),
    );
    assert_eq!(
        got,
        [
            "away: its phase 1 has it out of reach, with nothing but its health to end it",
            "spot: its spot nest is outside its leash"
        ]
    );
}

#[test]
fn units_move_and_turn_together_with_their_patrols() {
    let (_dir, mut editing) = open();
    let a = editing.place_unit(&wolf(), &[100.0, 100.0], 0.0).unwrap();
    let b = editing.place_unit(&wolf(), &[120.0, 30.0, 100.0], 0.0).unwrap();
    let patrol =
        fields(json!({"patrol": {"points": [[100, 100], [100, 140]], "loop": false, "pause": [3, 8]}}));
    editing
        .change_units(std::slice::from_ref(&a.id), &patrol)
        .unwrap();
    let ids = vec![a.id.clone(), b.id.clone()];
    let moved = editing.move_units(&ids, [0.0, 2.0, 10.0], 90.0).unwrap();
    // Turned a quarter about (110, 100), then 10 ft south: a goes from 10 ft west of it to 10 ft
    // south, and b from 10 ft east to where it was.
    assert_eq!(moved[0].at, (110.0, None, 120.0), "on the ground it stays on it");
    assert_eq!(moved[1].at, (110.0, Some(32.0), 100.0));
    assert_eq!(moved[0].yaw, 90.0);
    assert_eq!(moved[0].patrol_points(), [[110.0, 120.0], [150.0, 120.0]]);
    assert!(editing.move_units(&ids, [9000.0, 0.0, 0.0], 0.0).is_err());
    editing.remove_units(&ids).unwrap();
    assert!(editing.units().is_empty());
}

#[test]
fn the_old_checks_point_out_units_in_the_wrong_place() {
    let (_dir, mut editing) = open();
    let shark = editing
        .place_unit(&Who::Creature("shark".into()), &[100.0, 100.0], 0.0)
        .unwrap();
    let codes = |e: &mut Editing, u| e.unit_problems(u).iter().map(|p| p.code).collect::<Vec<_>>();
    assert_eq!(codes(&mut editing, &shark), ["landed"]);
    let buried = editing.place_unit(&wolf(), &[100.0, 2.0, 100.0], 0.0).unwrap();
    assert_eq!(codes(&mut editing, &buried), ["buried"]);
    let high = editing
        .place_unit(&Who::Npc("townsman".into()), &[200.0, 100.0], 0.0)
        .unwrap();
    let high = &editing
        .change_units(
            std::slice::from_ref(&high.id),
            &fields(json!({"levels": [12, 12]})),
        )
        .unwrap()[0];
    assert_eq!(codes(&mut editing, high), ["zone-high"]);
    assert_eq!(editing.zone_levels_at(200.0, 100.0), Some([1, 3]));
    assert_eq!(editing.zone_levels_at(2000.0, 100.0), None);
    let off = fields(json!({"patrol": {"points": [[200, 100], [200, 160], [200, -50]]}}));
    let walker = &editing
        .change_units(std::slice::from_ref(&high.id), &off)
        .unwrap()[0];
    assert_eq!(editing.blocked_legs(walker), [1], "the leg off the ground");
}

#[test]
fn the_list_shows_what_each_unit_does_and_filters() {
    let (_dir, mut editing) = open();
    editing.place_unit(&wolf(), &[100.0, 100.0], 0.0).unwrap();
    let keeper = editing
        .place_unit(&Who::Npc("townsman".into()), &[200.0, 100.0], 0.0)
        .unwrap();
    let settings =
        fields(json!({"name": "Mara", "vendor": {"sells": []}, "innkeeper": true, "hirelings": true}));
    editing
        .change_units(std::slice::from_ref(&keeper.id), &settings)
        .unwrap();
    let land = editing.land.clone();
    let quest = fields(json!({"id": "q1", "giver": keeper.id}));
    editing
        .package
        .lands
        .get_mut(&land)
        .unwrap()
        .records
        .insert("quests", "q1", quest)
        .unwrap();
    let all = editing.unit_list(&UnitFilter::default());
    assert_eq!(
        all.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(),
        ["Mara", "Wolf"]
    );
    assert_eq!(all[0].roles, ["vendor", "innkeeper", "tavern", "gives quests"]);
    let npcs = editing.unit_list(&UnitFilter {
        npc: Some(true),
        ..UnitFilter::default()
    });
    assert_eq!(npcs.len(), 1);
    let found = editing.unit_list(&UnitFilter {
        text: Some("WOL".into()),
        ..UnitFilter::default()
    });
    assert_eq!(found[0].label, "Wolf");
    let vendors = editing.unit_list(&UnitFilter {
        role: Some("vendor".into()),
        ..UnitFilter::default()
    });
    assert_eq!(vendors[0].id, keeper.id);
    let kinds = editing.unit_kinds();
    assert_eq!(
        kinds.iter().map(|k| k.id.as_str()).collect::<Vec<_>>(),
        ["hydra", "shark", "townsman", "wolf"]
    );
    assert!(kinds[2].npc);
    assert_eq!(editing.units_near([190.0, 100.0], 20.0)[0].id, keeper.id);
}

#[test]
fn an_npc_can_say_the_package_s_dialogues_each_shown_by_its_first_line() {
    let (dir, _) = open();
    let mut package = Package::read(dir.path()).unwrap();
    let d = json!({"id": "greet", "start": "hi", "lines": {"hi": {"text": "Well met, traveller.", "at": [0, 0]}}});
    package.records.insert("dialogues", "greet", fields(d)).unwrap();
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    assert_eq!(
        editing.dialogue_choices(),
        vec![("greet".to_string(), "Well met, traveller.".to_string())]
    );
}

#[test]
fn a_mob_in_an_instanced_land_takes_its_dungeons_respawn() {
    let (_dir, mut editing) = open();
    let boundary = json!([[0, 0], [2000, 0], [2000, 4000], [0, 4000]]);
    let instanced = json!({"levels": [1, 5], "sizes": [1], "boundary": boundary});
    editing
        .package
        .lands
        .get_mut(&editing.land)
        .unwrap()
        .settings
        .insert("instanced".into(), instanced);
    assert!(editing.in_copies());
    let placed = editing.place_unit(&wolf(), &[100.0, 200.0], 0.0).unwrap();
    assert_eq!(placed.settings.get("respawn"), None);
}

#[test]
fn a_summon_needs_the_spots_it_brings_adds_at_on_its_summoners_placement() {
    let (_dir, mut editing) = open();
    editing
        .package
        .records
        .insert(
            "abilities",
            "feed",
            fields(
                json!({"id": "feed", "name": "Feed", "target": "self", "effects": [
                {"type": "summon", "creature": "wolf", "at": ["east", "west"]}]}),
            ),
        )
        .unwrap();
    editing
        .package
        .records
        .insert(
            "creatures",
            "kindler",
            fields(json!({"id": "kindler", "name": "Kindler", "levels": [2, 4], "abilities": ["feed"]})),
        )
        .unwrap();
    let u = editing
        .place_unit(&Who::Creature("kindler".into()), &[200.0, 200.0], 0.0)
        .unwrap();
    let said: Vec<String> = editing
        .unit_problems(&u)
        .iter()
        .filter(|p| p.code == "spot")
        .map(|p| p.say.clone())
        .collect();
    assert_eq!(
        said,
        [
            "its summon brings adds at spot east, which it hasn't",
            "its summon brings adds at spot west, which it hasn't"
        ]
    );
    assert_eq!(
        editing.unit_spots(&u),
        [("east".to_string(), None), ("west".to_string(), None)]
    );
    let ids = vec![u.id.clone()];
    let spots = fields(json!({"spots": {"east": [220, 0, 200], "west": [180, 0, 200]}}));
    let [u] = editing.change_units(&ids, &spots).unwrap().try_into().unwrap();
    assert!(!editing.unit_problems(&u).iter().any(|p| p.code == "spot"));
}

#[test]
fn a_units_look_is_its_kinds_leaning_as_it_says() {
    let (_dir, mut editing) = open();
    let wolf = editing.place_unit(&wolf(), &[100.0, 200.0], 0.0).unwrap();
    assert_eq!(editing.unit_look(&wolf), Some((json!({"body": "wolf"}), 3)));
    let town = editing
        .place_unit(&Who::Npc("townsman".into()), &[120.0, 200.0], 0.0)
        .unwrap();
    assert_eq!(editing.unit_look(&town), Some((Value::Null, 0)));
    let ids = vec![town.id.clone()];
    let [mara] = editing
        .change_units(&ids, &fields(json!({"lean": "feminine"})))
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(editing.unit_look(&mara), Some((json!({"lean": "feminine"}), 0)));
    let mut gone = wolf.clone();
    gone.creature = "nothing".into();
    assert_eq!(editing.unit_look(&gone), None);
}

/// A boss using a family of spots its placement has none of gets a note, not a problem, and its
/// spots offer the family's first member; once it has one, the note goes.
#[test]
fn a_boss_using_a_spot_family_its_placement_lacks_is_noted() {
    let (_dir, mut editing) = open();
    let r = &mut editing.package.records;
    let call = json!({"id": "call", "name": "Call", "target": "self", "effects": [
        {"type": "summon", "creature": "wolf", "at": ["edge"]}]});
    r.insert("abilities", "call", fields(call)).unwrap();
    let boss = json!({"id": "warden", "name": "Warden", "levels": [2, 4], "abilities": ["call"],
        "phases": [{"starts": {"healthBelow": 50}, "spot": "far"}]});
    r.insert("creatures", "warden", fields(boss)).unwrap();
    let u = editing
        .place_unit(&Who::Creature("warden".into()), &[200.0, 200.0], 0.0)
        .unwrap();
    assert!(!editing.unit_problems(&u).iter().any(|p| p.code == "spot"));
    let said: Vec<String> = editing.unit_notes(&u).iter().map(|n| n.say.clone()).collect();
    assert_eq!(
        said,
        [
            "it uses edge spots, and its placement has no edge-1: its adds come spread round it",
            "it uses far spots, and its placement has no far-1: it stays where it is"
        ]
    );
    let offered: Vec<String> = editing.unit_spots(&u).into_iter().map(|(n, _)| n).collect();
    assert_eq!(offered, ["edge-1", "far-1"]);
    let ids = vec![u.id.clone()];
    let spots = fields(json!({"spots": {"edge-1": [240, 0, 200], "far-1": [160, 0, 200]}}));
    let [u] = editing.change_units(&ids, &spots).unwrap().try_into().unwrap();
    assert!(editing.unit_notes(&u).is_empty());
}

/// A layer's phase is checked at the levels it's on at, and says from which.
#[test]
fn a_layers_phase_is_checked_from_the_level_it_comes_on() {
    let (_dir, mut editing) = open();
    let boss = json!({"id": "warden", "name": "Warden", "levels": [2, 6],
        "layers": [{"name": "nest", "minLevel": 5,
            "phases": [{"starts": {"healthBelow": 50}, "spot": "nest"}]}]});
    editing
        .package
        .records
        .insert("creatures", "warden", fields(boss))
        .unwrap();
    let u = editing
        .place_unit(&Who::Creature("warden".into()), &[200.0, 200.0], 0.0)
        .unwrap();
    let said: Vec<String> = editing
        .unit_problems(&u)
        .iter()
        .filter(|p| p.code == "spot")
        .map(|p| p.say.clone())
        .collect();
    assert_eq!(
        said,
        ["its phase 1 goes to spot nest, which it hasn't from level 5"]
    );
}

/// A boss says what its room lacks of what it asks for: on open flat ground it has open sky, but
/// no cover and no platform, till its placement marks a spot named platform.
#[test]
fn a_boss_says_what_its_room_lacks_of_what_it_asks() {
    let (_dir, mut editing) = open();
    let boss = json!({"id": "warden", "name": "Warden", "levels": [2, 4],
        "room": ["cover", "platform", "openSky"]});
    editing
        .package
        .records
        .insert("creatures", "warden", fields(boss))
        .unwrap();
    let u = editing
        .place_unit(&Who::Creature("warden".into()), &[200.0, 200.0], 0.0)
        .unwrap();
    let said: Vec<String> = editing
        .unit_problems(&u)
        .iter()
        .filter(|p| p.code == "room")
        .map(|p| p.say.clone())
        .collect();
    assert_eq!(
        said,
        [
            "it asks for cover, and there's none within 45 ft of it",
            "it asks for a platform: raised ground within 45 ft of it, or a spot named platform"
        ]
    );
    let ids = vec![u.id.clone()];
    let spots = fields(json!({"spots": {"platform": [220, 16, 200]}}));
    let [u] = editing.change_units(&ids, &spots).unwrap().try_into().unwrap();
    let rooms = editing
        .unit_problems(&u)
        .into_iter()
        .filter(|p| p.code == "room")
        .count();
    assert_eq!(rooms, 1, "only cover's left");
}

/// A boss asking for water lacks it on dry ground, and has it once a pool deep enough to swim in
/// is dug and filled beside it.
#[test]
fn a_boss_asking_for_water_needs_water_to_swim_in_near() {
    let (_dir, mut editing) = open();
    let boss = json!({"id": "deepmaw", "name": "Deepmaw", "levels": [2, 4], "room": ["water"]});
    editing
        .package
        .records
        .insert("creatures", "deepmaw", fields(boss))
        .unwrap();
    let u = editing
        .place_unit(&Who::Creature("deepmaw".into()), &[200.0, 200.0], 0.0)
        .unwrap();
    let rooms = |editing: &mut Editing, u| {
        let said: Vec<String> = editing
            .unit_problems(u)
            .into_iter()
            .filter(|p| p.code == "room")
            .map(|p| p.say)
            .collect();
        said
    };
    assert_eq!(
        rooms(&mut editing, &u),
        ["it asks for water, and there's none deep enough to swim in within 45 ft of it"]
    );
    let ground = editing.terrain().height_at(225.0, 200.0).unwrap();
    editing
        .apply(&crate::ops::Op::Lower {
            at: [225.0, 200.0],
            radius: 20.0,
            height: 30.0,
        })
        .unwrap();
    editing.end_stroke();
    let fill = crate::ops::Op::Fill {
        at: [225.0, 200.0],
        level: ground - 2.0,
        kind: crate::water::Kind::Lake,
    };
    assert!(editing.apply(&fill).unwrap() > 0);
    editing.end_stroke();
    assert!(rooms(&mut editing, &u).is_empty(), "it has its water");
}
