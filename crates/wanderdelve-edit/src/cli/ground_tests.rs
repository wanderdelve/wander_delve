//! Tests of the commands that shape the ground and water.

use crate::cli_tests::{batch, delvedit, heights_at, hills};
use serde_json::{Value, json};
use wanderdelve_source::Package;

#[test]
fn each_brush_changes_the_ground_and_saves_it() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let said = delvedit(&["raise", at, "--at", "800,800", "--radius", "80", "--height", "20"]).unwrap();
    assert!(said["changed"].as_u64().unwrap() > 100, "{said}");
    assert_eq!(
        heights_at(dir.path(), &["800,800", "2000,2000"]),
        [json!(30.0), json!(10.0)]
    );

    delvedit(&["lower", at, "--at", "800,800", "--radius", "80", "--height", "20"]).unwrap();
    assert_eq!(heights_at(dir.path(), &["800,800"]), [json!(10.0)]);
    delvedit(&["flatten", at, "--at", "1600,1600", "--radius", "80", "--to", "-5"]).unwrap();
    assert_eq!(heights_at(dir.path(), &["1600,1600"]), [json!(-5.0)]);
    delvedit(&[
        "smooth",
        at,
        "--at",
        "1600,1600",
        "--radius",
        "120",
        "--share",
        "1",
    ])
    .unwrap();
    let smoothed = heights_at(dir.path(), &["1680,1600"])[0].as_f64().unwrap();
    assert!(smoothed > -5.0 && smoothed < 10.0, "{smoothed}");
    let ramp = [
        "ramp",
        at,
        "--from",
        "2400,800",
        "--to",
        "3200,800",
        "--width",
        "32",
        "--to-height",
        "110",
    ];
    delvedit(&ramp).unwrap();
    assert_eq!(heights_at(dir.path(), &["2800,800"]), [json!(60.0)]);
    let too_wide = delvedit(&["raise", at, "--at", "0,0", "--radius", "6000", "--height", "1"]).unwrap_err();
    assert!(too_wide.to_string().contains("a mile"), "{too_wide}");
}

#[test]
fn ridge_raises_a_crest_along_its_points_and_saves_it() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let said = delvedit(&[
        "ridge",
        at,
        "--point",
        "400,1000",
        "--point",
        "800,1000,110",
        "--point",
        "1600,1000,110,30,60",
        "--point",
        "2000,1000,,30,60",
        "--point",
        "1200,1400:3",
        "--roughness",
        "5",
        "--seed",
        "2",
    ])
    .unwrap();
    assert!(said["changed"].as_u64().unwrap() > 1000, "{said}");
    assert_eq!(
        heights_at(dir.path(), &["800,1000", "1600,1000", "800,1200"]),
        [json!(110.0), json!(110.0), json!(10.0)]
    );
    let branch = heights_at(dir.path(), &["1400,1200"])[0].as_f64().unwrap();
    assert!(branch > 40.0, "the branch from point 3: {branch}");
    let one = delvedit(&["ridge", at, "--point", "800,1000,110"]).unwrap_err();
    assert!(one.to_string().contains("three points"), "{one}");
    let bad = delvedit(&["ridge", at, "--point", "800,1000,1,2"]).unwrap_err();
    assert!(bad.to_string().contains("X,Z,HEIGHT"), "{bad}");
}

#[test]
fn run_raises_a_ridge_from_the_ridge_commands_point_words() {
    let dir = hills();
    let ops = json!([{"op": "ridge", "point": ["400,1000", "800,1000,110,30,60,30,60", "1200,1000"]}]);
    let said = batch(dir.path(), ops).unwrap();
    assert!(said["changed"].as_u64().unwrap() > 100, "{said}");
    assert_eq!(heights_at(dir.path(), &["800,1000"]), [json!(110.0)]);
    let bad = json!([{"op": "ridge", "point": ["400,1000", "800,1000,1,2", "1200,1000"]}]);
    let refused = batch(dir.path(), bad).unwrap_err();
    assert!(format!("{refused:#}").contains("X,Z,HEIGHT"), "{refused:#}");
}

#[test]
fn erode_wears_an_area_or_all_the_land_and_saves_it() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    delvedit(&[
        "raise",
        at,
        "--at",
        "2000,2000",
        "--radius",
        "1200",
        "--height",
        "400",
    ])
    .unwrap();
    let before = heights_at(dir.path(), &["2000,2300", "200,200"]);
    let said = delvedit(&[
        "erode",
        at,
        "--area",
        "1000,1000",
        "--area",
        "3000,1000",
        "--area",
        "3000,3000",
        "--area",
        "1000,3000",
        "--amount",
        "20",
    ])
    .unwrap();
    assert!(said["changed"].as_u64().unwrap() > 1000, "{said}");
    let after = heights_at(dir.path(), &["2000,2300", "200,200"]);
    assert_ne!(after[0], before[0], "worn inside");
    assert_eq!(after[1], before[1], "left outside");
    let all = delvedit(&["erode", at, "--all", "--amount", "5", "--style", "hills"]).unwrap();
    assert!(all["changed"].as_u64().unwrap() > 0, "{all}");
    let neither = delvedit(&["erode", at]).unwrap_err();
    assert!(neither.to_string().contains("--area"), "{neither}");
    let two = delvedit(&["erode", at, "--area", "0,0", "--area", "10,10"]).unwrap_err();
    assert!(two.to_string().contains("three points"), "{two}");
}

#[test]
fn valleys_carve_an_area_or_all_the_land_and_save_it() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    delvedit(&[
        "raise",
        at,
        "--at",
        "2000,2000",
        "--radius",
        "1500",
        "--height",
        "500",
    ])
    .unwrap();
    let before = heights_at(dir.path(), &["2000,2400", "200,200"]);
    let said = delvedit(&[
        "valleys",
        at,
        "--area",
        "800,800",
        "--area",
        "3200,800",
        "--area",
        "3200,3200",
        "--area",
        "800,3200",
        "--amount",
        "40",
    ])
    .unwrap();
    assert!(said["changed"].as_u64().unwrap() > 1000, "{said}");
    let after = heights_at(dir.path(), &["2000,2400", "200,200"]);
    assert_ne!(after[0], before[0], "carved inside");
    assert_eq!(after[1], before[1], "left outside");
    let all = delvedit(&["valleys", at, "--all", "--amount", "5"]).unwrap();
    assert!(all["changed"].as_u64().unwrap() > 0, "{all}");
    assert!(delvedit(&["valleys", at]).is_err());
}

#[test]
fn run_does_a_list_of_operations_or_none_of_them() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let ops = elsewhere.path().join("ops.json");
    std::fs::write(
        &ops,
        r#"[{"op": "raise", "at": [800, 800], "radius": 80, "height": 20},
            {"op": "flatten", "at": [800, 800], "radius": 40, "to": 25}]"#,
    )
    .unwrap();
    let said = delvedit(&["run", at, ops.to_str().unwrap()]).unwrap();
    assert_eq!(said["changed"].as_array().unwrap().len(), 2);
    assert_eq!(heights_at(dir.path(), &["800,800"]), [json!(25.0)]);

    std::fs::write(
        &ops,
        r#"[{"op": "raise", "at": [800, 800], "radius": 80, "height": 20},
            {"op": "smooth", "at": [800, 800], "radius": 40, "share": 2}]"#,
    )
    .unwrap();
    let refused = delvedit(&["run", at, ops.to_str().unwrap()]).unwrap_err();
    assert!(refused.to_string().contains("operation 2"), "{refused}");
    assert_eq!(
        heights_at(dir.path(), &["800,800"]),
        [json!(25.0)],
        "nothing done"
    );
    std::fs::write(&ops, r#"[{"op": "dig"}]"#).unwrap();
    assert!(delvedit(&["run", at, ops.to_str().unwrap()]).is_err());
}

/// Over a cave, details lists the floors under the point, lowest first, so a mob can be stood on
/// one; away from it, none.
#[test]
fn details_lists_the_cave_floors_under_a_point() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let ops = elsewhere.path().join("ops.json");
    std::fs::write(
        &ops,
        r#"[{"op": "caveRoughOut", "net": "den", "connections": [], "caverns": [
            {"id": "hall", "shape": "dome", "at": [800, -30, 800], "size": [64, 24, 64]}]}]"#,
    )
    .unwrap();
    delvedit(&["run", at, ops.to_str().unwrap()]).unwrap();
    let floors = |spot: &str| {
        let found = delvedit(&["details", at, "--at", spot, "--radius", "1", "--packages", at]).unwrap();
        found["ground"]["cave_floors"].as_array().unwrap().clone()
    };
    let hall = floors("800,800");
    let heights: Vec<f64> = hall.iter().map(|f| f["height"].as_f64().unwrap()).collect();
    assert_eq!(heights.len(), 1, "the hall's one floor: {hall:?}");
    assert!(
        (heights[0] + 30.0).abs() < 4.0,
        "at the hall's floor: {heights:?}"
    );
    assert_eq!(hall[0]["walkable"], true);
    assert_eq!(floors("200,200"), Vec::<Value>::new(), "no cave there");
}

#[test]
fn run_works_in_the_flow_it_is_given_for_a_dungeon_s_stages() {
    let dir = hills();
    crate::testing::flow_saved(dir.path(), "Den");
    let at = dir.path().to_str().unwrap();
    let lair = ["--name", "Lair", "--type", "cave", "--at", "800,-60,800"];
    let size = ["--size", "60,60", "--height", "24"];
    delvedit(&[&["mass", "add", at, "--flow", "den"][..], &lair, &size].concat()).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let ops = elsewhere.path().join("ops.json");
    std::fs::write(&ops, r#"[{"op": "caveDraft", "net": "den"}]"#).unwrap();
    let ops = ops.to_str().unwrap();

    let refused = delvedit(&["run", at, ops]).unwrap_err();
    assert!(refused.to_string().contains("--flow"), "{refused}");
    assert!(delvedit(&["run", at, ops, "--flow", "nowhere"]).is_err());
    let said = delvedit(&["run", at, ops, "--flow", "den"]).unwrap();
    assert_eq!(said["changed"]["caverns"][0]["mass"], "lair", "{said}");
    let package = Package::read(dir.path()).unwrap();
    assert!(package.lands["main"].caves.get("den").is_some(), "drafted");
}

#[test]
fn lakes_pools_and_touched_up_water_are_set_from_the_command_line() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    delvedit(&[
        "lower", at, "--at", "800,800", "--radius", "120", "--height", "30",
    ])
    .unwrap();
    let ring = [
        "--point", "640,640", "--point", "960,640", "--point", "960,960", "--point", "640,960",
    ];
    let lake = |more: &[&str]| delvedit(&[&["water", "lake", at][..], &ring, more].concat());
    let bare = lake(&["--plan"]).unwrap();
    assert!(
        bare["lake"]["lowest"].is_number() && bare.get("changed").is_none(),
        "{bare}"
    );
    assert!(lake(&[]).is_err(), "no level");
    let set = lake(&["--level", "0", "--kind", "swamp"]).unwrap();
    assert!(set["changed"].as_u64().unwrap() > 20 && set["lake"]["deepest"].as_f64().unwrap() > 5.0);
    let water = || delvedit(&["check", "heights", at, "800,800"]).unwrap()[0]["water"].clone();
    assert_eq!(water(), json!(0.0));
    let spot = ["--at", "800,800", "--radius", "16"];
    let flow = delvedit(
        &[
            &["water", "flow", at, "--speed", "2", "--direction", "-90"][..],
            &spot,
        ]
        .concat(),
    );
    flow.unwrap();
    let dried = delvedit(&[&["water", "wet", at, "--dry"][..], &spot].concat()).unwrap();
    assert!(dried["changed"].as_u64().unwrap() >= 4);
    assert_eq!(water(), Value::Null);
    delvedit(&[&["water", "wet", at][..], &spot].concat()).unwrap();
    assert_eq!(water(), json!(0.0));
    lake(&["--dry"]).unwrap();
    assert_eq!(water(), Value::Null);

    let pools = delvedit(&[
        "water",
        "pools",
        at,
        "--at",
        "2000,2000",
        "--radius",
        "900",
        "--count",
        "20",
        "--kind",
        "pond",
    ]);
    assert!(pools.unwrap()["changed"].is_number());
    let shelf = delvedit(&["water", "shallows", at, "--at", "800,800", "--radius", "500"]).unwrap();
    assert_eq!(shelf["changed"], 0, "no sea there");
    assert!(delvedit(&["water", "shallows", at, "--radius", "500"]).is_err());
}

#[test]
fn a_channel_is_dug_and_a_river_planned_set_and_dried() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let line = ["--point", "600,800", "--point", "1400,800"];
    let dug = delvedit(
        &[
            &[
                "water",
                "dig",
                at,
                "--depth",
                "8",
                "--max-depth",
                "60",
                "--width",
                "32",
            ][..],
            &line,
        ]
        .concat(),
    );
    assert!(dug.unwrap()["changed"].as_u64().unwrap() > 100);
    let river = [&["water", "river", at, "--reach", "24", "--bed", "2"][..], &line].concat();
    let planned = delvedit(&[&river[..], &["--plan"]].concat()).unwrap();
    assert!(planned["river"]["cells"].as_u64().unwrap() > 50, "{planned}");
    assert!(planned.get("changed").is_none());
    let water = || delvedit(&["check", "heights", at, "1380,800"]).unwrap()[0]["water"].clone();
    assert_eq!(water(), Value::Null, "only planned");
    let set = delvedit(&river).unwrap();
    assert_eq!(set["river"], planned["river"]);
    assert_eq!(water(), set["river"]["level"]);
    let dry = [&["water", "river", at, "--reach", "24", "--dry"][..], &line].concat();
    assert!(delvedit(&dry).unwrap()["changed"].as_u64().unwrap() > 50);
    assert_eq!(water(), Value::Null);
}

#[test]
fn water_fills_a_basin_drains_it_and_undoes_nothing_it_was_refused() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    delvedit(&["lower", at, "--at", "800,800", "--radius", "80", "--height", "30"]).unwrap();
    let filled = delvedit(&[
        "water", "fill", at, "--at", "800,800", "--level", "0", "--kind", "pond",
    ])
    .unwrap();
    assert!(filled["changed"].as_u64().unwrap() > 20, "{filled}");
    let said = delvedit(&["check", "heights", at, "800,800", "2000,2000"]).unwrap();
    assert_eq!(
        (said[0]["water"].clone(), said[1]["water"].clone()),
        (json!(0.0), Value::Null)
    );
    let spill = delvedit(&["water", "fill", at, "--at", "2000,2000", "--level", "50"]).unwrap_err();
    assert!(spill.to_string().contains("spill"), "{spill}");

    let elsewhere = tempfile::tempdir().unwrap();
    let ops = elsewhere.path().join("ops.json");
    std::fs::write(
        &ops,
        r#"[{"op": "drain", "at": [800, 800]}, {"op": "water fill", "at": [800, 800], "level": -2}]"#,
    )
    .unwrap();
    delvedit(&["run", at, ops.to_str().unwrap()]).unwrap();
    let said = delvedit(&["check", "heights", at, "800,800"]).unwrap();
    assert_eq!(said[0]["water"], json!(-2.0), "drained, then filled lower");
    delvedit(&["water", "drain", at, "--at", "800,800"]).unwrap();
    assert_eq!(
        delvedit(&["check", "heights", at, "800,800"]).unwrap()[0]["water"],
        Value::Null
    );
}

#[test]
fn run_exchanges_outlines_and_refuses_a_final_overlap_without_saving() {
    let dir = hills();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.add_zone("Vale", &[[0., 0.], [1024., 0.], [1024., 1024.], [0., 1024.]])
        .unwrap();
    let zone = e.zones()[0].id.clone();
    e.save().unwrap();
    let a = json!([[100., 100.], [200., 100.], [200., 200.], [100., 200.]]);
    let b = json!([[400., 400.], [500., 400.], [500., 500.], [400., 500.]]);
    batch(
        dir.path(),
        json!([
            {"op":"locationAdd","name":"East","id":"east","points":a},
            {"op":"add","table":"locations","record":{"id":"west","name":"West","points":b}}
        ]),
    )
    .unwrap();
    let exchange = json!([
        {"op":"set","table":"locations","id":"east","fields":{"points":b}},
        {"op":"locationSet","id":"west","points":a}
    ]);
    batch(dir.path(), exchange).unwrap();
    let list = || delvedit(&["location", "list", dir.path().to_str().unwrap(), "--zone", &zone]).unwrap();
    let placed = list();
    assert_eq!(placed[0]["points"], b);
    assert_eq!(placed[1]["points"], a);
    assert!(placed[0]["region"].is_array());
    let error=batch(dir.path(),json!([{"op":"raise","at":[800,800],"radius":80,"height":10},{"op":"locationSet","id":"east","points":a}])).unwrap_err();
    assert!(error.to_string().contains("overlaps"));
    let stopped = error.downcast_ref::<super::Stopped>().expect("stopped partway");
    assert!(
        stopped.why.starts_with("saving operations 1 to 2:"),
        "{}",
        stopped.why
    );
    let told: Value = serde_json::from_str(&stopped.done).unwrap();
    assert_eq!(told["unsaved"].as_array().unwrap().len(), 2, "{told}");
    assert_eq!(placed, list());
    assert_eq!(heights_at(dir.path(), &["800,800"]), [json!(10.)]);
}

#[test]
fn run_joins_two_named_cave_points_and_reports_what_remains() {
    let dir = hills();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 200);
        }
    }
    e.save().unwrap();
    let report = delvedit(&[
        "check",
        "entrance",
        dir.path().to_str().unwrap(),
        "--at",
        "800,800",
        "--width",
        "16",
    ])
    .unwrap();
    assert!(
        report["fits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["yaw"] == 270. && v["length"] == 48),
        "facing east, a quarter turn anticlockwise from south"
    );
    let start = json!({"op":"caveEntrance","net":"den","id":"e1","at":[800,800],"yaw":270,"width":16});
    batch(
        dir.path(),
        json!([start,
            {"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"},
            {"op":"cavePassage","from":"e1","to":[840,8,896],"id":"p2"}
        ]),
    )
    .unwrap();
    let before = std::fs::read(dir.path().join("lands/main/caves/den.voxels")).unwrap();
    assert!(
        batch(
            dir.path(),
            json!([{"op":"cavePassage","from":"p1","to":"p2","height":50}])
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read(dir.path().join("lands/main/caves/den.voxels")).unwrap(),
        before
    );
    let joined = batch(dir.path(), json!([{"op":"cavePassage","from":"p1","to":"p2"}])).unwrap();
    assert_eq!(joined["changed"]["joined"], true);
    let air = |x, z| {
        let p = Package::read(dir.path()).unwrap();
        let v = &p.lands["main"].caves.get("den").unwrap().voxels;
        !wanderdelve_ground::baking::Network::of(v)
            .spans_at(x, z)
            .is_empty()
    };
    assert!(air(880., 848.));
    assert!(air(816., 800.));
    let stored = &Package::read(dir.path()).unwrap().lands["main"].records;
    assert_eq!(
        stored.get("cave-entrances", "e1").unwrap()["yaw"],
        90.0,
        "kept as the game turns it"
    );
    let listed = batch(dir.path(), json!([{"op":"caveNetworks"}])).unwrap();
    assert_eq!(listed["changed"][0]["entrances"][0]["yaw"], 270.0);
    let remove = batch(dir.path(), json!([{"op":"caveRemove","id":"e1"}])).unwrap();
    assert!(remove["changed"]["warning"].as_str().unwrap().contains("remain"));
    assert!(air(880., 848.));
    assert!(!air(816., 800.));
}

#[test]
fn cave_operations_take_their_headings_clockwise() {
    use crate::cli::clockwise::cave_op;
    let stamp = cave_op(json!({"op": "caveStamp", "kind": "pillar", "yaw": 90}));
    assert_eq!(stamp["yaw"], 270.0);
    let set = cave_op(json!({"op": "caveSet", "id": "e1", "fields": {"yaw": 45, "width": 20}}));
    assert_eq!(set["fields"], json!({"yaw": 315.0, "width": 20}));
    let rough =
        cave_op(json!({"op": "caveRoughOut", "caverns": [{"id": "hall", "yaw": 30}, {"id": "nook"}]}));
    assert_eq!(
        rough["caverns"],
        json!([{"id": "hall", "yaw": 330.0}, {"id": "nook"}])
    );
    let brush = json!({"op": "caveBrush", "yaw": 90});
    assert_eq!(cave_op(brush.clone()), brush, "a brush has no heading");
}
