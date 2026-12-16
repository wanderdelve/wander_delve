use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::catalog_items_tests::fields;
use crate::roads::RoadRoute;

/// A Land of one flat chunk with zone "vale" over its northwest, a hub there with no levels, and a
/// wolf too high for it.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    package
        .records
        .insert("creatures", "wolf", fields(json!({"name": "Wolf"})))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(160));
    let outline = json!([[0, 0], [2000, 0], [2000, 2000], [0, 2000]]);
    let mut put = |kind: &str, id: &str, r: serde_json::Value| {
        land.records.insert(kind, id, fields(r)).unwrap();
    };
    put(
        "zones",
        "vale",
        json!({"id": "vale", "name": "Vale", "points": outline, "levels": [1, 5]}),
    );
    put(
        "hubs",
        "mill",
        json!({"id": "mill", "name": "Mill", "at": [500, 500]}),
    );
    put(
        "spawns",
        "w1",
        json!({"id": "w1", "creature": "wolf", "at": [900, null, 900], "levels": [20, 20]}),
    );
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

fn lay_road(e: &mut Editing) -> String {
    let way = RoadRoute {
        pins: vec![[600.0, 600.0], [1400.0, 600.0]],
        ..RoadRoute::default()
    };
    e.route_road(&way).unwrap().0.id
}

#[test]
fn it_finds_what_the_open_land_does_from_another_thread() {
    let (dir, mut e) = open();
    lay_road(&mut e);
    let mut copy = e.checking();
    let (ready, zone) = std::thread::spawn(move || (copy.not_ready(), copy.zone("vale")))
        .join()
        .unwrap();
    assert_eq!(ready.unwrap(), e.not_ready().unwrap());
    let zone = zone.unwrap();
    let mut catalog = crate::catalog::Catalog::open(dir.path()).unwrap();
    assert_eq!(zone.review, e.review("vale", &mut catalog).unwrap());
    assert_eq!(zone.hubs, e.zone_hubs("vale", &mut catalog).unwrap());
    assert_eq!(zone.mobs, e.zone_mobs("vale").unwrap());
    assert_eq!((zone.levels, zone.roads.len()), (Some([1, 5]), 1));
    assert!(!zone.review.hubs.is_empty() && !zone.review.mobs.is_empty());
}

#[test]
fn it_keeps_the_records_as_they_were_and_says_what_it_cant_check() {
    let (_dir, mut e) = open();
    let mut copy = e.checking();
    lay_road(&mut e);
    assert_eq!(copy.zone("vale").unwrap().roads.len(), 0);
    assert!(copy.zone("nowhere").unwrap_err().contains("nowhere"));
    assert!(copy.skilling("vale").is_err(), "the packages haven't been read");
}

#[test]
fn the_lands_edits_change_with_its_ground_and_its_records() {
    let (_dir, mut e) = open();
    let first = e.edits();
    e.set_height((10, 10), 200);
    e.end_stroke();
    let shaped = e.edits();
    assert_ne!(shaped, first);
    lay_road(&mut e);
    let laid = e.edits();
    assert_ne!(laid[1], shaped[1]);
    e.undo();
    assert_ne!(e.edits()[1], laid[1]);
}
