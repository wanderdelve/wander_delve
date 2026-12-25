use crate::{
    Editing,
    cave_air::{Air, Cuts, close_pockets, fill, slivers},
    cave_ops_tests::{dig, entrance, hill},
    cave_stamps::KINDS,
};
use serde_json::{Value, json};
use wanderdelve_ground::baking::Network;

/// A den with a straight passage 48 ft wide and 32 high, its floor at 8 ft, running east from
/// x 840 to 960 along z 800.
pub(crate) fn den() -> (tempfile::TempDir, Editing) {
    let (dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let wide = json!({"op":"cavePassage","from":"e1","to":[960,8,800],"id":"p1","width":48,"height":32});
    dig(&mut e, wide);
    (dir, e)
}

/// The air over (x, z), [floor, roof] each, feet.
pub(crate) fn spans(e: &Editing, x: f64, z: f64) -> Vec<[f64; 2]> {
    let caves = &e.package.lands["main"].caves;
    Network::of(&caves.get("den").unwrap().voxels)
        .spans_at(x, z)
        .iter()
        .map(|s| [s.floor as f64, s.ceiling as f64])
        .collect()
}

fn stamp(kind: &str, at: [f64; 3], yaw: f64) -> Value {
    json!({"op":"caveStamp","net":"den","kind":kind,"at":at,"yaw":yaw})
}

#[test]
fn every_stamp_changes_the_cave_and_undoes() {
    let (_dir, mut e) = den();
    let before = e.package.lands["main"].caves.clone();
    for kind in KINDS {
        // the ones cut into a wall go in the south one, the rest on the floor
        let at = match kind.name {
            "alcove" | "niche" => [900., 8., 820.],
            _ => [900., 8., 800.],
        };
        let op = match kind.name {
            "ledge" | "overhang" => stamp(kind.name, [900., 20., 800.], 0.),
            _ => stamp(kind.name, at, 0.),
        };
        let done = e
            .cave_op(&op)
            .unwrap_or_else(|why| panic!("{}: {why}", kind.name));
        e.end_stroke();
        assert_eq!(done["stamp"], kind.name);
        assert_ne!(
            e.package.lands["main"].caves.get("den"),
            before.get("den"),
            "{}",
            kind.name
        );
        e.undo();
        assert_eq!(
            e.package.lands["main"].caves.get("den"),
            before.get("den"),
            "{}",
            kind.name
        );
    }
}

#[test]
fn a_stamp_fills_and_opens_where_its_turned() {
    let (_dir, mut e) = den();
    let [floor, roof] = spans(&e, 902., 802.)[0];
    dig(&mut e, stamp("pillar", [902., floor, 802.], 0.));
    assert!(
        spans(&e, 902., 802.).iter().all(|s| s[0] >= floor + 40.),
        "{roof}"
    );
    // a step down runs from where it's put the way it faces: east at yaw 90
    dig(&mut e, stamp("stepDown", [920., floor, 800.], 90.));
    assert_eq!(spans(&e, 930., 802.)[0][0], floor - 4.);
    assert_eq!(spans(&e, 914., 802.)[0][0], floor);
    // a stair climbs 4 ft a step
    dig(&mut e, stamp("cutStair", [860., floor, 800.], 90.));
    let steps: Vec<_> = [864., 873., 882., 891.].map(|x| spans(&e, x, 802.)[0][0]).into();
    assert_eq!(steps, [4., 8., 12., 16.].map(|h| floor + h));
}

#[test]
fn a_stamp_that_cant_be_put_changes_nothing() {
    let (_dir, mut e) = den();
    dig(&mut e, entrance("other", "e2", 860.));
    let before = e.package.lands["main"].caves.clone();
    for (op, why) in [
        (stamp("door", [900., 8., 800.], 0.), "give kind"),
        (stamp("pillar", [900., 8., 900.], 0.), "changes nothing"),
        (json!({"op":"caveStamp","net":"den","kind":"pillar"}), "give at"),
        (
            json!({"op":"caveStamp","net":"den","kind":"pillar","at":[900,8,800],"size":[1,9,9]}),
            "give size",
        ),
        (
            json!({"op":"caveStamp","net":"den","kind":"alcove","at":[820,8,812],"size":[16,10,40]}),
            "too close to cave other",
        ),
        (
            stamp("pillar", [900., 8., 800.], 0.)
                .as_object()
                .map(|o| {
                    let mut o = o.clone();
                    o.insert("tall".into(), json!(4));
                    json!(o)
                })
                .unwrap(),
            "no tall",
        ),
    ] {
        let err = e.cave_op(&op).unwrap_err();
        assert!(err.contains(why), "{err}");
        assert_eq!(e.package.lands["main"].caves.get("den"), before.get("den"));
    }
}

#[test]
fn a_network_moves_whole_and_saves() {
    let (dir, mut e) = den();
    dig(&mut e, entrance("other", "e2", 900.));
    let was = e.cave_networks()[0].clone();
    let moved = dig(&mut e, json!({"op":"caveMove","net":"den","by":[16,4,-8]}));
    assert_eq!(moved["moved"], "den");
    let now = e.cave_networks()[0].clone();
    let add = |p: &Value| {
        json!([
            p[0].as_f64().unwrap() + 16.,
            p[1].as_f64().unwrap() + 4.,
            p[2].as_f64().unwrap() - 8.
        ])
    };
    assert_eq!(now["points"][0]["at"], add(&was["points"][0]["at"]));
    assert_eq!(now["entrances"][0]["mouth"], add(&was["entrances"][0]["mouth"]));
    assert_eq!(
        now["box"][0].as_i64().unwrap(),
        was["box"][0].as_i64().unwrap() + 16
    );
    assert_eq!(spans(&e, 918., 794.)[0][0], 12.);
    for by in [json!([4, 0, 0]), json!([0, 2, 0]), json!([0, 0, 96]), json!("up")] {
        assert!(
            e.cave_op(&json!({"op":"caveMove","net":"den","by":by})).is_err(),
            "{by}"
        );
    }
    // up out of the hill, its entrance meets no ground
    let off = dig(&mut e, json!({"op":"caveMove","net":"den","by":[0,200,0]}));
    assert!(off["warnings"][0].as_str().unwrap().contains("e1"), "{off}");
    e.undo();
    e.save().unwrap();
    let again = Editing::open(dir.path(), None).unwrap();
    assert_eq!(again.cave_networks(), e.cave_networks());
    // the tube it last carved moved too, so taking the entrance away fills it
    dig(&mut e, json!({"op":"caveRemove","id":"e1"}));
    assert!(spans(&e, 834., 794.).is_empty());
}

/// A room of columns from (0, 0) to (x, z), 0 to 12 ft up.
fn room(x: i32, z: i32) -> Cuts {
    (0..x)
        .flat_map(|i| {
            (0..z).map(move |j| {
                (
                    (i * 4, j * 4),
                    vec![Air {
                        lo: 0,
                        hi: 12,
                        open: false,
                    }],
                )
            })
        })
        .collect()
}

#[test]
fn slivers_no_one_can_reach_are_filled() {
    let high = |_: f64, _: f64| Some(100.);
    let mut cols = room(5, 5);
    cols.insert(
        (20, 0),
        vec![Air {
            lo: 8,
            hi: 20,
            open: false,
        }],
    ); // too high to step up to
    cols.insert(
        (40, 0),
        vec![Air {
            lo: 0,
            hi: 12,
            open: false,
        }],
    ); // apart
    cols.insert(
        (20, 8),
        vec![Air {
            lo: 4,
            hi: 16,
            open: false,
        }],
    ); // a step up
    for i in 0..5 {
        cols.insert(
            (60 + i * 4, 0),
            vec![Air {
                lo: 0,
                hi: 12,
                open: false,
            }],
        ); // a cave of its own
    }
    assert_eq!(slivers(&mut cols, high), 2);
    assert!(!cols.contains_key(&(20, 0)) && !cols.contains_key(&(40, 0)));
    assert!(cols.contains_key(&(20, 8)) && cols.contains_key(&(60, 0)));
    assert_eq!(slivers(&mut cols, high), 0);
}

#[test]
fn filling_closes_the_small_pockets_it_leaves() {
    let high = |_: f64, _: f64| Some(100.);
    let mut cols = room(9, 1);
    let rock: Cuts = [(
        (8, 0),
        vec![Air {
            lo: 0,
            hi: 40,
            open: false,
        }],
    )]
    .into();
    fill(&mut cols, &rock);
    close_pockets(&mut cols, &rock, high);
    // two columns of 3 voxels on one side, six on the other
    assert_eq!(
        cols.keys().map(|k| k.0).collect::<Vec<_>>(),
        [12, 16, 20, 24, 28, 32]
    );
    // air open to the ground stays
    let mut cols = room(2, 1);
    close_pockets(&mut cols, &rock, |_, _| Some(10.));
    assert_eq!(cols.len(), 2);
}

#[test]
fn a_cut_stair_bakes_into_a_climb_a_character_walks_up_and_one_too_steep_isnt_put() {
    for [w, h, d] in [[16., 16., 36.], [16., 16., 16.], [16., 32., 32.]] {
        let (_dir, mut e) = den();
        let [floor, _] = spans(&e, 902., 802.)[0];
        let mut op = stamp("cutStair", [860., floor, 800.], 90.);
        op["size"] = json!([w, h, d]);
        dig(&mut e, op);
        e.save().unwrap();
        let stock = [
            wanderdelve_source::testing::folder(),
            wanderdelve_source::testing::stock_folder(),
        ];
        e.read_biomes(&stock).unwrap();
        let (g, _) = e.ground_as_edited().unwrap();
        let (foot, top) = ([854., floor, 800.], [859. + d, floor + h, 800.]);
        assert!(wanderdelve_nav::reaches(&g, foot, top), "up {h} ft in {d}");
    }
    let (_dir, mut e) = den();
    let mut steep = stamp("cutStair", [860., 8., 800.], 90.);
    steep["size"] = json!([16, 16, 12]);
    let err = e.cave_op(&steep).unwrap_err();
    assert!(err.contains("a depth of 16 ft or more"), "{err}");
}
