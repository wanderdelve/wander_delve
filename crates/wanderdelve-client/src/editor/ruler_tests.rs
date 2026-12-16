use super::ruler::{circle, length, marks};

#[test]
fn a_rulers_marks_are_the_three_widest_steps_that_fit() {
    // A point a foot: 2,000 ft shows quarter miles, 500s and 100s, not 10s.
    let m = marks(2000.0, 1.0);
    assert_eq!(m.iter().filter(|m| m.1 == 14.0).count(), 1);
    assert_eq!(m.iter().filter(|m| m.1 == 9.0).count(), 4);
    // The 100s that aren't 500s too.
    assert_eq!(m.iter().filter(|m| m.1 == 5.0).count(), 16);
    // Far off, marks nearer than 5 points are left out, and a short ruler has none.
    assert!(marks(2000.0, 0.006).iter().all(|m| m.0 % 1320.0 == 0.0));
    assert_eq!(marks(8.0, 10.0), []);
    assert_eq!(marks(35.0, 10.0), [(10.0, 14.0), (20.0, 14.0), (30.0, 14.0)]);
}

#[test]
fn lengths_and_areas_are_said_in_feet_miles_and_acres() {
    assert_eq!(length(1320.0), "1320 ft · 0.25 mi");
    assert_eq!(
        circle(2640.0),
        "radius 2640 ft · 0.50 mi\narea 0.79 sq mi · 503 acres"
    );
    assert_eq!(circle(100.0), "radius 100 ft · 0.02 mi\narea 0.7 acres");
}
