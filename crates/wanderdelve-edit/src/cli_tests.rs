use clap::Parser;
use serde_json::{Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

use crate::cli::{Cli, run};

/// A package's source in a temp dir: an item, and Lands `lands`, each with a zone and settings.
fn package(lands: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let record = |v: Value| v.as_object().unwrap().clone();
    package
        .records
        .insert(
            "items",
            "pebble",
            record(json!({"id": "pebble", "name": "Pebble"})),
        )
        .unwrap();
    for key in lands {
        let mut land = Land::new(key).unwrap();
        land.settings.insert("name".into(), json!(format!("The {key}")));
        land.records
            .insert("zones", "vale", record(json!({"id": "vale", "name": "Vale"})))
            .unwrap();
        package.lands.insert(key.to_string(), land);
    }
    package.write(dir.path()).unwrap();
    dir
}

/// What delvedit prints for `args`, read as JSON.
fn delvedit(args: &[&str]) -> anyhow::Result<Value> {
    let cli = Cli::try_parse_from(std::iter::once("delvedit").chain(args.iter().copied()))?;
    Ok(serde_json::from_str(&run(cli)?.text)?)
}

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
            .join("stock-sounds")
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

/// The test set and the stock packages, in one folder in `dir`.
#[cfg(unix)]
fn test_packages(dir: &std::path::Path) -> std::path::PathBuf {
    let packages = dir.join("packages");
    std::fs::create_dir(&packages).unwrap();
    for from in [
        wanderdelve_source::testing::folder(),
        wanderdelve_source::testing::stock_folder(),
    ] {
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_dir() {
                std::os::unix::fs::symlink(entry.path(), packages.join(entry.file_name())).unwrap();
            }
        }
    }
    packages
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

/// A package's source in a temp dir with one Land, `main`: a chunk of ground flat at 10 ft.
pub(crate) fn hills() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground
        .insert(0, 0, wanderdelve_source::land::Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    dir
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
fn force_adds_changes_rubs_out_and_removes_a_zones_forces() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    let mut add = vec!["zone", "add", at, "--name", "Vale"];
    for p in ["0,0", "900,0", "900,900", "0,900"] {
        add.extend(["--point", p]);
    }
    let zone = delvedit(&add).unwrap();
    let zone = zone["zone"]["id"].as_str().unwrap();
    let fields = r#"{"strokes": [[[0, 0], [100, 0]]], "notes": "Hungry."}"#;
    let add = [
        "force", "add", at, "--zone", zone, "--name", "Wolves", "--fields", fields,
    ];
    let wolves = delvedit(&add).unwrap();
    let id = wolves["id"].as_str().unwrap();
    let change = |fields: &str| delvedit(&["force", "change", at, "--id", id, "--fields", fields]);
    let changed = change(r#"{"loci": [[10, 20]], "notes": null}"#).unwrap();
    assert_eq!(
        (&changed["loci"], &changed["notes"]),
        (&json!([[10.0, 20.0]]), &Value::Null)
    );
    assert!(change(r#"{"id": "other"}"#).is_err() && change(r#"{"color": "red"}"#).is_err());
    let rubbed = delvedit(&["force", "erase", at, "--at", "100,0", "--radius", "40"]).unwrap();
    assert_eq!(rubbed, json!({"changed": [id]}));
    let list = delvedit(&["force", "list", at, "--zone", zone]).unwrap();
    assert_eq!(list[0]["strokes"], json!([[[0.0, 0.0], [60.0, 0.0]]]));
    assert!(delvedit(&["force", "list", at, "--zone", "nope"]).is_err());
    delvedit(&["force", "remove", at, "--id", id]).unwrap();
    assert_eq!(delvedit(&["force", "list", at]).unwrap(), json!([]));
}

#[test]
fn quest_and_npc_plans_are_made_and_placed() {
    let (dir, _) = crate::questing::tests::open();
    let at = dir.path().to_str().unwrap();
    let run = |cmd: &str, what: &str, args: &[&str]| delvedit(&[&[cmd, what, at], args].concat());
    let quests = |what: &str, args: &[&str]| run("quest-plan", what, args);
    let line = quests("add-line", &["--zone", "vale", "--name", "The flood"]).unwrap();
    let line = line["key"].as_str().unwrap();
    let add = ["--zone", "vale", "--name", "Flour", "--line", line];
    let flour = quests("add", &add).unwrap();
    let flour = flour["id"].as_str().unwrap();
    let giver = [
        "--id",
        &format!("quests/{flour}"),
        "--fields",
        r#"{"giver": "Ada"}"#,
    ];
    run("note", "change", &giver).unwrap();
    quests("move", &["--id", flour]).unwrap();
    quests("move", &["--id", flour, "--line", line, "--index", "0"]).unwrap();
    assert_eq!(quests("make", &["--id", flour]).unwrap()["giver"], "ada");
    let linked = quests("link", &["--hub", "mill", "--near"]).unwrap();
    assert_eq!(linked, json!({"hub": "mill", "quests": [flour]}));
    quests("link", &["--id", flour]).unwrap();
    assert!(quests("link", &[]).is_err() && quests("link", &["--hub", "mill"]).is_err());
    let list = quests("list", &["--zone", "vale"]).unwrap();
    assert_eq!(list["lines"][0]["quests"], json!([flour]));
    let plan = &list["quests"][0];
    assert_eq!(
        (&plan["made"], &plan["hub"], &plan["line"]),
        (&json!(true), &json!("mill"), &json!(line))
    );
    quests("remove", &["--id", flour]).unwrap();
    quests("remove-line", &["--line", line]).unwrap();

    let bo = run("npc-plan", "add", &["--zone", "vale", "--name", "Bo"]).unwrap();
    let bo = bo["id"].as_str().unwrap();
    let place = ["--id", bo, "--npc", "miller", "--at", "700,500", "--y", "40"];
    assert_eq!(
        run("npc-plan", "place", &place).unwrap()["at"],
        json!([700.0, 40.0, 500.0])
    );
    let npcs = run("npc-plan", "list", &["--zone", "vale"]).unwrap();
    assert!(npcs.as_array().unwrap().iter().all(|n| n["placed"] == true));
}

/// The ground's heights at points of the Land in `dir`, as `check heights` says them.
fn heights_at(dir: &std::path::Path, points: &[&str]) -> Vec<Value> {
    let mut args = vec!["check", "heights", dir.to_str().unwrap()];
    args.extend(points);
    delvedit(&args)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["height"].clone())
        .collect()
}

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
        r#"[{"op": "drain", "at": [800, 800]}, {"op": "fill", "at": [800, 800], "level": -2}]"#,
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
fn biome_paint_and_bake_change_the_lands_cells_and_say_how_many() {
    let (dir, installed) = crate::surface_tests::package();
    let hills = dir.path().join("hills");
    let (hills, installed) = (hills.to_str().unwrap(), installed.to_str().unwrap());
    let baked = delvedit(&["biome", "bake", hills, "--packages", installed]).unwrap();
    assert_eq!(
        baked["changed"], 0,
        "reading a Land that listed no biomes worked its cells out"
    );
    let list = std::fs::read_to_string(dir.path().join("hills/lands/main/biomes.json")).unwrap();
    assert!(list.contains("bio:grass"), "and saving listed them: {list}");
    let circle = ["--at", "2048,2048", "--radius", "300", "--packages", installed];
    let mut args = vec!["biome", "paint", hills, "--biome", "bio:woods", "--sparse"];
    args.extend(circle);
    assert!(delvedit(&args).unwrap()["painted"].as_u64().unwrap() > 60);
    let mut args = vec!["biome", "paint", hills, "--erase", "--slope", "0,10"];
    args.extend(circle);
    assert!(delvedit(&args).unwrap()["painted"].as_u64().unwrap() > 60);
    let fill = [
        "biome",
        "paint",
        hills,
        "--biome",
        "bio:crag",
        "--fill",
        "100,100",
        "--packages",
        installed,
    ];
    assert_eq!(delvedit(&fill).unwrap()["painted"], 64 * 64);
    let mut both = vec![
        "biome", "paint", hills, "--biome", "bio:crag", "--fill", "1,1", "--area", "1,1",
    ];
    both.extend(["--packages", installed]);
    assert!(delvedit(&both).is_err(), "one shape at a time");
    let none = [
        "biome",
        "paint",
        hills,
        "--biome",
        "bio:crag",
        "--packages",
        installed,
    ];
    assert!(delvedit(&none).is_err(), "no shape");
    let near = [
        "biome",
        "paint",
        hills,
        "--biome",
        "bio:crag",
        "--near-water",
        "5",
        "--far-from-water",
        "9",
    ];
    assert!(delvedit(&near).is_err());
}

#[test]
fn climate_shows_sets_picks_and_draws_areas() {
    let (dir, installed) = crate::surface_tests::package();
    let hills = dir.path().join("hills");
    let (hills, installed) = (hills.to_str().unwrap(), installed.to_str().unwrap());
    let on = |args: &[&str]| {
        let mut all: Vec<&str> = args.to_vec();
        all.extend([hills, "--packages", installed]);
        delvedit(&all)
    };
    let shown = on(&["climate", "show"]).unwrap();
    assert_eq!(shown["climate"], "temperate");
    assert_eq!(shown["picks"]["temperate"]["flat"]["biome"], "bio:grass");
    assert_eq!(
        shown["picks"]["cold"]["steep"],
        json!({"biome": null, "fits": []})
    );
    on(&["climate", "set", "--climate", "cold"]).unwrap();
    on(&[
        "climate",
        "pick",
        "--climate",
        "cold",
        "--kind",
        "steep",
        "--biome",
        "bio:crag",
    ])
    .unwrap();
    assert!(
        on(&[
            "climate",
            "pick",
            "--climate",
            "cold",
            "--kind",
            "wet",
            "--biome",
            "bio:moss"
        ])
        .is_err()
    );
    let made = on(&[
        "climate",
        "area",
        "--climate",
        "hot",
        "--area",
        "0,0",
        "--area",
        "900,0",
        "--area",
        "0,900",
    ]);
    let id = made.unwrap()["id"].as_str().unwrap().to_string();
    let shown = on(&["climate", "show"]).unwrap();
    assert_eq!(shown["climate"], "cold");
    assert_eq!(shown["picks"]["cold"]["steep"]["biome"], "bio:crag");
    assert_eq!(shown["areas"][0]["id"], id.as_str());
    assert_eq!(shown["areas"][0]["points"][1], json!([900.0, 0.0]));
    on(&["climate", "remove", "--id", &id]).unwrap();
    assert!(on(&["climate", "remove", "--id", &id]).is_err());
    assert_eq!(on(&["climate", "show"]).unwrap()["areas"], json!([]));
}

#[test]
fn paint_paints_a_look_and_erases_it_and_says_how_many_tiles() {
    let (dir, installed) = crate::surface_tests::package();
    let hills = dir.path().join("hills");
    let (hills, installed) = (hills.to_str().unwrap(), installed.to_str().unwrap());
    let circle = ["--at", "1300,1300", "--radius", "100", "--packages", installed];
    let mut args = vec!["paint", hills, "--look", "rock", "--strength", "0.5"];
    args.extend(circle);
    assert_eq!(delvedit(&args).unwrap()["changed"], 1);
    let read = Package::read(std::path::Path::new(hills)).unwrap();
    assert_ne!(
        read.lands["main"].ground.paint(20, 20).unwrap().paint.looks[0],
        0xFFFF
    );
    let mut args = vec!["paint", hills, "--erase", "--fade", "0"];
    args.extend(circle);
    assert_eq!(delvedit(&args).unwrap()["changed"], 1);
    let read = Package::read(std::path::Path::new(hills)).unwrap();
    assert!(read.lands["main"].ground.paint(20, 20).unwrap().is_none());
    let mut args = vec!["paint", hills, "--look", "nothing"];
    args.extend(circle);
    assert!(
        delvedit(&args)
            .unwrap_err()
            .to_string()
            .contains("no look nothing")
    );
    let shapeless = ["paint", hills, "--look", "rock", "--packages", installed];
    assert!(delvedit(&shapeless).is_err());
}

#[test]
fn fill_grows_a_biomes_scatters_and_clear_scatter_takes_them_away() {
    let (dir, installed) = crate::surface_tests::package();
    crate::growing_tests::objects(&installed);
    let hills = dir.path().join("hills");
    let (hills, installed) = (hills.to_str().unwrap(), installed.to_str().unwrap());
    let paint = [
        "biome",
        "paint",
        hills,
        "--biome",
        "bio:woods",
        "--fill",
        "10,10",
        "--packages",
        installed,
    ];
    delvedit(&paint).unwrap();
    let fill = [
        "fill",
        hills,
        "--biome-at",
        "2000,2000",
        "--seed",
        "3",
        "--packages",
        installed,
    ];
    let out = delvedit(&fill).unwrap();
    let placed = out["placed"].as_u64().unwrap();
    assert!(placed > 1000, "{out}");
    assert_eq!(
        delvedit(&fill).unwrap()["cleared"],
        placed,
        "the same again in its place"
    );
    let read = Package::read(std::path::Path::new(hills)).unwrap();
    assert_eq!(read.lands["main"].placements.len() as u64, placed);
    let clear = [
        "clear-scatter",
        hills,
        "--at",
        "2000,2000",
        "--radius",
        "300",
        "--trees-only",
        "--packages",
        installed,
    ];
    assert!(delvedit(&clear).unwrap()["count"].as_u64().unwrap() > 10);
    let neither = ["fill", hills, "--packages", installed];
    assert!(delvedit(&neither).is_err());
}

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
    assert_eq!(delvedit(&["unit", "remove", f, "--id", &id]).unwrap()["count"], 1);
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
fn gather_lists_removes_and_clears_points() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let listed = delvedit(&["gather", "list", f]).unwrap();
    assert_eq!(listed, json!({"points": [], "targets": []}));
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
    let cleared = delvedit(&["gather", "clear", f, "--profession", "herbalism", "--zone", &zone]).unwrap();
    assert_eq!(cleared["removed"], 0);
    assert!(delvedit(&["gather", "remove", f, "--id", "nopoint1"]).is_err());
}

#[test]
fn item_and_loot_table_edit_a_package_s_items() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let staff = delvedit(&[
        "item",
        "add",
        f,
        "--name",
        "Oak Staff",
        "--fields",
        r#"{"slot": "twoHand", "itemLevel": 200}"#,
    ])
    .unwrap();
    assert_eq!(
        (staff["id"].as_str(), staff["weaponType"].as_str()),
        (Some("oak-staff"), Some("greatsword"))
    );
    let shown = delvedit(&["item", "show", f, "--id", "oak-staff"]).unwrap();
    assert_eq!(shown["budget"]["mode"], "guided");
    let guided = delvedit(&[
        "item",
        "guide",
        f,
        "--id",
        "oak-staff",
        "--primary",
        "intellect",
        "--secondary",
        "masteryRating",
    ]);
    assert!(guided.unwrap()["intellect"].as_f64().unwrap() > 0.0);
    delvedit(&[
        "item",
        "change",
        f,
        "--id",
        "oak-staff",
        "--fields",
        r#"{"stats": {"intellect": 900}}"#,
    ])
    .unwrap();
    assert!(
        delvedit(&["item", "fit", f, "--id", "oak-staff"]).unwrap()["intellect"]
            .as_f64()
            .unwrap()
            < 900.0
    );
    let table = r#"{"bands": [{"from": 1, "gold": 2, "pools": [{"chance": 1, "items": ["oak-staff"]}]}]}"#;
    delvedit(&["loot-table", "put", f, "--id", "box", "--table", table]).unwrap();
    assert_eq!(delvedit(&["loot-table", "list", f]).unwrap()[0]["id"], "box");
    assert!(delvedit(&["item", "remove", f, "--id", "oak-staff"]).is_err());
    delvedit(&["item", "remove", f, "--id", "oak-staff", "--anyway"]).unwrap();
    delvedit(&["loot-table", "remove", f, "--id", "box"]).unwrap();
    assert!(
        delvedit(&["item", "list", f])
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["id"] != "oak-staff")
    );
}

#[test]
fn dialogue_edits_lines_choices_and_openings() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["dialogue", "add", f]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let line = delvedit(&[
        "dialogue",
        "add-line",
        f,
        "--id",
        &id,
        "--text",
        "Back again?",
        "--at",
        "0,300",
    ])
    .unwrap();
    let line = line["line"].as_str().unwrap().to_string();
    delvedit(&[
        "dialogue",
        "add-choice",
        f,
        "--id",
        &id,
        "--line",
        "hello",
        "--text",
        "Again?",
        "--to",
        &line,
    ])
    .unwrap();
    delvedit(&[
        "dialogue",
        "change-choice",
        f,
        "--id",
        &id,
        "--line",
        "hello",
        "--choice",
        "2",
        "--when",
        r#"{"inLog": ["q1"]}"#,
    ])
    .unwrap();
    delvedit(&[
        "dialogue",
        "opening",
        f,
        "--id",
        &id,
        "--line",
        &line,
        "--when",
        r#"{"finished": ["q1"]}"#,
    ])
    .unwrap();
    let shown = delvedit(&["dialogue", "show", f, "--id", &id]).unwrap();
    assert_eq!(shown["dialogue"]["openings"][0]["line"], json!(line));
    assert_eq!(shown["problems"].as_array().unwrap().len(), 2, "no quest q1");
    delvedit(&[
        "dialogue",
        "move-choice",
        f,
        "--id",
        &id,
        "--line",
        "hello",
        "--choice",
        "2",
    ])
    .unwrap();
    delvedit(&["dialogue", "remove-line", f, "--id", &id, "--line", &line]).unwrap();
    assert!(
        delvedit(&["dialogue", "show", f, "--id", &id]).unwrap()["problems"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    delvedit(&["dialogue", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn faction_adds_changes_and_removes_factions() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["faction", "add", f, "--name", "Lamplighters"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let changed = delvedit(&[
        "faction",
        "change",
        f,
        "--id",
        &id,
        "--fields",
        r#"{"group": "Towns", "start": 500}"#,
    ])
    .unwrap();
    assert_eq!(changed["group"], "Towns");
    assert_eq!(
        delvedit(&["faction", "list", f]).unwrap()[0]["start"],
        "500 points"
    );
    assert_eq!(
        delvedit(&["faction", "show", f, "--id", &id]).unwrap()["uses"]["quests"],
        0
    );
    delvedit(&["faction", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn origin_adds_and_changes_origins() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["origin", "add", f, "--name", "Marshfolk"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    delvedit(&[
        "origin",
        "change",
        f,
        "--id",
        &id,
        "--fields",
        r#"{"description": "Born to the reeds."}"#,
    ])
    .unwrap();
    let listed = delvedit(&["origin", "list", f]).unwrap();
    assert_eq!(listed["origins"][0]["offered"], false);
    assert!(delvedit(&["origin", "offer", f, "--id", &id, "--arrival", "nowhere1"]).is_err());
    assert_eq!(delvedit(&["origin", "bodies", f]).unwrap()[0], "humanoid");
    delvedit(&["origin", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn profession_adds_entries_to_a_package_s_own_profession() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["profession", "add", f, "--name", "Weaving"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let item = delvedit(&["profession", "add-entry", f, "--name", &id, "--list", "items"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let recipe = format!(
        r#"{{"id": "cloth", "learn": 1, "gray": 30, "reagents": [], "makes": {{"item": "{id}/{item}"}}}}"#
    );
    delvedit(&[
        "profession",
        "put-entry",
        f,
        "--name",
        &id,
        "--list",
        "recipes",
        "--entry",
        &recipe,
    ])
    .unwrap();
    let shown = delvedit(&["profession", "show", f, "--name", &id]).unwrap();
    assert_eq!(shown["problems"], json!([]));
    assert_eq!(
        delvedit(&[
            "profession",
            "add-entry",
            f,
            "--name",
            &id,
            "--list",
            "recipes",
            "--copy",
            "cloth"
        ])
        .unwrap()["id"],
        "cloth-copy"
    );
    delvedit(&[
        "profession",
        "remove-entry",
        f,
        "--name",
        &id,
        "--list",
        "recipes",
        "--id",
        "cloth-copy",
    ])
    .unwrap();
    assert_eq!(
        delvedit(&["profession", "list", f]).unwrap()[0]["listed"],
        true,
        "listed in the World"
    );
    delvedit(&["profession", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn class_adds_parts_and_talents() {
    let dir = package(&[]);
    let f = dir.path().to_str().unwrap();
    let id = delvedit(&["class", "add", f, "--name", "Warden"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let key = delvedit(&[
        "class",
        "add-part",
        f,
        "--id",
        &id,
        "--list",
        "resources",
        "--kind",
        "rage",
    ])
    .unwrap();
    assert_eq!(key["id"], "rage");
    let ability = r#"{"id": "strike01", "name": "Strike", "level": 1, "target": "enemy", "range": "melee", "effects": [], "cost": [{"resource": "fury", "amount": 5}]}"#;
    let put = delvedit(&[
        "class",
        "put-part",
        f,
        "--id",
        &id,
        "--list",
        "abilities",
        "--part",
        ability,
    ])
    .unwrap();
    assert!(put["problems"][0].as_str().unwrap().contains("fury"));
    let t = delvedit(&["class", "add-talent", f, "--id", &id, "--level", "15"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    delvedit(&["class", "remove-talent", f, "--id", &id, "--talent", &t]).unwrap();
    delvedit(&[
        "class",
        "change",
        f,
        "--id",
        &id,
        "--fields",
        r#"{"weapons": ["axe"]}"#,
    ])
    .unwrap();
    let shown = delvedit(&["class", "show", f, "--id", &id]).unwrap();
    assert_eq!(shown["class"]["startingGear"]["weapon"], "axe");
    assert_eq!(delvedit(&["class", "list", f]).unwrap()[0]["problems"], 1);
    delvedit(&["class", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn quest_adds_quests_and_objectives_on_a_land() {
    let dir = package(&["vale"]);
    let f = dir.path().to_str().unwrap();
    let land = "vale";
    let id = delvedit(&["quest", "add", f, "--land", land, "--name", "Errand"]).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let o = delvedit(&["quest", "add-objective", f, "--id", &id, "--kind", "act"]).unwrap();
    assert_eq!(o["id"], "a");
    let shown = delvedit(&["quest", "show", f, "--id", &id]).unwrap();
    assert!(
        shown["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "nothing gives it")
    );
    assert!(shown["pay"]["xp"].as_i64().unwrap() > 0);
    assert_eq!(delvedit(&["quest", "list", f]).unwrap()[0]["id"], id.as_str());
    assert!(
        delvedit(&["quest", "chain", f]).unwrap()["cards"]
            .get(&id)
            .is_some()
    );
    delvedit(&["quest", "remove", f, "--id", &id]).unwrap();
}

#[test]
fn lore_search_links_and_checks_a_readable_across_saves() {
    let dir = package(&["east"]);
    let at = dir.path().to_str().unwrap();
    for (id, fields) in [
        (
            "sea",
            r#"{"name":"Sea","tags":["Blue"],"text":"[[salt]] and [[lost]]"}"#,
        ),
        ("salt", r#"{"name":"Salt","text":"Sea"}"#),
        ("past", r#"{"name":"Past sea","status":"dropped"}"#),
    ] {
        delvedit(&["lore", "add", at, "--id", id, "--fields", fields]).unwrap();
    }
    let hits = delvedit(&["lore", "search", at, "sea"]).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 2);
    assert_eq!(hits[0]["id"], "sea");
    assert_eq!(hits[0]["score"], 16);
    assert_eq!(
        delvedit(&["lore", "search", at, "se", "bl", "--tag", "BLUE"])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let show = |id: &str| delvedit(&["lore", "show", at, "--id", id]).unwrap();
    assert_eq!(show("sea")["missing"], json!(["lost"]));
    assert_eq!(show("salt")["backlinks"][0]["lore"], "sea");
    let add = delvedit(&["item", "add", at, "--name", "Journal"]).unwrap();
    let id = add["id"].as_str().unwrap();
    delvedit(&[
        "item",
        "change",
        at,
        "--id",
        id,
        "--fields",
        r#"{"text":"The sea","look":"page","inLibrary":true}"#,
    ])
    .unwrap();
    let link = [
        "lore", "link", at, "--kind", "items", "--id", id, "--entry", "sea",
    ];
    delvedit(&link).unwrap();
    assert_eq!(show("sea")["shown"][0]["recheck"], false);
    delvedit(&[
        "lore",
        "change",
        at,
        "--id",
        "sea",
        "--fields",
        r#"{"summary":"Salt water"}"#,
    ])
    .unwrap();
    delvedit(&link).unwrap();
    assert_eq!(show("sea")["shown"][0]["recheck"], true);
    delvedit(&[link.as_slice(), &["--check"]].concat()).unwrap();
    assert_eq!(show("sea")["shown"][0]["recheck"], false);
    assert!(delvedit(&["lore", "remove", at, "--id", "sea"]).is_err());
    assert!(
        delvedit(&[
            "lore",
            "change",
            at,
            "--id",
            "sea",
            "--fields",
            r#"{"type":"new"}"#
        ])
        .is_err()
    );
}

#[test]
fn achievement_commands_keep_order_and_replace_a_criterion() {
    let dir = package(&[]);
    let at = dir.path().to_str().unwrap();
    let mut c = crate::catalog::Catalog::open(dir.path()).unwrap();
    c.set_record(
        "world",
        "settings",
        Some(crate::testing::fields(json!({"name":"Hills","levelCap":20}))),
    )
    .unwrap();
    c.save().unwrap();
    let added = delvedit(&[
        "achievement",
        "add",
        at,
        "--fields",
        r#"{"name":"Rich","text":"Earn copper","category":"Loot","coin":{"count":7}}"#,
    ])
    .unwrap();
    let id = added["id"].as_str().unwrap();
    assert_eq!(id.len(), 8);
    let change = |fields: &str| delvedit(&["achievement", "change", at, "--id", id, "--fields", fields]);
    assert!(change(r#"{"coin":{"count":0}}"#).is_err());
    let changed = change(r#"{"level":{"level":21}}"#).unwrap();
    assert!(changed.get("coin").is_none());
    let problems = || delvedit(&["achievement", "list", at, "--problems"]).unwrap();
    assert!(problems()[0]["text"].as_str().unwrap().contains("level cap"));
    change(&json!({"achievements":[id]}).to_string()).unwrap();
    assert!(problems()[0]["text"].as_str().unwrap().contains("itself"));
    change(r#"{"level":{"level":21}}"#).unwrap();
    delvedit(&["achievement", "stock", at, "--id", "stock/*"]).unwrap();
    delvedit(&["achievement", "mail-from", at, "--name", " Archivist "]).unwrap();
    let file = crate::catalog::Catalog::open(dir.path())
        .unwrap()
        .achievement_file()
        .unwrap();
    assert_eq!(file["achievements"][0]["level"]["level"], 21);
    assert_eq!(file["off"], json!(["stock/*"]));
    assert_eq!(file["mailFrom"], "Archivist");
    delvedit(&["achievement", "stock", at, "--id", "stock/*", "--on"]).unwrap();
    delvedit(&["achievement", "mail-from", at]).unwrap();
    delvedit(&["achievement", "remove", at, "--id", id]).unwrap();
    assert!(!dir.path().join("records/world/achievements.json").exists());
}

#[test]
fn lore_rename_and_undo_cover_notes_links_and_placed_readables() {
    use crate::catalog::Catalog;
    use crate::testing::fields;
    use wanderdelve_source::placements::{Placement, write_lines};
    let dir = package(&["east"]);
    let mut c = Catalog::open(dir.path()).unwrap();
    let mut sign = Placement::new("sign", 0., 0.);
    sign.id = Some("gate".into());
    sign.settings = Some(fields(json!({"text":"Here"})));
    let path = dir.path().join("lands/east/placements");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("0_0.jsonl"), write_lines(&[sign])).unwrap();
    c.put_lore("one", &fields(json!({"name":"One","type":"people"})), true)
        .unwrap();
    c.put_lore("two", &fields(json!({"name":"Two","text":"[[one]]"})), true)
        .unwrap();
    c.set_record("notes", "town", Some(fields(json!({"note":{"people":"one"}}))))
        .unwrap();
    c.set_shown_lore("east", "objects", "gate", &["one".into()], false)
        .unwrap();
    c.save().unwrap();
    c.rename_lore("one", "new").unwrap();
    c.save().unwrap();
    let check = |name: &str| {
        let mut saved = Catalog::open(dir.path()).unwrap();
        let info = saved.show_lore(name).unwrap();
        assert_eq!(info["backlinks"].as_array().unwrap().len(), 2);
        assert_eq!(info["shown"][0]["id"], "gate");
        assert_eq!(info["shown"][0]["recheck"], false);
    };
    check("new");
    assert!(c.undo());
    c.save().unwrap();
    check("one");
    assert!(c.redo());
    c.save().unwrap();
    check("new");
}

#[test]
fn readable_checks_apply_to_items_and_object_settings() {
    use crate::catalog_items_tests::catalog;
    use crate::testing::fields;
    let (_dir, mut c) = catalog();
    for bad in [
        json!({"text":"<i>Hi"}),
        json!({"look":"page"}),
        json!({"text":"a","set":"x".repeat(61)}),
        json!({"text":"a","lore":[{"entry":"one","checked":"wrong"}]}),
    ] {
        assert!(c.add_item("Book", &fields(bad)).is_err());
    }
    let valid = fields(
        json!({"text":"1 < 2","look":"stone","inLibrary":true,"label":"A tablet","lore":[{"entry":"one","checked":"1234abcd"}]}),
    );
    assert!(crate::catalog_lore::readable_problems(&valid).is_empty());
    assert!(!crate::catalog_lore::readable_problems(&fields(json!({"label":"a\nb"}))).is_empty());
}

#[test]
fn package_definitions_share_a_folder_without_a_land() {
    let dir = package(&[]);
    let at = dir.path().to_str().unwrap();
    let add = |cmd: &str, name: &str, fields: Value| {
        delvedit(&[cmd, "add", at, "--name", name, "--fields", &fields.to_string()]).unwrap()
    };
    let unit = add(
        "npc",
        "Keeper",
        json!({"levels":[4,9],"says":["Greetings"],"look":{"body":"humanoid","height":[5.5,6]}}),
    );
    let object = add(
        "object-kind",
        "Bench",
        json!({"collection":"furniture","set":"seats","lofi":true,"pieces":[{"type":"box","size":[6,2,2],"at":[0,1,0],"turn":[0,0,0],"color":0,"texts":[{"name":"plaque","text":"SIT","ink":"0","face":"0,0,1","at":[0.5,0.5],"size":[4,1]}]}]}),
    );
    let plan = add("structure-plan", "Lodge", json!({}));
    let template = add(
        "template-plan",
        "Furnished lodge",
        json!({"structures":[{"structure":plan["id"],"at":[0,0,0]}],"objects":[{"type":object["id"],"at":[0,-4]}]}),
    );
    let get = |cmd: &str, v: &Value| delvedit(&[cmd, "show", at, "--id", v["id"].as_str().unwrap()]).unwrap();
    assert_eq!(get("npc", &unit)["definition"]["levels"], json!([4, 9]));
    let shown = get("object-kind", &object);
    assert_eq!(shown["details"]["footholds"], json!([2.0]));
    assert_eq!(shown["details"]["triangles"], 14, "its box, and its words' two");
    assert_eq!(shown["definition"]["footprint"]["rect"], json!([6.0, 2.0]));
    assert_eq!(shown["uses"].as_array().unwrap().len(), 1);
    assert!(
        delvedit(&[
            "object-kind",
            "remove",
            at,
            "--id",
            object["id"].as_str().unwrap()
        ])
        .is_err()
    );
    let id = plan["id"].as_str().unwrap();
    delvedit(&[
        "structure-plan",
        "part",
        at,
        "--id",
        id,
        "--path",
        "/floors/0/walls/1/openings",
        "--value",
        r#"{"kind":"window","along":3,"width":4,"height":5,"sill":3}"#,
    ])
    .unwrap();
    let new = get("structure-plan", &plan);
    assert_eq!(
        new["definition"]["floors"][0]["walls"][1]["openings"][0]["kind"],
        "window"
    );
    let saved = get("template-plan", &template);
    let old = &saved["definition"]["structures"][0]["structure"];
    assert_ne!(old, id);
    let revision = get("structure-plan", &json!({"id":old}));
    assert_eq!(revision["definition"]["revisionOf"], id);
    assert!(
        revision["definition"]["floors"][0]["walls"][1]
            .get("openings")
            .is_none()
    );
    assert!(dir.path().join("records/items/pebble.json").exists());
    assert!(!dir.path().join("lands").exists());
}

#[test]
fn removing_an_unused_swatch_keeps_the_pieces_colour() {
    use crate::{catalog_definitions::Definition::Object, catalog_items_tests::catalog, testing::fields};
    let (_dir, mut c) = catalog();
    let r = c
        .add_definition(
            Object,
            "Post",
            &fields(json!({
                "palette":[{"color":"#112233"},{"color":"#abcdef"}],
                "pieces":[{"type":"box","at":[0,4,0],"turn":[0,0,0],"size":[1,8,1],"color":1}]
            })),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap();
    assert!(c.edit_part(Object, id, "/palette", Some(1), None).is_err());
    let changed = c.edit_part(Object, id, "/palette", Some(0), None).unwrap();
    assert_eq!(changed["pieces"][0]["color"], 0);
    assert_eq!(changed["palette"][0]["color"], "#abcdef");
}

#[test]
fn objects_bake_separate_posts_and_reject_invalid_changes() {
    use crate::{catalog_definitions::Definition::Object, catalog_items_tests::catalog, testing::fields};
    let (dir, mut c) = catalog();
    let post = |x| json!({"type":"box","at":[x,4,0],"turn":[0,0,0],"size":[1,8,1],"color":0});
    let r=c.add_definition(Object,"Arch",&fields(json!({"pieces":[post(-4),post(4)],"light":{"at":[0,7,0],"also":[[4,7,0]],"color":"#ffaa11","strength":1,"radius":20}}))).unwrap();
    let id = r["id"].as_str().unwrap();
    assert_eq!(r["footprint"]["outlines"].as_array().unwrap().len(), 2);
    assert_eq!(r["solid"]["pieces"].as_array().unwrap().len(), 2);
    c.save().unwrap();
    assert!(
        c.edit_part(Object, id, "/pieces", Some(0), Some(post(200)))
            .is_err()
    );
    assert!(
        c.change_definition(
            Object,
            id,
            &fields(json!({"light":{"at":[0,0,0],"color":"#ff0000","radius":151,"strength":1}}))
        )
        .is_err()
    );
    assert!(!c.changed());
    c.change_definition(
        Object,
        id,
        &fields(json!({"walkThrough":true,"blocksSight":false})),
    )
    .unwrap();
    assert_eq!(c.definition(Object, id).unwrap()["solid"]["pieces"], json!([]));
    c.save().unwrap();
    assert!(c.undo());
    c.save().unwrap();
    let reopened = crate::catalog::Catalog::open(dir.path()).unwrap();
    assert_eq!(reopened.definition(Object, id).unwrap()["solid"], r["solid"]);
    c.remove_definition(Object, id, false).unwrap();
    c.save().unwrap();
    assert!(c.definitions(Object).unwrap().is_empty());
    assert!(c.undo());
    c.save().unwrap();
    assert_eq!(c.definitions(Object).unwrap().len(), 1);
}

#[test]
fn units_keep_kit_parameters_in_range_and_drop_unused_tactics() {
    use crate::{
        catalog_definitions::Definition::{Creature, Npc},
        catalog_items_tests::catalog,
        testing::fields,
    };
    let (_dir, mut c) = catalog();
    c.set_record(
        "kits",
        "beast",
        Some(fields(
            json!({"abilities":[{"id":"howl","params":{"time":{"min":1,"max":5,"default":2}}}]}),
        )),
    )
    .unwrap();
    let r=c.add_definition(Creature,"Wolf",&fields(json!({"levels":[1,6],"abilities":[{"id":"beast/howl","params":{"time":15}}],"onDeath":"beast/howl","tactics":{"type":"priority","abilities":["beast/howl"]},"loot":{"junk":0.5}}))).unwrap();
    let id = r["id"].as_str().unwrap();
    assert_eq!(r["abilities"][0]["params"]["time"], 5.0);
    for bad in [
        json!({"levels":[9,1]}),
        json!({"loot":{"gear":1.2}}),
        json!({"abilities":["beast/sing"]}),
        json!({"health":0}),
    ] {
        assert!(c.change_definition(Creature, id, &fields(bad)).is_err());
    }
    let changed = c.edit_part(Creature, id, "/abilities", Some(0), None).unwrap();
    for key in ["onDeath", "abilities", "tactics"] {
        assert!(!changed.contains_key(key));
    }
    for bad in [json!({"reaction":"hostile"}), json!({"loot":{"junk":0.5}})] {
        assert!(c.add_definition(Npc, "Cook", &fields(bad)).is_err());
    }
}

#[test]
fn plan_revisions_follow_placed_structures_through_undo() {
    use crate::{catalog::Catalog, catalog_definitions::Definition::Structure, testing::fields};
    let dir = package(&["east", "west"]);
    let mut c = Catalog::open(dir.path()).unwrap();
    let plan = c.add_definition(Structure, "Tower", &fields(json!({}))).unwrap();
    let id = plan["id"].as_str().unwrap();
    for land in ["east", "west"] {
        c.set_land_record(
            land,
            "placed-structures",
            "keep",
            Some(fields(json!({"structure":id,"at":[0,0,0],"turn":0}))),
        )
        .unwrap();
    }
    c.save().unwrap();
    c.change_definition(Structure, id, &fields(json!({"name":"Watchtower"})))
        .unwrap();
    assert_eq!(c.definitions(Structure).unwrap().len(), 1);
    c.end_step();
    let upstairs = json!({"id":"loft","y":10,"height":10,"areas":[[[-10,-20],[10,-20],[10,0],[-10,0]]]});
    c.edit_part(Structure, id, "/floors", None, Some(upstairs))
        .unwrap();
    let p=c.edit_part(Structure,id,"/connections",None,Some(json!({"kind":"stairs","lower":"ground","upper":"loft","width":4,"foot":[4,-2],"head":[4,-16]}))).unwrap();
    assert_eq!(
        c.plan_details(&p, [-5., -5.]).unwrap()["footholds"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    c.save().unwrap();
    let key = |c: &mut Catalog, land| {
        let placed = c.land_records("placed-structures").unwrap();
        let (_, _, r) = placed
            .into_iter()
            .find(|(l, id, _)| l == land && id == "keep")
            .unwrap();
        r["structure"].clone()
    };
    let old = key(&mut c, "east");
    assert_ne!(old, id);
    assert_eq!(old, key(&mut c, "west"));
    assert_eq!(c.definitions(Structure).unwrap().len(), 2);
    assert!(c.undo());
    c.save().unwrap();
    assert_eq!(key(&mut c, "east"), id);
    assert_eq!(c.definitions(Structure).unwrap().len(), 1);
    assert!(c.redo());
    assert_eq!(key(&mut c, "east"), old);
}

#[test]
fn a_plan_bakes_a_cut_floor_double_doors_and_an_object_from_the_same_package() {
    use crate::{
        catalog_definitions::Definition::{Object, Structure},
        catalog_items_tests::catalog,
        testing::fields,
    };
    let (dir, mut c) = catalog();
    let asset = dir.path().join("assets/openings");
    std::fs::create_dir_all(&asset).unwrap();
    std::fs::write(asset.join("pair.json"), r#"{"file":"pair.opening.json"}"#).unwrap();
    std::fs::write(
        asset.join("pair.opening.json"),
        r#"{"id":"pair","name":"Pair","door":"double"}"#,
    )
    .unwrap();
    c.read_among(&[]).unwrap();
    let o = c.add_definition(Object, "Altar", &fields(json!({}))).unwrap();
    let floor = json!({"id":"ground","height":12,"y":0,
        "pieces":[{"op":"add","rect":[-10,-20,10,0]},{"op":"hole","rect":[-2,-12,2,-8]}],
        "objects":[{"type":o["id"],"at":[-4,-15],"scale":1}],
        "walls":[{"from":[-10,0],"to":[10,0],"openings":[{"kind":"doorway","along":7,"width":6,"height":9,"style":"pair","door":{"open":0.5}}]}]});
    let r = c
        .add_definition(Structure, "Hall", &fields(json!({"floors":[floor]})))
        .unwrap();
    let f = &r["floors"][0];
    assert_eq!(f["objects"][0]["height"], 1.);
    assert_eq!(f["doors"].as_array().unwrap().len(), 2);
    assert_eq!(f["doors"][0]["footprint"]["rect"], json!([3., 0.2]));
    assert_eq!(f["holes"].as_array().unwrap().len(), 1);
    assert_eq!(c.plan_details(&r, [0., -10.]).unwrap()["footholds"], json!([]));
    assert_eq!(c.plan_details(&r, [4., -10.]).unwrap()["footholds"], json!([0.0]));
    c.save().unwrap();
}

#[test]
fn bad_stairs_and_missing_ground_do_not_change_a_plan() {
    use crate::{catalog_definitions::Definition::Structure, catalog_items_tests::catalog, testing::fields};
    let (_dir, mut c) = catalog();
    let p = c.add_definition(Structure, "Hut", &fields(json!({}))).unwrap();
    let id = p["id"].as_str().unwrap();
    assert!(
        c.change_definition(Structure, id, &fields(json!({"ground":"missing"})))
            .is_err()
    );
    assert!(c.edit_part(Structure,id,"/connections",None,Some(json!({"kind":"stairs","lower":"ground","upper":"missing","width":4,"foot":[1,1],"head":[1,9]}))).is_err());
    assert_eq!(c.definition(Structure, id).unwrap(), p);
}

#[test]
fn finds_count_secrets_and_keep_readables_when_switched_off() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&[
        "object",
        "place",
        f,
        "--kind",
        "stock-objects:book",
        "--at",
        "100,100",
    ])
    .unwrap();
    let change = |mode: &str, fields: &str| {
        delvedit(&[
            "finds", "change", f, "--at", "100,100", "--secret", mode, "--fields", fields,
        ])
    };
    assert!(change("counted", "{}").is_err());
    let object=change("counted",r#"{"text":"Open me","look":"page","loot":{"table":"old","refill":30,"items":[{"item":"other:gem","count":[2,4],"chance":0.5}]}}"#).unwrap();
    let list = || delvedit(&["finds", "list", f]).unwrap();
    assert_eq!(list()["counted"], 1);
    assert_eq!(
        object["settings"]["loot"],
        json!({"items":[{"item":"other:gem","count":[2,2]}],"refill":"never"})
    );
    let id = object["id"].as_str().unwrap();
    delvedit(&["finds", "change", f, "--id", id, "--secret", "uncounted"]).unwrap();
    assert!(
        delvedit(&[
            "finds",
            "change",
            f,
            "--id",
            id,
            "--fields",
            r#"{"loot":{"refill":10}}"#
        ])
        .is_err()
    );
    assert_eq!(list()["uncounted"], 1);
    change("off", "{}").unwrap();
    assert_eq!(list()["readable"], 1);
    assert_eq!(list()["uncounted"], 0);
}

#[test]
fn annotations_keep_other_fields_and_undo_with_the_land() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.add_zone("Vale", &[[0., 0.], [512., 0.], [512., 512.], [0., 512.]])
        .unwrap();
    e.save().unwrap();
    let zone = e.zones()[0].id.clone();
    let id = format!("zones/{zone}");
    let pending = delvedit(&["note", "list", f, "--pending", "--zone", &zone]).unwrap();
    assert_eq!(pending[0]["id"], id);
    let set = |s: &str| delvedit(&["note", "change", f, "--id", &id, "--fields", s]);
    set(r#"{"story":"See [[home]]","tags":["old"],"mood":"calm"}"#).unwrap();
    set(r#"{"mood":null,"tags":["new"]}"#).unwrap();
    assert!(set(r#"{"zone":true}"#).is_err());
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.change_note(&id, None).unwrap();
    e.end_stroke();
    assert!(e.annotations(None, false).unwrap().is_empty());
    e.undo();
    assert_eq!(
        e.annotations(None, false).unwrap()[0]["note"],
        json!({"story":"See [[home]]","tags":["new"]})
    );
    e.redo();
    e.save().unwrap();
    assert_eq!(delvedit(&["note", "list", f]).unwrap(), json!([]));
}

#[test]
fn traps_only_report_reachable_pits_in_the_area_without_an_exit() {
    let dir = hills();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.set_height((100, 100), -40);
    e.save().unwrap();
    let traps = |at: &str| {
        delvedit(&[
            "check",
            "traps",
            dir.path().to_str().unwrap(),
            "--at",
            at,
            "--radius",
            "32",
        ])
        .unwrap()
    };
    assert_eq!(
        traps("800,800"),
        json!([{"at":[800.,800.],"low":-10.,"depth":20.,"size":64,"bounds":[800.,800.,800.,800.]}])
    );
    assert_eq!(traps("900,800"), json!([]));
    e.set_height((100, 100), 32);
    e.save().unwrap();
    assert_eq!(traps("800,800"), json!([]));
}

#[test]
fn cave_traps_follow_air_spans_back_to_a_mouth() {
    use wanderdelve_source::caves::{Cave, Span, Voxels};
    let dir = hills();
    let mut p = Package::read(dir.path()).unwrap();
    let mut v = Voxels::empty([800, 0, 800], [0, -12, 0], [12, 20, 4]);
    v.columns[0].push(Span {
        floor: 3,
        height: 4,
        open: true,
    });
    v.columns[1].push(Span {
        floor: 1,
        height: 4,
        open: false,
    });
    let c = &mut p.lands.get_mut("main").unwrap().caves;
    c.insert(
        "hole",
        Cave {
            voxels: v,
            objects: vec![],
        },
    )
    .unwrap();
    p.write(dir.path()).unwrap();
    let traps = || {
        crate::Editing::open(dir.path(), None)
            .unwrap()
            .traps(None, Some(([800., 800.], 40.)))
            .unwrap()
    };
    assert_eq!(traps()[0]["at"], json!([806., -8., 802.]));
    assert_eq!(traps()[0]["cave"], "hole");
    p.lands
        .get_mut("main")
        .unwrap()
        .caves
        .get_mut("hole")
        .unwrap()
        .voxels
        .columns[1][0] = Span {
        floor: 2,
        height: 3,
        open: false,
    };
    p.write(dir.path()).unwrap();
    assert_eq!(traps(), json!([]));
}

#[test]
fn a_deep_pool_can_be_swum_out_of_when_the_shore_is_low_enough() {
    let dir = hills();
    let mut p = Package::read(dir.path()).unwrap();
    let ground = &mut p.lands.get_mut("main").unwrap().ground;
    ground.set_height(100, 100, -40);
    for ((i, j), water) in crate::water::fill(ground, [800., 800.], 8., crate::water::Kind::Lake).unwrap() {
        ground.set_water(i, j, water);
    }
    p.write(dir.path()).unwrap();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.add_zone("Lake", &[[750., 750.], [850., 750.], [850., 850.], [750., 850.]])
        .unwrap();
    let z = e.zones()[0].id.clone();
    assert_eq!(e.traps(Some(&z), None).unwrap(), json!([]));
}

fn batch(dir: &std::path::Path, ops: Value) -> anyhow::Result<Value> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("ops.json");
    std::fs::write(&path, serde_json::to_vec(&ops)?)?;
    delvedit(&["run", dir.to_str().unwrap(), path.to_str().unwrap()])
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
    assert_eq!(placed, list());
    assert_eq!(heights_at(dir.path(), &["800,800"]), [json!(10.)]);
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
            .any(|v| v["yaw"] == 90. && v["length"] == 48)
    );
    let start = json!({"op":"caveEntrance","net":"den","id":"e1","at":[800,800],"yaw":90,"width":16});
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
    let remove = batch(dir.path(), json!([{"op":"caveRemove","id":"e1"}])).unwrap();
    assert!(remove["changed"]["warning"].as_str().unwrap().contains("remain"));
    assert!(air(880., 848.));
    assert!(!air(816., 800.));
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

/// The repo's folder.
fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The Markdown files in `folder` and the folders in it.
fn markdown(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(markdown(&path));
        } else if path.extension().is_some_and(|e| e == "md") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// The words of a shell command, as far as the skills' examples need: quotes, and comments left out.
fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '#') if word.is_none() => break,
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// The commands `text` shows in shell blocks, each on one line.
fn commands(text: &str) -> Vec<String> {
    let (mut commands, mut shell, mut command) = (Vec::new(), false, String::new());
    for line in text.lines().map(str::trim) {
        if line.starts_with("```") {
            shell = line == "```sh";
            continue;
        }
        if !shell {
            continue;
        }
        command.push_str(line.trim_end_matches('\\'));
        // a command goes on past a backslash, or while its quotes are open
        if line.ends_with('\\') || command.matches('\'').count() % 2 == 1 {
            command.push(' ');
            continue;
        }
        commands.push(std::mem::take(&mut command));
    }
    commands
}

#[test]
fn every_command_the_skills_show_is_one_delvedit_takes() {
    let mut tried = 0;
    for file in markdown(&repo().join(".agents")) {
        for command in commands(&std::fs::read_to_string(&file).unwrap()) {
            let args = words(&command.replace("X,Z", "0,0").replace(" X ", " 0 "));
            if args.first().is_none_or(|a| a != "delvedit") || args.iter().any(|a| a == "--help") {
                continue;
            }
            tried += 1;
            if let Err(e) = Cli::try_parse_from(&args) {
                panic!("{}: {command}\n{e}", file.display());
            }
        }
    }
    assert!(tried > 50, "only {tried} commands");
}

#[test]
fn every_link_in_the_docs_goes_somewhere() {
    let root = repo();
    let mut files = markdown(&root.join(".agents"));
    files.extend(markdown(&root.join("docs")));
    files.push(root.join("AGENTS.md"));
    let anchors = |path: &std::path::Path| -> Vec<String> {
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .filter(|l| l.starts_with('#'))
            .map(|l| {
                let title = l.trim_start_matches('#').trim().to_lowercase();
                title
                    .chars()
                    .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-'))
                    .map(|c| if c == ' ' { '-' } else { c })
                    .collect()
            })
            .collect()
    };
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for link in text.split("](").skip(1) {
            let link = link.split(')').next().unwrap();
            if link.contains("://") || link.contains(char::is_whitespace) {
                continue;
            }
            let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
            let to = match path {
                "" => file.clone(),
                path => file.parent().unwrap().join(path),
            };
            assert!(
                to.exists(),
                "{} links to {link}, which isn't there",
                file.display()
            );
            if !anchor.is_empty() {
                assert!(
                    anchors(&to).iter().any(|a| a == anchor),
                    "{} links to {link}, which has no such heading",
                    file.display()
                );
            }
        }
    }
}
