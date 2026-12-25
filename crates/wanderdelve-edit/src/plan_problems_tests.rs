use crate::plan_moves::{Climb, move_floor, new_passage, new_slope, write_passages};
use crate::plan_problems::*;
use crate::plan_shapes::reshape;
use crate::plan_tools::{Part, add_opening, new_opening, wall_near};
use serde_json::{Value, json};

fn story(id: &str, y: i32, rect: [i32; 4]) -> Value {
    let mut f = json!({"id": id, "y": y, "height": 12, "areas": [], "walls": []});
    reshape(&mut f, |f| f["pieces"] = json!([{"op": "add", "rect": rect}])).unwrap();
    f
}

/// Cuts an opening of `kind` in floor `n`'s wall at `p`.
fn cut(plan: &mut Value, n: usize, kind: &str, p: [f64; 2]) {
    let (at, along) = wall_near(plan, n, p, 1.5, true).expect("a wall's there");
    let id = plan["floors"][n]["id"].clone();
    let w = at.of_mut(plan).unwrap();
    let o = new_opening(w, kind, along, along, &id, &id).expect("it fits");
    add_opening(w, o);
}

/// A hall 40 ft square with its door at the entrance, and a loft over it.
fn house() -> Value {
    let mut p = json!({"version": 1, "ground": "hall",
        "floors": [story("hall", 0, [-20, -40, 20, 0]), story("loft", 13, [-20, -40, 20, 0])]});
    cut(&mut p, 0, "doorway", [0., 0.]);
    let c = new_slope(&p, "hall", [-4., -10.], [4., -10.], "stairs", Climb::Straight).unwrap();
    p["connections"] = json!([c]);
    p
}

fn texts(p: &Value) -> Vec<String> {
    problems(p, None, &|_| None).into_iter().map(|p| p.text).collect()
}

#[track_caller]
fn only(p: &Value, word: &str) -> Problem {
    let mut all = problems(p, None, &|_| None);
    assert!(all.len() == 1 && all[0].text.contains(word), "{word}: {all:#?}");
    all.remove(0)
}

#[test]
fn a_sound_house_has_nothing_wrong_and_shutting_it_shuts_all_of_it() {
    let p = house();
    assert_eq!(texts(&p), Vec::<String>::new());
    let mut shut = p.clone();
    shut["floors"][0]["walls"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .for_each(|w| {
            w.as_object_mut().unwrap().remove("openings");
        });
    assert_eq!(texts(&shut).len(), 2);
    assert!(texts(&shut)[0].contains("Nothing reaches floor hall"));
    let mut window = shut.clone();
    cut(&mut window, 0, "window", [0., 0.]);
    assert_eq!(texts(&window).len(), 2, "no one climbs in a window");
    let mut stairless = p.clone();
    stairless["connections"] = json!([]);
    assert_eq!(
        only(&stairless, "Nothing reaches floor loft").floor.as_deref(),
        Some("loft")
    );
}

#[test]
fn a_room_with_no_door_is_named_till_its_dismissed_or_given_one() {
    let mut p = house();
    reshape(&mut p["floors"][0], |f| {
        let walls = [[[10, -40], [10, -30]], [[10, -30], [20, -30]]];
        for [from, to] in walls {
            f["lines"]
                .as_array_mut()
                .unwrap()
                .push(json!({"from": from, "to": to}));
        }
    })
    .unwrap();
    only(&p, "A space of 100 sq ft on floor hall has no way in");
    p["floors"][0]["rooms"] =
        json!([{"name": "Pantry", "outline": [[10, -40], [20, -40], [20, -30], [10, -30]]}]);
    let shut = only(&p, "The room Pantry on floor hall has no way in");
    assert_eq!(shut.part, Some(Part::Room(0)));
    dismiss(&mut p, &shut, true);
    assert!(only(&p, "Pantry").dismissed);
    dismiss(&mut p, &shut, false);
    assert!(!only(&p, "Pantry").dismissed);
    assert!(p.get("dismissed").is_none());
    cut(&mut p, 0, "gap", [10., -35.]);
    assert_eq!(texts(&p), Vec::<String>::new());
}

#[test]
fn the_ground_floor_has_to_be_at_the_ground_with_the_entrance_on_its_edge() {
    let mut p = house();
    move_floor(
        &mut p,
        "hall",
        crate::plan_moves::Move {
            by: [0., 0., -9.],
            ..Default::default()
        },
    );
    let first = &problems(&p, None, &|_| None)[0];
    assert!(first.error && first.text.contains("main entrance"), "{first:?}");
    let mut high = house();
    high["floors"][0]["y"] = json!(4);
    assert!(problems(&high, None, &|_| None)[0].text.contains("is at 4 ft"));
    high["foundation"] = json!("stilts");
    let found = problems(&high, None, &|_| None);
    assert!(!found.iter().any(|p| p.error));
    assert!(found[0].text.contains("stands 4 ft over its entrance"));
}

#[test]
fn doors_onto_nothing_walls_off_the_floor_and_rooms_over_each_other_are_found() {
    let mut p = house();
    cut(&mut p, 1, "archway", [20., -20.]);
    let found = only(&p, "An archway on floor loft opens onto nothing");
    assert!(matches!(found.part, Some(Part::Opening(at, 0)) if at.floor == 1));

    let mut p = house();
    reshape(&mut p["floors"][0], |f| {
        f["lines"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from": [20, -20], "to": [30, -20]}));
    })
    .unwrap();
    let off = only(&p, "A wall on floor hall stands off the floor");
    assert_eq!(off.at.map(|at| at.map(f64::round)), Some([25., -20.]));

    let mut p = house();
    p["floors"][0]["rooms"] = json!([
        {"name": "Bar", "outline": [[-20, -40], [0, -40], [0, -20], [-20, -20]]},
        {"outline": [[0, -40], [10, -40], [10, -20], [0, -20]]},
        {"outline": [[-5, -40], [0, -40], [0, -20], [-5, -20]]}]);
    only(&p, "room 3 overlaps room Bar");
    p["floors"][0]["rooms"] = json!([]);
    p["floors"][0]["lights"] = json!([{"kind": "brazier", "at": [50, 0], "up": 0}]);
    only(&p, "A brazier on floor hall isn't over the floor");
}

#[test]
fn a_light_out_in_the_open_floor_is_found() {
    let mut p = house();
    let lit = |p: &mut Value, l: Value| p["floors"][0]["lights"] = json!([l]);
    // The hall's walls run round [-20, -40] to [20, 0]; its middle's [0, -20].
    lit(
        &mut p,
        json!({"kind": "sconce", "at": [-19.5, -30], "up": 7, "yaw": 90}),
    );
    assert_eq!(texts(&p), Vec::<String>::new(), "on the west wall");
    lit(&mut p, json!({"kind": "brazier", "at": [-6, -4], "up": 0}));
    assert_eq!(texts(&p), Vec::<String>::new(), "beside the doorway");
    lit(&mut p, json!({"kind": "chandelier", "at": [0, -25], "up": 9}));
    assert_eq!(texts(&p), Vec::<String>::new(), "hung in the middle");

    lit(&mut p, json!({"kind": "sconce", "at": [0, -25], "up": 7}));
    only(&p, "A sconce on floor hall isn't on a wall");
    lit(&mut p, json!({"kind": "brazier", "at": [0, -25], "up": 0}));
    let found = only(&p, "A brazier on floor hall stands out in the open floor");
    assert_eq!(found.at, Some([0., -25.]));

    // On the loft, only the hall's west wall rises past it, 30 ft tall, and a sconce hangs on it.
    let mut p = house();
    let walls = p["floors"][1]["walls"].as_array_mut().unwrap();
    walls.retain(|w| w["from"][0] != -20 || w["to"][0] != -20);
    let hall = p["floors"][0]["walls"].as_array_mut().unwrap();
    let west = hall
        .iter_mut()
        .find(|w| w["from"][0] == -20 && w["to"][0] == -20)
        .unwrap();
    west["height"] = json!(30);
    p["floors"][1]["lights"] = json!([{"kind": "sconce", "at": [-19.5, -30], "up": 7, "yaw": 90}]);
    let found = texts(&p);
    assert!(found.iter().all(|t| !t.contains("sconce")), "{found:?}");
    p["floors"][1]["lights"][0]["up"] = json!(20);
    only(&p, "A sconce on floor loft isn't on a wall");
}

#[test]
fn doors_that_swing_into_walls_or_barely_open_are_found() {
    let mut p = house();
    // The opening's wall, and its leaf as the builder writes one out.
    let walls = p["floors"][0]["walls"].as_array().unwrap();
    let w = walls.iter().position(|w| w.get("openings").is_some()).unwrap();
    let leaf = |at: Value, yaw: f64| json!({"type": "door", "at": at, "yaw": yaw, "scale": 1, "height": 9, "footprint": {"rect": [6, 0.2]}, "opening": [w, 0]});
    p["floors"][0]["doors"] = json!([leaf(json!([-3, -3]), std::f64::consts::FRAC_PI_2)]);
    assert_eq!(texts(&p), Vec::<String>::new());
    p["floors"][0]["walls"][w]["openings"][0]["door"] = json!({"open": 0.1});
    only(&p, "leaves only 1.7 ft to go through");
    p["floors"][0]["walls"][w]["openings"][0]["door"] = json!({});
    p["floors"][0]["doors"] = json!([leaf(json!([19, -5]), 0.)]);
    only(&p, "swings into a wall");
}

#[test]
fn a_passage_and_a_hole_are_ways_in_and_a_spiral_needs_a_landing() {
    let mut p = json!({"version": 1, "ground": "hall",
        "floors": [story("hall", 0, [-20, -40, 20, 0]), story("tower", 4, [40, -40, 60, 0])]});
    cut(&mut p, 0, "doorway", [0., 0.]);
    cut(&mut p, 0, "doorway", [20., -20.]);
    cut(&mut p, 1, "doorway", [40., -20.]);
    // Its door's over 1.5 ft up, so without the passage it opens onto nothing.
    assert_eq!(texts(&p).len(), 2);
    let c = new_passage(&p, ("hall", [20., -20.]), ("tower", [40., -20.])).unwrap();
    p["connections"] = json!([c]);
    write_passages(&mut p);
    assert_eq!(texts(&p), Vec::<String>::new());

    let mut p = house();
    p["floors"]
        .as_array_mut()
        .unwrap()
        .push(story("cellar", -12, [-20, -40, 20, 0]));
    only(&p, "Nothing reaches floor cellar");
    reshape(&mut p["floors"][0], |f| {
        let hole = json!({"op": "hole", "rect": [10, -10, 16, -4]});
        f["pieces"].as_array_mut().unwrap().push(hole);
    })
    .unwrap();
    assert_eq!(texts(&p), Vec::<String>::new());

    let mut p = house();
    let mut c = new_slope(&p, "hall", [0., -20.], [4., -20.], "stairs", Climb::Spiral).unwrap();
    c["sweep"] = json!(16);
    p["connections"] = json!([c]);
    let found = problems(&p, None, &|_| None);
    assert!(
        found.iter().any(|p| p.text.contains("ft of floor past its top")),
        "{found:#?}"
    );
}

/// Object `o` on floor 0 of the house, a box 2 ft square and 3 high at `at` unless it says.
fn with_object(at: [f64; 2], more: Value) -> Value {
    let mut p = house();
    let mut o = json!({"type": "box", "at": at, "up": 0, "yaw": 0, "scale": 1, "height": 3, "footprint": {"rect": [2, 2]}});
    o.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    p["floors"][0]["objects"] = json!([o]);
    p
}

#[test]
fn objects_floating_in_walls_or_in_the_way_are_warned_of() {
    let none = json!({});
    assert_eq!(
        texts(&with_object([10., -30.], none.clone())),
        Vec::<String>::new()
    );
    let up = |up: f64| json!({ "up": up });
    let found = only(&with_object([10., -30.], up(4.)), "floats");
    assert_eq!((found.part, found.at), (Some(Part::Object(0)), Some([10., -30.])));
    assert_eq!(found.floor.as_deref(), Some("hall"));
    assert_eq!(texts(&with_object([10., -30.], up(9.))).len(), 0, "it hangs");
    assert_eq!(
        texts(&with_object([18.4, -30.], up(4.))).len(),
        0,
        "a wall's behind it"
    );
    only(&with_object([19.2, -30.], none.clone()), "reaches into a wall");
    only(
        &with_object([20., -30.], json!({"footprint": {"rect": [6, 2]}})),
        "right through a wall",
    );
    only(&with_object([0., -1.8], none.clone()), "in a doorway");
    only(&with_object([0., -9.], none.clone()), "foot or top of stairs");
    let walked_through = json!({"footprint": {"rect": [2, 2], "open": 1}, "up": 4});
    assert_eq!(texts(&with_object([10., -30.], walked_through)).len(), 0);

    let mut stacked = with_object([10., -30.], none);
    let mut jar = stacked["floors"][0]["objects"][0].clone();
    jar["up"] = json!(3);
    stacked["floors"][0]["objects"].as_array_mut().unwrap().push(jar);
    assert_eq!(texts(&stacked), Vec::<String>::new(), "one's on the other");
}

#[test]
fn a_candle_with_nothing_under_it_is_warned_of() {
    let candle = |p: &Value, at: [f64; 2], up: f64| {
        let mut p = p.clone();
        p["floors"][0]["lights"] = json!([{"kind": "candle", "at": at, "up": up}]);
        p
    };
    let table = with_object([10., -30.], json!({}));
    let found = only(&candle(&table, [5., -30.], 3.), "candle");
    assert_eq!((found.part, found.at), (Some(Part::Light(0)), Some([5., -30.])));
    assert_eq!(found.floor.as_deref(), Some("hall"));
    only(&candle(&table, [10., -30.], 5.), "candle");
    for (at, up, on) in [
        ([10., -30.], 3., "the table"),
        ([10., -30.], 2., "a low part of it"),
        ([5., -30.], 0., "the floor"),
    ] {
        assert_eq!(texts(&candle(&table, at, up)), Vec::<String>::new(), "on {on}");
    }
    let mut lamp = candle(&table, [5., -30.], 3.);
    lamp["floors"][0]["lights"][0]["kind"] = json!("lamp");
    assert_eq!(texts(&lamp), Vec::<String>::new(), "a lamp has its chain");
}

#[test]
fn a_pitch_dark_floor_the_day_gets_into_is_warned_of() {
    let mut p = house();
    p["floors"][0]["ambient"] = json!("pitch-dark");
    only(&p, "dim at its darkest");
    p["floors"][0]["ambient"] = json!("dark");
    p["floors"][1]["ambient"] = json!("pitch-dark");
    assert_eq!(texts(&p), Vec::<String>::new(), "the loft has no windows");
}

#[test]
fn more_kinds_of_light_than_can_be_drawn_in_one_place_are_warned_of() {
    let mut p = house();
    let lights = |n: usize| -> Value {
        let lamp = |k: usize| json!({"kind": "lamp", "at": [10, -30 + k as i32], "up": 8, "light": {"color": format!("#{:02x}40ff", k * 20)}});
        (0..n).map(lamp).collect()
    };
    p["floors"][0]["lights"] = lights(3);
    assert_eq!(texts(&p), Vec::<String>::new());
    p["floors"][0]["lights"] = lights(12);
    assert_eq!(only(&p, "kinds of light").floor, None);
}

#[test]
fn a_fireplace_set_into_a_wall_its_hole_cuts_away_is_fine() {
    let p = with_object([19.2, -30.], json!({"yaw": -std::f64::consts::FRAC_PI_2}));
    only(&p, "reaches into a wall");
    let firebox = json!({"palette": [{"color": "#222222"}], "pieces": [
        {"type": "box", "at": [0, 1.5, -0.5], "size": [2, 3, 2], "cut": true}]});
    let firebox: wanderdelve_render::objects::recipe::Recipe = serde_json::from_value(firebox).unwrap();
    let firebox = std::sync::Arc::new(firebox);
    let found = problems(&p, None, &|_| Some(firebox.clone()));
    assert!(found.is_empty(), "{:?}", found[0].text);
}

#[test]
fn stairs_join_the_floor_above_wherever_their_head_sits_between_whole_feet() {
    for head in [-29., -29.25, -29.5, -29.75, -30.] {
        let mut p = house();
        p["connections"][0]["head"] = json!([0, head]);
        assert_eq!(texts(&p), Vec::<String>::new(), "head at {head}");
    }
}
