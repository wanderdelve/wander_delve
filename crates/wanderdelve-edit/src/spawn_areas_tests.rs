use serde_json::json;
use wanderdelve_source::Package;

use crate::Editing;
use crate::slab_shapes::in_polygon;
use crate::spawn_areas::{KIND, Spawn, mobs_for};
use crate::testing::{fields, flat, hills, opened};
use crate::units::Who;

/// A flat Land at 10 ft with creatures wolf (levels 2-6) and shark (aquatic), and an older spawn
/// area "old" naming regions.json's area "glade".
fn open() -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let r = &mut package.records;
    r.insert(
        "creatures",
        "wolf",
        fields(json!({"id": "wolf", "name": "Wolf", "levels": [2, 6]})),
    )
    .unwrap();
    r.insert(
        "creatures",
        "shark",
        fields(json!({"id": "shark", "name": "Shark", "water": "aquatic"})),
    )
    .unwrap();
    let mut land = flat(2);
    let glade = json!({"id": "glade", "points": [[600, 0], [700, 0], [700, 100], [600, 100]]});
    land.records.insert("regions", "glade", fields(glade)).unwrap();
    let old = json!({"id": "old", "area": "glade", "spawns": []});
    land.records.insert(KIND, "old", fields(old)).unwrap();
    opened(package, land)
}

const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [400.0, 0.0], [400.0, 400.0], [0.0, 400.0]];

fn wolves(density: f64, pack: Option<[i64; 2]>) -> Spawn {
    Spawn {
        creature: "wolf".into(),
        density,
        levels: json!([2, 3]),
        pack,
        respawn: Some(60.0),
        ..Spawn::default()
    }
}

#[test]
fn an_area_scatters_its_mobs_once_and_they_stay_its_own() {
    let (dir, mut editing) = open();
    let (area, mobs) = editing
        .add_spawn_area("Den", SQUARE.to_vec(), vec![wolves(10.0, None)], true, 0)
        .unwrap();
    assert_eq!(mobs.len(), mobs_for(10.0, &SQUARE));
    assert!(mobs.len() >= 5);
    for m in &mobs {
        assert!(in_polygon(&SQUARE, [m.at.0, m.at.2]), "{:?} outside", m.at);
        assert_eq!(m.settings["spawnArea"], area.id.as_str());
        assert_eq!(m.settings["respawn"], 60.0);
        assert_eq!(m.at.1, None);
    }
    for (i, a) in mobs.iter().enumerate() {
        for b in &mobs[i + 1..] {
            assert!(
                (a.at.0 - b.at.0).hypot(a.at.2 - b.at.2) >= 20.0,
                "{:?} and {:?} too near",
                a.at,
                b.at
            );
        }
    }
    // Moved and changed by hand, it's still the area's.
    let ids = vec![mobs[0].id.clone()];
    editing.move_units(&ids, [5.0, 0.0, 5.0], 0.0).unwrap();
    editing.change_units(&ids, &fields(json!({"levels": 3}))).unwrap();
    assert_eq!(editing.area_mobs(&area.id).len(), mobs.len());
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    let saved = read.lands["main"].records.get(KIND, &area.id).unwrap();
    assert_eq!(saved["refill"], true);
    assert_eq!(saved["points"][1], json!([400.0, 0.0]));
    editing.undo();
    assert!(editing.spawn_area(&area.id).is_err() && editing.units().is_empty());
}

#[test]
fn packs_stand_together_and_share_a_pack() {
    let (_dir, mut editing) = open();
    let (_, mobs) = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![wolves(10.0, Some([3, 3]))], false, 7)
        .unwrap();
    let mut packs: std::collections::BTreeMap<String, Vec<[f64; 2]>> = Default::default();
    for m in &mobs {
        let pack = m.settings["pack"].as_str().unwrap().to_string();
        packs.entry(pack).or_default().push([m.at.0, m.at.2]);
    }
    for (pack, at) in &packs {
        assert!(at.len() <= 3, "{pack}: {}", at.len());
        assert!(
            at.iter().all(|p| (p[0] - at[0][0]).hypot(p[1] - at[0][1]) <= 8.1),
            "{pack}: {at:?}"
        );
    }
}

#[test]
fn scattering_again_replaces_all_the_areas_mobs_and_removing_takes_them_or_frees_them() {
    let (_dir, mut editing) = open();
    let (area, first) = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![wolves(4.0, None)], false, 0)
        .unwrap();
    let hand = editing
        .place_unit(&Who::Creature("wolf".into()), &[50.0, 50.0], 0.0)
        .unwrap();
    let join = fields(json!({"spawnArea": area.id}));
    editing
        .change_units(std::slice::from_ref(&hand.id), &join)
        .unwrap();
    let again = editing.scatter_spawn_area(&area.id, 1).unwrap();
    assert_eq!(again.len(), first.len());
    assert_eq!(
        editing.area_mobs(&area.id).len(),
        again.len(),
        "the hand-placed one went too"
    );
    assert_ne!(again[0].at, first[0].at, "another seed, another scatter");
    let bad = fields(json!({"spawnArea": "nowhere"}));
    assert!(
        editing
            .change_units(std::slice::from_ref(&again[0].id), &bad)
            .is_err()
    );
    editing.remove_spawn_area(&area.id, true).unwrap();
    assert_eq!(editing.units().len(), again.len());
    assert!(
        editing
            .units()
            .iter()
            .all(|u| !u.settings.contains_key("spawnArea"))
    );
    let (area, _) = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![wolves(4.0, None)], false, 0)
        .unwrap();
    editing.remove_spawn_area(&area.id, false).unwrap();
    assert_eq!(editing.units().len(), again.len(), "its own mobs went with it");
}

#[test]
fn areas_that_cant_be_are_refused_and_sea_creatures_keep_to_water() {
    let (_dir, mut editing) = open();
    let line = vec![[0.0, 0.0], [10.0, 0.0]];
    assert!(
        editing
            .add_spawn_area("", line, vec![], false, 0)
            .unwrap_err()
            .contains("outline")
    );
    let dragons = Spawn {
        creature: "dragon".into(),
        ..wolves(1.0, None)
    };
    let why = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![dragons], false, 0)
        .unwrap_err();
    assert!(why.contains("which there isn't"), "{why}");
    let young = Spawn {
        levels: json!(1),
        ..wolves(1.0, None)
    };
    let why = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![young], false, 0)
        .unwrap_err();
    assert!(why.contains("outside its 2-6"), "{why}");
    let sharks = Spawn {
        creature: "shark".into(),
        levels: json!(1),
        ..wolves(4.0, None)
    };
    let (_, mobs) = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![sharks], false, 0)
        .unwrap();
    assert!(mobs.is_empty(), "there's no water to swim in");
}

#[test]
fn an_older_area_takes_its_outline_from_regions_till_its_changed() {
    let (_dir, mut editing) = open();
    let old = editing.spawn_area("old").unwrap();
    assert_eq!(old.points.len(), 4);
    assert_eq!(editing.spawn_areas_at(650.0, 50.0)[0].id, "old");
    let changed = editing
        .change_spawn_area("old", &fields(json!({"refill": true, "name": "Glade"})))
        .unwrap();
    assert!(changed.area.is_empty() && changed.points.len() == 4 && changed.refill);
    let bad = fields(json!({"points": [[0, 0], [1, 1]]}));
    assert!(editing.change_spawn_area("old", &bad).is_err());
}

#[test]
fn an_instanced_lands_area_mobs_take_its_dungeons_respawn_unless_their_spawn_gives_one() {
    let (_dir, mut editing) = open();
    let boundary = json!([[0, 0], [2000, 0], [2000, 4000], [0, 4000]]);
    let instanced = json!({"levels": [1, 5], "players": 1, "boundary": boundary});
    let land = editing.package.lands.get_mut(&editing.land).unwrap();
    land.settings.insert("instanced".into(), instanced);
    let unset = Spawn {
        respawn: None,
        ..wolves(4.0, None)
    };
    let (_, mobs) = editing
        .add_spawn_area("", SQUARE.to_vec(), vec![unset], false, 0)
        .unwrap();
    assert!(!mobs.is_empty());
    assert!(mobs.iter().all(|m| m.settings.get("respawn").is_none()));
    let far = [[1000.0, 0.0], [1400.0, 0.0], [1400.0, 400.0], [1000.0, 400.0]];
    let (_, mobs) = editing
        .add_spawn_area("", far.to_vec(), vec![wolves(4.0, None)], false, 0)
        .unwrap();
    assert!(!mobs.is_empty());
    assert!(mobs.iter().all(|m| m.settings["respawn"] == 60.0));
}
