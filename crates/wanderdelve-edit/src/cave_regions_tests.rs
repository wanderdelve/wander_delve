use serde_json::json;

use crate::cave_ops_tests::dig;
use crate::cave_scatter_tests::dug;

#[test]
fn regions_are_added_last_changed_in_place_and_taken_away_where_they_are_on_the_land() {
    let (_dir, mut e) = dug(json!([]));
    let origin = e.package.lands["main"]
        .caves
        .get("den")
        .unwrap()
        .voxels
        .origin
        .map(f64::from);
    let ball = dig(
        &mut e,
        json!({"op":"caveRegion","net":"den","theme":"bio:grotto",
            "sphere":{"at":[900, 9, 800],"radius":20}}),
    );
    assert_eq!(ball["id"], "r1");
    assert_eq!(ball["sphere"]["at"], json!([900.0, 9.0, 800.0]));
    let wall = dig(
        &mut e,
        json!({"op":"caveRegion","net":"den","theme":"bio:grotto","id":"east-wall",
            "prism":{"points":[[910, 790], [930, 790], [930, 810]],"low":0,"high":20}}),
    );
    assert_eq!(wall["prism"]["low"], json!(0.0));
    let regions = &e.package.lands["main"].caves.get("den").unwrap().regions;
    assert_eq!(
        regions.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["r1", "east-wall"],
        "in the order added"
    );
    let kept = regions[0].sphere.as_ref().unwrap();
    assert_eq!(
        kept.at,
        [900.0 - origin[0], 9.0 - origin[1], 800.0 - origin[2]],
        "from its origin"
    );
    assert_eq!(
        regions[1].prism.as_ref().unwrap().points[0],
        [910.0 - origin[0], 790.0 - origin[2]]
    );

    // Changed, it keeps its place in the order; given a prism, it's no longer a sphere.
    let moved = dig(
        &mut e,
        json!({"op":"caveRegion","net":"den","id":"r1","theme":"other",
            "prism":{"points":[[0, 0], [8, 0], [8, 8]],"low":-4,"high":4}}),
    );
    assert_eq!(
        (moved["theme"].clone(), moved["sphere"].clone()),
        (json!("other"), json!(null))
    );
    let regions = &e.package.lands["main"].caves.get("den").unwrap().regions;
    assert_eq!(regions[0].id, "r1");
    assert!(regions[0].sphere.is_none() && regions[0].prism.is_some());

    for bad in [
        json!({"op":"caveRegion","net":"den","sphere":{"at":[0, 0, 0],"radius":4}}),
        json!({"op":"caveRegion","net":"den","theme":"x"}),
        json!({"op":"caveRegion","net":"den","theme":"x","sphere":{"at":[0, 0, 0],"radius":0}}),
        json!({"op":"caveRegion","net":"den","theme":"x","sphere":{"at":[0, 0],"radius":4}}),
        json!({"op":"caveRegion","net":"den","theme":"x","sphere":{"at":[0, 0, 0],"radius":4},
            "prism":{"points":[[0, 0], [1, 0], [1, 1]],"low":0,"high":1}}),
        json!({"op":"caveRegion","net":"den","theme":"x","prism":{"points":[[0, 0], [1, 0]],"low":0,"high":1}}),
        json!({"op":"caveRegion","net":"den","theme":"x","cavern":"nowhere"}),
        json!({"op":"caveRegion","net":"den","id":"r9","remove":true}),
        json!({"op":"caveRegion","net":"den","theme":"x","sphere":{"at":[0, 0, 0],"radius":4},"colour":1}),
    ] {
        assert!(e.cave_op(&bad).is_err(), "{bad}");
    }
    dig(
        &mut e,
        json!({"op":"caveRegion","net":"den","id":"r1","remove":true}),
    );
    let regions = &e.package.lands["main"].caves.get("den").unwrap().regions;
    assert_eq!(regions.len(), 1);
}

#[test]
fn a_region_fills_a_cavern_named_by_its_mass_or_its_drafted_point() {
    let (_dir, mut e) = dug(json!([]));
    let mass = json!({"name": "Hall", "type": "cave", "shape": "box", "at": [900, 0, 800],
        "size": [40, 20], "height": 16});
    let land = e.package.lands.get_mut("main").unwrap();
    land.records
        .insert(crate::masses::MASSES, "hall", mass.as_object().unwrap().clone())
        .unwrap();
    let point = json!({"net": "den", "at": [900, 0, 800], "mass": "hall"});
    land.records
        .insert(
            crate::cave_ops::POINT,
            "c-hall",
            point.as_object().unwrap().clone(),
        )
        .unwrap();
    for name in ["hall", "c-hall"] {
        let made = dig(
            &mut e,
            json!({"op":"caveRegion","net":"den","theme":"bio:grotto","cavern":name}),
        );
        let prism = &made["prism"];
        assert_eq!(prism["low"], json!(-8.0), "a wall's depth under the floor");
        assert_eq!(
            prism["high"],
            json!(40.0),
            "over the mass's roof, as a draft's shapes reach"
        );
        let xs: Vec<f64> = prism["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_f64().unwrap())
            .collect();
        let (lo, hi) = xs
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(lo < 880.0 && hi > 920.0, "past its walls: {lo} to {hi}");
    }
}

#[test]
fn check_ready_lists_a_region_drawn_in_a_theme_that_isnt_there() {
    let (_dir, mut e) = dug(json!([]));
    dig(
        &mut e,
        json!({"op":"caveRegion","net":"den","theme":"bio:grotto","sphere":{"at":[900, 9, 800],"radius":8}}),
    );
    assert!(!e.not_ready().unwrap().iter().any(|f| f.why == "region-theme"));
    dig(
        &mut e,
        json!({"op":"caveRegion","net":"den","theme":"bio:lost","sphere":{"at":[905, 9, 800],"radius":8}}),
    );
    let found = e.not_ready().unwrap();
    let lost: Vec<_> = found.iter().filter(|f| f.why == "region-theme").collect();
    assert_eq!(lost.len(), 1);
    assert!(
        lost[0].say.contains("r2") && lost[0].say.contains("bio:lost"),
        "{}",
        lost[0].say
    );
    assert_eq!(lost[0].at, Some([905.0, 800.0]));
}
