//! Tests of the commands for what the ground's covered with.

use crate::cli_tests::{delvedit, hills};
use serde_json::json;
use wanderdelve_source::Package;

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
    let zone = [
        "biome",
        "bake",
        hills,
        "--zone",
        "nowhere",
        "--packages",
        installed,
    ];
    let refused = delvedit(&zone).unwrap_err();
    assert!(refused.to_string().contains("no zone nowhere"), "{refused}");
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
fn a_whole_land_bake_warns_of_each_zone_it_changed_much_of() {
    let (dir, installed) = crate::surface_tests::package();
    let mut editing = crate::Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let cells = |x0: i64, n: i64| -> Vec<(i64, i64)> { (0..n).map(|k| (x0 + k % 20, k / 20)).collect() };
    assert!(
        super::surface::rebaked_warnings(&editing, &cells(0, 1200)).is_empty(),
        "a Land with no zones yet"
    );
    let id = editing
        .add_zone("West", &[[0.0, 0.0], [200.0, 0.0], [200.0, 512.0], [0.0, 512.0]])
        .unwrap()
        .zone
        .id;
    // Cells 0 to 19 across are in the zone; from 40 they're outside it.
    let few = super::surface::rebaked_warnings(&editing, &cells(0, 999));
    assert!(few.is_empty(), "{few:?}");
    let mut both = cells(0, 1000);
    both.extend(cells(40, 1000));
    let lines = super::surface::rebaked_warnings(&editing, &both);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains(&format!("1000 cells in zone {id}")),
        "{lines:?}"
    );
    assert!(lines[1].contains("1000 cells outside any zone"), "{lines:?}");
}
