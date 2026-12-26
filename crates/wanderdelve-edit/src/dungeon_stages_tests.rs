use serde_json::json;

use crate::cli_tests::delvedit;
use crate::dungeon_stages::StageRow;
use crate::groups::GroupChange;
use crate::groups_tests::keep;

#[test]
fn a_stage_reads_as_not_started_all_ready_or_how_many_arent() {
    let row = |count, not_ready, noted| StageRow {
        stage: "masses",
        started: count > 0,
        count,
        things: "masses",
        not_ready,
        noted,
    };
    assert_eq!(row(0, 0, 0).line(), "masses: not started");
    assert_eq!(row(64, 0, 0).line(), "masses: 64 masses, all ready");
    assert_eq!(row(64, 3, 2).line(), "masses: 64 masses, 3 not ready, 2 noted");
    assert_eq!(row(1, 0, 0).line(), "masses: 1 mass, all ready");
}

#[test]
fn only_a_dungeon_has_stages() {
    let dir = crate::cli_tests::hills();
    let e = crate::Editing::open(dir.path(), Some("main")).unwrap();
    assert!(e.dungeon_stages(&[], &[]).unwrap_err().contains("only a dungeon"));
}

#[test]
fn dungeon_stages_sums_up_each_stage_of_a_dungeon() {
    let (dir, mut e) = keep();
    e.add_group([0.0, 0.0, 100.0], &GroupChange::default()).unwrap();
    e.save().unwrap();
    let f = dir.path().to_str().unwrap();
    let none = dir.path().join("none");
    let args = [
        "dungeon",
        "stages",
        f,
        "--dungeon",
        "keep",
        "--packages",
        none.to_str().unwrap(),
    ];
    let rows = delvedit(&args).unwrap();
    let lines: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["line"].as_str().unwrap())
        .collect();
    assert_eq!(lines[0], "graph: 4 spaces, all ready");
    assert!(lines[1].starts_with("masses: 4 masses, "), "{lines:?}");
    assert_eq!(lines[3], "groups: 1 group or patrol, 1 not ready");
    assert_eq!(lines[4], "units: not started");
    assert_eq!(rows[3]["notReady"], json!(1));
}
