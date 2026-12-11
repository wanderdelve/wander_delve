//! The map's fog, picture and view.

use std::collections::BTreeSet;

use egui::{Color32, Pos2, Rect, vec2};
use wanderdelve_ground::platter::{PARTS, Platter, RENDITION_CORNERS, Rendition};
use wanderdelve_world::zones::{Location, Zone};

use crate::map::{FOG_FT, View, bounds, fog, platter_picture};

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
fn the_fogs_picture_is_parchment_over_land_and_inks_water_in() {
    let corners = vec![0.0; RENDITION_CORNERS * RENDITION_CORNERS];
    let mut water = vec![None; PARTS];
    water[0] = Some(0.0);
    let mut steep = vec![0u8; PARTS];
    steep[1] = 63;
    let tile = Rendition {
        heights: corners,
        peak: None,
        water: Some(water),
        steep: Some(steep),
    };
    let platter = Platter {
        tiles: [(0, tile)].into(),
        ..Default::default()
    };
    let zones = [zone("all", square(-1000.0, -1000.0, 4000.0))];
    let fogged = fog(&zones, &[], &BTreeSet::new(), FOG_FT).unwrap();
    let image = platter_picture((0, 0), &platter, &fogged);
    assert_eq!(
        image[(2, 0)],
        Color32::from_rgb(228, 214, 181),
        "parchment over land"
    );
    assert_eq!(image[(0, 0)], Color32::from_rgb(178, 182, 168), "water inked in");
    assert_eq!(image[(8, 0)], Color32::TRANSPARENT, "no tile");
    let clear = fog(&zones, &[], &BTreeSet::new(), FOG_FT).map(|mut f| {
        f.alpha.fill(0);
        f
    });
    let image = platter_picture((0, 0), &platter, &clear.unwrap());
    assert_eq!(image[(2, 0)], Color32::TRANSPARENT, "clear");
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
