//! The map's fog, picture and view.

use std::collections::BTreeSet;

use egui::{Color32, Pos2, Rect, vec2};
use wanderdelve_world::zones::{Location, Zone};

use crate::map::{FOG_FT, PART_FT, PLATTER_FT, View, bounds, fog, fog_pictures};

fn square(x0: f64, z0: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x0, z0], [x0 + side, z0], [x0 + side, z0 + side], [x0, z0 + side]]
}

fn zone(id: &str, points: Vec<[f64; 2]>) -> Zone {
    Zone {
        id: id.into(),
        points,
        ..Default::default()
    }
}

fn location(id: &str, region: Vec<[f64; 2]>) -> Location {
    Location {
        id: id.into(),
        region,
        ..Default::default()
    }
}

#[test]
fn a_discovered_region_clears_and_the_rest_of_its_zone_stays_fogged() {
    // Two zones side by side, 4,000 ft each; the west one has two regions, the east none.
    let zones = [
        zone("west", square(0.0, 0.0, 4000.0)),
        zone("east", square(4000.0, 0.0, 4000.0)),
    ];
    let locations = [
        location("farm", square(0.0, 0.0, 2000.0)),
        location("wood", square(2000.0, 2000.0, 2000.0)),
    ];
    let none = fog(&zones, &locations, &BTreeSet::new(), FOG_FT).unwrap();
    assert_eq!(none.at(1000.0, 1000.0), 1.0, "nothing found: all fogged");

    let found = BTreeSet::from(["farm".to_string()]);
    let f = fog(&zones, &locations, &found, FOG_FT).unwrap();
    assert_eq!(f.at(500.0, 500.0), 0.0, "the farm's found");
    assert_eq!(f.at(3500.0, 3500.0), 1.0, "the wood isn't");
    assert_eq!(f.at(200.0, 2300.0), 0.0, "nearest the farm, so cleared with it");
    assert_eq!(
        f.at(6000.0, 2000.0),
        1.0,
        "a zone with no regions is fogged whole"
    );
    assert_eq!(f.at(-5000.0, 0.0), 0.0, "outside every zone, no fog");
    // Between the cleared farm side and the fogged wood side, it fades.
    let row: Vec<f32> = (0..64).map(|k| f.at(k as f64 * 64.0, 1000.0)).collect();
    assert!(row.iter().any(|&v| v > 0.1 && v < 0.9), "the edge fades: {row:?}");
}

#[test]
fn no_zones_no_fog() {
    assert!(fog(&[], &[], &BTreeSet::new(), FOG_FT).is_none());
}

#[test]
fn the_fogs_pictures_are_parchment_over_everything_not_found() {
    let zones = [zone("all", square(0.0, 0.0, 4000.0))];
    let locations = [
        location("farm", square(0.0, 0.0, 2000.0)),
        location("wood", square(2000.0, 2000.0, 2000.0)),
    ];
    let found = BTreeSet::from(["farm".to_string()]);
    let fogged = fog(&zones, &locations, &found, FOG_FT).unwrap();
    let pictures = fog_pictures(&fogged);
    let at = |x: f64, z: f64| {
        let of = |v: f64| (v / PLATTER_FT).floor() as i64;
        let (_, image) = pictures.iter().find(|(p, _)| *p == (of(x), of(z)))?;
        let pixel = |v: f64| (v.rem_euclid(PLATTER_FT) / PART_FT) as usize;
        Some(image[(pixel(x), pixel(z))])
    };
    assert_eq!(at(3500.0, 3500.0), Some(Color32::from_rgb(228, 214, 181)));
    assert!(
        at(500.0, 500.0).is_none_or(|c| c == Color32::TRANSPARENT),
        "found"
    );
    let clear = fog(&zones, &locations, &found, FOG_FT).map(|mut f| {
        f.alpha.fill(0);
        f
    });
    assert!(
        fog_pictures(&clear.unwrap()).is_empty(),
        "no fog, nothing to draw"
    );
}

#[test]
fn the_view_fits_pans_and_zooms_round_the_pointer() {
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0));
    let mut v = View::fit([0.0, 0.0], [1000.0, 1000.0], rect.size());
    assert_eq!(v.center, [500.0, 500.0]);
    assert!((v.scale - 0.18).abs() < 1e-6, "fit to the shorter side");
    let p = v.to_screen(rect, 500.0, 500.0);
    assert_eq!(p, rect.center());
    let under = v.to_feet(rect, Pos2::new(300.0, 50.0));
    v.zoom_at(rect, Pos2::new(300.0, 50.0), 2.0);
    let after = v.to_feet(rect, Pos2::new(300.0, 50.0));
    assert!((under[0] - after[0]).abs() < 1e-3 && (under[1] - after[1]).abs() < 1e-3);
    let before = v.center;
    v.pan(vec2(v.scale * 10.0, 0.0));
    assert!((before[0] - v.center[0] - 10.0).abs() < 1e-3);
    assert_eq!(
        bounds(&[[1.0, 5.0], [-2.0, 3.0]]),
        Some(([-2.0, 3.0], [1.0, 5.0]))
    );
}

#[test]
fn roads_are_read_from_the_lands_road_records() {
    let mut world = wanderdelve_source::testing::bare();
    let land = world.lands.get_mut("main").unwrap();
    for road in [
        serde_json::json!({"id": "roada001", "kind": "trail", "points": [[0, 0, 6], [100, 50, 6]]}),
        serde_json::json!({"id": "roada002", "kind": "road", "points": [[5, 5, 14]]}),
    ] {
        let id = road["id"].as_str().unwrap().to_owned();
        let serde_json::Value::Object(road) = road else {
            unreachable!()
        };
        land.records.insert("roads", &id, road).unwrap();
    }
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut world);
    let source = wanderdelve_world::source::Source::package(set, "bare").unwrap();
    assert_eq!(
        crate::map::roads_of(&source, "main"),
        [crate::map::Road {
            kind: "trail".into(),
            points: vec![[0.0, 0.0, 6.0], [100.0, 50.0, 6.0]],
        }],
        "a road needs two points"
    );
    assert!(crate::map::roads_of(&source, "elsewhere").is_empty());
}
