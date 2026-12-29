use serde_json::json;
use wanderdelve_combat::{AGGRO_FT, DETECT_FT};

use crate::aggro_rings::{Ring, paint};
use crate::map::Area;
use crate::testing::{fields, flat, hills, opened};
use crate::units::Who;

fn ring(seer: bool) -> Ring {
    Ring {
        id: "u".into(),
        at: [100.0, 100.0],
        y: None,
        yaw: 0.0,
        aggro: 40.0,
        seer,
    }
}

#[test]
fn a_mob_spots_stealth_further_in_front_of_it_than_behind() {
    let r = ring(false);
    // Yaw 0 faces +z.
    assert!(r.in_spotting([100.0, 100.0 + DETECT_FT - 1.0]), "in front");
    assert!(
        !r.in_spotting([100.0, 100.0 + DETECT_FT + 1.0]),
        "past it in front"
    );
    assert!(!r.in_spotting([100.0, 100.0 - 10.0]), "10 ft behind");
    assert!(r.in_spotting([100.0, 100.0 - 5.0]), "5 ft behind");
    let edge = r.spotting_edge().unwrap();
    let far = edge.iter().map(|p| p[1] - 100.0).fold(f64::MIN, f64::max);
    let near = edge.iter().map(|p| p[1] - 100.0).fold(f64::MAX, f64::min);
    assert!(
        (far - DETECT_FT).abs() < 0.01 && (near + DETECT_FT / 3.0).abs() < 0.01,
        "{far} {near}"
    );
    assert_eq!(
        ring(true).spotting_edge(),
        None,
        "a seer spots stealth out to its whole radius"
    );
}

#[test]
fn every_mob_that_comes_for_players_has_rings_and_a_seer_says_so() {
    let mut package = hills();
    for c in [
        json!({"id": "wolf", "name": "Wolf"}),
        json!({"id": "eye", "name": "Eye", "seesStealth": true, "aggroRadius": 50}),
        json!({"id": "deer", "name": "Deer", "reaction": "neutral"}),
    ] {
        let id = c["id"].as_str().unwrap().to_string();
        package.records.insert("creatures", &id, fields(c)).unwrap();
    }
    package
        .records
        .insert(
            "npcs",
            "townsman",
            fields(json!({"id": "townsman", "name": "Townsman"})),
        )
        .unwrap();
    let (_dir, mut editing) = opened(package, flat(2));
    for (who, x) in [
        (Who::Creature("wolf".into()), 100.0),
        (Who::Creature("eye".into()), 300.0),
        (Who::Creature("deer".into()), 500.0),
        (Who::Npc("townsman".into()), 700.0),
    ] {
        editing.place_unit(&who, &[x, 200.0], 0.0).unwrap();
    }
    let rings = editing.aggro_rings();
    let got: Vec<(f64, f64, bool)> = rings.iter().map(|r| (r.at[0], r.aggro, r.seer)).collect();
    assert_eq!(got, vec![(100.0, AGGRO_FT, false), (300.0, 50.0, true)]);
}

/// A wolf placed to see through stealth rings blue, though wolves don't.
#[test]
fn a_placement_that_sees_through_stealth_rings_as_a_seer() {
    let mut package = hills();
    package
        .records
        .insert("creatures", "wolf", fields(json!({"id": "wolf", "name": "Wolf"})))
        .unwrap();
    let (_dir, mut editing) = opened(package, flat(2));
    let wolf = Who::Creature("wolf".into());
    editing.place_unit(&wolf, &[100.0, 200.0], 0.0).unwrap();
    let seer = editing.place_unit(&wolf, &[300.0, 200.0], 0.0).unwrap();
    let set = json!({"seesStealth": true});
    editing
        .change_units(std::slice::from_ref(&seer.id), set.as_object().unwrap())
        .unwrap();
    let got: Vec<(f64, bool)> = editing.aggro_rings().iter().map(|r| (r.at[0], r.seer)).collect();
    assert_eq!(got, vec![(100.0, false), (300.0, true)]);
}

#[test]
fn a_map_washes_aggro_light_red_and_a_seers_blue() {
    let area = Area {
        from: [0.0, 0.0],
        to: [200.0, 200.0],
        ft_per_px: 1.0,
    };
    let mut picture = image::RgbaImage::from_pixel(200, 200, image::Rgba([0, 0, 0, 255]));
    let mut seer = ring(true);
    seer.at = [150.0, 150.0];
    seer.aggro = 30.0;
    assert_eq!(paint(&mut picture, area, &[ring(false), seer]), (2, 1));
    let red = picture.get_pixel(100, 130).0;
    let blue = picture.get_pixel(150, 165).0;
    assert!(red[0] > red[2] && red[0] > 20, "{red:?}");
    assert!(blue[2] > blue[0] && blue[2] > 20, "{blue:?}");
    assert_eq!(picture.get_pixel(10, 10).0, [0, 0, 0, 255], "outside every ring");
}
