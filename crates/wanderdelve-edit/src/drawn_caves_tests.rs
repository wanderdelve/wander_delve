use crate::cave_ops_tests::{dig, entrance, hill};
use crate::ops::Op;
use serde_json::json;
use std::sync::Arc;
use wanderdelve_ground::Biomes;

#[test]
fn its_drawn_caves_keep_up_with_carving_and_undo() {
    let (_dir, mut e) = hill();
    let t = e.terrain().clone();
    assert!(t.caves().is_empty() && !t.near_caves(800., 800.));
    t.take_changed();
    let mouth = |e: &crate::Editing| {
        let tile = e.terrain().drawn_tile(1, 1, Arc::new(Biomes::default())).unwrap();
        tile.mouth
    };
    assert_eq!(mouth(&e), None);
    dig(&mut e, entrance("den", "e1", 800.));
    let version = t.caves_version();
    assert!(version > 0 && t.near_caves(800., 800.));
    assert_eq!(t.take_changed(), [(1, 1)], "where its mouth opens");
    let pieces = mouth(&e).expect("the ground's left out at its mouth");
    assert!(!pieces.cells.is_empty() && !pieces.corners.is_empty());
    let den = t.caves()[0].clone();
    assert_eq!(
        (den.slug.as_str(), den.entrances.len(), den.mouths.len()),
        ("den", 1, 1)
    );
    assert!(den.bake().meshes().any(|(_, t)| !t.is_empty()));

    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    assert!(t.caves_version() > version);
    assert!(!Arc::ptr_eq(&t.caves()[0], &den), "it's drawn again");
    assert!(t.cave_air(912., 800.).len() == 1);
    let now = t.caves()[0].clone();
    e.show_caves();
    assert!(Arc::ptr_eq(&t.caves()[0], &now), "nothing changed");

    e.undo();
    assert!(t.cave_air(912., 800.).is_empty());
    e.undo();
    assert!(t.caves().is_empty());
    assert_eq!(mouth(&e), None);
}

#[test]
fn ground_changed_over_a_cave_has_it_drawn_again() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let t = e.terrain().clone();
    let (version, all) = (t.caves()[0].version(), t.caves_version());
    let raise = |at| Op::Raise {
        at,
        radius: 20.,
        height: 4.,
    };
    e.apply(&raise([2000., 2000.])).unwrap();
    assert_eq!(
        (t.caves()[0].version(), t.caves_version()),
        (version, all),
        "far off"
    );
    e.apply(&raise([900., 900.])).unwrap();
    assert!(t.caves()[0].version() > version && t.caves_version() > all);
}

#[test]
fn a_ray_meets_a_cave_s_rock_only_from_inside_it() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    let t = e.terrain();
    let from = [880., 14., 800.];
    assert_eq!(t.cave_at(from).as_deref(), Some("den"));
    assert_eq!(t.cave_at([880., 60., 800.]), None, "over the ground");
    assert_eq!(t.cave_at([880., 40., 800.]), None, "in the rock");

    let down = t.cave_hit(from, [0., -1., 0.], 64.).unwrap();
    assert_eq!((down.net.as_str(), down.out), ("den", [0, 1, 0]));
    assert_eq!(down.at[1], 8.);
    assert_eq!(
        (down.rock[1], down.air[1]),
        (4, 8),
        "the blocks either side of the floor"
    );
    let up = t.cave_hit(from, [0., 1., 0.], 64.).unwrap();
    assert_eq!(up.out, [0, -1, 0]);
    let side = t.cave_hit(from, [0., 0., 1.], 64.).unwrap();
    assert_eq!(side.out, [0, 0, -1]);
    assert_eq!(side.rock[2] - side.air[2], 4);

    assert_eq!(t.cave_hit(from, [0., -1., 0.], 2.), None, "too far");
    assert_eq!(t.cave_hit([880., 60., 800.], [0., -1., 0.], 64.), None);
    assert_eq!(t.cave_hit(from, [-1., 0., 0.], 300.), None, "out by its mouth");
}

#[test]
fn caves_near_a_place_are_found_and_new_ones_named() {
    use crate::cave_near::cave_slug;
    let (_dir, mut e) = hill();
    assert_eq!(e.new_cave_name([800., 800.]), "cave-1");
    dig(&mut e, entrance("cave-1", "e1", 800.));
    dig(&mut e, entrance("den", "e2", 900.));
    assert_eq!(e.new_cave_name([800., 800.]), "cave-2");
    assert_eq!(e.caves_near([800., 890.]), ["den", "cave-1"], "nearest first");
    assert!(e.caves_near([800., 2500.]).is_empty());
    assert_eq!(cave_slug("  The Deep, Den! "), "the-deep-den");
    assert!(e.cave_looks("cave-themes").is_empty(), "no packages read");
}

#[test]
fn a_cave_says_where_to_stand_in_it_and_keeps_its_rock_when_only_its_record_changes() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let t = e.terrain().clone();
    let den = t.caves()[0].clone();
    let (at, yaw) = den.spot().unwrap();
    assert_eq!(yaw, 90.);
    assert_eq!(t.cave_at(at).as_deref(), Some("den"));
    assert!(den.laid[0].entrance.problem(&t.heights()).is_none() && !den.laid[0].locked);

    dig(&mut e, json!({"op":"caveLock","id":"e1","locked":true}));
    let locked = t.caves()[0].clone();
    assert!(locked.laid[0].locked);
    dig(&mut e, json!({"op":"caveScore","net":"den","score":"drips"}));
    let scored = t.caves()[0].clone();
    assert_eq!(scored.record["score"], "drips");
    assert_eq!(scored.version(), locked.version(), "its rock's as it was");

    dig(&mut e, json!({"op":"caveLock","id":"e1","locked":false}));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    dig(
        &mut e,
        json!({"op":"caveRoughOut","net":"den","connections":[],"caverns":[
        {"id":"hall","shape":"hall","at":[940,0,860],"size":[32,16,32]}]}),
    );
    dig(&mut e, json!({"op":"caveRemove","id":"e1"}));
    let (at, _) = t.caves()[0].spot().expect("somewhere in it without an entrance");
    assert_eq!(t.cave_at(at).as_deref(), Some("den"));
}

#[test]
fn a_cave_s_blocks_face_its_air() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    let t = e.terrain();
    let (corners, triangles) = t.caves()[0].blocks(t);
    assert!(triangles.len() > 600);
    let corner = |n: u32| -> [f64; 3] { std::array::from_fn(|k| corners[n as usize * 3 + k]) };
    for t3 in triangles.as_chunks::<6>().0 {
        let [a, b, c] = [t3[0], t3[1], t3[2]].map(corner);
        let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let n = [0, 1, 2].map(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]);
        let long = n.iter().map(|v| v * v).sum::<f64>().sqrt();
        // A foot off the face's middle is air before it and rock behind.
        let at = |by: f64| -> [f64; 3] { std::array::from_fn(|k| (a[k] + c[k]) / 2. + n[k] / long * by) };
        let air = |[x, y, z]: [f64; 3]| t.cave_air(x, z).iter().any(|s| s[0] <= y && y < s[1]);
        assert!(air(at(1.)) && !air(at(-1.)), "{a:?} {c:?} faces {n:?}");
    }
}

#[test]
fn things_stand_on_the_ground_drawn_at_a_caves_mouth() {
    let (_dir, mut e) = hill();
    let t = e.terrain().clone();
    let spots = (0..60).flat_map(|i| (0..60).map(move |k| (f64::from(i) + 760.5, f64::from(k) + 770.25)));
    for (x, z) in spots.clone() {
        assert_eq!(t.standing_face(x, z), t.face_at(x, z));
    }
    dig(&mut e, entrance("den", "e1", 800.));
    let tile = t.drawn_tile(1, 1, Arc::new(Biomes::default())).unwrap();
    let drawn = tile.mouth.expect("its mouth").corners;
    let (mut met, mut moved) = (0, 0);
    for piece in drawn.as_chunks::<3>().0 {
        let middle = [0, 1, 2].map(|k| piece.iter().map(|c| f64::from(c[k])).sum::<f64>() / 3.);
        // In its tile, at 512 ft each way.
        let (x, z) = (middle[0] + 512., middle[2] + 512.);
        let stood = t.standing_height(x, z).unwrap();
        assert!(
            (stood - middle[1]).abs() < 1e-3,
            "at {x}, {z}: {stood}, drawn at {middle:?}"
        );
        met += 1;
        moved += usize::from((stood - t.height_at(x, z).unwrap()).abs() > 1.);
    }
    assert!(
        met > 0 && moved > 0,
        "{met} pieces, {moved} off the ground's shape"
    );
    e.undo();
    for (x, z) in spots {
        assert_eq!(t.standing_face(x, z), t.face_at(x, z));
    }
    assert_eq!(t.standing_height(-1e9, 0.), None);
}
