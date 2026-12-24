use serde_json::json;
use wanderdelve_source::Package;
use wanderdelve_source::placements::{Blocking, Placement};

use crate::Editing;
use crate::placing::{Change, OwnOr};
use crate::testing::{flat, hills, opened};

/// A Land of two flat chunks side by side at 10 ft, open.
fn open() -> (tempfile::TempDir, Editing) {
    opened(hills(), flat(2))
}

fn all(editing: &Editing) -> Vec<Placement> {
    editing.terrain().read_placed(|p| p.all().cloned().collect())
}

fn rock(x: f64, z: f64) -> Placement {
    Placement::new("stock-objects:rock", x, z)
}

#[test]
fn an_object_placed_by_hand_is_kept_to_quarter_feet_and_64ths_and_undoes() {
    let (dir, mut editing) = open();
    let mut p = rock(100.1, 200.3);
    p.turn = 14.0;
    let placed = editing.place_object(p).unwrap();
    assert_eq!(placed.at, [100.0, 200.25]);
    assert_eq!(placed.turn, 11.25);
    assert!(placed.by_hand);
    assert_eq!(all(&editing), std::slice::from_ref(&placed));
    assert!(
        editing.place_object(rock(9000.0, 100.0)).is_err(),
        "off the ground"
    );
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].placements.all().collect::<Vec<_>>(), [&placed]);
    editing.undo();
    assert!(all(&editing).is_empty());
}

#[test]
fn objects_move_and_turn_together_about_their_middle_across_chunks() {
    let (_dir, mut editing) = open();
    let a = editing.place_object(rock(4000.0, 100.0)).unwrap();
    let b = editing.place_object(rock(4020.0, 100.0)).unwrap();
    let moved = editing
        .move_objects(&[a, b], [100.0, 0.0], 1.5, 90.0, None)
        .unwrap();
    // A quarter turn about (4010, 100): the pair stands north and south of it, then 100 ft east.
    assert_eq!(moved[0].at, [4110.0, 110.0]);
    assert_eq!(moved[1].at, [4110.0, 90.0]);
    assert_eq!((moved[0].turn, moved[0].lift), (90.0, 1.5));
    assert_eq!(moved[0].chunk(), (1, 0));
    let mut now = all(&editing);
    now.sort_by(|a, b| a.order(b));
    assert_eq!(now, [moved[1].clone(), moved[0].clone()]);
    let stale = rock(4000.0, 100.0);
    assert!(
        editing
            .move_objects(&[stale], [1.0, 0.0], 0.0, 0.0, None)
            .is_err(),
        "not there any more"
    );
}

#[test]
fn changes_set_size_blocking_light_height_and_settings_with_an_id() {
    let (_dir, mut editing) = open();
    let p = editing.place_object(rock(100.0, 100.0)).unwrap();
    let change = Change {
        scale: Some(1.5),
        lift: Some(2.0),
        blocking: Some(OwnOr::Own(Blocking::Low)),
        night: Some(OwnOr::Own(true)),
        settings: Some(
            json!({"label": "A sign", "text": "Hello", "secret": "uncounted"})
                .as_object()
                .unwrap()
                .clone(),
        ),
        ..Change::default()
    };
    let [p] = editing.change_objects(&[p], &change).unwrap().try_into().unwrap();
    assert_eq!((p.scale, p.lift, p.blocking), (1.5, 2.0, Some(Blocking::Low)));
    assert!(
        p.id.as_deref()
            .is_some_and(|id| id.starts_with("obj") && id.len() == 8)
    );
    let s = p.settings.clone().unwrap();
    assert_eq!(s["light"]["night"], true);
    assert_eq!(s["text"], "Hello");
    let kept = Change {
        keep_height: Some(true),
        ..Change::default()
    };
    let [p] = editing.change_objects(&[p], &kept).unwrap().try_into().unwrap();
    assert_eq!((p.at.clone(), p.lift), (vec![100.0, 12.0, 100.0], 0.0));
    let plain = Change {
        keep_height: Some(false),
        blocking: Some(OwnOr::AsKind),
        night: Some(OwnOr::AsKind),
        settings: Some(
            json!({"label": null, "text": null, "secret": null})
                .as_object()
                .unwrap()
                .clone(),
        ),
        ..Change::default()
    };
    let [p] = editing.change_objects(&[p], &plain).unwrap().try_into().unwrap();
    assert_eq!(
        (p.at.clone(), p.lift, p.blocking),
        (vec![100.0, 100.0], 2.0, None)
    );
    assert!(p.settings.is_none() && p.id.is_none(), "no settings, no id");
    let bad = |settings: serde_json::Value| Change {
        settings: Some(settings.as_object().unwrap().clone()),
        ..Change::default()
    };
    assert!(
        editing
            .change_objects(std::slice::from_ref(&p), &bad(json!({"colour": "red"})))
            .is_err()
    );
    assert!(
        editing
            .change_objects(
                std::slice::from_ref(&p),
                &bad(json!({"loot": {"refill": "soon"}}))
            )
            .is_err()
    );
    assert!(
        editing
            .change_objects(
                &[p],
                &Change {
                    scale: Some(9.0),
                    ..Change::default()
                }
            )
            .is_err()
    );
}

#[test]
fn objects_are_found_near_a_point_and_taken_away() {
    let (_dir, mut editing) = open();
    let a = editing.place_object(rock(100.0, 100.0)).unwrap();
    let b = editing.place_object(rock(103.0, 100.0)).unwrap();
    editing.place_object(rock(300.0, 100.0)).unwrap();
    assert_eq!(editing.objects_near([102.5, 100.0], 10.0), [b.clone(), a.clone()]);
    assert_eq!(editing.remove_objects(&[a, b]).unwrap(), 2);
    assert_eq!(all(&editing).len(), 1);
}

#[test]
fn a_group_is_placed_whole_or_not_at_all_with_ids_of_its_own() {
    let (_dir, mut editing) = open();
    let mut signed = rock(100.0, 100.0);
    signed.id = Some("objsame1".into());
    signed.settings = Some(json!({"text": "Hi"}).as_object().unwrap().clone());
    let first = editing.place_objects(vec![signed.clone()]).unwrap();
    assert_eq!(first[0].id.as_deref(), Some("objsame1"));
    let pasted = editing
        .place_objects(vec![
            Placement {
                at: vec![120.0, 100.0],
                ..signed.clone()
            },
            rock(130.0, 100.0),
        ])
        .unwrap();
    assert_ne!(
        pasted[0].id.as_deref(),
        Some("objsame1"),
        "a copy gets its own id"
    );
    assert_eq!(all(&editing).len(), 3);
    assert!(
        editing
            .place_objects(vec![rock(140.0, 100.0), rock(9000.0, 0.0)])
            .is_err()
    );
    assert_eq!(all(&editing).len(), 3, "none of a group that can't all go");
}

#[test]
fn a_repeating_object_is_met_at_any_of_its_segments() {
    let (dir, installed) = crate::surface_tests::package();
    let objects = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&objects).unwrap();
    std::fs::write(
        objects.join("fence001.json"),
        r#"{"name": "fence", "file": "fence001.object.json"}"#,
    )
    .unwrap();
    let fence = json!({"footprint": {"rect": [1, 1]}, "height": 4, "step": [4, 0, 0]});
    std::fs::write(objects.join("fence001.object.json"), fence.to_string()).unwrap();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let mut long = Placement::new("bio:fence001", 100.0, 100.0);
    long.segments = 5;
    let long = editing.place_object(long).unwrap();
    let mut down = |x: f64| {
        editing
            .object_hit([x, 50.0, 100.0], [0.0, -1.0, 0.0], 1000.0)
            .map(|h| h.0)
    };
    assert_eq!(down(100.0), Some(long.clone()), "its first segment");
    assert_eq!(down(116.0), Some(long.clone()), "its last");
    assert_eq!(down(110.0), None, "between them");
    assert_eq!(down(124.0), None, "past its end");
}

#[test]
fn a_tipped_object_is_met_where_it_lies() {
    let (_dir, mut editing) = open();
    let upright = editing.place_object(rock(100.0, 100.0)).unwrap();
    let mut tipped = rock(300.0, 100.0);
    tipped.tilt = 90.0;
    let tipped = editing.place_object(tipped).unwrap();
    // Upright it's 4 ft tall and 1 ft round; tipped forward it lies along +z, 1 ft high.
    let mut down = |x: f64, z: f64| {
        editing
            .object_hit([x, 50.0, z], [0.0, -1.0, 0.0], 1000.0)
            .map(|h| h.0)
    };
    assert_eq!(down(300.0, 103.0), Some(tipped.clone()), "along where it lies");
    assert_eq!(down(100.0, 103.0), None);
    let mut across = |x: f64| {
        editing
            .object_hit([x - 50.0, 13.0, 100.0], [1.0, 0.0, 0.0], 1000.0)
            .map(|h| h.0)
    };
    assert_eq!(across(100.0), Some(upright), "3 ft up its side");
    assert_eq!(across(300.0), None, "over it, lying down");
}

#[test]
fn the_object_a_ray_meets_first_is_found() {
    let (_dir, mut editing) = open();
    let near = editing.place_object(rock(100.0, 100.0)).unwrap();
    let far = editing.place_object(rock(200.0, 100.0)).unwrap();
    // From the west at head height, looking east along z = 100: the nearer rock first.
    let (hit, t) = editing
        .object_hit([0.0, 12.0, 100.0], [1.0, 0.0, 0.0], 1000.0)
        .unwrap();
    assert_eq!(hit, near);
    assert!((t - 99.0).abs() < 1e-9, "{t}");
    // Straight down onto the far one's top.
    let (hit, t) = editing
        .object_hit([200.0, 50.0, 100.0], [0.0, -1.0, 0.0], 1000.0)
        .unwrap();
    assert_eq!((hit, t), (far, 36.0));
    assert!(
        editing
            .object_hit([0.0, 12.0, 300.0], [1.0, 0.0, 0.0], 1000.0)
            .is_none(),
        "misses both"
    );
    assert!(
        editing
            .object_hit([0.0, 50.0, 100.0], [1.0, 0.0, 0.0], 1000.0)
            .is_none(),
        "over them"
    );
}

#[test]
fn land_quests_undo_an_object_id_together_with_the_reference() {
    let (dir, mut e) = open();
    let p = e.place_object(rock(120., 180.)).unwrap();
    e.end_stroke();
    let quest = e.new_quest("The stone").unwrap();
    e.end_stroke();
    let id = e.quest_object_id(&p).unwrap();
    let mut row = e.land_rows("quests").next().unwrap().1.clone();
    row.insert("giverObject".into(), serde_json::json!(id));
    e.edit_quest(&quest, Some(row)).unwrap();
    e.end_stroke();
    e.undo();
    assert!(all(&e)[0].id.is_none());
    assert!(
        !e.land_rows("quests")
            .next()
            .unwrap()
            .1
            .contains_key("giverObject")
    );
    e.redo();
    let mut catalog = crate::catalog::Catalog::open(dir.path()).unwrap();
    let known = e.quest_references(&mut catalog).unwrap();
    assert!(known.objects.unwrap().contains(&id));
    assert!(known.quests.unwrap().contains(&quest));
    assert!(catalog.land_records("quests").unwrap().is_empty());
    let scaled = e
        .change_objects(
            &all(&e),
            &Change {
                scale: Some(1.25),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(scaled[0].id.as_ref(), Some(&id));
    e.save().unwrap();
    let e = Editing::open(dir.path(), None).unwrap();
    assert_eq!(all(&e)[0].id.as_ref(), Some(&id));
    assert_eq!(e.land_rows("quests").next().unwrap().1["giverObject"], id);
}

/// Flat ground but for a dip west of x 400, and kind `bio:bush`, 4 ft round and 10 ft tall and two
/// to three times that where it stands.
fn bush_by_a_dip() -> (tempfile::TempDir, Editing, Placement) {
    let (dir, installed) = crate::surface_tests::package();
    let objects = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&objects).unwrap();
    let meta = json!({"name": "Bush", "file": "bush.object.json"});
    std::fs::write(objects.join("bush.json"), meta.to_string()).unwrap();
    let bush = json!({"footprint": {"circle": 4}, "height": 10, "size": [2, 3]});
    std::fs::write(objects.join("bush.object.json"), bush.to_string()).unwrap();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    editing.terrain().edit(|g| {
        let corners: Vec<_> = (0..=50).flat_map(|x| (0..=50).map(move |z| (x, z))).collect();
        for &(x, z) in &corners {
            g.set_height(x, z, 0);
        }
        corners
    });
    let bush = editing
        .place_object(Placement::new("bio:bush", 408.0, 200.0))
        .unwrap();
    (dir, editing, bush)
}

#[test]
fn an_object_stands_on_the_lowest_ground_round_it_as_big_as_its_kind_is_there() {
    let (_dir, mut editing, bush) = bush_by_a_dip();
    let objects = editing.objects().unwrap();
    let stand = objects.stand(editing.terrain(), "hills", &bush).unwrap();
    assert_eq!(stand.foot, 0.0, "its middle's over ground at 10 ft");
    assert!((2.0..3.0).contains(&stand.scale));
    assert_eq!(stand.size, Some((4.0 * stand.scale, 10.0 * stand.scale)));
    // It's met as big as it is: 7 ft out from its middle, and 18 ft up.
    let hit = editing.object_hit([415.0, 100.0, 200.0], [0.0, -1.0, 0.0], 1000.0);
    assert_eq!(hit.unwrap().0, bush);
    let hit = editing.object_hit([300.0, 18.0, 200.0], [1.0, 0.0, 0.0], 1000.0);
    assert_eq!(hit.unwrap().0, bush);
    assert!(
        objects
            .stand(editing.terrain(), "hills", &rock(9000.0, 0.0))
            .is_none()
    );
}

#[test]
fn an_object_stays_where_it_stands_as_it_keeps_its_height_stops_and_is_made_a_template() {
    let (_dir, mut editing, bush) = bush_by_a_dip();
    let objects = editing.objects().unwrap();
    let foot = |e: &Editing, p: &Placement| objects.stand(e.terrain(), "hills", p).unwrap().foot;
    let mut change = |p: Placement, keep: bool, lift: Option<f64>| {
        let change = Change {
            keep_height: Some(keep),
            lift,
            ..Change::default()
        };
        editing.change_objects(&[p], &change).unwrap().remove(0)
    };
    let kept = change(bush, true, Some(2.0));
    assert_eq!((kept.y(), kept.lift), (Some(2.0), 0.0));
    let back = change(kept, false, None);
    assert_eq!((back.y(), back.lift), (None, 2.0));
    assert_eq!(foot(&editing, &back), 2.0);
    let t = editing
        .capture_template("Bush", std::slice::from_ref(&back), &[], &[], false)
        .unwrap();
    let base = editing.terrain().height_at(408.0, 200.0).unwrap();
    assert_eq!(t.objects[0].y, Some(2.0 - base));
}

#[test]
fn an_object_is_there_for_those_with_flags_there_are() {
    let mut package = hills();
    let cellar = json!({"id": "cellar", "name": "The cellar"});
    package
        .records
        .insert("flags", "cellar", cellar.as_object().unwrap().clone())
        .unwrap();
    let (_dir, mut editing) = opened(package, flat(2));
    let door = editing.place_object(rock(100.0, 100.0)).unwrap();
    let present = |present: serde_json::Value| Change {
        settings: Some(json!({ "present": present }).as_object().unwrap().clone()),
        ..Change::default()
    };
    let mut change = |p: &Placement, c| editing.change_objects(std::slice::from_ref(p), &present(c));
    let refused = |r: Result<Vec<Placement>, String>| r.unwrap_err();
    assert_eq!(
        refused(change(&door, json!({"if": ["attic"]}))),
        "there's no flag attic"
    );
    assert!(refused(change(&door, json!({}))).contains("names no flag"));
    let [door] = change(&door, json!({"unless": ["cellar"]}))
        .unwrap()
        .try_into()
        .unwrap();
    assert!(door.id.is_some(), "it has an id, with settings");
    assert_eq!(
        door.settings.as_ref().unwrap()["present"],
        json!({"unless": ["cellar"]})
    );
    let [plain] = change(&door, json!(null)).unwrap().try_into().unwrap();
    assert!(
        plain.settings.is_none() && plain.id.is_none(),
        "there for everyone"
    );
    let mut pasted = rock(120.0, 100.0);
    pasted.settings = Some(json!({"present": {"if": ["attic"]}}).as_object().unwrap().clone());
    assert_eq!(editing.place_object(pasted).unwrap_err(), "there's no flag attic");
}
