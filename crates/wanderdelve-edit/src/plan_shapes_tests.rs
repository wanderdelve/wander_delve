use crate::plan_shapes::*;
use crate::plan_walls::Wall;
use serde_json::{Value, json};

/// A floor drawn a piece at a time, as the builder draws it.
fn drawn(pieces: Vec<Value>) -> Value {
    let mut f = json!({"id": "ground", "y": 0, "height": 12, "areas": [], "walls": []});
    reshape(&mut f, |f| f["pieces"] = json!(pieces)).unwrap();
    f
}
fn add(rect: [i32; 4]) -> Value {
    json!({"op": "add", "rect": rect})
}
fn walls(f: &Value) -> &Vec<Value> {
    f["walls"].as_array().unwrap()
}
fn total(f: &Value) -> f64 {
    walls(f)
        .iter()
        .map(|w| Wall::read(w).unwrap().edge().length)
        .sum()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_rectangle_is_an_area_with_a_wall_down_each_side() {
    let f = drawn(vec![add([0, 0, 20, 10])]);
    assert_eq!(f["areas"].as_array().unwrap().len(), 1);
    assert_eq!(f["areas"][0].as_array().unwrap().len(), 4);
    assert_eq!(walls(&f).len(), 4);
    assert!(near(total(&f), 60.));
    let f = drawn(vec![add([0, 0, 20, 10]), add([10, 0, 20, 30])]);
    assert_eq!(f["areas"][0].as_array().unwrap().len(), 6);
    assert!(near(total(&f), 100.));
}

#[test]
fn a_courtyard_cut_out_is_walled_and_a_hole_isnt() {
    let court = drawn(vec![
        add([0, 0, 30, 30]),
        json!({"op": "cut", "rect": [10, 10, 20, 20]}),
    ]);
    assert_eq!(court["holes"].as_array().unwrap().len(), 1);
    assert!(near(total(&court), 160.));
    let well = drawn(vec![
        add([0, 0, 30, 30]),
        json!({"op": "hole", "rect": [10, 10, 20, 20]}),
    ]);
    assert_eq!(well["holes"].as_array().unwrap().len(), 1);
    assert!(near(total(&well), 120.));
}

#[test]
fn a_circle_stays_round_and_joins_a_rectangle_with_an_arc() {
    let f = drawn(vec![json!({"op": "add", "circle": [0, 0, 8]})]);
    let area = f["areas"][0].as_array().unwrap();
    assert_eq!(area.len(), 2);
    assert!(area.iter().all(|c| near(c[2].as_f64().unwrap().abs(), 180.)));
    assert_eq!(walls(&f).len(), 2);
    assert!((total(&f) - 16. * std::f64::consts::PI).abs() < 0.5);

    let f = drawn(vec![
        add([0, 0, 20, 10]),
        json!({"op": "add", "circle": [20, 5, 5]}),
    ]);
    assert_eq!(f["areas"].as_array().unwrap().len(), 1);
    let arcs: Vec<_> = walls(&f).iter().filter(|w| w.get("arc").is_some()).collect();
    assert_eq!(arcs.len(), 1);
    assert!((arcs[0]["arc"].as_f64().unwrap().abs() - 180.).abs() < 1.);
    assert!(
        walls(&f)
            .iter()
            .all(|w| w["from"][0].is_i64() && w["to"][1].is_i64())
    );
}

#[test]
fn a_wall_taken_away_stays_away_and_new_edge_is_walled() {
    let mut f = drawn(vec![add([0, 0, 20, 10])]);
    let south = json!({"from": [0, 10], "to": [20, 10]});
    reshape(&mut f, |f| unwall(f, &south)).unwrap();
    assert_eq!(walls(&f).len(), 3);
    reshape(&mut f, |f| f["pieces"][0]["rect"] = json!([0, 0, 30, 10])).unwrap();
    // The old east wall went, the new edge is walled and the old south side's still open.
    assert!(near(total(&f), 60.), "{f}");
    assert!(!walls(&f).iter().any(|w| w["from"][0] == 20 && w["to"][0] == 20));
}

#[test]
fn a_wall_is_made_a_rail_or_low_and_bent() {
    let mut f = drawn(vec![add([0, 0, 20, 10])]);
    reshape(&mut f, |f| {
        restyle(f, &json!({"from": [0, 10], "to": [10, 10]}), WallKind::Rail);
        restyle(f, &json!({"from": [10, 10], "to": [20, 10]}), WallKind::Low);
    })
    .unwrap();
    let kinds: Vec<_> = walls(&f).iter().map(WallKind::of).collect();
    for (kind, n) in [(WallKind::Full, 3), (WallKind::Rail, 1), (WallKind::Low, 1)] {
        assert_eq!(kinds.iter().filter(|k| **k == kind).count(), n, "{kind:?}");
    }

    let north = json!({"from": [0, 0], "to": [20, 0]});
    reshape(&mut f, |f| curve(f, &north, true)).unwrap();
    assert_eq!(line_along(&f, &north).unwrap()["curved"], true);
    assert_eq!(arc_through([0., 0.], [20., 0.], [10., -10.]), 180.);
    assert_eq!(arc_through([0., 0.], [20., 0.], [10., 0.]), 0.);
    reshape(&mut f, |f| bend(f, &north, [10., 5.])).unwrap();
    let bent: Vec<_> = walls(&f)
        .iter()
        .filter(|w| w.get("arc").is_some())
        .cloned()
        .collect();
    assert_eq!(bent.len(), 1);
    reshape(&mut f, |f| curve(f, &bent[0], false)).unwrap();
    assert!(walls(&f).iter().all(|w| w.get("arc").is_none()));
}

#[test]
fn a_door_stays_where_it_was_as_the_floor_grows() {
    let mut f = drawn(vec![add([0, 0, 20, 10])]);
    let north = walls(&f)
        .iter()
        .position(|w| w["from"][1] == 0 && w["to"][1] == 0)
        .unwrap();
    f["walls"][north]["openings"] = json!([{"kind": "doorway", "along": 8, "width": 4, "height": 8}]);
    f["walls"][north]["paint"] = json!({"left": "marble"});
    reshape(&mut f, |f| f["pieces"][0]["rect"] = json!([0, 0, 30, 10])).unwrap();
    let with: Vec<_> = walls(&f).iter().filter(|w| w.get("openings").is_some()).collect();
    assert_eq!(with.len(), 1);
    assert_eq!(with[0]["paint"]["left"], "marble");
    let e = Wall::read(with[0]).unwrap().edge();
    let at = e.point_at((with[0]["openings"][0]["along"].as_f64().unwrap() + 2.) / e.length);
    assert!((at[0] - 10.).abs() < 0.6 && at[1] == 0.);
}

#[test]
fn a_railed_hole_takes_its_rail_with_it() {
    let hole = |x: i32| json!({"op": "hole", "rect": [x, 4, x + 4, 8], "rail": true});
    let rails = |f: &Value| {
        let mut out: Vec<_> = walls(f)
            .iter()
            .filter(|w| w["rail"] == true)
            .map(|w| w["from"][0].as_i64().unwrap())
            .collect();
        out.sort();
        out
    };
    let mut f = drawn(vec![add([0, 0, 20, 20]), hole(4)]);
    assert_eq!(rails(&f), [4, 4, 8, 8]);
    reshape(&mut f, |f| f["pieces"][1] = hole(10)).unwrap();
    assert_eq!(rails(&f), [10, 10, 14, 14]);
    reshape(&mut f, |f| {
        f["pieces"][1].as_object_mut().unwrap().remove("rail");
    })
    .unwrap();
    assert_eq!(rails(&f), [0; 0]);
    assert_eq!(walls(&f).len(), 4);
}

#[test]
fn a_floor_drawn_before_it_had_pieces_gets_them_and_keeps_its_doors() {
    let mut f = json!({"id": "ground", "y": 0, "height": 10,
        "areas": [[[0, 0], [20, 0], [20, 10], [0, 10]]],
        "walls": [{"from": [0, 0], "to": [20, 0], "openings": [{"kind": "doorway", "along": 2, "width": 4, "height": 8}]},
                  {"from": [20, 0], "to": [20, 10]}, {"from": [0, 10], "to": [0, 0], "rail": true}]});
    let walls_before = f["walls"].clone();
    reshape(&mut f, |_| {}).unwrap();
    assert_eq!(f["pieces"][0]["op"], "add");
    assert_eq!(f["walls"], walls_before);
    reshape(&mut f, |f| {
        f["pieces"].as_array_mut().unwrap().push(add([0, 10, 20, 20]));
    })
    .unwrap();
    assert_eq!(f["areas"].as_array().unwrap().len(), 1);
    assert!(walls(&f).iter().any(|w| w.get("openings").is_some()));
}

#[test]
fn a_wall_off_its_floor_says_where() {
    let mut f = drawn(vec![add([0, 0, 20, 10])]);
    reshape(&mut f, |f| {
        f["lines"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from": [10, -5], "to": [10, 15]}));
    })
    .unwrap();
    let across: Vec<_> = walls(&f)
        .iter()
        .filter(|w| w["from"][0] == 10 && w["to"][0] == 10)
        .collect();
    let off: Vec<_> = across.iter().map(|w| off_floor(&f, w).len()).collect();
    assert_eq!(off, [1, 0, 1]);
    assert_eq!(
        walls(&f).iter().filter(|w| !off_floor(&f, w).is_empty()).count(),
        2
    );
}

#[test]
fn pieces_move_and_resize_by_their_handles() {
    let rect = add([0, 0, 4, 4]);
    assert_eq!(moved_piece(&rect, [2., -1.])["rect"], json!([2, -1, 6, 3]));
    let round = json!({"op": "add", "circle": [1, 1, 3]});
    assert_eq!(moved_piece(&round, [1., 1.])["circle"], json!([2, 2, 3]));
    assert_eq!(piece_handles(&rect).len(), 8);
    let corner = Handle::Sides(Some(2), Some(3));
    assert_eq!(
        resized_piece(&rect, corner, [9., 7.])["rect"],
        json!([0, 0, 9, 7])
    );
    assert_eq!(
        resized_piece(&rect, corner, [-9., -7.])["rect"],
        json!([0, 0, 1, 1]),
        "its sides never meet"
    );
    assert_eq!(resized_piece(&round, Handle::Radius, [1., 7.])["circle"][2], 6);
    let outline = json!({"op": "add", "outline": [[0, 0], [4, 0, 90], [4, 4]]});
    assert_eq!(moved_piece(&outline, [1., 1.])["outline"][1], json!([5, 1, 90]));
    assert_eq!(
        resized_piece(&outline, Handle::Corner(1), [8., 0.])["outline"][1],
        json!([8, 0, 90])
    );
}

#[test]
fn a_floor_can_be_emptied() {
    let mut f = drawn(vec![add([0, 0, 4, 4])]);
    reshape(&mut f, |f| f["pieces"] = json!([])).unwrap();
    assert_eq!((&f["areas"], &f["walls"]), (&json!([]), &json!([])));
}

#[test]
fn floors_side_by_side_share_the_wall_between_them_with_both_their_doors() {
    let mut hall = drawn(vec![add([0, 0, 20, 30])]);
    hall["height"] = json!(40);
    let mut floors = vec![hall];
    for (n, y) in [0, 14, 28].into_iter().enumerate() {
        let mut room = drawn(vec![add([20, 0, 40, 30])]);
        room["id"] = json!(format!("room{n}"));
        room["y"] = json!(y);
        room["height"] = json!(13);
        floors.push(room);
    }
    let along = |f: &Value| -> Vec<Value> {
        walls(f)
            .iter()
            .filter(|w| w["from"][0] == 20 && w["to"][0] == 20)
            .cloned()
            .collect()
    };
    for w in floors[2]["walls"].as_array_mut().unwrap() {
        if w["from"][0] == 20 && w["to"][0] == 20 {
            w["openings"] = json!([{"kind": "doorway", "along": 10, "width": 4, "height": 8}]);
        }
    }
    let mut plan = json!({"floors": floors});
    settle(&mut plan, None).unwrap();
    for n in 1..4 {
        assert!(along(&plan["floors"][n]).is_empty());
    }
    let shared = along(&plan["floors"][0]);
    assert_eq!(shared.len(), 1);
    assert_eq!(
        (&shared[0]["height"], &shared[0]["shared"]),
        (&json!(41), &json!(true))
    );
    assert_eq!(shared[0]["openings"].as_array().unwrap().len(), 1);
    assert_eq!(shared[0]["openings"][0]["floor"], "room1");
    let again = plan.clone();
    settle(&mut plan, None).unwrap();
    assert_eq!(plan, again, "settled already");

    // Taken away from beside it, the hall has its own wall back.
    plan["floors"].as_array_mut().unwrap().truncate(1);
    settle(&mut plan, None).unwrap();
    let own = along(&plan["floors"][0]);
    assert!(own[0].get("shared").is_none() && own[0].get("height").is_none());
}

#[test]
fn a_round_floor_with_a_round_hole_is_a_plan_that_reads() {
    use crate::catalog_structures::read_plan;
    let mut f = json!({"id": "ground", "y": 0, "height": 12, "areas": [], "walls": []});
    reshape(&mut f, |f| {
        f["pieces"] = json!([{"op": "add", "circle": [0, 0, 20]}, {"op": "cut", "circle": [0, 0, 5]}]);
    })
    .unwrap();
    assert_eq!(f["areas"][0].as_array().unwrap().len(), 2, "{}", f["areas"]);
    assert_eq!(f["holes"].as_array().unwrap().len(), 1);
    let plan = json!({"id": "tower", "name": "Tower", "version": 1, "ground": "ground", "floors": [f]});
    read_plan(plan.as_object().unwrap()).unwrap();
    let mut flat = plan.clone();
    flat["floors"][0]["areas"] = json!([[[0, 0], [9, 0]]]);
    assert!(
        read_plan(flat.as_object().unwrap()).is_err(),
        "two corners with no curve"
    );
}

#[test]
fn a_walkable_hole_stays_floor_as_it_s_walked_and_is_written_out_clear() {
    let f = drawn(vec![
        add([0, 0, 30, 30]),
        json!({"op": "hole", "rect": [10, 10, 14, 14], "walkable": true}),
    ]);
    assert!(f["holes"].as_array().is_none_or(Vec::is_empty), "{}", f["holes"]);
    assert!(near(total(&f), 120.), "no walls round it");
    let clear = f["clear"].as_array().unwrap();
    assert_eq!(clear.len(), 1);
    assert_eq!(clear[0].as_array().unwrap().len(), 4);
    let plain = drawn(vec![add([0, 0, 30, 30])]);
    assert!(
        plain.get("clear").is_none(),
        "a floor with none says nothing of it"
    );
}
