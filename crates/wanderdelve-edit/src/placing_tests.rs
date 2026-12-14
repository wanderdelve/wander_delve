use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::placements::{Blocking, Placement};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::placing::{Change, OwnOr};

/// A Land of two flat chunks side by side at 10 ft, open.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    land.ground.insert(1, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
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
