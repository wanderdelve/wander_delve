use crate::{
    Editing,
    cave_ground::{self, LIFT_FT},
    cave_ops_tests::{dig, entrance, hill},
    cave_stamps_tests::den,
    ops::Op,
};
use serde_json::{Value, json};
use wanderdelve_ground::mouths::Mouth;

fn mouth(e: &Editing) -> Mouth {
    let land = &e.package.lands["main"];
    let den = &land.caves.get("den").unwrap().voxels;
    cave_ground::mouths(land, "den", den).remove(0)
}

fn height(e: &Editing, at: (i64, i64)) -> f64 {
    f64::from(e.terrain().read(|g| g.height(at.0, at.1)).unwrap()) / 4.
}

/// Every corner's height round the hill.
fn heights(e: &Editing) -> Vec<i32> {
    e.terrain().read(|g| {
        (80..150)
            .flat_map(|x| (80..140).map(move |z| (x, z)))
            .map(|(x, z)| g.height(x, z).unwrap())
            .collect()
    })
}

fn raise(at: [f64; 2], radius: f64, height: f64) -> Op {
    Op::Raise { at, radius, height }
}

fn lower(at: [f64; 2], radius: f64, height: f64) -> Op {
    Op::Lower { at, radius, height }
}

#[test]
fn the_ground_cant_be_moved_so_it_breaks_a_cave() {
    let (_dir, mut e) = den();
    let before = heights(&e);
    let m = mouth(&e);
    let [i0, j0, i1, j1] = m.bounds();
    let middle = [(i0 + i1) as f64 * 2., (j0 + j1) as f64 * 2.];
    for (op, why) in [
        (lower([920., 800.], 60., 30.), "open the roof of cave den"),
        (raise(middle, 40., 40.), "a mouth of cave den"),
        (lower(middle, 40., 60.), "a mouth of cave den"),
    ] {
        let said = e.apply(&op).unwrap_err();
        assert!(said.contains(why), "{said}");
        assert_eq!(heights(&e), before);
        assert!(e.replace_stroke(Some(&op)).is_err());
        assert_eq!(heights(&e), before);
    }
    // over its roof the ground goes up freely, and beside the cave either way
    e.apply(&raise([920., 800.], 40., 20.)).unwrap();
    e.apply(&lower([960., 940.], 24., 20.)).unwrap();
    assert_ne!(heights(&e), before);
}

#[test]
fn a_locked_mouths_ground_stays_where_it_is() {
    let (_dir, mut e) = den();
    let lock = |on: bool| json!({"op":"caveLock","id":"e1","locked":on});
    // a little off the ground beyond the mouth, which breaks nothing
    let nudge = {
        let m = mouth(&e);
        let [i0, j0, _, j1] = m.bounds();
        raise([(i0 * 4) as f64 - 4., (j0 + j1) as f64 * 2.], 12., 0.5)
    };
    e.apply(&nudge).unwrap();
    e.undo();
    dig(&mut e, lock(true));
    assert_eq!(e.cave_networks()[0]["entrances"][0]["locked"], true);
    let before = heights(&e);
    let said = e.apply(&nudge).unwrap_err();
    assert!(said.contains("den's locked mouth e1"), "{said}");
    assert_eq!(heights(&e), before);
    let set = json!({"op":"caveSet","id":"e1","fields":{"width":20}});
    assert!(e.cave_op(&set).unwrap_err().contains("unlock it first"));
    dig(&mut e, lock(false));
    assert_eq!(e.cave_networks()[0]["entrances"][0].get("locked"), None);
    e.apply(&nudge).unwrap();
    for (op, why) in [
        (
            json!({"op":"caveLock","id":"e9","locked":true}),
            "no cave entrance",
        ),
        (json!({"op":"caveLock","id":"e1"}), "true or false"),
        (
            json!({"op":"caveLock","id":"e1","locked":true,"net":"den"}),
            "no net",
        ),
    ] {
        assert!(e.cave_op(&op).unwrap_err().contains(why));
    }
}

#[test]
fn a_moved_cave_brings_the_ground_to_its_mouth_and_over_its_air() {
    for by in [[16, 4, -8], [0, 12, 0], [-24, -8, 16]] {
        let (_dir, mut e) = den();
        dig(&mut e, json!({"op":"caveLock","id":"e1","locked":true}));
        let before = heights(&e);
        let was = mouth(&e);
        let done = dig(&mut e, json!({"op":"caveMove","net":"den","by":by}));
        assert_eq!(done["warnings"], json!([]), "{by:?}");
        assert_eq!(done["unlocked"], json!(["e1"]));
        assert!(done["groundMoved"].as_u64().unwrap() > 0);
        let now = mouth(&e);
        assert_eq!(now.points.len(), was.points.len());
        for (n, &[si, sj]) in now.points.iter().enumerate() {
            assert_eq!(now.heights[n], was.heights[n] + f64::from(by[1]));
            if si % 2 == 0 && sj % 2 == 0 {
                assert_eq!(height(&e, (si / 2, sj / 2)), now.heights[n], "{by:?} {si},{sj}");
            }
        }
        // nowhere but in its mouth does its air come near the top of the ground
        let land = &e.package.lands["main"];
        let air = wanderdelve_ground::baking::Network::of(&land.caves.get("den").unwrap().voxels);
        for x in (780..1000).step_by(4) {
            for z in (720..880).step_by(4) {
                let (x, z) = (f64::from(x) + 2., f64::from(z) + 2.);
                let spans = air.spans_at(x, z);
                if spans.iter().any(|s| s.open) || now.inside(x / 4., z / 4.) {
                    continue;
                }
                let on_edge = now
                    .points
                    .iter()
                    .any(|&[si, sj]| ((si * 4) as f64 - x).abs() <= 8. && ((sj * 4) as f64 - z).abs() <= 8.);
                for s in spans.iter().filter(|_| !on_edge) {
                    let ground = e.terrain().height_at(x, z).unwrap();
                    assert!(ground >= s.ceiling as f64 + LIFT_FT, "{by:?} {x},{z}");
                }
            }
        }
        e.undo();
        assert_eq!(heights(&e), before);
        assert_eq!(e.cave_networks()[0]["entrances"][0]["locked"], true);
    }
}

#[test]
fn the_ground_brought_to_a_mouth_can_be_walked() {
    let dir = crate::cli_tests::hills();
    let e = Editing::open(dir.path(), None).unwrap();
    for by in [-30., -12., 3., 20., 32.] {
        let at = height(&e, (100, 100)) + by;
        let points = vec![[200, 200], [204, 200], [204, 204], [200, 204]];
        let mouth = Mouth {
            net: "den".into(),
            entrance: "e1".into(),
            locked: false,
            heights: vec![at; points.len()],
            points,
        };
        e.terrain().edit(|ground| {
            let met = cave_ground::meet(ground, "den", &Default::default(), &[mouth]);
            assert!(met.warnings.is_empty());
            met.heights
                .iter()
                .map(|&((gx, gz), h)| {
                    ground.set_height(gx, gz, h);
                    (gx, gz)
                })
                .collect()
        });
        assert_eq!(height(&e, (102, 102)), at);
        let steepest = (80..125)
            .flat_map(|x| (80..125).map(move |z| (x, z)))
            .filter_map(|(x, z)| e.terrain().steepness(x, z))
            .fold(0., f64::max);
        assert!(steepest < 45., "{by} ft: {steepest}");
        e.terrain().edit(|ground| {
            (80..125)
                .flat_map(|x| (80..125).map(move |z| (x, z)))
                .map(|(x, z)| {
                    ground.set_height(x, z, 40);
                    (x, z)
                })
                .collect()
        });
    }
}

#[test]
fn a_cave_moved_too_far_from_the_ground_leaves_it_and_says_so() {
    let (_dir, mut e) = den();
    let done = dig(&mut e, json!({"op":"caveMove","net":"den","by":[0,200,0]}));
    let warnings = done["warnings"].as_array().unwrap();
    assert!(
        warnings[0].as_str().unwrap().contains("entrance e1 is up to"),
        "{done}"
    );
    assert!(warnings[1].as_str().unwrap().contains("short of"), "{done}");
    // off the Land there's no ground to bring
    let off = dig(&mut e, json!({"op":"caveMove","net":"den","by":[-80000,0,0]}));
    assert!(
        off["warnings"][0].as_str().unwrap().contains("there's no ground"),
        "{off}"
    );
    let still = dig(&mut e, json!({"op":"caveMove","net":"den","by":[0,0,0]}));
    assert_eq!(still["groundMoved"], 0);
}

#[test]
fn a_moved_cave_wont_move_another_caves_locked_mouth() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(&mut e, entrance("other", "e2", 880.));
    dig(&mut e, json!({"op":"caveLock","id":"e2","locked":true}));
    let before = (heights(&e), e.cave_networks());
    let near = json!({"op":"caveMove","net":"den","by":[0,12,40]});
    let said = e.cave_op(&near).unwrap_err();
    assert!(said.contains("other's locked mouth e2"), "{said}");
    assert_eq!((heights(&e), e.cave_networks()), before);
}

#[test]
fn erosion_leaves_the_ground_it_would_break_a_cave_with() {
    let erode = |e: &mut Editing, in_window: bool| {
        if in_window {
            let pass = crate::erosion::Pass::Erode(crate::erosion::Style::Hills);
            let job = e.erode(None, pass, 20, Box::new(|| {}));
            e.finish_job(job).unwrap();
        } else {
            let op: Op = serde_json::from_value(json!({"op":"erode","amount":20})).unwrap();
            e.apply(&op).unwrap();
            e.end_stroke();
        }
    };
    for in_window in [true, false] {
        let (_dir, mut e) = den();
        dig(&mut e, json!({"op":"caveLock","id":"e1","locked":true}));
        let before = heights(&e);
        let m = mouth(&e);
        let edge: Vec<_> = m
            .points
            .iter()
            .filter(|p| p[0] % 2 == 0 && p[1] % 2 == 0)
            .map(|p| (p[0] / 2, p[1] / 2))
            .collect();
        let was: Vec<f64> = edge.iter().map(|&at| height(&e, at)).collect();
        erode(&mut e, in_window);
        assert_ne!(heights(&e), before, "it wears the hill down");
        let now: Vec<f64> = edge.iter().map(|&at| height(&e, at)).collect();
        assert_eq!(now, was);
        e.undo();
        assert_eq!(heights(&e), before);
    }
}

#[test]
fn a_lock_saves() {
    let (dir, mut e) = den();
    dig(&mut e, json!({"op":"caveLock","id":"e1","locked":true}));
    e.save().unwrap();
    let again = Editing::open(dir.path(), None).unwrap();
    let locked: &Value = &again.cave_networks()[0]["entrances"][0]["locked"];
    assert_eq!(locked, true);
}

#[test]
fn an_entrance_at_a_cliffs_foot_can_be_walked_into() {
    // the cliff's rise, quarter feet, how it runs, and how the entrance goes in
    for (rise, skew, at, yaw, style) in [
        (112, 0., 800., 90, "natural"),
        (160, 0., 800., 90, "mine"),
        (320, 0.5, 800., 60, "natural"),
        (320, 1., 800., 45, "natural"),
        (320, 1., 799., 45, "mine"),
    ] {
        let dir = crate::cli_tests::hills();
        let mut e = Editing::open(dir.path(), None).unwrap();
        for x in 80..=135 {
            for z in 80..=125 {
                let up = (x - 100) as f64 + (z - 100) as f64 * skew > 0.5;
                e.set_height((x, z), if up { 48 + rise } else { 48 });
            }
        }
        e.end_stroke();
        let mut op = entrance("den", "e1", 800.);
        (op["at"], op["yaw"], op["style"]) = (json!([at, 800.]), json!(yaw), json!(style));
        let what = op.to_string();
        dig(&mut e, op);
        let m = mouth(&e);
        let (s, c) = f64::from(yaw).to_radians().sin_cos();
        let inside = |x: f64, z: f64| m.inside(x / 4., z / 4.);
        // the way in along its middle, up to the mouth's edge
        let mut way = (0..160).map(|n| f64::from(n) / 4. - 28.);
        let mut edge = None;
        for d in way.by_ref() {
            let (x, z) = (at + 0.1 + s * d, 800.1 + c * d);
            if inside(x, z) {
                edge = Some((x, z));
                break;
            }
            let (_, slope) = e.terrain().standing_face(x, z).unwrap();
            assert!(slope.atan().to_degrees() < 50., "{what} at {x}, {z}: {slope}");
        }
        let (x, z) = edge.expect("the way goes in");
        let (out, _) = e.terrain().standing_face(x - s * 0.3, z - c * 0.3).unwrap();
        assert!((out - 12.).abs() < 1., "{what}: its edge is at {out}");
    }
}

#[test]
fn the_ground_at_an_entrances_foot_can_still_be_touched_up() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let [i0, j0, ..] = mouth(&e).bounds();
    let foot = ((i0 / 2), (j0 / 2 + 1));
    let was = height(&e, foot);
    for by in [0.25, -0.25] {
        let heights = [(foot, ((was + by) * 4.) as i32)];
        let land = &e.package.lands["main"];
        e.terrain()
            .read(|g| cave_ground::guard(land, g, &heights, None))
            .unwrap();
    }
}
