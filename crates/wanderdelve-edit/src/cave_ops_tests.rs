use crate::{Editing, cli_tests::hills};
use serde_json::{Value, json};

/// A Land with a block of ground 50 ft up to dig in, its west face at x 808.
pub(crate) fn hill() -> (tempfile::TempDir, Editing) {
    let dir = hills();
    let mut e = Editing::open(dir.path(), None).unwrap();
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 200);
        }
    }
    e.end_stroke();
    (dir, e)
}

/// Does `op` as a stroke of its own.
pub(crate) fn dig(e: &mut Editing, op: Value) -> Value {
    let done = e.cave_op(&op).unwrap();
    e.end_stroke();
    done
}

pub(crate) fn entrance(net: &str, id: &str, z: f64) -> Value {
    json!({"op":"caveEntrance","net":net,"id":id,"at":[800.,z],"yaw":90,"width":16})
}

fn air(e: &Editing, net: &str, x: f64, z: f64) -> bool {
    e.package.lands["main"].caves.get(net).is_some_and(|c| {
        !wanderdelve_ground::baking::Network::of(&c.voxels)
            .spans_at(x, z)
            .is_empty()
    })
}

#[test]
fn caves_undo_and_redo_with_their_records_and_save() {
    let (dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    assert!(air(&e, "den", 912., 800.));
    e.undo();
    assert!(!air(&e, "den", 912., 800.) && air(&e, "den", 816., 800.));
    assert_eq!(e.cave_networks()[0]["points"], json!([]));
    e.undo();
    assert!(e.cave_networks().is_empty());
    e.redo();
    e.redo();
    assert_eq!(e.cave_networks()[0]["points"][0]["id"], "p1");
    e.save().unwrap();
    assert!(!e.changed());
    let again = Editing::open(dir.path(), None).unwrap();
    assert!(air(&again, "den", 912., 800.));
    assert_eq!(again.cave_networks(), e.cave_networks());
}

#[test]
fn an_entrance_changed_fills_its_old_tube_and_carves_the_new_one() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let mouth = e.cave_networks()[0]["entrances"][0]["mouth"].clone();
    let moved = json!([mouth[0], mouth[1], 840.]);
    dig(
        &mut e,
        json!({"op":"caveSet","id":"e1","fields":{"mouth":moved,"style":"mine"}}),
    );
    assert!(air(&e, "den", 826., 840.) && !air(&e, "den", 826., 800.));
    assert_eq!(e.cave_networks()[0]["entrances"][0]["style"], "mine");
    for fields in [json!({"width":40}), json!({"net":"x"}), json!({"length":20})] {
        let before = e.cave_networks();
        assert!(
            e.cave_op(&json!({"op":"caveSet","id":"e1","fields":fields}))
                .is_err()
        );
        assert_eq!(e.cave_networks(), before);
    }
    e.undo();
    assert!(!air(&e, "den", 826., 840.) && air(&e, "den", 826., 800.));
}

#[test]
fn a_networks_name_and_look_change_and_it_goes_whole() {
    let (dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    dig(&mut e, entrance("other", "e2", 900.));
    e.save().unwrap();
    assert!(
        e.cave_op(&json!({"op":"caveRename","net":"den","to":"other"}))
            .is_err()
    );
    assert!(
        e.cave_op(&json!({"op":"caveRename","net":"den","to":"Big Den"}))
            .is_err()
    );
    dig(&mut e, json!({"op":"caveRename","net":"den","to":"lair"}));
    dig(&mut e, json!({"op":"caveHewn","net":"lair","hewn":true}));
    dig(
        &mut e,
        json!({"op":"caveTheme","net":"lair","theme":"rocks:mined"}),
    );
    dig(&mut e, json!({"op":"caveScore","net":"lair","score":"drips"}));
    dig(&mut e, json!({"op":"caveScore","net":"lair","score":null}));
    dig(
        &mut e,
        json!({"op":"caveAtmosphere","net":"lair","atmosphere":{"light":"#a0c0ff","fogFt":[10,80]}}),
    );
    for wrong in [json!({"fog": "blue"}), json!({"glow": 1}), json!(3)] {
        let op = json!({"op":"caveAtmosphere","net":"lair","atmosphere":wrong});
        assert!(e.cave_op(&op).is_err(), "{wrong}");
    }
    assert!(
        e.cave_op(&json!({"op":"caveHewn","net":"lair","hewn":1}))
            .is_err()
    );
    assert!(
        e.cave_op(&json!({"op":"caveHewn","net":"den","hewn":true}))
            .is_err()
    );
    let lair = &e.cave_networks()[0];
    assert_eq!((&lair["slug"], &lair["hewn"]), (&json!("lair"), &json!(true)));
    assert_eq!(lair["theme"], "rocks:mined");
    assert_eq!(
        lair["atmosphere"],
        json!({"light": "#a0c0ff", "fogFt": [10.0, 80.0]})
    );
    assert!(lair.get("score").is_none());
    assert_eq!(lair["entrances"][0]["net"], "lair");
    assert_eq!(lair["points"][0]["net"], "lair");
    e.save().unwrap();
    let caves = dir.path().join("lands/main/caves");
    assert!(!caves.join("den.voxels").exists() && caves.join("lair.voxels").exists());
    let gone = dig(&mut e, json!({"op":"caveRemove","net":"lair"}));
    assert_eq!(gone["ends"], json!(["e1", "p1"]));
    assert_eq!(e.cave_networks().len(), 1);
    e.undo();
    assert_eq!(e.cave_networks().len(), 2);
    assert!(air(&e, "lair", 912., 800.));
}

#[test]
fn a_refused_operation_changes_nothing() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(&mut e, entrance("other", "e2", 850.));
    let before = e.cave_networks();
    for op in [
        json!({"op":"cavePassage","from":"e1","to":[840,8,850]}),
        json!({"op":"cavePassage","from":"e1","to":"e2"}),
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"wide":20}),
        json!({"op":"caveRemove","id":"e9"}),
        json!({"op":"caveRemove","net":"gone"}),
        json!({"op":"caveFly","net":"den"}),
    ] {
        assert!(e.cave_op(&op).is_err(), "{op}");
        assert_eq!(e.cave_networks(), before);
    }
}
