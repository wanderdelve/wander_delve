//! Drafting structure plans from masses.

use serde_json::{Value, json};
use wanderdelve_world::masses::{Mark, Mass};

use super::{Unsettled, draft};

fn mass(id: &str, space: &str, at: [f64; 3], size: [f64; 2], height: f64) -> Mass {
    serde_json::from_value(
        json!({"id": id, "name": id.to_uppercase(), "space": space, "at": at,
        "size": size, "height": height}),
    )
    .unwrap()
}

fn mark(kind: &str, a: &str, pa: [f64; 3], b: &str, pb: [f64; 3]) -> Mark {
    serde_json::from_value(json!({"id": format!("{a}-{b}"), "kind": kind,
        "from": {"mass": a, "at": pa}, "to": {"mass": b, "at": pb}}))
    .unwrap()
}

fn whys(unsettled: &[Unsettled]) -> Vec<(&str, &str)> {
    unsettled.iter().map(|u| (u.id.as_str(), u.why)).collect()
}

/// The walls of floor `n` of the only plan.
fn walls(plan: &Value, n: usize) -> Vec<Value> {
    plan["floors"][n]["walls"].as_array().cloned().unwrap_or_default()
}

/// A hall 40 by 20 and a tower room 20 by 20 east of it, a wall-width apart, with a door between.
fn hall_and_tower() -> (Vec<Mass>, Vec<Mark>) {
    let hall = mass("hall", "hall", [0.0, 0.0, 0.0], [40.0, 20.0], 16.0);
    let tower = mass("tower", "tower", [32.0, 0.0, 0.0], [20.0, 20.0], 16.0);
    let door = mark("door", "hall", [19.0, 0.0, 0.0], "tower", [23.0, 0.0, 0.0]);
    (vec![hall, tower], vec![door])
}

#[test]
fn masses_a_wall_apart_share_one_wall_down_the_middle_with_a_door_in_it() {
    let (masses, marks) = hall_and_tower();
    let (drafts, unsettled) = draft(&masses, &marks, 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].structure, "Keep");
    assert_eq!(
        drafts[0].at,
        [32.0, 0.0, 11.0],
        "anchored mid-south, on the wall, so in feet from there"
    );
    let plan = &drafts[0].plan;
    assert_eq!(plan["floors"].as_array().unwrap().len(), 1);
    let floor = &plan["floors"][0];
    assert_eq!(
        (floor["y"].clone(), floor["height"].clone()),
        (json!(0.0), json!(16.0))
    );
    assert_eq!(
        floor["areas"].as_array().unwrap().len(),
        1,
        "they meet, so one floor runs under both"
    );
    let between: Vec<Value> = walls(plan, 0)
        .into_iter()
        .filter(|w| w["from"][0] == json!(-11) && w["to"][0] == json!(-11))
        .collect();
    assert_eq!(
        between.len(),
        1,
        "one wall at x 21, between them: {:?}",
        walls(plan, 0)
    );
    let door = &between[0]["openings"][0];
    assert_eq!(door["kind"], "doorway");
    assert_eq!(door["width"], json!(super::DOOR_FT));
    let outer = walls(plan, 0)
        .iter()
        .any(|w| w["from"][0] == json!(-53) || w["to"][0] == json!(-53));
    assert!(outer, "the bare west edge has its wall half a wall out");
    let rooms = floor["rooms"].as_array().unwrap();
    let names: Vec<&str> = rooms.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["HALL", "TOWER"]);
    assert_eq!(rooms[0]["mass"], "hall", "each room records its mass");
}

#[test]
fn a_spaces_overlapping_masses_make_one_room_and_two_spaces_masses_are_said() {
    let hall = mass("hall", "hall", [0.0, 0.0, 0.0], [40.0, 20.0], 16.0);
    let bend = mass("bend", "hall", [15.0, 0.0, 15.0], [10.0, 30.0], 16.0);
    let (drafts, unsettled) = draft(&[hall.clone(), bend], &[], 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    let rooms = drafts[0].plan["floors"][0]["rooms"].as_array().unwrap().clone();
    assert_eq!(rooms.len(), 1);
    assert_eq!(
        (rooms[0]["mass"].clone(), rooms[0]["masses"].clone()),
        (json!("hall"), json!(["hall", "bend"]))
    );
    let crypt = mass("crypt", "crypt", [15.0, 0.0, 15.0], [10.0, 30.0], 16.0);
    let (drafts, unsettled) = draft(&[hall, crypt], &[], 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("hall", "overlap")]);
    assert_eq!(drafts[0].plan["floors"][0]["rooms"].as_array().unwrap().len(), 2);
}

#[test]
fn stairs_climb_at_one_slope_up_to_their_markings_upper_end_and_holes_open_the_floor_above() {
    let hall = mass("hall", "hall", [0.0, 0.0, 0.0], [60.0, 40.0], 16.0);
    let loft = mass("loft", "loft", [0.0, 20.0, 0.0], [60.0, 40.0], 12.0);
    let stairs = mark("stairs", "hall", [-20.0, 0.0, 0.0], "loft", [0.0, 20.0, 0.0]);
    let hole = mark("hole", "hall", [20.0, 0.0, 10.0], "loft", [20.0, 20.0, 10.0]);
    let (drafts, unsettled) = draft(&[hall.clone(), loft.clone()], &[stairs, hole], 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    let plan = &drafts[0].plan;
    assert_eq!(
        plan["connections"],
        json!([{"kind": "stairs", "lower": "f1", "upper": "f2", "foot": [-23.8, -21.0], "head": [0.0, -21.0],
                "width": super::STAIRS_FT, "rail": true}])
    );
    let pieces = plan["floors"][1]["pieces"].as_array().unwrap();
    assert!(
        pieces.iter().any(|p| p["op"] == "hole" && p["walkable"] == true),
        "{pieces:?}"
    );
    // 20 ft up at 40° runs 23.8 ft, however long the marking.
    let long = mark("stairs", "hall", [-29.0, 0.0, 0.0], "loft", [29.0, 20.0, 0.0]);
    let (drafts, unsettled) = draft(&[hall.clone(), loft.clone()], &[long], 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    let stairs = &drafts[0].plan["connections"][0];
    assert_eq!(
        (stairs["foot"][0].clone(), stairs["head"][0].clone()),
        (json!(5.2), json!(29.0))
    );
    // Up into a loft reaching past the hall's east end, from the hall's east wall, they'd stand past
    // the hall, either way.
    let over = mass("loft", "loft", [50.0, 20.0, 0.0], [40.0, 40.0], 12.0);
    let off = mark("stairs", "hall", [29.0, 0.0, 0.0], "loft", [40.0, 20.0, 0.0]);
    let (_, unsettled) = draft(&[hall.clone(), over], std::slice::from_ref(&off), 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("hall-loft", "stairs-room")]);
    assert!(
        unsettled[0].say.contains("neither fits in HALL under LOFT"),
        "{}",
        unsettled[0].say
    );
    // 40 ft up runs 47.7 ft, longer than a 40 ft room, so they turn back on a landing.
    let room = mass("room", "room", [0.0, 0.0, 0.0], [40.0, 40.0], 40.0);
    let top = mass("top", "top", [0.0, 40.0, 0.0], [40.0, 40.0], 12.0);
    let up = mark("stairs", "room", [-15.0, 0.0, 0.0], "top", [-10.0, 40.0, 0.0]);
    let (drafts, unsettled) = draft(&[room, top], &[up], 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    let stairs = &drafts[0].plan["connections"][0];
    let x0 = drafts[0].at[0];
    let x = |v: &Value| v[0].as_f64().unwrap() + x0;
    assert_eq!(stairs["shape"], "switchback");
    assert_eq!(
        (x(&stairs["foot"]), x(&stairs["head"])),
        (-15.0, -15.0),
        "side by side"
    );
    assert_eq!(
        x(&stairs["landing"]),
        16.8,
        "half the run and a flight's width on"
    );
    assert_eq!(
        stairs["head"][1].as_f64().unwrap() - stairs["foot"][1].as_f64().unwrap(),
        super::STAIRS_FT
    );
    // Nor do they run out under the walls of a room above too small to hold them.
    let room = mass("room", "room", [0.0, 0.0, 0.0], [40.0, 40.0], 40.0);
    let nook = mass("top", "top", [-15.0, 40.0, 0.0], [10.0, 40.0], 12.0);
    let up = mark("stairs", "room", [-15.0, 0.0, 0.0], "top", [-12.0, 40.0, 0.0]);
    let (_, unsettled) = draft(&[room, nook], &[up], 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("room-top", "stairs-room")]);
    let far = mass("loft", "loft", [80.0, 20.0, 0.0], [20.0, 20.0], 12.0);
    let (_, unsettled) = draft(&[hall.clone(), far], &[off], 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("hall-loft", "stairs-room")]);
    let up = mark("stairs", "hall", [0.0, 0.0, 0.0], "loft", [0.0, 20.0, 0.0]);
    let (drafts, unsettled) = draft(&[hall, loft], &[up], 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("hall-loft", "stairs-way")]);
    assert_eq!(drafts[0].plan["connections"], json!([]));
}

#[test]
fn masses_split_by_structure_and_floor_and_what_cant_be_settled_is_said() {
    let (mut masses, mut marks) = hall_and_tower();
    // A court open over the hall's west end, a wall-width off it, twice as tall.
    let mut high = mass("high", "high", [-32.0, 0.0, 0.0], [20.0, 20.0], 40.0);
    masses.push(high.clone());
    marks.push(mark("door", "high", [-23.0, 0.0, 0.0], "hall", [-19.0, 0.0, 0.0]));
    let (drafts, unsettled) = draft(&masses, &marks, 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    let plan = &drafts[0].plan;
    assert_eq!(
        plan["floors"].as_array().unwrap().len(),
        1,
        "one floor, for all its heights"
    );
    assert_eq!(plan["floors"][0]["height"], 16.0, "the lowest mass's");
    // In plan feet, x is the dungeon's less the anchor's.
    let x0 = drafts[0].at[0];
    let tall = |w: &Value, x: f64| {
        let middle = (w["from"][0].as_f64().unwrap() + w["to"][0].as_f64().unwrap()) / 2.0 + x0;
        (middle - x).abs() < 0.5 && w["height"] == 40.0
    };
    let all = walls(plan, 0);
    assert!(
        all.iter().any(|w| tall(w, -21.0)),
        "the wall it shares with the hall: {all:?}"
    );
    assert!(all.iter().any(|w| tall(w, -43.0)), "its own far wall");
    let east = all
        .iter()
        .find(|w| w["from"][0] == w["to"][0] && w["from"][0].as_f64().unwrap() + x0 > 40.0);
    assert!(
        east.is_some_and(|w| w.get("height").is_none()),
        "the tower's far wall stands as the floor does"
    );
    let door = all.iter().find(|w| tall(w, -21.0)).unwrap();
    assert_eq!(
        door["openings"][0]["kind"], "doorway",
        "and the door between them"
    );
    marks.pop();
    high.structure = Some("Gatehouse".into());
    masses[2] = high;
    let (drafts, unsettled) = draft(&masses, &marks, 2.0, "Keep");
    assert_eq!(whys(&unsettled), []);
    let names: Vec<&str> = drafts.iter().map(|d| d.structure.as_str()).collect();
    assert_eq!(names, ["Gatehouse", "Keep"]);
    let far = mass("far", "far", [200.0, 0.0, 0.0], [20.0, 20.0], 16.0);
    let mut turned = mass("turned", "turned", [0.0, 0.0, 25.0], [20.0, 20.0], 16.0);
    turned.turn = 30.0;
    masses.extend([far, turned]);
    marks.push(mark("door", "tower", [41.0, 0.0, 0.0], "far", [191.0, 0.0, 0.0]));
    let (_, unsettled) = draft(&masses, &marks, 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("hall", "unwalled"), ("tower-far", "no-wall")]);
}

#[test]
fn a_round_cut_in_two_drafts_two_rooms_with_a_straight_wall_between() {
    let round = |id: &str, toward: f64, at: f64| -> Mass {
        serde_json::from_value(
            json!({"id": id, "name": id.to_uppercase(), "space": id, "shape": "round",
            "at": [0.0, 0.0, 0.0], "radius": 50.0, "height": 16.0, "cut": {"toward": toward, "at": at}}),
        )
        .unwrap()
    };
    let room = round("room", 180.0, 24.0);
    let back = round("back", 0.0, -26.0);
    let door = mark("door", "room", [0.0, 0.0, -24.0], "back", [0.0, 0.0, -26.0]);
    let (drafts, unsettled) = draft(&[room, back], &[door], 2.0, "Tower");
    assert_eq!(whys(&unsettled), []);
    assert_eq!(drafts[0].at[2], 51.0, "anchored on the round's south wall");
    let plan = &drafts[0].plan;
    let straight: Vec<Value> = walls(plan, 0)
        .into_iter()
        .filter(|w| w["from"][1] == json!(-76) && w["to"][1] == json!(-76))
        .collect();
    assert_eq!(straight.len(), 1, "the cut's wall: {:?}", walls(plan, 0));
    assert_eq!(straight[0]["openings"][0]["kind"], "doorway");
    let rooms = plan["floors"][0]["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 2);
}

#[test]
fn a_door_from_a_round_to_a_box_beside_it_drafts_a_floor_across_the_gap() {
    let round: Mass = serde_json::from_value(json!({"id": "round", "name": "Round",
        "space": "round", "shape": "round", "at": [0.0, 0.0, 0.0], "radius": 50.0, "height": 16.0}))
    .unwrap();
    // A passage off the round's north side, a wall-width off it.
    let passage = mass("passage", "passage", [0.0, 0.0, 63.0], [12.0, 22.0], 16.0);
    let door = mark("gap", "round", [0.0, 0.0, 49.0], "passage", [0.0, 0.0, 52.0]);
    let (drafts, unsettled) = draft(&[round, passage], &[door], 2.0, "Tower");
    assert_eq!(whys(&unsettled), []);
    let plan = &drafts[0].plan;
    let pieces = plan["floors"][0]["pieces"].as_array().unwrap();
    assert_eq!(pieces.len(), 3, "the round, the passage and the floor between");
    // No wall stands across the way from one to the other.
    let [x0, _, z0] = drafts[0].at;
    let across = walls(plan, 0)
        .into_iter()
        .filter(|w| w.get("arc").is_none())
        .find(|w| {
            let (fx, fz) = (
                w["from"][0].as_f64().unwrap() + x0,
                w["from"][1].as_f64().unwrap() + z0,
            );
            let (tx, tz) = (
                w["to"][0].as_f64().unwrap() + x0,
                w["to"][1].as_f64().unwrap() + z0,
            );
            let (mx, mz) = ((fx + tx) / 2.0, (fz + tz) / 2.0);
            mx.abs() < 6.0 && (48.0..=53.0).contains(&mz)
        });
    assert_eq!(across, None);
}

#[test]
fn a_ladder_cuts_a_hole_in_the_floor_above_and_is_put_up_by_hand() {
    let hall = mass("hall", "hall", [0.0, 0.0, 0.0], [60.0, 40.0], 16.0);
    let loft = mass("loft", "loft", [0.0, 20.0, 0.0], [60.0, 40.0], 12.0);
    let ladder = mark("ladder", "hall", [20.0, 0.0, 10.0], "loft", [20.0, 20.0, 10.0]);
    let (drafts, unsettled) = draft(&[hall, loft], &[ladder], 2.0, "Keep");
    assert_eq!(whys(&unsettled), [("hall-loft", "ladder")]);
    let pieces = drafts[0].plan["floors"][1]["pieces"].as_array().unwrap();
    assert!(pieces.iter().any(|p| p["op"] == "hole"), "{pieces:?}");
    assert_eq!(drafts[0].plan["connections"], json!([]));
}

#[test]
fn only_structure_masses_are_drafted() {
    let (mut masses, marks) = hall_and_tower();
    let typed = |id: &str, kind: &str, at: [f64; 3], height: f64| -> Mass {
        serde_json::from_value(json!({"id": id, "name": id, "type": kind, "at": at,
            "size": [20.0, 20.0], "height": height}))
        .unwrap()
    };
    masses.push(typed("yard", "surface", [0.0, 0.0, 40.0], 0.0));
    masses.push(typed("den", "cave", [0.0, -30.0, 0.0], 12.0));
    let (drafts, _) = draft(&masses, &marks, 2.0, "Keep");
    assert_eq!(drafts.len(), 1);
    assert_eq!(
        drafts[0].plan["floors"].as_array().unwrap().len(),
        1,
        "the hall's floor only"
    );
}
