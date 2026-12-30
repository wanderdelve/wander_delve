use crate::catalog_structures::read_plan;
use crate::plan_moves::*;
use crate::plan_shapes::{reshape, settle};
use crate::plan_stories::*;
use crate::plan_tools::*;
use serde_json::{Value, json};

fn story(id: &str, y: i32, rect: [i32; 4]) -> Value {
    let mut f = json!({"id": id, "y": y, "height": 12, "areas": [], "walls": []});
    reshape(&mut f, |f| f["pieces"] = json!([{"op": "add", "rect": rect}])).unwrap();
    f
}
fn plan(floors: Vec<Value>) -> Value {
    json!({"version": 1, "ground": floors[0]["id"], "floors": floors})
}
fn thick(_: &Value) -> f64 {
    1.
}
fn trouble(p: &Value) -> Vec<(usize, String)> {
    connection_trouble(p, &thick)
}

#[test]
fn a_floor_turns_about_its_middle_and_slides_with_whats_on_it() {
    let mut upper = story("loft", 13, [0, 0, 20, 10]);
    upper["rooms"] = json!([{"outline": [[0, 0], [5, 0], [5, 5]]}]);
    upper["lights"] = json!([{"kind": "sconce", "at": [10, 0], "up": 6, "yaw": 0}]);
    upper["objects"] = json!([{"type": "bed", "at": [10, 0], "yaw": 0, "scale": 1}]);
    let mut p = plan(vec![story("ground", 0, [0, 0, 20, 20]), upper]);
    let moved = slide_floor(&mut p, "loft", [1., 2., 0.], 1);
    assert_eq!(moved, [0.; 3]);
    let f = &p["floors"][1];
    assert_eq!(f["y"], 15);
    assert_eq!(f["pieces"][0]["rect"], json!([6, -5, 16, 15]));
    assert_eq!(f["lights"][0]["at"], json!([16, 5]), "north is east now");
    assert_eq!(f["lights"][0]["yaw"], 270);
    assert_eq!(f["objects"][0]["at"], json!([16, 5]));
    assert_eq!(f["objects"][0]["yaw"], -1.571);
    assert_eq!(f["walls"].as_array().unwrap().len(), 4);
    slide_floor(&mut p, "loft", [-1., -2., 0.], -1);
    assert_eq!(p["floors"][1]["pieces"][0]["rect"], json!([0, 0, 20, 10]));
}

#[test]
fn the_entrance_goes_on_the_ground_floors_edge_and_everything_moves_about_it() {
    let mut p = plan(vec![
        story("ground", 0, [0, 0, 20, 10]),
        story("loft", 13, [0, 0, 20, 10]),
    ]);
    p["roofs"] = json!([{"outline": [[0, 0], [20, 0], [20, 10]], "y": 25, "style": "flat"}]);
    assert!(entrance(&p).is_some(), "a corner's on its edge");
    assert_eq!(doorstep(&p, [10.2, 10.4], 1.), Some([10., 10.]));
    assert_eq!(doorstep(&p, [10., 5.], 1.), None);
    let by = anchor_at(&mut p, [10., 10.], "ground");
    assert_eq!(by, [-10., 0., -10.]);
    assert_eq!(p["floors"][1]["pieces"][0]["rect"], json!([-10, -10, 10, 0]));
    assert_eq!(p["roofs"][0]["outline"][2], json!([10, 0]));
    let door = entrance(&p).unwrap();
    assert!(door.out[1] > 0.99, "out is south: {door:?}");

    let mut p = plan(vec![story("ground", 0, [10, 10, 30, 20])]);
    assert!(entrance(&p).is_none());
    assert_eq!(find_entrance(&mut p), [-20., 0., -20.]);
    assert!(entrance(&p).is_some());

    // Slid, the ground floor keeps its entrance, so the rest go the other way.
    let mut p = plan(vec![
        story("ground", 0, [-10, -10, 10, 0]),
        story("loft", 13, [-10, -10, 10, 0]),
    ]);
    assert_eq!(slide_floor(&mut p, "ground", [5., 0., 0.], 0), [-5., 0., 0.]);
    assert_eq!(p["floors"][0]["pieces"][0]["rect"], json!([-10, -10, 10, 0]));
    assert_eq!(p["floors"][1]["pieces"][0]["rect"], json!([-15, -10, 5, 0]));
}

#[test]
fn a_floor_dragged_up_sits_on_walls_near_it() {
    let p = plan(vec![
        story("ground", 0, [0, 0, 20, 10]),
        story("loft", 20, [0, 0, 9, 9]),
    ]);
    assert_eq!(rise_snapped(&p, "loft", 12.2, 1.), 13.);
    assert_eq!(rise_snapped(&p, "loft", 0.9, 1.), 0.);
    assert_eq!(rise_snapped(&p, "loft", 17.3, 1.), 17.);
}

#[test]
fn stairs_climb_to_the_floor_over_and_drag_no_steeper_than_walkers_climb() {
    let mut p = plan(vec![
        story("ground", 0, [0, 0, 60, 60]),
        story("loft", 13, [0, 0, 60, 60]),
    ]);
    for (climb, b) in [
        (Climb::Straight, [32., 50.]),
        (Climb::Switchback, [32., 50.]),
        (Climb::Spiral, [38., 50.]),
    ] {
        let a = if climb == Climb::Spiral {
            [30., 30.]
        } else {
            [24., 50.]
        };
        let b = if climb == Climb::Spiral { [38., 30.] } else { b };
        let c = new_slope(&p, "ground", a, b, "stairs", climb).unwrap();
        p["connections"] = json!([c]);
        assert!(trouble(&p).is_empty(), "{climb:?} {:?} {c}", trouble(&p));
        read_plan(p.as_object().unwrap()).unwrap();
        let deg = steepness(&p, &c).unwrap();
        assert!(deg <= 36., "{climb:?} {deg}");
        for (grip, _, [at, _]) in slope_grips(&p, &c) {
            for to in [at, [at[0], at[1] + 30.], [30., 49.], [0., 0.]] {
                let dragged = slope_dragged(&p, &c, grip, to);
                let deg = steepness(&p, &dragged).unwrap();
                assert!(deg <= STEEPEST_DEG + 1e-9, "{climb:?} {grip:?} {to:?} {deg}");
            }
        }
    }
    assert!(new_slope(&p, "loft", [0., 0.], [8., 0.], "stairs", Climb::Straight).is_err());
}

#[test]
fn a_switchbacks_flights_run_straight_whatever_width_its_drawn() {
    let p = plan(vec![
        story("ground", 0, [0, 0, 60, 60]),
        story("loft", 13, [0, 0, 60, 60]),
    ]);
    for (a, b) in [([24., 50.], [29., 50.]), ([50., 24.], [50., 31.])] {
        let c = new_slope(&p, "ground", a, b, "stairs", Climb::Switchback).unwrap();
        let wide = slope_dragged(&p, &c, Grip::Head, [57., 33.]);
        for c in [c, wide] {
            for f in parts_of(&p, &c).unwrap().flights {
                let straight = f.foot[0] == f.head[0] || f.foot[1] == f.head[1];
                assert!(straight, "{:?} to {:?} of {c}", f.foot, f.head);
            }
        }
    }
}

#[test]
fn stairs_say_whats_wrong_once_the_floors_move() {
    let mut p = plan(vec![
        story("ground", 0, [0, 0, 60, 60]),
        story("loft", 13, [0, 0, 60, 60]),
    ]);
    let c = new_slope(&p, "ground", [24., 50.], [32., 50.], "stairs", Climb::Straight).unwrap();
    p["connections"] = json!([c]);
    let says = |p: &Value, word: &str| {
        let t = trouble(p);
        assert!(t.len() == 1 && t[0].1.contains(word), "{word}: {t:?}");
    };
    let mut away = p.clone();
    slide_floor(&mut away, "loft", [100., 0., 0.], 0);
    says(&away, "upper floor");
    let mut steep = p.clone();
    slide_floor(&mut steep, "loft", [0., 20., 0.], 0);
    says(&steep, "steeper");
    let mut between = p.clone();
    let floors = between["floors"].as_array_mut().unwrap();
    floors.push(story("between", 6, [0, 0, 60, 60]));
    says(&between, "passes through floor between");
    let mut gone = p.clone();
    gone["floors"].as_array_mut().unwrap().truncate(1);
    says(&gone, "hasn't got");
}

fn with_door(mut f: Value, p: [f64; 2]) -> Value {
    let mut whole = plan(vec![f.clone()]);
    let (at, along) = wall_near(&whole, 0, p, 1.5, true).unwrap();
    let id = f["id"].clone();
    let w = at.of_mut(&mut whole).unwrap();
    let o = new_opening(w, "doorway", along, along, &id, &id).unwrap();
    add_opening(w, o);
    f["walls"] = whole["floors"][0]["walls"].clone();
    f
}

#[test]
fn a_passage_bridges_two_doorways_and_follows_them() {
    let mut p = plan(vec![
        with_door(story("ground", 0, [0, 0, 20, 20]), [20., 10.]),
        with_door(story("tower", 4, [40, 0, 60, 20]), [40., 10.]),
    ]);
    let ends = (("ground", [20., 10.]), ("tower", [40., 10.]));
    let c = new_passage(&p, ends.0, ends.1).unwrap();
    assert!(passage_written(&p, &c).unwrap().problem.is_none());
    p["connections"] = json!([c]);
    write_passages(&mut p);
    settle(&mut p, None).unwrap();
    assert_eq!(p["floors"].as_array().unwrap().len(), 3);
    assert_eq!(p["connections"].as_array().unwrap().len(), 2);
    assert!(trouble(&p).is_empty(), "{:?}", trouble(&p));
    read_plan(p.as_object().unwrap()).unwrap();
    // Apart by too much height for the room between them, it says so and writes nothing.
    slide_floor(&mut p, "tower", [0., 40., 0.], 0);
    write_passages(&mut p);
    assert_eq!(p["floors"].as_array().unwrap().len(), 2);
    assert!(trouble(&p)[0].1.contains("steeper"));
    assert!(new_passage(&p, ends.0, ends.1).is_err());
}

#[test]
fn openings_go_slide_and_widen_clear_of_each_other() {
    let id = json!("ground");
    let mut w = json!({"from": [0, 0], "to": [20, 0]});
    let o = new_opening(&w, "doorway", 5., 5., &id, &id).unwrap();
    assert_eq!((&o["along"], &o["width"]), (&json!(2), &json!(6)));
    add_opening(&mut w, o);
    assert!(
        new_opening(&w, "window", 6., 6., &id, &id).is_none(),
        "in its way"
    );
    assert!(
        new_opening(&w, "window", 6., 6., &id, &json!("loft")).is_some(),
        "another floor's"
    );
    let o = new_opening(&w, "window", 10.1, 15.2, &id, &id).unwrap();
    assert_eq!((&o["along"], &o["width"]), (&json!(10), &json!(5)));
    assert_eq!(add_opening(&mut w, o), 1);
    let at = |how, to| {
        let o = slid_opening(&w, 0, how, to).unwrap();
        (o["along"].as_f64().unwrap(), o["width"].as_f64().unwrap())
    };
    assert_eq!(at(Slide::From(5.), 30.), (4., 6.), "up to the window");
    assert_eq!(at(Slide::Near, -5.), (0., 8.));
    assert_eq!(at(Slide::Near, 30.), (7.5, 0.5));
    assert_eq!(at(Slide::Far, 30.), (2., 8.));
}

#[test]
fn a_click_picks_an_opening_then_a_wall_then_each_piece_under_it() {
    let mut f = story("ground", 0, [0, 0, 20, 20]);
    reshape(&mut f, |f| {
        let more = json!({"op": "add", "rect": [0, 0, 10, 10]});
        f["pieces"].as_array_mut().unwrap().push(more);
    })
    .unwrap();
    f["rooms"] = json!([{"outline": [[0, 0], [9, 0], [9, 9]]}]);
    let p = plan(vec![with_door(f, [10., 0.])]);
    let pick = |at, was| part_at(&p, 0, at, 1.5, was);
    assert!(matches!(pick([10., 0.5], None), Some(Part::Opening(_, 0))));
    assert!(matches!(pick([19., 12.], None), Some(Part::Wall(_))));
    let first = pick([5., 5.], None);
    assert_eq!(first, Some(Part::Piece(1)));
    assert_eq!(pick([5., 5.], first), Some(Part::Piece(0)));
    assert_eq!(pick([5., 5.], Some(Part::Piece(0))), Some(Part::Piece(1)));
    assert_eq!(pick([40., 40.], None), None);
    let f = &p["floors"][0];
    assert_eq!(room_at(f, [8., 2.]), Some(0));
    assert_eq!(room_at(f, [2., 8.]), None);
    assert_eq!(snapped(f, [19.4, 19.4], 1.), [20., 20.]);
    assert_eq!(snapped(f, [14.4, 13.6], 1.), [14., 14.]);
}

#[test]
fn floors_are_added_on_top_copied_and_taken_away_with_what_joins_them() {
    let mut p = plan(vec![with_door(story("ground", 0, [0, 0, 40, 40]), [20., 40.])]);
    p["connections"] = json!([]);
    let empty = add_floor(&mut p, None, 1.);
    assert_eq!(p["floors"][1]["y"], 13);
    assert_eq!(top_floor(&p).unwrap()["id"], json!(empty));
    read_plan(p.as_object().unwrap()).unwrap();
    let copy = add_floor(&mut p, Some("ground"), 0.5);
    let f = floor(&p, &copy).unwrap().clone();
    assert_eq!((&f["y"], &f["name"]), (&json!(25.5), &json!("ground copy")));
    assert_eq!(f["pieces"], p["floors"][0]["pieces"]);
    let c = new_slope(&p, "ground", [10., 30.], [18., 30.], "stairs", Climb::Straight).unwrap();
    assert_eq!(c["upper"], json!(empty));
    p["connections"] = json!([c, {"kind": "drop", "floor": copy, "outline": [[0, 0], [4, 0], [4, 4]]}]);
    remove_floor(&mut p, &empty).unwrap();
    assert_eq!(p["connections"].as_array().unwrap().len(), 1);
    remove_floor(&mut p, &copy).unwrap();
    assert!(p.get("connections").is_none());
    assert!(remove_floor(&mut p, "ground").is_err());
}

#[test]
fn another_floor_made_the_ground_floor_is_at_0_with_its_entrance_on_its_edge() {
    let mut p = plan(vec![
        story("cellar", 0, [0, 0, 20, 20]),
        story("hall", 13, [0, 0, 20, 20]),
    ]);
    assert_eq!(make_ground(&mut p, "hall").unwrap(), [-10., -13., -20.]);
    assert_eq!(p["floors"][0]["y"], -13);
    assert_eq!(p["floors"][1]["y"], 0);
    assert!(entrance(&p).is_some());
    let empty = add_floor(&mut p, None, 1.);
    assert!(make_ground(&mut p, &empty).is_err());
}

#[test]
fn roofs_fit_the_top_floor_and_keep_only_what_their_style_has() {
    let mut p = plan(vec![
        story("ground", 0, [0, 0, 20, 20]),
        story("loft", 13, [0, 0, 10, 20]),
    ]);
    fit_roofs(&mut p, "gable").unwrap();
    let r = p["roofs"][0].clone();
    assert_eq!(
        (&r["y"], &r["pitch"], &r["ridge"]),
        (&json!(25), &json!(35), &json!(0))
    );
    assert_eq!(r["outline"], p["floors"][1]["areas"][0]);
    let mut bent = r.clone();
    bent["sag"] = json!(1);
    bent["clip"] = json!(0.5);
    bent["upsweep"] = json!(2);
    let hip = restyled(&bent, "hip");
    assert!(
        hip.get("clip").is_none() && hip["sag"] == 1 && hip["upsweep"] == 2,
        "{hip}"
    );
    let balcony = restyled(&bent, "balcony");
    assert!(
        balcony.get("sag").is_none() && balcony.get("upsweep").is_none() && balcony["edge"] == "rail",
        "{balcony}"
    );
    assert!(restyled(&balcony, "flat").get("edge").is_none());
    read_plan(p.as_object().unwrap()).unwrap();
}

#[test]
fn writing_a_plan_out_again_changes_nothing() {
    let mut p = plan(vec![
        with_door(story("ground", 0, [0, 0, 20, 20]), [20., 10.]),
        with_door(story("tower", 4, [40, 0, 60, 20]), [40., 10.]),
    ]);
    let c = new_passage(&p, ("ground", [20., 10.]), ("tower", [40., 10.])).unwrap();
    p["connections"] = json!([c]);
    let before = p.clone();
    write_plan(&mut p, &before, None).unwrap();
    let once = p.clone();
    write_plan(&mut p, &once, None).unwrap();
    assert_eq!(p, once);
}
