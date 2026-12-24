//! Tests of the commands for a dungeon's graph.

use clap::Parser;
use serde_json::json;

use crate::cli::{Cli, run};
use crate::cli_tests::{delvedit, hills};
use crate::dungeons::{DungeonChange, new_dungeon};

/// What delvedit prints for `args`, as it is.
fn text(args: &[&str]) -> String {
    let cli = Cli::try_parse_from(std::iter::once("delvedit").chain(args.iter().copied())).unwrap();
    run(cli).unwrap().text
}

#[test]
fn a_graph_is_built_shown_and_taken_apart() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let f = dir.path().to_str().unwrap();
    let graph = |what: &str, verb: &str, more: &[&str]| {
        delvedit(&[&["graph", what, verb, f, "--dungeon", "cellar"], more].concat())
    };
    let floor = graph("section", "add", &["--name", "Main floor", "--note", "the squat"]).unwrap();
    assert_eq!(
        floor,
        json!({"id": "main-floor", "name": "Main floor", "order": 1, "spaces": [], "note": "the squat"})
    );
    graph("section", "add", &["--name", "Tower"]).unwrap();
    let moved = graph("section", "change", &["--id", "tower", "--order", "1"]).unwrap();
    assert_eq!(moved["order"], 1);
    graph("section", "change", &["--id", "tower", "--order", "2"]).unwrap();

    let hall = graph(
        "space",
        "add",
        &[
            "--section",
            "main-floor",
            "--name",
            "Great hall",
            "--kind",
            "boss",
            "--encounters",
            "2",
        ],
    )
    .unwrap();
    assert_eq!((&hall["kind"], &hall["encounters"]), (&json!("boss"), &json!(2)));
    let why = graph(
        "space",
        "add",
        &["--section", "main-floor", "--name", "X", "--kind", "lair"],
    );
    assert!(why.unwrap_err().to_string().contains("plain, boss, rest, event"));
    let space = |section: &str, name: &str, more: &[&str]| {
        graph(
            "space",
            "add",
            &[&["--section", section, "--name", name], more].concat(),
        )
        .unwrap()
    };
    space("main-floor", "Gatehouse", &["--after", ""]);
    space(
        "main-floor",
        "Courtyard",
        &["--after", "gatehouse", "--encounters", "3"],
    );
    space("tower", "Library", &["--kind", "rest"]);
    space("tower", "Study", &[]);
    graph(
        "space",
        "change",
        &["--id", "study", "--kind", "boss", "--note", "the bound imp"],
    )
    .unwrap();

    let gate = graph(
        "path",
        "add",
        &[
            "--between",
            "gatehouse,courtyard",
            "--gate",
            "--note",
            "the portcullis",
        ],
    )
    .unwrap();
    assert_eq!(gate["gate"], true);
    for between in ["courtyard,great-hall", "great-hall,library", "library,study"] {
        graph("path", "add", &["--between", between]).unwrap();
    }
    let open = graph(
        "path",
        "change",
        &["--id", "gatehouse-courtyard", "--gate", "false"],
    )
    .unwrap();
    assert!(open.get("gate").is_none());
    let route = graph(
        "route",
        "add",
        &[
            "--name",
            "Up",
            "--spaces",
            "gatehouse,courtyard,great-hall,library,study",
        ],
    )
    .unwrap();
    assert_eq!(route["spaces"].as_array().unwrap().len(), 5);
    graph("route", "change", &["--id", "up", "--note", "the usual run"]).unwrap();

    let shown = text(&["graph", "show", f, "--dungeon", "cellar"]);
    let expected = "\
Cellar: 2 sections, 5 spaces, 4 paths, 1 route

1. Main floor (main-floor)
   the squat
   - Gatehouse (gatehouse), plain
       to Courtyard (courtyard): the portcullis
   - Courtyard (courtyard), plain, 3 encounters
       to Great hall (great-hall)
   - Great hall (great-hall), boss, 2 encounters
       to Library (library) in Tower

2. Tower (tower)
   - Library (library), rest
       to Study (study)
   - Study (study), boss: the bound imp

Routes
   - Up (up): Gatehouse > Courtyard > Great hall > Library > Study
       the usual run
";
    assert_eq!(shown, expected);
    let records = delvedit(&["graph", "show", f, "--dungeon", "cellar", "--json"]).unwrap();
    assert_eq!(records["sections"][0]["spaces"][0], "gatehouse");

    let png = dir.path().join("graph.png");
    let p = png.to_str().unwrap();
    let drawn = delvedit(&["graph", "picture", f, "--dungeon", "cellar", "--out", p]).unwrap();
    assert!(drawn["width"].as_u64().unwrap() > 400, "{drawn}");
    assert_eq!(
        image::open(&png).unwrap().width() as u64,
        drawn["width"].as_u64().unwrap()
    );

    graph("path", "remove", &["--id", "great-hall-library"]).unwrap();
    let shown = text(&["graph", "show", f, "--dungeon", "cellar"]);
    assert!(
        shown.contains("broken: no path from great-hall to library"),
        "{shown}"
    );
    graph("route", "remove", &["--id", "up"]).unwrap();
    graph("space", "remove", &["--id", "study"]).unwrap();
    let why = graph("section", "remove", &["--id", "tower"]).unwrap_err();
    assert!(why.to_string().contains("holds spaces"));
    graph("space", "change", &["--id", "library", "--section", "main-floor"]).unwrap();
    assert_eq!(
        graph("section", "remove", &["--id", "tower"]).unwrap(),
        json!({"removed": "tower"})
    );
    let why = delvedit(&["graph", "section", "add", f, "--name", "Nowhere"]).unwrap_err();
    assert!(why.to_string().contains("only a dungeon"), "{why}");
}
