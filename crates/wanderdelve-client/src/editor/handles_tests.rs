use super::handles::{Change, Grip, Handles};
use super::view::View;

/// Looking down at a slant: a foot a point, x across, z down the screen, and up is up it.
struct Slant;

impl View for Slant {
    fn screen(&self, at: [f64; 2], y: f64) -> Option<[f32; 2]> {
        Some([at[0] as f32, (at[1] - y) as f32])
    }
    fn ground(&self, _at: [f64; 2]) -> f64 {
        0.0
    }
    fn feet_per_point(&self, _at: [f64; 2], _y: f64) -> f64 {
        1.0
    }
    fn on_level(&self, at: [f32; 2], y: f64) -> Option<[f64; 2]> {
        Some([f64::from(at[0]), f64::from(at[1]) + y])
    }
}

const MIDDLE: [f64; 3] = [0.0, 0.0, 0.0];

/// The point on the ring at `deg` degrees from east toward south.
fn on_ring(deg: f32) -> [f32; 2] {
    let a = deg.to_radians();
    [60.0 * a.cos(), 60.0 * a.sin()]
}

#[test]
fn the_pointer_takes_an_arrow_before_the_ring() {
    let grip = |at| Handles::grip_at(&Slant, MIDDLE, at);
    assert_eq!(grip([40.0, 1.0]), Some(Grip::Arrow(0)));
    assert_eq!(grip([0.0, -40.0]), Some(Grip::Arrow(1)));
    assert_eq!(grip([1.0, 40.0]), Some(Grip::Arrow(2)));
    assert_eq!(grip([60.0, 0.0]), Some(Grip::Arrow(0)), "on both");
    assert_eq!(grip(on_ring(135.0)), Some(Grip::Ring));
    assert_eq!(grip([-30.0, -30.0]), None);
}

#[test]
fn an_arrow_dragged_moves_along_its_axis_in_quarter_feet() {
    let mut h = Handles::default();
    assert!(!h.press(&Slant, MIDDLE, [-30.0, -30.0]));
    assert!(h.press(&Slant, MIDDLE, [40.0, 0.0]));
    assert_eq!(
        h.drag_to(&Slant, [50.1, 7.0]),
        Some(Change::Move([10.0, 0.0, 0.0]))
    );
    assert_eq!(h.drag_to(&Slant, [50.05, 0.0]), None, "no further");
    assert_eq!(
        h.drag_to(&Slant, [52.0, 0.0]),
        Some(Change::Move([2.0, 0.0, 0.0]))
    );
    assert!(h.release());
    assert!(h.press(&Slant, MIDDLE, [0.0, -40.0]));
    assert_eq!(
        h.drag_to(&Slant, [3.0, -50.0]),
        Some(Change::Move([0.0, 10.0, 0.0]))
    );
    assert!(h.release());
    assert!(h.press(&Slant, MIDDLE, [0.0, 40.0]));
    assert_eq!(
        h.drag_to(&Slant, [0.0, 34.5]),
        Some(Change::Move([0.0, 0.0, -5.5]))
    );
    assert!(h.release());
    assert!(h.press(&Slant, MIDDLE, [0.0, 40.0]));
    assert!(!h.release(), "pressed and let go, nothing changed");
}

#[test]
fn the_ring_turns_by_its_snap_or_freely_by_64ths() {
    let mut h = Handles::default();
    assert!(h.press(&Slant, MIDDLE, on_ring(45.0)));
    assert_eq!(h.held(), Some(Grip::Ring));
    assert_eq!(h.drag_to(&Slant, on_ring(55.0)), None, "under the snap");
    assert_eq!(h.drag_to(&Slant, on_ring(75.0)), Some(Change::Turn(-22.5)));
    assert_eq!(h.drag_to(&Slant, on_ring(0.0)), Some(Change::Turn(67.5)));
    assert!(h.release());
    h.free = true;
    assert!(h.press(&Slant, MIDDLE, on_ring(45.0)));
    assert_eq!(h.drag_to(&Slant, on_ring(75.0)), Some(Change::Turn(-28.125)));
    assert_eq!(
        h.drag_to(&Slant, on_ring(-140.0)),
        Some(Change::Turn(-174.375 + 28.125)),
        "the short way round"
    );
}
