use crate::cli_tests::package;
use serde_json::json;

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
fn a_repeating_object_s_step_is_a_quarter_foot_to_128_ft_and_its_solid_repeats_too() {
    use crate::{catalog_definitions::Definition::Object, catalog_items_tests::catalog, testing::fields};
    let (_dir, mut c) = catalog();
    let rung = |repeat: &str| json!({"type":"box","at":[0,2,0],"turn":[0,0,0],"size":[3,0.5,0.5],"color":0,"repeat":repeat});
    let ladder = |step: serde_json::Value, repeat: &str| {
        fields(json!({"palette":[{"color":"#806040"}],"step":step,"pieces":[rung(repeat)]}))
    };
    let made = c
        .add_definition(Object, "Ladder", &ladder(json!([0, 4.5, 0]), "each"))
        .unwrap();
    assert_eq!(
        made["solid"]["pieces"][0]["repeat"], "each",
        "its solid repeats as it does"
    );
    assert!(
        c.add_definition(Object, "Ladder", &ladder(json!([0, 4.5, 0]), "end"))
            .is_ok()
    );
    for step in [json!([0, 0, 0]), json!([0, 200, 0]), json!([0, 0.1, 0.1])] {
        let e = c
            .add_definition(Object, "Ladder", &ladder(step, "each"))
            .unwrap_err();
        assert!(e.contains("a quarter foot to 128 ft"), "{e}");
    }
}

#[test]
fn a_ladder_gives_its_spots_near_its_ends() {
    use crate::{catalog_definitions::Definition::Object, catalog_items_tests::catalog, testing::fields};
    let (_dir, mut c) = catalog();
    let ladder = |spots: serde_json::Value| {
        fields(
            json!({"palette":[{"color":"#806040"}],"step":[0,2,0],"ladder":spots,
            "pieces":[{"type":"box","at":[0,1,0],"turn":[0,0,0],"size":[3,0.4,0.4],"color":0,"repeat":"each"}]}),
        )
    };
    let made = c
        .add_definition(
            Object,
            "Ladder",
            &ladder(json!({"foot": [0, 0, -2.5], "top": [0, 0, 2]})),
        )
        .unwrap();
    assert_eq!(made["ladder"]["top"], json!([0, 0, 2]));
    for (spots, said) in [
        (json!({"foot": [0, 0, -40], "top": [0, 0, 2]}), "within 32 ft"),
        (json!({"foot": [0, 0, -2]}), "foot and top spots"),
    ] {
        let e = c.add_definition(Object, "Ladder", &ladder(spots)).unwrap_err();
        assert!(e.contains(said), "{e}");
    }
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
fn a_creature_s_phases_start_by_something_and_use_abilities_there_are() {
    use crate::{catalog_definitions::Definition::Creature, catalog_items_tests::catalog, testing::fields};
    let (_dir, mut c) = catalog();
    c.set_record(
        "kits",
        "beast",
        Some(fields(json!({"abilities":[{"id":"howl"},{"id":"bite"}]}))),
    )
    .unwrap();
    let r = c
        .add_definition(
            Creature,
            "Hydra",
            &fields(json!({"abilities":["beast/bite"],
                "phases":[{"name":"Rage","starts":{"healthBelow":50},"enter":"beast/howl",
                    "tactics":{"type":"priority","abilities":["beast/howl","beast/bite"]}}],
                "intermissions":[{"starts":{"fightSeconds":30},"every":60,"ends":{"phaseSeconds":10},
                    "spot":"pool","away":true}]})),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap();
    assert_eq!(r["phases"][0]["enter"], "beast/howl");
    for (bad, says) in [
        (json!({"phases":[{"starts":{}}]}), "needs something to start it"),
        (
            json!({"phases":[{"starts":{"healthBelow":120}}]}),
            "a health share",
        ),
        (
            json!({"phases":[{"starts":{"addsDead":true},"enter":"beast/sing"}]}),
            "no kit ability",
        ),
        (
            json!({"phases":[{"starts":{"addsDead":true},"tactics":{"type":"rotation"}}]}),
            "tactical order",
        ),
        (
            json!({"phases":[{"starts":{"addsDead":true},"every":30}]}),
            "only an intermission",
        ),
        (
            json!({"phases":[{"starts":{"addsDead":true},"away":true}]}),
            "needs a spot",
        ),
        (
            json!({"intermissions":[{"starts":{"fightSeconds":5}}]}),
            "needs something to end it",
        ),
    ] {
        let err = c.change_definition(Creature, id, &fields(bad)).unwrap_err();
        assert!(err.contains(says), "{err}");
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
fn a_creature_s_kit_abilities_cast_only_abilities_there_are() {
    use crate::{catalog_definitions::Definition::Creature, catalog_items_tests::catalog, testing::fields};
    let (_dir, mut c) = catalog();
    let cast = |name: &str| json!({"effects":[{"type":"castAbility","affects":"self","ability":name}]});
    c.set_record(
        "kits",
        "bugs",
        Some(fields(json!({"abilities":[
            {"id":"spit","ability":cast("burst")},
            {"id":"burst","ability":{}},
            {"id":"hiss","ability":{"effects":[{"type":"status","affects":"self","status":"bugs/charged"}]}},
            {"id":"lost","ability":cast("bugs/gone")}],
            "statuses":[{"id":"bugs/charged","effects":[{"type":"trigger","on":"statusExpires",
                "effect":{"type":"castAbility","affects":"self","ability":"nowhere"}}]}]}))),
    )
    .unwrap();
    assert!(
        c.add_definition(Creature, "Beetle", &fields(json!({"abilities":["bugs/spit"]})))
            .is_ok()
    );
    for (pick, says) in [("bugs/lost", "bugs/gone"), ("bugs/hiss", "nowhere")] {
        let err = c
            .add_definition(Creature, "Beetle", &fields(json!({"abilities":[pick]})))
            .unwrap_err();
        assert!(
            err.contains(says) && err.contains("an ability there isn't"),
            "{err}"
        );
    }
}
