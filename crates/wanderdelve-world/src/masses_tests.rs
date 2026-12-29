//! A mass's outline, what it holds and its floor, and a marking's length.

use serde_json::Map;

use crate::masses::{Cut, Mark, MarkEnd, MarkKind, Mass, Shape};

fn mass(shape: Shape, turn: f64) -> Mass {
    Mass {
        id: "hall".into(),
        name: "Hall".into(),
        kind: Default::default(),
        space: Some("great-hall".into()),
        structure: None,
        cavern: None,
        shape,
        at: [10.0, 4.0, 20.0],
        lifted: false,
        size: Some([40.0, 20.0]),
        radius: Some(10.0),
        height: 16.0,
        turn,
        cut: None,
        note: None,
        rest: Map::new(),
    }
}

#[test]
fn a_box_holds_what_is_inside_its_walls_and_between_its_floor_and_ceiling() {
    let hall = mass(Shape::Box, 0.0);
    assert!(hall.holds([10.0, 4.0, 20.0]));
    assert!(hall.holds([29.9, 19.9, 29.9]));
    assert!(hall.holds([30.4, 4.0, 20.0]), "a door's mark on its wall");
    assert!(hall.holds([10.0, 20.4, 20.0]), "a hole's mark on its ceiling");
    assert!(!hall.holds([31.0, 4.0, 20.0]));
    assert!(!hall.holds([10.0, 3.0, 20.0]));
    assert!(!hall.holds([10.0, 4.0, 31.0]));
    assert_eq!(hall.floor_area(), 800.0);
}

#[test]
fn a_turned_box_holds_and_outlines_what_it_covers_turned() {
    let hall = mass(Shape::Box, 90.0);
    assert!(
        hall.holds([10.0, 4.0, 39.0]),
        "its width runs along z once turned"
    );
    assert!(!hall.holds([29.0, 4.0, 20.0]));
    let corners = hall.outline();
    assert_eq!(corners.len(), 4);
    for [x, z] in corners {
        assert!(((x - 10.0).abs() - 10.0).abs() < 1e-9 && ((z - 20.0).abs() - 20.0).abs() < 1e-9);
    }
}

#[test]
fn a_round_holds_what_is_within_its_radius() {
    let tower = mass(Shape::Round, 0.0);
    assert!(tower.holds([17.0, 4.0, 27.0]));
    assert!(!tower.holds([18.0, 4.0, 28.0]));
    assert_eq!(tower.outline().len(), crate::masses::ROUND_SIDES);
    assert!((tower.floor_area() - std::f64::consts::PI * 100.0).abs() < 1e-9);
}

#[test]
fn a_mass_needs_a_name_a_height_and_a_size_for_its_shape() {
    assert_eq!(mass(Shape::Box, 0.0).refusal(), None);
    let mut m = mass(Shape::Box, 0.0);
    m.size = None;
    assert!(m.refusal().unwrap().contains("size"));
    let mut m = mass(Shape::Round, 0.0);
    m.radius = Some(0.0);
    assert!(m.refusal().unwrap().contains("radius"));
    let mut m = mass(Shape::Round, 0.0);
    m.height = -1.0;
    assert!(m.refusal().unwrap().contains("height"));
    let mut m = mass(Shape::Round, 0.0);
    m.name = " ".into();
    assert!(m.refusal().unwrap().contains("name"));
}

#[test]
fn a_marking_has_a_length_and_a_climb_and_kinds_go_by_name() {
    let mark = Mark {
        id: "m".into(),
        kind: MarkKind::Stairs,
        path: None,
        from: MarkEnd {
            mass: "a".into(),
            at: [0.0, 0.0, 0.0],
        },
        to: MarkEnd {
            mass: "b".into(),
            at: [30.0, 12.0, 40.0],
        },
        note: None,
        rest: Map::new(),
    };
    let (length, climb) = mark.length_and_climb();
    assert!((length - (2500.0f64 + 144.0).sqrt()).abs() < 1e-9);
    assert_eq!(climb, 12.0);
    assert_eq!(MarkKind::named("hole"), Ok(MarkKind::Hole));
    assert_eq!(MarkKind::Gap.name(), "gap");
    assert_eq!(MarkKind::named("ladder"), Ok(MarkKind::Ladder));
    assert!(
        MarkKind::named("rope")
            .unwrap_err()
            .contains("door, stairs, ladder, hole, gap")
    );
}

#[test]
fn a_cut_round_keeps_one_side_of_a_straight_line() {
    let cut = |toward: f64, at: f64| Mass {
        shape: Shape::Round,
        at: [0.0, 0.0, 0.0],
        radius: Some(10.0),
        cut: Some(Cut { toward, at }),
        ..mass(Shape::Round, 0.0)
    };
    let room = cut(180.0, 5.0);
    assert!(room.holds([0.0, 1.0, 9.0]) && room.holds([0.0, 1.0, -5.0]));
    assert!(!room.holds([0.0, 1.0, -6.0]), "past the cut, toward -z");
    assert!(room.outline().iter().all(|p| p[1] >= -5.0 - 1e-9));
    let strip = cut(0.0, -5.0);
    assert!(strip.holds([0.0, 1.0, -8.0]) && !strip.holds([0.0, 1.0, 0.0]));
    let whole = std::f64::consts::PI * 100.0;
    let (a, b) = (room.floor_area(), strip.floor_area());
    assert!((a + b - whole).abs() < whole * 0.02, "{a} + {b} is the round");
    assert!(b < a);
    assert_eq!(room.refusal(), None);
    assert!(cut(0.0, 20.0).refusal().unwrap().contains("takes nothing off"));
    assert!(cut(0.0, -20.0).refusal().unwrap().contains("leaves nothing"));
}
