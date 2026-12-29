//! Tests of the commands that place things.

use crate::cli_tests::{delvedit, hills};
use serde_json::{Value, json};
use wanderdelve_source::Package;

#[test]
fn object_places_lists_moves_changes_and_removes_objects_by_hand() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let placed = delvedit(&[
        "object",
        "place",
        f,
        "--kind",
        "stock-objects:rock",
        "--at",
        "100,200",
        "--turn",
        "45",
    ])
    .unwrap();
    assert_eq!(placed["at"], json!([100.0, 200.0]));
    assert_eq!(placed["byHand"], true);
    let near = delvedit(&["object", "near", f, "--at", "100,201"]).unwrap();
    assert_eq!(near.as_array().unwrap().len(), 1);
    let moved = delvedit(&[
        "object", "move", f, "--pick", "100,200", "--by", "10,-5", "--up", "1",
    ])
    .unwrap();
    assert_eq!(moved[0]["at"], json!([110.0, 195.0]));
    assert_eq!(moved[0]["lift"], 1.0);
    let changed = delvedit(&[
        "object",
        "change",
        f,
        "--pick",
        "110,195",
        r#"{"settings": {"text": "Hi"}}"#,
    ])
    .unwrap();
    assert!(changed[0]["id"].as_str().unwrap().starts_with("obj"));
    assert!(
        delvedit(&["object", "remove", f, "--pick", "0,0"]).is_err(),
        "nothing there"
    );
    assert_eq!(
        delvedit(&["object", "remove", f, "--pick", "110,195"]).unwrap()["count"],
        1
    );
    let read = Package::read(dir.path()).unwrap();
    assert!(read.lands["main"].placements.is_empty());
}

#[test]
fn object_change_sets_a_signs_words_and_colors() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let kind = json!({"collection": "signs", "pieces": [{"type": "box", "size": [6, 2, 2], "at": [0, 1, 0],
        "turn": [0, 0, 0], "color": 0, "texts": [{"name": "name", "text": "INN", "ink": "0",
        "face": "0,0,1", "at": [0.5, 0.5], "size": [4, 1]}]}]});
    let sign = delvedit(&[
        "object-kind",
        "add",
        f,
        "--name",
        "Sign",
        "--fields",
        &kind.to_string(),
    ])
    .unwrap();
    let place = |kind: &str, at: &str| delvedit(&["object", "place", f, "--kind", kind, "--at", at]).unwrap();
    assert!(place(sign["id"].as_str().unwrap(), "100,200").get("id").is_none());
    place("stock-objects:bvill015", "300,200");
    let change = |at: &str, settings: Value| {
        let change = json!({ "settings": settings }).to_string();
        delvedit(&["object", "change", f, "--pick", at, &change])
    };
    let guild = json!({"texts": {"name": "GUILD"}, "colors": ["#aa2020"]});
    let changed = change("100,200", guild.clone()).unwrap();
    assert!(changed[0]["id"].as_str().unwrap().starts_with("obj"));
    assert_eq!(changed[0]["settings"], guild);
    let why = |at: &str, settings: Value| change(at, settings).unwrap_err().to_string();
    let said = why("100,200", json!({"texts": {"sign": "GUILD"}}));
    assert!(said.contains("no sign called sign: it has name"), "{said}");
    let said = why("300,200", json!({"texts": {"name": "GUILD"}}));
    assert!(said.contains("isn't among the packages read"), "{said}");
    assert!(why("100,200", json!({"texts": {"name": 3}})).contains("texts"));
    assert!(why("100,200", json!({"colors": ["red"]})).contains("colors"));
    let gone = change("100,200", json!({"texts": null, "colors": null})).unwrap();
    assert!(gone[0].get("settings").is_none());
}

#[test]
fn an_object_is_placed_and_changed_tilted_and_spun_its_spin_clockwise() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[&args[..2], &[f], &args[2..]].concat());
    let place = [
        "object",
        "place",
        "--kind",
        "stock-objects:rock",
        "--at",
        "100,200",
    ];
    let placed = run(&[&place[..], &["--tilt", "-20", "--spin", "30"]].concat()).unwrap();
    assert_eq!((&placed["tilt"], &placed["spin"]), (&json!(-20.0), &json!(30.0)));
    let kept = || {
        Package::read(dir.path()).unwrap().lands["main"]
            .placements
            .all()
            .next()
            .unwrap()
            .clone()
    };
    assert_eq!(
        (kept().tilt, kept().spin),
        (-20.0, 330.0),
        "kept counterclockwise"
    );

    let moved = run(&["object", "move", "--pick", "100,200", "--turn", "45"]).unwrap();
    assert_eq!(
        (&moved[0]["tilt"], &moved[0]["spin"]),
        (&json!(-20.0), &json!(30.0)),
        "turning leaves them"
    );
    let changed = run(&[
        "object",
        "change",
        "--pick",
        "100,200",
        r#"{"tilt": 15.5, "spin": 90}"#,
    ])
    .unwrap();
    assert_eq!(
        (&changed[0]["tilt"], &changed[0]["spin"]),
        (&json!(15.5), &json!(90.0))
    );
    assert_eq!((kept().tilt, kept().spin), (15.5, 270.0));
    let refused = run(&["object", "change", "--pick", "100,200", r#"{"tilt": 200}"#]).unwrap_err();
    assert!(refused.to_string().contains("tilt"), "{refused}");
    let upright = run(&[
        "object",
        "change",
        "--pick",
        "100,200",
        r#"{"tilt": 0, "spin": 0}"#,
    ])
    .unwrap();
    assert!(
        upright[0].get("tilt").is_none() && upright[0].get("spin").is_none(),
        "left out at 0"
    );
}

#[test]
fn a_repeating_object_is_placed_and_changed_by_its_segments() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[&args[..2], &[f], &args[2..]].concat());
    let placed = run(&[
        "object",
        "place",
        "--kind",
        "stock-objects:rock",
        "--at",
        "100,200",
        "--segments",
        "12",
    ])
    .unwrap();
    assert_eq!(placed["segments"], 12);
    let changed = run(&["object", "change", "--pick", "100,200", r#"{"segments": 1}"#]).unwrap();
    assert!(changed[0].get("segments").is_none(), "left out at 1");
    let refused = run(&["object", "change", "--pick", "100,200", r#"{"segments": 300}"#]).unwrap_err();
    assert!(refused.to_string().contains("segments"), "{refused}");
}

/// Every turn the commands take and print goes clockwise from above, whichever way the Land keeps
/// it: a structure's that way, an object's, a slab's, a unit's and an arrival's the other.
#[test]
fn turns_go_clockwise_from_above_for_everything_placed() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let shark = json!({"id": "shark", "name": "Shark", "water": "aquatic"});
    package
        .records
        .insert("creatures", "shark", shark.as_object().unwrap().clone())
        .unwrap();
    package.write(dir.path()).unwrap();
    let f = dir.path().to_str().unwrap();
    let run = |args: &[&str]| delvedit(&[&args[..2], &[f], &args[2..]].concat()).unwrap();
    let placed = run(&[
        "object",
        "place",
        "--kind",
        "stock-objects:rock",
        "--at",
        "100,200",
        "--turn",
        "90",
    ]);
    assert_eq!(placed["turn"], 90.0);
    let moved = run(&["object", "move", "--pick", "100,200", "--turn", "45"]);
    assert_eq!(moved[0]["turn"], 135.0);
    assert_eq!(run(&["object", "near", "--at", "100,200"])[0]["turn"], 135.0);
    let floor = r#"{"shape": "floor", "a": [100, 20, 100], "b": [120, 20, 110], "yaw": 30}"#;
    let slab = run(&["slab", "draw", "--shape", floor, "--surface", "stone"]);
    assert_eq!(slab[0]["turn"][0], 30.0);
    let id = slab[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        run(&["slab", "move", "--id", &id, "--turn", "15"])[0]["turn"][0],
        45.0
    );
    let unit = run(&[
        "unit",
        "place",
        "--creature",
        "shark",
        "--at",
        "300,300",
        "--yaw",
        "90",
    ]);
    assert_eq!(unit["yaw"], 90.0);
    let unit_id = unit["id"].as_str().unwrap().to_string();
    assert_eq!(
        run(&["unit", "move", "--id", &unit_id, "--turn", "90"])[0]["yaw"],
        180.0
    );
    let arrival = run(&["arrival", "add", "--at", "50,50", "--yaw", "1.5"]);
    assert_eq!(arrival["yaw"], 1.5);
    let land = &Package::read(dir.path()).unwrap().lands["main"];
    let kept = land.placements.all().next().unwrap();
    assert_eq!(kept.turn, 225.0, "an object's turn is kept counterclockwise");
    let slab = land.records.of("slabs").next().unwrap().1;
    assert_eq!(slab["turn"][0], -45.0);
    let shark = land.records.of("spawns").next().unwrap().1;
    assert_eq!(shark["yaw"], 180.0);
    let gate = land.records.of("arrivals").next().unwrap().1;
    let kept = gate["yaw"].as_f64().unwrap().rem_euclid(std::f64::consts::TAU);
    assert!((kept - (std::f64::consts::TAU - 1.5)).abs() < 1e-9, "{kept}");
}

#[test]
fn structure_places_finds_moves_upgrades_and_removes_structures() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let records = dir.path().join("records/structures");
    std::fs::create_dir_all(&records).unwrap();
    let mut cottage = file["structures"]["cottage"].clone();
    cottage["id"] = json!("cott0002");
    std::fs::write(records.join("cott0002.json"), cottage.to_string()).unwrap();
    cottage["id"] = json!("cott0001");
    cottage["revisionOf"] = json!("cott0002");
    cottage["revision"] = json!(1);
    std::fs::write(records.join("cott0001.json"), cottage.to_string()).unwrap();
    assert_eq!(
        delvedit(&["structure", "library", f]).unwrap()[0]["tiles"],
        json!([{"name": cottage["name"], "structures": ["cott0002"]}]),
        "the latest version only"
    );
    let placed = delvedit(&[
        "structure",
        "place",
        f,
        "--structure",
        "cott0001",
        "--at",
        "100,200",
    ])
    .unwrap();
    assert_eq!(placed["placed"]["at"], json!([100.0, 10.0, 200.0]));
    assert_eq!(placed["objectsInside"], json!([]));
    let id = placed["placed"]["id"].as_str().unwrap().to_string();
    let clash = [
        "structure",
        "place",
        f,
        "--structure",
        "cott0002",
        "--at",
        "110,210",
    ];
    assert!(delvedit(&clash).is_err(), "overlapping");
    let near = delvedit(&["structure", "near", f, "--at", "100,201"]).unwrap();
    assert_eq!(near[0]["id"], id.as_str());
    let covering = delvedit(&["structure", "near", f, "--at", "110,210", "--covering"]).unwrap();
    assert_eq!(covering.as_array().unwrap().len(), 1);
    let moved = delvedit(&[
        "structure",
        "move",
        f,
        "--id",
        &id,
        "--by",
        "10,-5",
        "--up",
        "1",
        "--turn",
        "90",
    ])
    .unwrap();
    assert_eq!(moved[0]["at"], json!([110.0, 11.0, 195.0]));
    assert_eq!(moved[0]["turn"], 90.0);
    let up = delvedit(&["structure", "upgrade", f, "--id", &id]).unwrap();
    assert_eq!(up[0]["structure"], "cott0002");
    assert_eq!(
        delvedit(&["structure", "inside", f, "--id", &id]).unwrap(),
        json!([])
    );
    assert!(delvedit(&["structure", "remove", f, "--id", "nothing0"]).is_err());
    assert_eq!(
        delvedit(&["structure", "remove", f, "--id", &id]).unwrap()["count"],
        1
    );
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].records.of("placed-structures").count(), 0);
}

#[test]
fn template_saves_what_is_picked_lists_it_and_stamps_it() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    for at in ["100,100", "116,100"] {
        delvedit(&["object", "place", f, "--kind", "stock-objects:rock", "--at", at]).unwrap();
    }
    let saved = delvedit(&[
        "template",
        "save",
        f,
        "--name",
        "Rocks",
        "--collection",
        "wild",
        "--pick",
        "100,100",
        "--pick",
        "116,100",
    ])
    .unwrap();
    let id = saved["id"].as_str().unwrap().to_string();
    let listed = delvedit(&["template", "list", f]).unwrap();
    assert_eq!(listed[0]["id"], id.as_str());
    assert_eq!(listed[0]["collection"], "wild");
    let stamped = delvedit(&[
        "template",
        "stamp",
        f,
        "--template",
        &id,
        "--at",
        "300,300",
        "--turn",
        "90",
    ])
    .unwrap();
    assert_eq!(stamped["at"], json!([300.0, 10.0, 300.0]));
    assert_eq!(stamped["objects"].as_array().unwrap().len(), 2);
    assert!(
        delvedit(&["template", "save", f, "--name", "None"]).is_err(),
        "nothing picked"
    );
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].placements.all().count(), 4);
}

#[test]
fn slab_draws_moves_changes_and_removes_slabs() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let deck =
        r#"{"shape": "polygon", "points": [[100, 100], [120, 100], [120, 110], [100, 110]], "top": 20}"#;
    let drawn = delvedit(&["slab", "draw", f, "--shape", deck, "--surface", "floorboards"]).unwrap();
    let id = drawn[0]["id"].as_str().unwrap().to_string();
    assert_eq!(drawn[0]["at"][1], 20.0);
    let at: Vec<f64> = serde_json::from_value(drawn[0]["at"].clone()).unwrap();
    let bad = [
        "slab",
        "draw",
        f,
        "--shape",
        deck,
        "--surface",
        r##"{"color": "#fff"}"##,
    ];
    assert!(delvedit(&bad).is_err(), "no such surface");
    let stairs = r#"{"shape": "stairs", "a": [100, 10, 90], "b": [106, 10, 90], "run": 10, "rise": 9}"#;
    let flight = delvedit(&["slab", "draw", f, "--shape", stairs, "--surface", "stone"]).unwrap();
    assert_eq!(flight[0]["kind"], "stairs");
    let near = delvedit(&["slab", "near", f, "--at", "100,100"]).unwrap();
    assert_eq!(near[0]["id"], id.as_str());
    let over = delvedit(&["slab", "near", f, "--at", "110,105", "--over"]).unwrap();
    assert_eq!(over[0]["id"], id.as_str());
    let moved = delvedit(&["slab", "move", f, "--id", &id, "--by", "0,-5", "--up", "1"]).unwrap();
    assert_eq!(moved[0]["at"], json!([at[0], 21.0, at[2] - 5.0]));
    let changed = delvedit(&[
        "slab",
        "change",
        f,
        "--id",
        &id,
        "--thickness",
        "2",
        "--turn",
        "10,0,0",
    ])
    .unwrap();
    assert_eq!(changed[0]["thickness"], 2.0);
    assert_eq!(changed[0]["turn"], json!([10.0, 0.0, 0.0]));
    let flight_id = flight[0]["id"].as_str().unwrap();
    assert_eq!(
        delvedit(&["slab", "remove", f, "--id", &id, "--id", flight_id]).unwrap()["count"],
        2
    );
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].records.of("slabs").count(), 0);
}

#[test]
fn unit_places_lists_checks_moves_changes_and_removes_units() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let shark = json!({"id": "shark", "name": "Shark", "water": "aquatic"});
    let Value::Object(shark) = shark else {
        unreachable!()
    };
    package.records.insert("creatures", "shark", shark).unwrap();
    package.write(dir.path()).unwrap();
    let f = dir.path().to_str().unwrap();
    let kinds = delvedit(&["unit", "kinds", f]).unwrap();
    assert_eq!(kinds[0]["id"], "shark");
    let placed = delvedit(&[
        "unit",
        "place",
        f,
        "--creature",
        "shark",
        "--at",
        "100,100",
        "--yaw",
        "45",
    ])
    .unwrap();
    let id = placed["id"].as_str().unwrap().to_string();
    assert_eq!(placed["at"], json!([100.0, null, 100.0]));
    assert!(delvedit(&["unit", "place", f, "--creature", "eel", "--at", "100,100"]).is_err());
    let listed = delvedit(&["unit", "list", f, "--text", "shark"]).unwrap();
    assert_eq!(listed[0]["id"], id.as_str());
    assert_eq!(delvedit(&["unit", "list", f, "--npcs"]).unwrap(), json!([]));
    assert_eq!(
        delvedit(&["unit", "near", f, "--at", "105,100"]).unwrap()[0]["id"],
        id.as_str()
    );
    let checked = delvedit(&["unit", "check", f]).unwrap();
    assert_eq!(checked[0]["problems"][0]["code"], "landed");
    let moved = delvedit(&["unit", "move", f, "--id", &id, "--by", "10,-5"]).unwrap();
    assert_eq!(moved[0]["at"], json!([110.0, null, 95.0]));
    let set = r#"{"levels": [3, 4], "pack": "pod"}"#;
    let changed = delvedit(&["unit", "change", f, "--id", &id, "--set", set]).unwrap();
    assert_eq!(changed[0]["levels"], json!([3, 4]));
    assert!(delvedit(&["unit", "change", f, "--id", &id, "--set", r#"{"title": "Sir"}"#]).is_err());
    let named = delvedit(&[
        "unit",
        "place",
        f,
        "--creature",
        "shark",
        "--at",
        "200,100",
        "--name",
        "Old Jaws",
    ])
    .unwrap();
    assert_eq!(
        named["name"], "Old Jaws",
        "a placed creature takes a name of its own"
    );
    let other = named["id"].as_str().unwrap().to_string();
    assert_eq!(
        delvedit(&["unit", "remove", f, "--id", &id, "--id", &other]).unwrap()["count"],
        2
    );
    assert_eq!(delvedit(&["unit", "list", f]).unwrap(), json!([]));
}

#[test]
fn spawn_area_adds_changes_scatters_and_removes_areas() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let Value::Object(wolf) = json!({"id": "wolf", "name": "Wolf"}) else {
        unreachable!()
    };
    package.records.insert("creatures", "wolf", wolf).unwrap();
    package.write(dir.path()).unwrap();
    let f = dir.path().to_str().unwrap();
    let points = "[[0, 0], [300, 0], [300, 300], [0, 300]]";
    let spawns = r#"[{"creature": "wolf", "density": 10, "levels": [1, 2]}]"#;
    let added = delvedit(&[
        "spawn-area",
        "add",
        f,
        "--points",
        points,
        "--spawns",
        spawns,
        "--refill",
    ])
    .unwrap();
    let id = added["area"]["id"].as_str().unwrap().to_string();
    let count = added["mobs"].as_array().unwrap().len();
    assert!(count > 0 && added["area"]["refill"] == true);
    let listed = delvedit(&["spawn-area", "list", f]).unwrap();
    assert_eq!(listed[0]["mobs"], count);
    let changed = delvedit(&[
        "spawn-area",
        "change",
        f,
        "--id",
        &id,
        "--set",
        r#"{"refill": null}"#,
    ])
    .unwrap();
    assert!(changed.get("refill").is_none());
    let again = delvedit(&["spawn-area", "scatter", f, "--id", &id, "--seed", "3"]).unwrap();
    assert_eq!(again.as_array().unwrap().len(), count);
    delvedit(&["spawn-area", "remove", f, "--id", &id, "--keep-mobs"]).unwrap();
    assert_eq!(delvedit(&["spawn-area", "list", f]).unwrap(), json!([]));
    assert_eq!(
        delvedit(&["unit", "list", f]).unwrap().as_array().unwrap().len(),
        count
    );
}

#[test]
fn graveyard_adds_changes_lists_and_removes_graveyards() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let g = delvedit(&["graveyard", "add", f, "--name", "Glen", "--at", "100,200"]).unwrap();
    let id = g["id"].as_str().unwrap().to_string();
    let moved = delvedit(&["graveyard", "change", f, "--id", &id, "--at", "110,-0"]).unwrap();
    assert_eq!(moved["at"], json!([110.0, 0.0]));
    assert_eq!(delvedit(&["graveyard", "list", f]).unwrap()[0]["name"], "Glen");
    delvedit(&["graveyard", "remove", f, "--id", &id]).unwrap();
    assert_eq!(delvedit(&["graveyard", "list", f]).unwrap(), json!([]));
}

#[test]
fn arrival_adds_changes_lists_and_removes_arrivals() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let a = delvedit(&[
        "arrival", "add", f, "--name", "Gate", "--at", "100,200", "--yaw", "1.5",
    ])
    .unwrap();
    let id = a["id"].as_str().unwrap().to_string();
    delvedit(&["arrival", "add", f, "--at", "50,50"]).unwrap();
    let turned = delvedit(&["arrival", "change", f, "--id", &id, "--yaw", "0.5"]).unwrap();
    assert_eq!(
        (turned["yaw"].as_f64(), turned["at"].clone()),
        (Some(0.5), json!([100.0, 200.0]))
    );
    assert_eq!(
        delvedit(&["arrival", "list", f])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    delvedit(&["arrival", "remove", f, "--id", &id]).unwrap();
    assert_eq!(
        delvedit(&["arrival", "list", f])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn loot_lists_tables_and_items() {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let Value::Object(chest) = json!({"id": "chest", "name": "Chest"}) else {
        unreachable!()
    };
    let Value::Object(bread) = json!({"id": "bread", "name": "Bread"}) else {
        unreachable!()
    };
    package.records.insert("loot-tables", "chest", chest).unwrap();
    package.records.insert("items", "food/bread", bread).unwrap();
    package.write(dir.path()).unwrap();
    let f = dir.path().to_str().unwrap();
    assert_eq!(
        delvedit(&["loot", "tables", f]).unwrap(),
        json!([{"id": "chest", "name": "Chest"}])
    );
    assert_eq!(
        delvedit(&["loot", "items", f, "--like", "bre"]).unwrap()[0]["id"],
        "food/bread"
    );
}
