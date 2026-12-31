//! Tests of the commands that only look.

use super::{Cli, run};
use crate::cli_tests::{delvedit, hills, package, test_packages};
use clap::Parser;
use serde_json::{Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

#[test]
fn get_lists_the_kinds_the_package_and_its_lands_hold() {
    let dir = package(&["east", "west"]);
    let at = dir.path().to_str().unwrap();
    assert_eq!(
        delvedit(&["get", at]).unwrap(),
        json!({"records": ["items"], "lands": {"east": ["zones"], "west": ["zones"]}})
    );
}

#[test]
fn get_gives_a_kinds_ids_a_record_or_the_manifest() {
    let dir = package(&["main"]);
    let at = dir.path().to_str().unwrap();
    assert_eq!(delvedit(&["get", at, "items"]).unwrap(), json!(["pebble"]));
    assert_eq!(
        delvedit(&["get", at, "items", "pebble"]).unwrap()["name"],
        "Pebble"
    );
    assert_eq!(delvedit(&["get", at, "package"]).unwrap()["slug"], "hills");
    let missing = delvedit(&["get", at, "items", "boulder"]).unwrap_err();
    assert!(missing.to_string().contains("no items boulder"), "{missing}");
}

#[test]
fn get_reads_a_lands_records_and_settings_naming_it_when_there_are_more() {
    let dir = package(&["east", "west"]);
    let at = dir.path().to_str().unwrap();
    assert_eq!(
        delvedit(&["get", at, "zones", "--land", "west"]).unwrap(),
        json!(["vale"])
    );
    assert_eq!(
        delvedit(&["get", at, "land", "--land", "west"]).unwrap()["name"],
        "The west"
    );
    let unnamed = delvedit(&["get", at, "land"]).unwrap_err();
    assert!(unnamed.to_string().contains("more than one Land"), "{unnamed}");
    assert!(delvedit(&["get", at, "land", "--land", "north"]).is_err());

    let one = package(&["main"]);
    assert_eq!(
        delvedit(&["get", one.path().to_str().unwrap(), "land"]).unwrap()["name"],
        "The main"
    );
}

#[test]
fn a_folder_that_isnt_a_package_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let refused = delvedit(&["get", dir.path().to_str().unwrap()]).unwrap_err();
    assert!(refused.to_string().contains("isn't a package"), "{refused}");
}

#[test]
fn validate_gives_the_compactors_problems_and_says_the_package_is_wanting() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("loose", "Loose"));
    let table = json!({"id": "pocket", "name": "Pocket", "bands": [{"from": 1, "pools": [{"chance": 1, "items": ["marble"]}]}]});
    package
        .records
        .insert("loot-tables", "pocket", table.as_object().unwrap().clone())
        .unwrap();
    package.write(dir.path()).unwrap();
    let packages = tempfile::tempdir().unwrap();
    let at = dir.path().to_str().unwrap();
    let cli = Cli::try_parse_from([
        "delvedit",
        "validate",
        at,
        "--packages",
        packages.path().to_str().unwrap(),
    ])
    .unwrap();
    let printed = run(cli).unwrap();
    let problems: Value = serde_json::from_str(&printed.text).unwrap();
    let expected = wanderdelve_server::compact::compact(dir.path(), packages.path()).problems;
    assert!(expected.iter().any(|p| p.contains("marble")), "{expected:?}");
    assert_eq!(problems, json!({ "problems": expected }));
    assert!(printed.wanting);
}

#[test]
fn validate_finds_nothing_wrong_with_a_whole_package() {
    let packages = tempfile::tempdir().unwrap();
    let cli = Cli::try_parse_from([
        "delvedit",
        "validate",
        wanderdelve_source::testing::folder()
            .join("stock-audio")
            .to_str()
            .unwrap(),
        "--packages",
        packages.path().to_str().unwrap(),
    ])
    .unwrap();
    let printed = run(cli).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&printed.text).unwrap(),
        json!({ "problems": [] })
    );
    assert!(!printed.wanting);
}

#[test]
fn render_refuses_a_land_the_package_hasnt_and_views_that_dont_read() {
    let dir = package(&["main"]);
    let at = dir.path().to_str().unwrap();
    let views = dir.path().join("views.json");
    std::fs::write(&views, r#"[{"at": [1]}]"#).unwrap();
    let out = dir.path().join("out");
    let (views, out) = (views.to_str().unwrap(), out.to_str().unwrap());
    let unknown = delvedit(&["render", at, views, "--out", out, "--land", "north"]).unwrap_err();
    assert!(unknown.to_string().contains("no Land north"), "{unknown}");
    let unread = delvedit(&["render", at, views, "--out", out]).unwrap_err();
    assert!(unread.to_string().contains("view 1 needs at"), "{unread}");
    let sized = delvedit(&["render", at, views, "--out", out, "--size", "wide"]).unwrap_err();
    assert!(sized.to_string().contains("WIDTHxHEIGHT"), "{sized}");
    let caves = delvedit(&["render", at, views, "--out", out, "--caves", "blocks"]).unwrap_err();
    assert!(caves.to_string().contains("walkable"), "{caves}");
    let floors = delvedit(&["render", at, views, "--out", out, "--caves", "walkable"]).unwrap_err();
    assert!(floors.to_string().contains("view 1 needs at"), "{floors}");
}

#[test]
#[cfg(unix)]
#[ignore = "needs a GPU"]
fn render_draws_each_view_of_the_land_into_a_picture() {
    let out = tempfile::tempdir().unwrap();
    let views = out.path().join("views.json");
    std::fs::write(
        &views,
        r#"[{"name": "over", "at": [100, 100], "above": 400, "tilt": -30}, {"at": [200, 50, 200]}]"#,
    )
    .unwrap();
    let fixture = wanderdelve_source::testing::fixture_path();
    let packages = test_packages(out.path());
    let drawn = delvedit(&[
        "render",
        fixture.to_str().unwrap(),
        views.to_str().unwrap(),
        "--out",
        out.path().join("pictures").to_str().unwrap(),
        "--size",
        "64x32",
        "--packages",
        packages.to_str().unwrap(),
    ])
    .unwrap();
    let files: Vec<std::path::PathBuf> = serde_json::from_value(drawn).unwrap();
    assert_eq!(
        files
            .iter()
            .map(|f| f.file_name().unwrap().to_str().unwrap())
            .collect::<Vec<_>>(),
        ["over.png", "view-02.png"]
    );
    let picture = image::open(&files[0]).unwrap();
    assert_eq!((picture.width(), picture.height()), (64, 32));
}

#[test]
#[cfg(unix)]
fn render_stands_the_lands_people_and_creatures_where_they_spawn() {
    let dir = tempfile::tempdir().unwrap();
    let packages = test_packages(dir.path());
    let fixture = wanderdelve_source::testing::fixture_path();
    let world = wanderdelve_world::World::open_among(&fixture, &packages).unwrap();
    let figures = super::looking::placed_figures(&world, "main").unwrap();
    let mut feet: Vec<[i64; 2]> = figures
        .iter()
        .map(|f| [f.foot[0].round() as i64, f.foot[2].round() as i64])
        .collect();
    feet.sort();
    let mut spawned: Vec<[i64; 2]> = world
        .placed
        .iter()
        .filter(|p| p.continent == "main")
        .map(|p| [p.at.0[0].round() as i64, p.at.0[2].round() as i64])
        .collect();
    spawned.sort();
    assert_eq!(spawned.len(), 4, "the fixture's goblins and wolf");
    assert_eq!(feet, spawned);
    assert!(
        super::looking::placed_figures(&world, "nowhere")
            .unwrap()
            .is_empty()
    );
}

#[test]
#[cfg(unix)]
fn render_stands_an_instanced_land_s_creatures_on_it_and_refuses_a_land_there_isnt() {
    let dir = hills();
    // Its goblin's a person, drawn from the test person models.
    wanderdelve_source::testing::depend_on_stock_models(dir.path());
    let mut package = Package::read(dir.path()).unwrap();
    let Value::Object(goblin) = json!({"id": "goblin", "name": "Goblin"}) else {
        unreachable!()
    };
    package.records.insert("creatures", "goblin", goblin).unwrap();
    package.write(dir.path()).unwrap();
    crate::testing::instanced_saved(dir.path(), "cellar");
    let f = dir.path().to_str().unwrap();
    let place = ["unit", "place", f, "--land", "cellar", "--creature", "goblin"];
    delvedit(&[&place[..], &["--at", "10,20", "--y", "0"]].concat()).unwrap();
    let packages = test_packages(dir.path());
    let world = wanderdelve_world::World::open_among(dir.path(), &packages).unwrap();
    let figures = super::looking::placed_figures(&world, "cellar").unwrap();
    let feet: Vec<[i64; 2]> = figures
        .iter()
        .map(|f| [f.foot[0].round() as i64, f.foot[2].round() as i64])
        .collect();
    assert_eq!(feet, [[10, 20]]);

    let views = dir.path().join("views.json");
    std::fs::write(&views, r#"[{"at": [0, 0, 0]}]"#).unwrap();
    let out = dir.path().join("out");
    let (views, out, packages) = (
        views.to_str().unwrap(),
        out.to_str().unwrap(),
        packages.to_str().unwrap(),
    );
    let render = ["render", f, views, "--out", out, "--packages", packages];
    let nope = delvedit(&[&render[..], &["--land", "attic"]].concat()).unwrap_err();
    assert!(nope.to_string().contains("attic"), "{nope}");
}

#[test]
fn picture_refuses_what_it_cant_draw() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let out = dir.path().join("out.png");
    let out = out.to_str().unwrap();
    let nope = delvedit(&["picture", at, "object:nope", "--out", out]).unwrap_err();
    assert!(nope.to_string().contains("nope"), "{nope}");
    for (args, why) in [
        (&["barrel"][..], "isn't object:"),
        (&["object:a", "--tilt", "90"], "-89 to 89"),
        (&["object:a", "--zoom", "0"], "0.05 to 50"),
        (&["object:a", "--angles", "0"], "1..=36"),
        (&["object:a", "--ref", "none.png"], "none.png"),
    ] {
        let said = delvedit(&[&["picture", at], args, &["--out", out]].concat()).unwrap_err();
        assert!(said.to_string().contains(why), "{said}");
    }
    assert!(!std::path::Path::new(out).exists());
}

#[test]
fn sheet_refuses_a_collection_with_nothing_in_it() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let out = dir.path().join("sheets/none.jpg");
    let said = delvedit(&["sheet", at, "nowhere", "--out", out.to_str().unwrap()]).unwrap_err();
    assert!(
        said.to_string().contains("no objects in collection nowhere"),
        "{said}"
    );
    let rows = delvedit(&[
        "sheet",
        at,
        "nowhere",
        "--rows",
        "0",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap_err();
    assert!(rows.to_string().contains("1..=40"), "{rows}");
    assert!(!dir.path().join("sheets").exists());
}

#[test]
#[cfg(unix)]
#[ignore = "needs a GPU"]
fn picture_draws_whats_asked_for_beside_a_reference() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let mut c = crate::catalog::Catalog::open(dir.path()).unwrap();
    let fields = json!({"palette": [{"color": "#ff0000"}], "pieces": [
        {"type": "box", "at": [0, 1, 0], "turn": [0, 0, 0], "size": [2, 2, 2], "color": 0}]});
    let made = c
        .add_definition(
            crate::catalog_definitions::Definition::Object,
            "Block",
            fields.as_object().unwrap(),
        )
        .unwrap();
    c.save().unwrap();
    let block = format!("object:{}", made["id"].as_str().unwrap());
    let reference = dir.path().join("ref.png");
    image::RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 255, 255]))
        .save(&reference)
        .unwrap();
    let out = dir.path().join("pictures/block.png");
    let said = delvedit(&[
        "picture",
        at,
        &block,
        "--out",
        out.to_str().unwrap(),
        "--size",
        "64x48",
        "--angles",
        "2",
        "--ref",
        reference.to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(
        said["subjects"],
        json!([{ "subject": block, "feet": [2.0, 2.0, 2.0] }])
    );
    let picture = image::open(&out).unwrap().to_rgba8();
    assert_eq!(json!([picture.width(), picture.height()]), said["size"]);
    assert_eq!(picture.dimensions(), (64 * 2 + 4 * 2 + 48, 48));
    let at = |x| picture.get_pixel(x, 24).0;
    for x in [32, 100] {
        assert!(at(x)[0] > at(x)[1] + 60, "the block at {x}: {:?}", at(x));
    }
    assert_eq!(at(160), [0, 0, 255, 255]);
}

#[test]
fn map_draws_an_area_of_the_land_and_says_its_heights() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground
        .insert(0, 0, wanderdelve_source::land::Chunk::flat(40));
    for (gx, gz) in [(5, 5), (6, 5), (5, 6), (6, 6)] {
        land.ground.set_height(gx, gz, 400);
    }
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let out = dir.path().join("map.png");
    let at = dir.path().to_str().unwrap();
    let said = delvedit(&[
        "map",
        at,
        "--from",
        "0,0",
        "--to",
        "160,80",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(said["size"], json!([20, 10]));
    assert_eq!(said["lowest"], json!(10.0));
    assert!(said["highest"].as_f64().unwrap() > 50.0);
    let picture = image::open(&out).unwrap();
    assert_eq!((picture.width(), picture.height()), (20, 10));

    let backwards = delvedit(&[
        "map",
        at,
        "--from",
        "160,80",
        "--to",
        "0,0",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap_err();
    assert!(backwards.to_string().contains("east and south"), "{backwards}");
    let west = delvedit(&[
        "map",
        at,
        "--from",
        "-80,-80",
        "--to",
        "8,8",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(
        west["size"],
        json!([11, 11]),
        "a corner west and north of the origin is fine"
    );
}

#[test]
#[cfg(unix)]
fn details_lists_what_is_near_a_point_nearest_first() {
    let dir = tempfile::tempdir().unwrap();
    let packages = test_packages(dir.path());
    let fixture = wanderdelve_source::testing::fixture_path();
    let (fixture, packages) = (fixture.to_str().unwrap(), packages.to_str().unwrap());
    let whole = delvedit(&[
        "details",
        fixture,
        "--at",
        "0,0",
        "--radius",
        "5280",
        "--packages",
        packages,
    ])
    .unwrap();
    assert_eq!(whole["land"], "main");
    assert!(whole["ground"]["height"].is_number(), "{}", whole["ground"]);
    const PLACED: [&str; 4] = ["things", "creatures", "slabs", "cave_entrances"];
    for key in PLACED.iter().chain(&["records"]) {
        let distances: Vec<f64> = whole[*key]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["distance"].as_f64().unwrap())
            .collect();
        assert!(
            distances.windows(2).all(|w| w[0] <= w[1]),
            "{key} nearest first: {distances:?}"
        );
        assert!(distances.iter().all(|&d| d <= 5280.0), "{key} within the radius");
    }

    // Round the first thing found, a small circle holds it and nothing farther than its radius.
    let first = PLACED
        .iter()
        .find_map(|k| whole[*k].as_array().unwrap().first().cloned())
        .expect("something near");
    let spot = format!("{},{}", first["at"][0], first["at"][2]);
    let near = delvedit(&[
        "details",
        fixture,
        "--at",
        &spot,
        "--radius",
        "20",
        "--packages",
        packages,
    ])
    .unwrap();
    let all: Vec<&Value> = PLACED.iter().flat_map(|k| near[*k].as_array().unwrap()).collect();
    assert!(!all.is_empty());
    assert!(all.iter().all(|t| t["distance"].as_f64().unwrap() <= 20.0));
}

#[test]
fn details_looks_no_farther_than_a_mile() {
    let dir = package(&["main"]);
    let too_far = delvedit(&[
        "details",
        dir.path().to_str().unwrap(),
        "--at",
        "0,0",
        "--radius",
        "6000",
    ])
    .unwrap_err();
    assert!(too_far.to_string().contains("a mile"), "{too_far}");
}

#[test]
fn lights_lists_those_that_look_like_another_over_the_land_or_round_a_point() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let mut last = String::new();
    for k in 0..9 {
        let fields = json!({"pieces": [{"type": "box", "at": [0, 4, 0], "turn": [0, 0, 0], "size": [1, 8, 1], "color": 0}],
            "light": {"at": [0, 7, 0], "color": format!("#{k}0aa11"), "strength": 1.0 - f64::from(k) * 0.05, "radius": 20}});
        let (name, fields) = (format!("Lamp {k}"), fields.to_string());
        let made = delvedit(&["object-kind", "add", f, "--name", &name, "--fields", &fields]).unwrap();
        last = format!("hills:{}", made["id"].as_str().unwrap());
        let at = format!("{},100", 100 + k * 3);
        delvedit(&["object", "place", f, "--kind", &last, "--at", &at]).unwrap();
    }
    let packages = dir.path().to_str().unwrap();
    let said = delvedit(&["lights", f, "--packages", packages]).unwrap();
    assert_eq!((&said["land"], &said["lights"]), (&json!("main"), &json!(9)));
    let crowded = said["crowded"].as_array().unwrap();
    assert_eq!(crowded.len(), 1, "{said}");
    assert_eq!(crowded[0]["object"], json!(last));
    assert_eq!(crowded[0]["structure"], Value::Null);
    assert_eq!(crowded[0]["caveMouth"], false);
    assert_eq!(crowded[0]["at"], json!([124.0, 17.0, 100.0]));
    assert_eq!(
        (&crowded[0]["color"], &crowded[0]["kinds"]),
        (&json!("#80aa11"), &json!(9))
    );
    let round = |at: &str, radius: &str| {
        delvedit(&[
            "lights",
            f,
            "--at",
            at,
            "--radius",
            radius,
            "--packages",
            packages,
        ])
    };
    let far = round("2000,2000", "100").unwrap();
    assert_eq!((&far["lights"], &far["crowded"]), (&json!(0), &json!([])));
    assert_eq!(round("124,100", "2").unwrap()["crowded"], said["crowded"]);
    assert!(round("0,0", "6000").unwrap_err().to_string().contains("a mile"));
}

#[test]
fn lights_finds_none_on_a_land_with_no_ground() {
    let dir = package(&["main"]);
    let f = dir.path().to_str().unwrap();
    let said = delvedit(&["lights", f]).unwrap();
    assert_eq!(said, json!({"land": "main", "lights": 0, "crowded": []}));
}

#[test]
fn walk_gives_the_way_and_wants_one() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let walk = ["walk", at, "--from", "100,100", "--to", "900,100"];
    let way = delvedit(&walk).unwrap();
    assert_eq!(
        (&way["state"], &way["way"]["ft"]),
        (&json!("found"), &json!(800.0))
    );
    let short = [walk.as_slice(), &["--most", "500"]].concat();
    let none = delvedit(&short).unwrap();
    assert_eq!((&none["state"], &none["way"]), (&json!("none"), &Value::Null));
}

#[test]
fn review_and_check_ready_list_whats_wrong_with_a_zone() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let mut add = vec!["zone", "add", at, "--name", "Vale"];
    for p in ["0,0", "900,0", "900,900", "0,900"] {
        add.extend(["--point", p]);
    }
    delvedit(&add).unwrap();
    let ready = delvedit(&["check", "ready", at]).unwrap();
    assert_eq!(ready["notReady"][0]["why"], "nolocations");
    let zone = ready["notReady"][0]["id"].as_str().unwrap();
    let review = delvedit(&["review", at, "--zone", zone]).unwrap();
    assert_eq!(review["problems"]["hubs"], json!([]));
    assert_eq!(review["problems"]["rewards"][0]["why"], "noreward");
    let shown = delvedit(&["review", at, "--zone", zone, "--show"]).unwrap();
    assert_eq!(shown, json!({"zone": zone, "hubs": [], "mobs": []}));
}

#[test]
fn review_says_how_professions_level_and_sources_where_recipes_come_from() {
    use crate::recipe_sources::tests::{trader, world};
    let (dir, _) = world(&[trader(&["vial"])]);
    let at = dir.path().to_str().unwrap();
    let said = delvedit(&["review", at, "--zone", "vale", "--professions"]).unwrap();
    assert_eq!(said["skills"], json!([20, 30]));
    let brewing = &said["professions"][0];
    // The spare brew, learned at 1, still gives skill at 20.
    let runs = json!([{"skills": [20, 20], "ease": "yellow"}, {"skills": [21, 30], "ease": "red"}]);
    assert_eq!(brewing["runs"], runs);
    assert_eq!(said["problems"][0]["id"], "brewing");
    let all = delvedit(&["profession", "sources", at]).unwrap();
    let brewing = delvedit(&["profession", "sources", at, "--name", "brewing"]).unwrap();
    assert_eq!(all, brewing, "the rest have no recipes");
    assert!(
        all.as_array()
            .unwrap()
            .iter()
            .any(|r| r["missing"][0] == "Sage: no points spawn Sage")
    );
    assert!(delvedit(&["profession", "sources", at, "--name", "nope"]).is_err());
}

#[test]
fn map_draws_how_water_drains_when_asked() {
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
    let out = dir.path().join("flow.png");
    let said = delvedit(&[
        "map",
        at,
        "--from",
        "0,0",
        "--to",
        "4000,4000",
        "--ft-per-px",
        "16",
        "--out",
        out.to_str().unwrap(),
        "--flow",
    ])
    .unwrap();
    assert!(said["basins"].is_u64(), "{said}");
    assert!(said["pits"].is_u64(), "{said}");
    assert!(out.exists());
    let plain = delvedit(&[
        "map",
        at,
        "--from",
        "0,0",
        "--to",
        "400,400",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap();
    assert!(plain.get("basins").is_none(), "{plain}");
}

#[test]
fn check_says_heights_and_finds_ground_too_steep_to_walk() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let flat = delvedit(&["check", "steepness", at, "--at", "800,800", "--radius", "100"]).unwrap();
    assert_eq!(
        (flat["too_steep"].clone(), flat["steepest"].clone()),
        (json!(0), Value::Null)
    );
    delvedit(&["raise", at, "--at", "800,800", "--radius", "40", "--height", "60"]).unwrap();
    let steep = delvedit(&["check", "steepness", at, "--at", "800,800", "--radius", "100"]).unwrap();
    let cells = steep["cells"].as_array().unwrap();
    assert!(!cells.is_empty() && steep["too_steep"].as_u64().unwrap() as usize == cells.len());
    assert!(cells.iter().all(|c| c["degrees"].as_f64().unwrap() > 50.0));
    assert_eq!(steep["steepest"], cells[0]["degrees"]);

    let said = delvedit(&["check", "heights", at, "800,800", "-8,0"]).unwrap();
    assert_eq!(
        said,
        json!([{"at": [800.0, 800.0], "height": 70.0, "water": null}, {"at": [-8.0, 0.0], "height": null, "water": null}])
    );
}

#[test]
fn check_profile_says_how_the_ground_climbs_along_a_line() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let profile = |from: &str, to: &str, step: &str| {
        delvedit(&["check", "profile", at, "--from", from, "--to", to, "--step", step])
    };
    let flat = profile("600,800", "1000,800", "100").unwrap();
    assert_eq!(
        (&flat["length"], &flat["steepest"], &flat["walls"]),
        (&json!(400.0), &json!(0.0), &json!([]))
    );
    assert_eq!(flat["percent"]["under 5"], json!(100.0));
    assert_eq!(flat["points"].as_array().unwrap().len(), 5);
    assert_eq!(
        flat["points"][0],
        json!({"ft": 0.0, "height": 10.0, "slope": null, "water": null})
    );

    // 20 ft up over 80 is 14°, and the line's end counts though it's no whole step.
    delvedit(&[
        "ramp",
        at,
        "--from",
        "800,800",
        "--to",
        "880,800",
        "--width",
        "200",
        "--to-height",
        "30",
    ])
    .unwrap();
    let climb = profile("800,800", "900,800", "16").unwrap();
    let points = climb["points"].as_array().unwrap();
    assert_eq!(points[1]["slope"], json!(14.0));
    assert_eq!(points.last().unwrap()["ft"], json!(100.0));

    // A wall is one run of steps, however many it takes.
    delvedit(&[
        "raise",
        at,
        "--at",
        "1600,1600",
        "--radius",
        "40",
        "--height",
        "120",
    ])
    .unwrap();
    let wall = profile("1560,1600", "1600,1600", "8").unwrap();
    assert_eq!(wall["walls"].as_array().unwrap().len(), 1, "{wall}");

    // Past the ground there's no height, and a line has to be worth measuring.
    assert_eq!(
        profile("-80,0", "0,0", "16").unwrap()["points"][0]["height"],
        Value::Null
    );
    for (to, step, why) in [
        ("1000,800", "4", "8 ft or more"),
        ("610,800", "16", "shorter than its step"),
        ("90000,800", "8", "longer --step"),
    ] {
        let refused = profile("600,800", to, step).unwrap_err().to_string();
        assert!(refused.contains(why), "{refused}");
    }
}

#[test]
fn plans_include_names_and_sight_checks_every_pair_in_both_directions() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.add_zone("Vale", &[[0., 0.], [1024., 0.], [1024., 1024.], [0., 1024.]])
        .unwrap();
    let zone = e.zones()[0].id.clone();
    for (name, x) in [("East", 128.), ("Center", 384.), ("West", 640.), ("Away", 1500.)] {
        e.add_pin(
            "hubs",
            name,
            [x, 256.],
            json!({"type":"town"}).as_object().unwrap(),
        )
        .unwrap();
    }
    e.add_pin("camps", "Camp", [320., 512.], &Default::default())
        .unwrap();
    e.set_height((20, 32), 80);
    e.save().unwrap();
    let mut p = Package::read(dir.path()).unwrap();
    p.lands
        .get_mut("main")
        .unwrap()
        .records
        .insert(
            "forces",
            &format!("{zone}/wind"),
            json!({"name":"Wind","loci":[[200,700]],"strokes":[[[200,700],[500,700]]]})
                .as_object()
                .unwrap()
                .clone(),
        )
        .unwrap();
    p.write(dir.path()).unwrap();
    let check =
        || run(Cli::try_parse_from(["delvedit", "check", "hubs", f, "--zone", &zone]).unwrap()).unwrap();
    let printed = check();
    assert!(printed.wanting);
    let report: Value = serde_json::from_str(&printed.text).unwrap();
    assert_eq!(report["checked"], 3);
    let seen = report["visible"].as_array().unwrap();
    assert_eq!(seen.len(), 3);
    assert!(
        seen.iter()
            .any(|p| p["distance"] == 512. && p["forward"] != p["reverse"])
    );
    let out = dir.path().join("plan.png");
    let info = delvedit(&[
        "map",
        f,
        "--plan",
        "--zone",
        &zone,
        "--ft-per-px",
        "4",
        "--out",
        out.to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(info["plan"]["hubs"], 3);
    assert_eq!(info["plan"]["forces"], 1);
    assert_eq!(info["plan"]["camps"], 1);
    assert!(
        image::open(out)
            .unwrap()
            .to_rgba8()
            .pixels()
            .any(|p| p.0 == [116, 254, 234, 255])
    );
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    for x in [30, 60] {
        e.set_height((x, 32), 200);
    }
    e.save().unwrap();
    assert!(!check().wanting);
}
