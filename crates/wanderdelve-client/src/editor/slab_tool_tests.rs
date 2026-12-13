use serde_json::json;
use wanderdelve_edit::slab_shapes::{Stuff, rectangle_pieces};
use wanderdelve_edit::slabs::Draw;

use super::slab_tool::{Mode, Phase, Point, Pointing, SlabTool, camera_yaw, snap, top_hit};
use super::view::View;

/// Looking straight down: a foot a point, x across and z down the screen.
struct Down;

impl View for Down {
    fn screen(&self, at: [f64; 2], _y: f64) -> Option<[f32; 2]> {
        Some([at[0] as f32, at[1] as f32])
    }
    fn ground(&self, _at: [f64; 2]) -> f64 {
        0.0
    }
    fn feet_per_point(&self, _at: [f64; 2], _y: f64) -> f64 {
        1.0
    }
}

fn on(at: [f64; 3]) -> Point {
    Point { at, on_floor: false }
}

/// A floor 20 ft square, its top 2 ft up, from (0, 0).
fn floor() -> wanderdelve_edit::slab_shapes::SlabShape {
    let stuff = Stuff {
        thickness: 1.0,
        surface: json!("stone"),
    };
    rectangle_pieces([0.0, 1.0, 0.0], [20.0, 1.0, 20.0], 0.0, &stuff).remove(0)
}

#[test]
fn a_floor_is_dragged_level_and_drawn_when_let_go() {
    let mut tool = SlabTool::default();
    assert_eq!(tool.press(on([0.0, 3.0, 0.0]), false), None);
    assert_eq!(tool.pointing(), Pointing::Level { y: 3.0, keep: true });
    tool.square_to(15.0);
    tool.point(on([10.0, 3.0, 8.0]));
    let drawn = Some(Draw::Floor {
        a: [0.0, 3.0, 0.0],
        b: [10.0, 3.0, 8.0],
        yaw: 15.0,
    });
    assert_eq!(tool.draw(), drawn);
    assert_eq!(tool.release(), drawn);
    assert!(tool.drawing.is_none());
    tool.press(on([0.0, 0.0, 0.0]), false);
    assert_eq!(tool.release(), None, "a click draws nothing");
}

#[test]
fn a_floor_started_on_a_floor_sits_flush_with_it() {
    let mut tool = SlabTool {
        thickness: 0.5,
        ..SlabTool::default()
    };
    tool.press(
        Point {
            at: [0.0, 2.0, 0.0],
            on_floor: true,
        },
        false,
    );
    tool.point(on([8.0, 2.0, 8.0]));
    let Some(Draw::Floor { a, .. }) = tool.draw() else {
        panic!("a floor")
    };
    assert_eq!(a, [0.0, 1.5, 0.0], "its top at the floor's");
}

#[test]
fn a_polygon_is_clicked_out_and_closes_on_its_first_corner_or_enter() {
    let mut tool = SlabTool::default();
    tool.choose(Mode::Polygon);
    tool.press(on([0.0, 2.0, 0.0]), false);
    tool.press(on([10.0, 2.0, 0.0]), false);
    assert_eq!(tool.close(), None, "two corners aren't a floor");
    tool.point(on([10.0, 2.0, 10.0]));
    assert!(
        matches!(tool.draw(), Some(Draw::Polygon { ref points, .. }) if points.len() == 3),
        "to the pointer"
    );
    assert_eq!(tool.lines().len(), 2);
    tool.press(on([10.0, 2.0, 10.0]), false);
    let closed = tool.press(on([0.0, 2.0, 0.0]), true);
    assert_eq!(
        closed,
        Some(Draw::Polygon {
            points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]],
            top: 3.0
        })
    );
    assert!(tool.drawing.is_none());
    tool.press(on([0.0, 2.0, 0.0]), false);
    tool.press(on([10.0, 2.0, 0.0]), false);
    tool.press(on([0.0, 2.0, 10.0]), false);
    assert!(tool.close().is_some(), "Enter closes it");
}

#[test]
fn a_ramp_is_its_bottom_edge_dragged_then_its_top_edge_in_its_plane() {
    let mut tool = SlabTool::default();
    tool.choose(Mode::Ramp);
    tool.press(on([0.0, 0.0, 0.0]), false);
    tool.point(on([10.0, 0.0, 0.0]));
    assert_eq!(tool.release(), None);
    assert_eq!(tool.pointing(), Pointing::Hit, "the top edge starts on anything");
    tool.press(on([0.0, 4.0, 12.0]), false);
    let Pointing::Plane { normal, .. } = tool.pointing() else {
        panic!("its top edge's end is in the ramp's plane")
    };
    assert!(normal[1].abs() > 0.0);
    tool.point(on([10.0, 4.0, 12.0]));
    assert!(tool.draw().is_some());
    assert_eq!(tool.lines().len(), 2);
    let made = tool.release();
    assert_eq!(
        made,
        Some(Draw::Ramp {
            a: [0.0, 0.0, 0.0],
            b: [10.0, 0.0, 0.0],
            c: [0.0, 4.0, 12.0],
            d: [10.0, 4.0, 12.0]
        })
    );
    assert!(
        matches!(
            tool.drawing,
            Some(super::slab_tool::Drawing::Ramp {
                phase: Phase::Top,
                ..
            })
        ),
        "kept till it's made, to try again where it can't be"
    );
    tool.made();
    assert!(tool.drawing.is_none());
}

#[test]
fn a_flight_runs_to_whichever_side_the_pointer_is_and_a_click_places_it() {
    let mut tool = SlabTool::default();
    tool.choose(Mode::Stairs);
    tool.press(on([0.0, 0.0, 0.0]), false);
    tool.point(on([6.0, 5.0, 0.0]));
    tool.release();
    assert_eq!(
        tool.pointing(),
        Pointing::Hit,
        "its top goes to whatever's pointed at"
    );
    tool.point(on([3.0, 6.0, -10.0]));
    let Some(Draw::Stairs { a, b, run, rise, .. }) = tool.draw() else {
        panic!("a flight")
    };
    assert_eq!(
        (a[0], b[0], run, rise),
        (6.0, 0.0, 10.0, 1.0),
        "turned round, toward the pointer"
    );
    assert!(tool.press(on([3.0, 6.0, -10.0]), false).is_some());
    assert!(tool.escape(), "kept till it's made");
    assert!(!tool.escape());
}

#[test]
fn choosing_another_mode_drops_what_s_half_drawn() {
    let mut tool = SlabTool::default();
    tool.press(on([0.0, 0.0, 0.0]), false);
    tool.choose(Mode::Floor);
    assert!(tool.drawing.is_some());
    tool.choose(Mode::Stairs);
    assert!(tool.drawing.is_none());
}

#[test]
fn its_stuff_is_the_preset_or_the_preset_tinted() {
    let mut tool = SlabTool {
        surface: "brick".into(),
        thickness: 40.0,
        ..SlabTool::default()
    };
    assert_eq!(tool.stuff().surface, json!("brick"));
    assert_eq!(tool.stuff().thickness, 16.0, "no thicker than a slab can be");
    tool.tint = Some([0xa0, 0x50, 0x50]);
    assert_eq!(
        tool.stuff().surface,
        json!({"preset": "brick", "color": "#a05050"})
    );
}

#[test]
fn points_snap_to_corners_then_edges_near_them_on_the_screen() {
    let slabs = [floor()];
    let corner = snap([21.0, 0.0, -3.0], &slabs, &Down, false).expect("near its corner");
    assert_eq!(corner.at, [20.0, 2.0, 0.0]);
    assert!(corner.on_floor);
    let level = snap([21.0, 0.0, -3.0], &slabs, &Down, true).unwrap();
    assert_eq!(level.at, [20.0, 0.0, 0.0], "kept at its height");
    let edge = snap([10.0, 0.0, 27.0], &slabs, &Down, false).expect("near its edge");
    assert_eq!(edge.at, [10.0, 2.0, 20.0]);
    assert_eq!(snap([10.0, 0.0, 40.0], &slabs, &Down, false), None, "too far");
    assert_eq!(snap([0.0, 0.0, 0.0], &[], &Down, false), None);
}

#[test]
fn the_way_meets_a_floor_s_top() {
    let slabs = [floor()];
    let (t, at, which) = top_hit(&slabs, [5.0, 10.0, 5.0], [0.0, -1.0, 0.0]).expect("over it");
    assert!((t - 8.0).abs() < 1e-9 && (at[1] - 2.0).abs() < 1e-9 && which == 0);
    assert_eq!(
        top_hit(&slabs, [30.0, 10.0, 5.0], [0.0, -1.0, 0.0]),
        None,
        "beside it"
    );
    assert_eq!(
        top_hit(&slabs, [5.0, 10.0, 5.0], [0.0, 1.0, 0.0]),
        None,
        "looking away"
    );
}

#[test]
fn a_floor_squares_to_the_camera_to_the_nearest_5_degrees() {
    assert_eq!(camera_yaw([0.0, -0.5, -1.0]), 0.0);
    assert_eq!(camera_yaw([1.0, -0.5, 0.02]).rem_euclid(360.0), 270.0);
}

#[test]
fn a_surface_reads_back_as_its_preset_and_tint() {
    use super::slab_tool::{surface_of, surface_parts};
    for (name, tint) in [("brick", None), ("stone", Some([1, 2, 255]))] {
        assert_eq!(
            surface_parts(&surface_of(name, tint)),
            Some((name.to_string(), tint))
        );
    }
    assert_eq!(
        surface_parts(&json!({"color": "#ffffff", "pattern": "grass"})),
        None,
        "not a preset's"
    );
}
