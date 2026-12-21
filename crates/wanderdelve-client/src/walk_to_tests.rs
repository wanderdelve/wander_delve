use wanderdelve_ground::Sample;
use wanderdelve_protocol::messages::{ClientMessage, PathFromServer};

use crate::walk_to::{ARRIVE_FT, WalkTo, ground_hit};
use crate::walker::{Controls, WalkGround, Walker};

/// Ground sloping up toward +x, a foot each ten.
struct Ramp;

impl WalkGround for Ramp {
    fn sample(&self, x: f64, _z: f64) -> Option<Sample> {
        Some(Sample {
            ground: x / 10.0,
            water: f64::NAN,
            ..Default::default()
        })
    }

    fn blocks(&self, _a: [f64; 3], _b: [f64; 3]) -> bool {
        false
    }
}

#[test]
fn a_click_lands_on_the_ground_the_ray_first_meets() {
    let down = std::f64::consts::FRAC_1_SQRT_2;
    let hit = ground_hit(&Ramp, [0.0, 20.0, 0.0], [down, -down, 0.0]).unwrap();
    // y = 20 - x meets y = x / 10 at x = 200 / 11.
    assert!((hit[0] - 200.0 / 11.0).abs() < 0.01, "{hit:?}");
    assert!((hit[1] - hit[0] / 10.0).abs() < 1e-9);
    assert!(
        ground_hit(&Ramp, [0.0, 20.0, 0.0], [0.0, 1.0, 0.0]).is_none(),
        "the sky"
    );
}

#[test]
fn walk_to_runs_you_along_the_way_round_its_corners() {
    let mut walker = Walker::new([0.0; 3], 0.0, &Ramp);
    let mut walk_to = WalkTo::default();
    assert!(
        walk_to.ask([0.0, 0.0, 30.0]).is_none(),
        "off, a click asks nothing"
    );
    walk_to.toggle(&mut walker);
    let spot = [20.0, 2.0, 20.0];
    assert!(matches!(walk_to.ask(spot), Some(ClientMessage::FindPath(m)) if m.spot == spot));
    let places = vec![[0.0, 0.0, 20.0], spot];
    walk_to.heard(
        &PathFromServer {
            spot,
            places,
            why: String::new(),
        },
        &mut walker,
    );

    let mut corners = 0;
    for _ in 0..600 {
        if walk_to.frame(&mut walker, false) {
            corners += 1;
        }
        walker.step(1.0 / 60.0, &Controls::default(), &Ramp);
        if walk_to.places.is_empty() {
            break;
        }
    }
    assert!(walk_to.places.is_empty(), "never got there: {:?}", walker.at);
    assert_eq!(corners, 2);
    assert!(!walker.autorun, "stopped at the end");
    assert!((walker.at[0] - 20.0).hypot(walker.at[2] - 20.0) <= ARRIVE_FT + 1.0);
}

#[test]
fn a_move_of_your_own_stops_it_and_no_way_says_why() {
    let mut walker = Walker::new([0.0; 3], 0.0, &Ramp);
    let mut walk_to = WalkTo::default();
    walk_to.toggle(&mut walker);
    let spot = [0.0, 0.0, 50.0];
    walk_to.ask(spot);
    walk_to.heard(
        &PathFromServer {
            spot,
            places: vec![spot],
            why: String::new(),
        },
        &mut walker,
    );
    walk_to.frame(&mut walker, false);
    assert!(walker.autorun);
    walk_to.frame(&mut walker, true);
    assert!(!walker.autorun && walk_to.places.is_empty());

    walk_to.ask(spot);
    walk_to.heard(
        &PathFromServer {
            spot,
            places: vec![],
            why: "too far".into(),
        },
        &mut walker,
    );
    assert_eq!(walk_to.why.as_deref(), Some("No way there: too far."));
    // An answer to something it didn't ask is no answer.
    walk_to.heard(
        &PathFromServer {
            spot: [1.0, 0.0, 1.0],
            places: vec![[1.0, 0.0, 1.0]],
            why: String::new(),
        },
        &mut walker,
    );
    assert!(walk_to.places.is_empty());
}

#[test]
fn options_turn_it_on_and_off() {
    let mut walker = Walker::new([0.0; 3], 0.0, &Ramp);
    let mut walk_to = WalkTo::default();
    walk_to.set(true, &mut walker);
    assert!(walk_to.ask([0.0, 0.0, 30.0]).is_some(), "it asks the way when on");
    walk_to.set(true, &mut walker);
    assert!(walk_to.on, "the same again leaves it on");
    walk_to.set(false, &mut walker);
    assert!(walk_to.ask([0.0, 0.0, 30.0]).is_none());
}
