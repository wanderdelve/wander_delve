//! Tests of the commands for a Land's layout.

use crate::cli_tests::{delvedit, hills};
use serde_json::{Value, json};

#[test]
fn road_routes_changes_checks_levels_and_removes_roads() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let out = delvedit(&[
        "road", "route", f, "--pin", "100,100", "--pin", "400,150", "--kind", "footpath",
    ])
    .unwrap();
    let id = out["road"]["id"].as_str().unwrap().to_string();
    assert_eq!(out["road"]["kind"], "footpath");
    assert!(out["routed"]["length"].as_f64().unwrap() >= 300.0);
    let changed = delvedit(&[
        "road", "change", f, "--id", &id, "--kind", "trail", "--width", "5",
    ])
    .unwrap();
    assert_eq!(changed["points"][0][2], 5.0);
    assert_eq!(delvedit(&["road", "list", f]).unwrap()[0]["kind"], "trail");
    let check = delvedit(&["road", "check", f]).unwrap();
    assert_eq!(check[0]["id"], json!(id));
    assert!(check[0]["trouble"].is_array());
    assert!(
        delvedit(&["road", "level", f, "--at", "200,120", "--radius", "40"]).unwrap()["corners"].is_number()
    );
    delvedit(&["road", "remove", f, "--id", &id]).unwrap();
    assert_eq!(delvedit(&["road", "list", f]).unwrap(), json!([]));
}

#[test]
fn zone_adds_changes_checks_and_removes_zones() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let square = [
        "--point",
        "0,0",
        "--point",
        "1000,0",
        "--point",
        "1000,1000",
        "--point",
        "0,1000",
    ];
    let mut args = vec!["zone", "add", f, "--name", "Glen"];
    args.extend(square);
    let glen = delvedit(&args).unwrap();
    let id = glen["zone"]["id"].as_str().unwrap().to_string();
    let changed = delvedit(&[
        "zone",
        "change",
        f,
        "--id",
        &id,
        "--levels",
        "3,6",
        "--group-size",
        "2",
        "--beyond",
        r#"[{"from": [0, 0], "to": [1000, 0], "label": "the sea"}]"#,
    ])
    .unwrap();
    assert_eq!(changed["zone"]["levels"], json!([3, 6]));
    assert_eq!(changed["zone"]["beyond"][0]["label"], "the sea");
    assert_eq!(delvedit(&["zone", "list", f]).unwrap()[0]["groupSize"], 2);
    for wrong in ["1.9,3", "-1,5", "4"] {
        let levels = format!("--levels={wrong}");
        assert!(delvedit(&["zone", "change", f, "--id", &id, &levels]).is_err());
    }
    let check = delvedit(&["zone", "check", f, "--id", &id]).unwrap();
    assert_eq!(check["guidance"]["word"], "passage");
    assert_eq!(delvedit(&["zone", "strays", f]).unwrap(), json!([]));
    delvedit(&["zone", "change", f, "--id", &id, "--levels", "hubs"]).unwrap();
    assert!(delvedit(&["zone", "list", f]).unwrap()[0].get("levels").is_none());
    let score = |s: &str| delvedit(&["zone", "change", f, "--id", &id, "--score", s]);
    assert_eq!(
        score("stock-audio:green-vale").unwrap()["zone"]["score"],
        "stock-audio:green-vale"
    );
    assert!(score("Green Vale").is_err());
    assert!(score("").unwrap()["zone"].get("score").is_none());
    delvedit(&["zone", "remove", f, "--id", &id]).unwrap();
    assert_eq!(delvedit(&["zone", "list", f]).unwrap(), json!([]));
}

#[test]
fn location_and_region_draw_locations_and_edit_their_regions() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let pts = |x: i32, z: i32, side: i32| {
        [(x, z), (x + side, z), (x + side, z + side), (x, z + side)]
            .iter()
            .flat_map(|(a, b)| ["--point".to_string(), format!("{a},{b}")])
            .collect::<Vec<_>>()
    };
    let run = |head: &[&str], tail: Vec<String>| {
        let mut args: Vec<String> = head.iter().map(|s| s.to_string()).collect();
        args.extend(tail);
        delvedit(&args.iter().map(String::as_str).collect::<Vec<_>>()).unwrap()
    };
    let zone = run(&["zone", "add", f, "--name", "Glen"], pts(0, 0, 1200));
    let zone = zone["zone"]["id"].as_str().unwrap().to_string();
    let inn = run(&["location", "add", f, "--name", "Inn"], pts(150, 550, 100));
    let mill = run(&["location", "add", f, "--name", "Mill"], pts(950, 550, 100));
    let id = mill["id"].as_str().unwrap().to_string();
    assert!(inn["region"].is_array());
    let regions = delvedit(&["region", "grow", f, "--zone", &zone]).unwrap();
    assert_eq!(regions.as_object().unwrap().len(), 2);
    assert!(
        delvedit(&[
            "region", "move", f, "--zone", &zone, "--from", "1,1", "--to", "2,2"
        ])
        .is_err()
    );
    delvedit(&["region", "keep", f, "--zone", &zone, "--keep", "true"]).unwrap();
    assert_eq!(
        delvedit(&["zone", "list", f]).unwrap()[0]["regionsProtected"],
        true
    );
    delvedit(&["region", "keep", f, "--zone", &zone, "--keep", "false"]).unwrap();
    let renamed = delvedit(&["location", "change", f, "--id", &id, "--name", "Old Mill"]).unwrap();
    assert_eq!(renamed["name"], "Old Mill");
    let change = ["location", "change", f, "--id", &id];
    let music = ["--score", "none", "--region-score", "stock-audio:green-vale"];
    let scored = delvedit(&[&change[..], &music[..]].concat()).unwrap();
    assert_eq!(
        (&scored["score"], &scored["regionScore"]),
        (&json!("none"), &json!("stock-audio:green-vale"))
    );
    assert_eq!(scored["region"], renamed["region"]);
    delvedit(&["location", "remove", f, "--id", &id]).unwrap();
    assert_eq!(
        delvedit(&["location", "list", f])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn route_puts_takes_and_bends_the_way_between_hubs() {
    let (dir, _) = crate::questing::tests::open();
    let at = dir.path().to_str().unwrap();
    let route = |what: &str, args: &[&str]| {
        delvedit(&[&["route", what, at, "--zone", "vale"], args].concat()).unwrap()
    };
    route("put", &["--hub", "ford"]);
    assert_eq!(route("put", &["--hub", "mill"])["hubs"], json!(["mill", "ford"]));
    let bent = route("bend", &["--from", "mill", "--point", "800,900"]);
    assert_eq!(bent["legs"][0]["points"], json!([[800.0, 900.0]]));
    let turned = route("put", &["--hub", "mill", "--after", "ford"]);
    assert_eq!(
        (&turned["hubs"], &turned["legs"]),
        (&json!(["ford", "mill"]), &Value::Null)
    );
    route("take", &["--hub", "ford"]);
    assert_eq!(route("take", &["--hub", "mill"]), Value::Null);
}

#[test]
fn pin_and_route_sketch_hubs_camps_and_routes() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let hub = |name: &str, at: &str| {
        delvedit(&[
            "pin",
            "add",
            f,
            "--kind",
            "hubs",
            "--name",
            name,
            "--at",
            at,
            "--fields",
            r#"{"type": "town"}"#,
        ])
        .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (a, b) = (hub("A", "100,100"), hub("B", "400,400"));
    let camp = delvedit(&[
        "pin", "add", f, "--kind", "camps", "--name", "Mine", "--at", "300,100",
    ])
    .unwrap();
    let camp = camp["id"].as_str().unwrap().to_string();
    let shown = delvedit(&[
        "pin", "change", f, "--kind", "camps", "--id", &camp, "--shown", "true",
    ])
    .unwrap();
    assert_eq!(shown["shown"], true);
    assert_eq!(
        delvedit(&["pin", "list", f, "--kind", "camps"]).unwrap()[0]["onMap"],
        true
    );
    let mut args = vec!["zone", "add", f, "--name", "Glen"];
    args.extend([
        "--point",
        "0,0",
        "--point",
        "1000,0",
        "--point",
        "1000,1000",
        "--point",
        "0,1000",
    ]);
    let zone = delvedit(&args).unwrap()["zone"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let route = delvedit(&["route", "set", f, "--zone", &zone, "--hub", &a, "--hub", &b]).unwrap();
    assert_eq!(route["hubs"], json!([a, b]));
    assert_eq!(
        delvedit(&["route", "list", f]).unwrap().as_array().unwrap().len(),
        1
    );
    delvedit(&["route", "remove", f, "--zone", &zone]).unwrap();
    delvedit(&["pin", "remove", f, "--kind", "hubs", "--id", &a]).unwrap();
    assert_eq!(
        delvedit(&["pin", "list", f, "--kind", "hubs"])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn area_draws_lists_changes_and_removes_areas() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let square = [
        "--point", "0,0", "--point", "100,0", "--point", "100,100", "--point", "0,100",
    ];
    let add = [&["area", "add", f, "--notes", "The inn."][..], &square[..]].concat();
    let a = delvedit(&add).unwrap();
    let id = a["id"].as_str().unwrap();
    assert_eq!(a["notes"], "The inn.");
    let changed = delvedit(&["area", "change", f, "--id", id, "--notes", ""]).unwrap();
    assert_eq!((changed.get("notes"), &changed["points"]), (None, &a["points"]));
    let moved = [&["area", "change", f, "--id", id][..], &square[..6]].concat();
    assert_eq!(delvedit(&moved).unwrap()["points"].as_array().unwrap().len(), 3);
    assert!(
        delvedit(&["area", "change", f, "--id", id]).is_err(),
        "nothing to change"
    );
    let listed = delvedit(&["area", "list", f, "--at", "90,10"]).unwrap();
    assert_eq!(
        (&listed[0]["area"]["id"], &listed[0]["namedBy"]),
        (&a["id"], &json!([]))
    );
    assert_eq!(
        delvedit(&["area", "list", f, "--at", "500,10"]).unwrap(),
        json!([])
    );
    delvedit(&["area", "remove", f, "--id", id]).unwrap();
    assert_eq!(delvedit(&["area", "list", f]).unwrap(), json!([]));
}

#[test]
fn worn_draws_lists_changes_and_removes_worn_ground() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let w = delvedit(&[
        "worn", "add", f, "--point", "0,0", "--point", "64,0", "--point", "64,64",
    ])
    .unwrap();
    let id = w["id"].as_str().unwrap();
    assert_eq!(w["surface"], "earth");
    let change = |more: &[&str]| delvedit(&[&["worn", "change", f, "--id", id][..], more].concat());
    assert_eq!(
        change(&["--surface", "cobbles"]).unwrap()["outline"],
        w["outline"]
    );
    let moved = change(&["--point", "8,0", "--point", "64,0", "--point", "64,64"]).unwrap();
    assert_eq!(
        (&moved["surface"], &moved["outline"][0]),
        (&json!("cobbles"), &json!([8.0, 0.0]))
    );
    assert!(change(&[]).is_err(), "nothing to change");
    assert_eq!(delvedit(&["worn", "list", f]).unwrap(), json!([moved]));
    delvedit(&["worn", "remove", f, "--id", id]).unwrap();
    assert_eq!(delvedit(&["worn", "list", f]).unwrap(), json!([]));
}
