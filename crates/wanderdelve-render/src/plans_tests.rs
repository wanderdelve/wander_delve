//! Drawing floor plans as shapes.

use super::{PlanFloor, PlanStair, Plans, shapes};

#[test]
fn a_floor_its_walls_and_a_stair_are_drawn_as_a_shape_each() {
    assert!(shapes(&Plans::default()).is_empty());
    let floor = PlanFloor {
        y: 10.0,
        areas: vec![vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, -10.0],
            [10.0, -10.0],
            [10.0, -20.0],
            [0.0, -20.0],
        ]],
        walls: vec![[[0.0, 0.0], [20.0, 0.0]]],
        ..PlanFloor::default()
    };
    let stair = PlanStair {
        foot: [0.0, 0.0, 0.0],
        head: [10.0, 10.0, 0.0],
        width: 6.0,
    };
    let drawn = shapes(&Plans {
        floors: vec![floor],
        stairs: vec![stair],
    });
    assert_eq!(drawn.len(), 3, "the floors, the walls and the stairs");
    let crate::shapes::Geometry::Mesh(floors) = &drawn[0].geometry else {
        panic!("a mesh");
    };
    assert_eq!(
        floors.triangles.len(),
        4 * 3,
        "an L of six corners is four triangles, concave or not"
    );
}

#[test]
fn rooms_are_drawn_a_shape_for_each_hue_over_the_floor() {
    let room = |hue| super::PlanRoom {
        outline: vec![[0.0, 0.0], [10.0, 0.0], [10.0, -10.0]],
        hue,
        ..super::PlanRoom::default()
    };
    let floor = PlanFloor {
        rooms: vec![room(Some(0.0)), room(Some(0.0)), room(Some(137.5)), room(None)],
        ..PlanFloor::default()
    };
    let drawn = shapes(&Plans {
        floors: vec![floor],
        stairs: vec![],
    });
    assert_eq!(drawn.len(), 2, "two hues, and the plain room isn't coloured");
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01);
    assert!(
        close(super::room_color(0.0), [0.7525, 0.3475, 0.3475]),
        "{:?}",
        super::room_color(0.0)
    );
    assert!(close(super::room_color(240.0), [0.3475, 0.3475, 0.7525]));
}
