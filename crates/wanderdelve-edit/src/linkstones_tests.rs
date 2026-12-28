use serde_json::json;

use crate::Editing;
use crate::cli_tests::{delvedit, hills};
use crate::linkstones::LinkstoneChange;
use crate::testing::open;

/// The hills with an instanced Land, cellar, and what `linkstone` prints there.
fn with_cellar() -> (
    tempfile::TempDir,
    impl Fn(&[&str]) -> anyhow::Result<serde_json::Value>,
) {
    let dir = hills();
    crate::testing::instanced_saved(dir.path(), "cellar");
    let f = dir.path().to_str().unwrap().to_string();
    // On main where no Land's given, but for list, which is of every Land.
    let stone = move |args: &[&str]| {
        let main: &[&str] = match args[0] == "list" || args.contains(&"--land") {
            true => &[],
            false => &["--land", "main"],
        };
        delvedit(&[&["linkstone", args[0], &*f], &args[1..], main].concat())
    };
    (dir, stone)
}

const IN: [&str; 2] = ["--land", "cellar"];

#[test]
fn linkstones_are_placed_changed_connected_listed_and_removed() {
    let (_dir, stone) = with_cellar();
    let town = stone(&["add", "--name", "town", "--at", "4,6"]).unwrap();
    let id = town["id"].as_str().unwrap().to_string();
    assert_eq!(
        town,
        json!({"id": id, "name": "town", "at": [4.0, 10.0, 6.0], "yaw": 0.0}),
        "on the ground, as usual"
    );
    let add_inside = |more: &[&str]| {
        let add = ["add", "--name", "cellar", "--at", "1,3"];
        stone(&[&add, &IN[..], more].concat())
    };
    let inside = add_inside(&["--holder", "iron-claws", "--flow", "down"]).unwrap();
    assert_eq!(
        (&inside["holder"], &inside["flow"]),
        (&json!("iron-claws"), &json!("down"))
    );
    let inner = inside["id"].as_str().unwrap().to_string();

    let connected = stone(&["connect", "--id", &id, "--to", "cellar"]).unwrap();
    assert_eq!(connected["links"], json!(["cellar"]));
    let all = stone(&["list"]).unwrap();
    assert_eq!(
        (&all[1]["land"], &all[1]["connected"]),
        (&json!("main"), &json!(["cellar"]))
    );
    assert_eq!(
        (&all[0]["dungeon"], &all[0]["connected"]),
        (&json!("cellar"), &json!(["town"])),
        "it goes both ways"
    );
    let back = stone(&[&["connect", "--id", &inner, "--to", "town"], &IN[..]].concat()).unwrap();
    assert!(back.get("links").is_none(), "it's connected already");
    let why = stone(&[&["disconnect", "--id", &inner, "--from", "town"], &IN[..]].concat())
        .unwrap_err()
        .to_string();
    assert!(why.contains("open main"), "it says where it's kept: {why}");
    stone(&["disconnect", "--id", &id, "--from", "cellar"]).unwrap();
    assert_eq!(stone(&["list"]).unwrap()[0]["connected"], json!([]));
    assert!(stone(&["disconnect", "--id", &id, "--from", "cellar"]).is_err());

    let set =
        |title: &str, arrive: &str| stone(&["change", "--id", &id, "--title", title, "--arrive", arrive]);
    let titled = set("The Town", "1.5").unwrap();
    assert_eq!(
        (&titled["title"], &titled["arrive"]),
        (&json!("The Town"), &json!(1.5))
    );
    let usual = set("", "as-before").unwrap();
    assert!(usual.get("title").is_none() && usual.get("arrive").is_none());
    assert!(set("", "north").is_err() && set("", "NaN").is_err());

    let moved = stone(&["change", "--id", &id, "--at", "8,6", "--color", "#ff8000"]).unwrap();
    assert_eq!(
        (&moved["at"], &moved["color"]),
        (&json!([8.0, 10.0, 6.0]), &json!("#ff8000"))
    );
    stone(&["remove", "--id", &id]).unwrap();
    assert_eq!(stone(&["list"]).unwrap().as_array().unwrap().len(), 1);
    assert!(stone(&["remove", "--id", &id]).is_err());
}

#[test]
fn a_linkstone_that_cant_be_is_refused() {
    let (_dir, stone) = with_cellar();
    let add = |name: &str, more: &[&str]| stone(&[&["add", "--name", name], more].concat());
    let inside = [&IN[..], &["--at", "1,2", "--y", "0"]].concat();
    add("town", &inside).unwrap();
    let why = add("town", &["--at", "4,6"]).unwrap_err().to_string();
    assert!(why.contains("in cellar"), "names are the package's: {why}");
    assert!(add("far", &["--at", "90000,0"]).is_err(), "off the ground");
    assert!(add(" ", &["--at", "4,6"]).is_err() && add("a:b", &["--at", "4,6"]).is_err());
    for bad in [
        ["--holder", "bucket"],
        ["--pattern", "plaid"],
        ["--flow", "sideways"],
        ["--color", "red"],
        ["--yaw", "nan"],
    ] {
        assert!(
            add("other", &[&["--at", "4,6"], &bad[..]].concat()).is_err(),
            "{bad:?}"
        );
    }
    let id = stone(&["list"]).unwrap()[0]["id"].as_str().unwrap().to_string();
    for to in ["town", "nowhere"] {
        assert!(stone(&[&["connect", "--id", &id, "--to", to], &IN[..]].concat()).is_err());
    }
}

#[test]
fn renaming_or_removing_a_linkstone_keeps_the_others_here_right_and_undoes_whole() {
    let (_dir, mut e) = open();
    let usual = LinkstoneChange::default();
    let a = e.add_linkstone("a", [4.0, 6.0], &usual).unwrap();
    let b = e.add_linkstone("b", [14.0, 6.0], &usual).unwrap();
    e.connect_linkstone(&b.id, "a").unwrap();
    e.end_stroke();
    let name = |name: &str| LinkstoneChange {
        name: Some(name.into()),
        ..Default::default()
    };
    e.change_linkstone(&a.id, &name("hall")).unwrap();
    assert_eq!(e.linkstone(&b.id).unwrap().links, ["hall"]);
    e.end_stroke();
    e.undo();
    assert_eq!(e.linkstone(&b.id).unwrap().links, ["a"]);
    // Taken from the end that doesn't say it.
    e.disconnect_linkstone(&a.id, "b").unwrap();
    assert!(e.linkstone(&b.id).unwrap().links.is_empty());
    e.end_stroke();
    e.undo();
    e.remove_linkstone(&a.id).unwrap();
    assert!(e.linkstone(&b.id).unwrap().links.is_empty());
}

#[test]
fn a_connection_to_a_stone_that_isnt_there_is_seen() {
    let (dir, _) = with_cellar();
    let mut e = Editing::open(dir.path(), Some("main")).unwrap();
    let usual = LinkstoneChange::default();
    let a = e.add_linkstone("a", [4.0, 6.0], &usual).unwrap();
    let b = e.add_linkstone("b", [14.0, 6.0], &usual).unwrap();
    e.connect_linkstone(&a.id, "b").unwrap();
    e.connect_linkstone(&a.id, "other-world:gate").unwrap();
    e.save().unwrap();
    let mut package = wanderdelve_source::Package::read(dir.path()).unwrap();
    let records = &mut package.lands.get_mut("main").unwrap().records;
    records.remove(crate::linkstones::KIND, &b.id);
    let seen = crate::linkstones::package_stones(&package).remove(0);
    assert_eq!(seen.missing, ["b"], "another package's can't be looked up");
    assert!(seen.connected.is_empty());
}

#[test]
fn a_stone_is_marked_open_and_back() {
    let (_dir, stone) = with_cellar();
    let hall = stone(&["add", "--name", "hall", "--at", "4,6", "--open", "true"]).unwrap();
    assert_eq!(hall["open"], true);
    let id = hall["id"].as_str().unwrap();
    let shut = stone(&["change", "--id", id, "--open", "false"]).unwrap();
    assert!(shut.get("open").is_none(), "left out when it isn't: {shut}");
}
