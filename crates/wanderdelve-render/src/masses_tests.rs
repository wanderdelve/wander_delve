//! The walls, edges and lines a dungeon's masses are drawn with.

use serde_json::Map;
use wanderdelve_world::masses::{Mark, MarkEnd, MarkKind, Mass, Shape as Footprint};

use super::{WALL_OPACITY, mark_color, shapes};
use crate::shapes::Geometry;

fn boxed(id: &str, x: f64, size: [f64; 2]) -> Mass {
    Mass {
        id: id.into(),
        name: id.into(),
        kind: Default::default(),
        space: None,
        structure: None,
        cavern: None,
        shape: Footprint::Box,
        at: [x, 0.0, 0.0],
        lifted: false,
        size: Some(size),
        radius: None,
        height: 10.0,
        turn: 0.0,
        cut: None,
        note: None,
        rest: Map::new(),
    }
}

/// How many wall corners there are, the ceilings' among them.
fn wall_corners(masses: &[Mass]) -> usize {
    let drawn = shapes(masses, &[]);
    let walls = drawn.iter().find(|s| s.look.color[3] == WALL_OPACITY).unwrap();
    match &walls.geometry {
        Geometry::Mesh(m) => m.corners.len(),
        _ => unreachable!(),
    }
}

#[test]
fn a_box_has_four_walls_a_ceiling_and_its_edges() {
    let one = [boxed("a", 0.0, [4.0, 2.0])];
    // Each 2 ft piece of wall is four corners; the ceiling is its middle and four.
    assert_eq!(wall_corners(&one), (2 + 1 + 2 + 1) * 4 + 5);
    assert_eq!(shapes(&one, &[]).len(), 2, "its walls and ceiling, and its edges");
}

#[test]
fn walls_inside_another_mass_are_left_out() {
    let apart = [boxed("a", 0.0, [4.0, 2.0]), boxed("b", 10.0, [4.0, 2.0])];
    let overlapping = [boxed("a", 0.0, [4.0, 2.0]), boxed("b", 3.0, [4.0, 2.0])];
    assert!(wall_corners(&overlapping) < wall_corners(&apart));
}

#[test]
fn each_marking_is_a_line_in_its_kinds_colour() {
    let end = |mass: &str, at| MarkEnd {
        mass: mass.into(),
        at,
    };
    let mark = |kind, to| Mark {
        id: "m".into(),
        kind,
        path: None,
        from: end("a", [0.0, 0.0, 0.0]),
        to: end("b", to),
        note: None,
        rest: Map::new(),
    };
    let marks = [
        mark(MarkKind::Stairs, [10.0, 8.0, 0.0]),
        mark(MarkKind::Hole, [0.0, 10.0, 0.0]),
    ];
    let drawn = shapes(&[], &marks);
    assert_eq!(drawn.len(), 2);
    for (s, kind) in drawn.iter().zip([MarkKind::Stairs, MarkKind::Hole]) {
        assert_eq!(s.look.color[..3], mark_color(kind));
        let Geometry::Mesh(m) = &s.geometry else {
            unreachable!()
        };
        assert_eq!(m.corners.len(), 8, "two strips crossed, even straight up");
    }
}
