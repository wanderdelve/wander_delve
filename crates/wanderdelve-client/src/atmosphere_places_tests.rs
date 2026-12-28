//! Which atmosphere you're in, and how play fades between them.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_ground::Ground;
use wanderdelve_source::{Package, testing};
use wanderdelve_world::atmospheres::{Atmosphere, Whole};
use wanderdelve_world::source::Source;

use crate::atmosphere_places::{Atmospheres, Here, Places};

fn record(v: Value) -> Map<String, Value> {
    let Value::Object(map) = v else {
        panic!("{v} isn't an object")
    };
    map
}

fn add(world: &mut Package, kind: &str, records: &[Value]) {
    let land = world.lands.get_mut("main").unwrap();
    for r in records {
        let id = r["id"].as_str().unwrap().to_owned();
        land.records.insert(kind, &id, record(r.clone())).unwrap();
    }
}

fn fog(hex: &str) -> Value {
    json!({"fog": hex})
}

/// A World whose places name atmospheres: the World, Land main, zone glen, the inn and its
/// region, and the old mine.
fn world() -> (tempfile::TempDir, Arc<Source>) {
    let mut world = testing::bare();
    testing::set_setting(&mut world, "atmosphere", fog("#000001"));
    let main = world.lands.get_mut("main").unwrap();
    main.settings = record(json!({"name": "Main", "atmosphere": fog("#000002")}));
    let square = json!([[0, 0], [100, 0], [100, 100], [0, 100]]);
    add(
        &mut world,
        "zones",
        &[json!({"id": "glen", "name": "Glen", "points": square, "atmosphere": fog("#000003")})],
    );
    add(
        &mut world,
        "locations",
        &[
            json!({"id": "inn", "name": "Inn", "points": [[10, 10], [20, 10], [20, 20], [10, 20]],
            "region": [[0, 0], [50, 0], [50, 50], [0, 50]],
            "atmosphere": fog("#000004"), "regionAtmosphere": fog("#000005")}),
        ],
    );
    add(
        &mut world,
        "cave-networks",
        &[
            json!({"id": "old-mine", "slug": "old-mine", "atmosphere": {"light": "#ff0000"}}),
            json!({"id": "bare-cave", "slug": "bare-cave"}),
        ],
    );
    let (dir, _, set) = testing::set_with(&mut world);
    let source = Source::package(set, &world.manifest.slug).unwrap();
    (dir, Arc::new(source))
}

fn named(a: Option<&Atmosphere>) -> Option<&str> {
    a.and_then(|a| a.fog.as_deref())
}

#[test]
fn the_most_specific_place_naming_an_atmosphere_wins() {
    let (_dir, source) = world();
    let ground = Ground::of(source.clone(), "main");
    let main = Places::read(&source, "main", &ground, None);
    let at = |zone: &str, location: &str, at: [f64; 2], biome: Option<&str>| {
        named(main.surface(zone, location, at, biome)).map(str::to_string)
    };
    assert_eq!(at("glen", "inn", [15.0, 15.0], None).as_deref(), Some("#000004"));
    assert_eq!(
        at("glen", "", [40.0, 40.0], None).as_deref(),
        Some("#000005"),
        "its region"
    );
    assert_eq!(at("glen", "", [80.0, 80.0], None).as_deref(), Some("#000003"));
    assert_eq!(
        at("", "", [80.0, 80.0], None).as_deref(),
        Some("#000002"),
        "the Land's"
    );
    let isle = Atmosphere {
        fog: Some("#000006".into()),
        ..Atmosphere::default()
    };
    let instanced = Places::read(&source, "main", &ground, Some(&isle));
    assert_eq!(
        named(instanced.surface("", "", [80.0, 80.0], None)),
        Some("#000006")
    );
    let elsewhere = Places::read(&source, "nowhere", &ground, None);
    assert_eq!(
        named(elsewhere.surface("", "", [0.0, 0.0], None)),
        Some("#000001"),
        "the World's"
    );
    assert!(main.cave("old-mine").light[0] > 0.9, "a network's own");
    assert_eq!(main.cave("bare-cave"), Whole::default(), "a cave's cool dark");
}

#[test]
fn play_starts_in_where_you_are_and_fades_to_where_you_go() {
    let (_dir, source) = world();
    let ground = Ground::of(source.clone(), "main");
    let here = |at: [f64; 2], black: bool| Here {
        source: &source,
        land: "main",
        ground: &ground,
        own: None,
        zone: "glen",
        location: "",
        you: [at[0], 0.0, at[1]],
        at,
        black,
    };
    let mut air = Atmospheres::default();
    let first = air.frame(0.016, Some(here([80.0, 80.0], false)));
    let glen = [0.0, 0.0, 3.0 / 255.0];
    assert_eq!(first.tint.fog, glen, "no fade into the first");
    assert_eq!(first.tint.fog_share, 0.5);
    assert_eq!(first.dark, None, "under the sky");
    let region = [0.0, 0.0, 5.0 / 255.0];
    let soon = air.frame(0.6, Some(here([40.0, 40.0], false)));
    assert!(
        soon.tint.fog[2] > glen[2] && soon.tint.fog[2] < region[2],
        "{:?}",
        soon.tint.fog
    );
    let later = air.frame(10.0, None);
    assert!(
        (later.tint.fog[2] - region[2]).abs() < 1e-4,
        "{:?}",
        later.tint.fog
    );
    let dark = air.frame(0.6, Some(here([80.0, 80.0], true)));
    assert_eq!(dark.dark.map(|d| d.fog), Some(glen), "a black sky takes it whole");
}
