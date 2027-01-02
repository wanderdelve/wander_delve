use serde_json::json;

use crate::cli_tests::{delvedit, hills};
use crate::dungeons::DungeonChange;
use crate::portals::PortalChange;
use crate::testing::open;

/// The hills with an instanced Land, cellar, and what `portal` prints there.
fn with_cellar() -> (
    tempfile::TempDir,
    impl Fn(&[&str]) -> anyhow::Result<serde_json::Value>,
) {
    let dir = hills();
    crate::testing::instanced_saved(dir.path(), "cellar");
    let f = dir.path().to_str().unwrap().to_string();
    // On main where no Land's given, but for list, which is of every Land.
    let portal = move |args: &[&str]| {
        let main: &[&str] = match args[0] == "list" || args.contains(&"--land") {
            true => &[],
            false => &["--land", "main"],
        };
        delvedit(&[&["portal", args[0], &*f], &args[1..], main].concat())
    };
    (dir, portal)
}

const IN: [&str; 2] = ["--land", "cellar"];

#[test]
fn a_portals_ends_are_placed_changed_listed_and_removed() {
    let (_dir, portal) = with_cellar();
    let add = |more: &[&str]| portal(&[&["add", "--name", "door"], more].concat());
    let out = add(&["--at", "4,6"]).unwrap();
    let id = out["id"].as_str().unwrap().to_string();
    assert_eq!(
        out,
        json!({"id": id, "name": "door", "at": [4.0, 10.0, 6.0], "yaw": 0.0, "width": 8.0, "height": 10.0}),
        "on the ground"
    );
    let inside = add(&[&IN[..], &["--at", "1,3", "--y", "12", "--yaw", "3"]].concat()).unwrap();
    assert_eq!(
        (&inside["at"], &inside["yaw"]),
        (&json!([1.0, 12.0, 3.0]), &json!(3.0))
    );

    let all = portal(&["list"]).unwrap();
    let ends: Vec<_> = all.as_array().unwrap().iter().collect();
    assert_eq!(
        (&ends[1]["land"], &ends[1]["others"]),
        (&json!("main"), &json!(1))
    );
    assert_eq!(
        (&ends[0]["dungeon"], &ends[0]["others"]),
        (&json!("cellar"), &json!(1))
    );

    let change = |more: &[&str]| portal(&[&["change", "--id", &*id], more].concat()).unwrap();
    let changed = change(&["--at", "8,6", "--y", "11", "--size", "6,9"]);
    assert_eq!(changed["at"], json!([8.0, 11.0, 6.0]));
    assert_eq!(
        (&changed["width"], &changed["height"]),
        (&json!(6.0), &json!(9.0))
    );
    assert_eq!(change(&["--yaw", "1"])["at"], changed["at"], "left where it was");
    assert_eq!(
        change(&["--at", "9,6"])["at"][1],
        json!(10.0),
        "back on the ground"
    );
    change(&["--name", "well"]);
    let alone = portal(&["list"]).unwrap();
    assert_eq!((&alone[0]["others"], &alone[1]["others"]), (&json!(0), &json!(0)));

    portal(&["remove", "--id", &id]).unwrap();
    let left = portal(&["list"]).unwrap();
    assert_eq!(left.as_array().unwrap().len(), 1, "the other end stays");
    assert!(portal(&["remove", "--id", &id]).is_err());
}

#[test]
fn a_portal_that_cant_be_is_refused() {
    let (_dir, portal) = with_cellar();
    let add = |more: &[&str]| portal(&[&["add", "--name", "door"], more].concat());
    assert!(add(&["--at", "90000,0"]).is_err(), "off the ground");
    assert!(
        add(&["--at", "4,6", "--land", "attic"]).is_err(),
        "no such dungeon"
    );
    for bad in [["--size", "0,9"], ["--yaw", "nan"], ["--color", "red"]] {
        assert!(add(&[&["--at", "4,6"], &bad[..]].concat()).is_err(), "{bad:?}");
    }
    let why = add(&["--at", "4,6", "--pattern", "plaid"])
        .unwrap_err()
        .to_string();
    assert!(why.contains("pool-rings"), "it lists them: {why}");
    assert!(portal(&["add", "--name", " ", "--at", "4,6"]).is_err(), "no name");
    assert_eq!(portal(&["list"]).unwrap(), json!([]));
}

#[test]
fn a_portals_pattern_and_color_are_set_taken_away_and_undone() {
    let (_dir, mut e) = open();
    let look = |pattern: &str, color: &str| PortalChange {
        pattern: Some(pattern.into()),
        color: Some(color.into()),
        ..Default::default()
    };
    let p = e
        .add_portal("door", [4.0, 6.0], &look("ink-veins", "#ff8000"))
        .unwrap();
    assert_eq!(p.pattern.as_deref(), Some("ink-veins"));
    assert_eq!(p.color.as_deref(), Some("#ff8000"));
    e.end_stroke();
    let p = e.change_portal(&p.id, &look("", "")).unwrap();
    assert_eq!((&p.pattern, &p.color), (&None, &None));
    e.end_stroke();
    e.undo();
    let p = e.portal(&p.id).unwrap();
    assert_eq!(p.color.as_deref(), Some("#ff8000"));
    e.undo();
    assert!(e.portals().is_empty() && e.package_portals().is_empty());
}

#[test]
fn an_end_looks_as_its_other_end_says_or_as_its_dungeons_usually_do() {
    use crate::Editing;
    use wanderdelve_world::dungeons::{Color, Pattern, usual_color};
    let (dir, _) = with_cellar();
    let settings = DungeonChange {
        sizes: Some(vec![1, 6]),
        ..Default::default()
    };
    crate::dungeons::change_instanced(dir.path(), "cellar", &settings).unwrap();
    let mut e = Editing::open(dir.path(), Some("main")).unwrap();
    e.add_portal("door", [4.0, 6.0], &PortalChange::default())
        .unwrap();
    let alone = e.portals_seen().remove(0);
    assert_eq!((alone.color, alone.joined), (usual_color(1), None));
    assert!(e.joinable_portals().is_empty(), "its own Land's aren't");
    e.save().unwrap();

    let mut e = Editing::open(dir.path(), Some("cellar")).unwrap();
    let found = e.joinable_portals();
    assert_eq!((found[0].place(), &*found[0].portal.name), ("main", "door"));
    let inside = PortalChange {
        y: Some(0.0),
        pattern: Some("ink-veins".into()),
        ..Default::default()
    };
    let p = e.add_portal("door", [1.0, 2.0], &inside).unwrap();
    assert_eq!(e.portals_seen()[0].color, usual_color(6), "its dungeon's own");
    assert!(e.joinable_portals().is_empty(), "it's joined now");
    let orange = PortalChange {
        color: Some("#ff8000".into()),
        ..Default::default()
    };
    e.change_portal(&p.id, &orange).unwrap();
    e.save().unwrap();
    let seen = Editing::open(dir.path(), Some("main"))
        .unwrap()
        .portals_seen()
        .remove(0);
    assert_eq!(
        (seen.pattern, seen.color),
        (Pattern::InkVeins, Color([255, 128, 0]))
    );
    assert_eq!(seen.joined.unwrap().place(), "cellar");
}

#[test]
fn an_end_is_marked_open_and_back() {
    let (_dir, portal) = with_cellar();
    let gate = portal(
        &[
            &[
                "add", "--name", "gate", "--at", "1,2", "--y", "2", "--open", "true",
            ],
            &IN[..],
        ]
        .concat(),
    )
    .unwrap();
    assert_eq!(gate["open"], true);
    let id = gate["id"].as_str().unwrap();
    let shut = portal(&[&["change", "--id", id, "--open", "false"], &IN[..]].concat()).unwrap();
    assert!(shut.get("open").is_none(), "left out when it isn't: {shut}");
}
