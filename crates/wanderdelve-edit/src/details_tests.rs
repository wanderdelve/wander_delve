use crate::details::{Circle, distance_to, inside};

#[test]
fn a_point_is_inside_a_polygon_or_some_way_from_it() {
    let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    assert!(inside(&square, 5.0, 5.0));
    assert!(!inside(&square, 15.0, 5.0));
    assert_eq!(distance_to(&square, [5.0, 5.0]), 0.0);
    assert_eq!(distance_to(&square, [13.0, 14.0]), 5.0);
    assert_eq!(distance_to(&[], [0.0, 0.0]), f64::INFINITY);
}

#[test]
fn a_circle_reaches_the_cells_it_overlaps_and_no_more_than_a_mile() {
    let c = Circle {
        at: [100.0, 100.0],
        radius: 50.0,
    };
    assert_eq!(c.cells(512.0).collect::<Vec<_>>(), [(0, 0)]);
    let wide = Circle {
        at: [0.0, 0.0],
        radius: 600.0,
    };
    assert_eq!(
        wide.cells(512.0).count(),
        16,
        "-600 to 600 reaches cells -2 to 1 each way"
    );
    assert!(
        Circle {
            at: [0.0, 0.0],
            radius: 5281.0
        }
        .check()
        .is_err()
    );
    assert!(
        Circle {
            at: [0.0, 0.0],
            radius: 0.0
        }
        .check()
        .is_err()
    );
    assert!(c.check().is_ok());
}
