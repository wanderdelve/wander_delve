use super::markers::{Act, Grip, Marker, Markers, facing_end, under, yaw_toward};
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

fn marker(id: &str, at: [f64; 2], yaw: Option<f64>) -> Marker {
    Marker {
        id: id.into(),
        name: String::new(),
        at,
        yaw,
    }
}

#[test]
fn a_press_picks_the_marker_under_it_or_adds_one_on_the_ground() {
    let markers = [marker("a", [100.0, 100.0], None)];
    let mut tool = Markers::default();
    assert_eq!(
        tool.press(&markers, [300.0, 300.0], Some([300.0, 300.0]), &Down),
        Some(Act::Add([300.0, 300.0]))
    );
    assert_eq!(
        tool.press(&markers, [300.0, 300.0], None, &Down),
        None,
        "off the ground"
    );
    assert_eq!(
        tool.press(&markers, [105.0, 104.0], Some([105.0, 104.0]), &Down),
        None
    );
    assert_eq!(tool.picked.as_deref(), Some("a"));
    assert_eq!(tool.release(), None, "a click moves nothing");
}

#[test]
fn dragging_a_marker_moves_it_once_the_pointer_s_moved_a_little() {
    let markers = [marker("a", [100.0, 100.0], None)];
    let mut tool = Markers::default();
    tool.press(&markers, [100.0, 100.0], Some([100.0, 100.0]), &Down);
    assert_eq!(
        tool.drag(&markers, [102.0, 100.0], Some([102.0, 100.0])),
        None,
        "not yet"
    );
    assert_eq!(
        tool.drag(&markers, [130.0, 100.0], Some([130.0, 100.0])),
        Some(Act::Move("a".into(), [130.0, 100.0]))
    );
    assert!(tool.holding());
    assert_eq!(tool.release(), Some(Act::Done));
    assert!(!tool.holding());
}

#[test]
fn an_arrival_s_facing_grip_turns_it_toward_the_pointer() {
    let markers = [marker("a", [100.0, 100.0], Some(0.0))];
    let end = facing_end(&markers[0], 0.0, &Down).unwrap();
    assert_eq!(end, [100.0, 148.0], "out along +z");
    assert_eq!(
        under(&markers, [100.0, 146.0], &Down),
        Some(("a".into(), Grip::Facing))
    );
    let mut tool = Markers::default();
    tool.press(&markers, [100.0, 148.0], Some(end), &Down);
    let Some(Act::Face(id, yaw)) = tool.drag(&markers, [148.0, 100.0], Some([148.0, 100.0])) else {
        panic!("it turns")
    };
    assert_eq!(id, "a");
    assert!(
        (yaw - std::f64::consts::FRAC_PI_2).abs() < 1e-9,
        "toward +x: {yaw}"
    );
    assert!(
        facing_end(&marker("g", [0.0, 0.0], None), 0.0, &Down).is_none(),
        "a graveyard has none"
    );
}

#[test]
fn yaw_is_zero_facing_plus_z() {
    assert_eq!(yaw_toward([0.0, 0.0], [0.0, 5.0]), 0.0);
    assert!((yaw_toward([0.0, 0.0], [0.0, -5.0]).abs() - std::f64::consts::PI).abs() < 1e-9);
}
