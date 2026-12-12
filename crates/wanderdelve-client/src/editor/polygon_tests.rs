use super::polygon::Polygon;
use super::view::View;

/// Looking straight down, 10 ft to a point, on flat ground at 10 ft.
struct Flat;

impl View for Flat {
    fn screen(&self, at: [f64; 2], _y: f64) -> Option<[f32; 2]> {
        Some([(at[0] / 10.0) as f32, (at[1] / 10.0) as f32])
    }
    fn ground(&self, _at: [f64; 2]) -> f64 {
        10.0
    }
    fn feet_per_point(&self, _at: [f64; 2], _y: f64) -> f64 {
        10.0
    }
}

fn feet(p: [f32; 2]) -> Option<[f64; 2]> {
    Some([f64::from(p[0]) * 10.0, f64::from(p[1]) * 10.0])
}

fn click(polygon: &mut Polygon, p: [f32; 2]) {
    polygon.press(&Flat, p, feet(p));
    polygon.release();
}

fn drag(polygon: &mut Polygon, from: [f32; 2], to: [f32; 2]) {
    polygon.press(&Flat, from, feet(from));
    polygon.drag_to(feet(to));
    polygon.release();
}

#[test]
fn clicks_lay_points_and_three_make_a_ring() {
    let mut polygon = Polygon::default();
    click(&mut polygon, [0.0, 0.0]);
    click(&mut polygon, [100.0, 0.0]);
    assert_eq!(polygon.ring(), None, "two points make no ring");
    click(&mut polygon, [0.0, 100.0]);
    assert_eq!(
        polygon.ring(),
        Some(vec![[0.0, 0.0], [1000.0, 0.0], [0.0, 1000.0]])
    );
    assert!(polygon.take_last());
    assert_eq!(polygon.ring(), None);
    polygon.clear();
    assert!(polygon.is_empty() && !polygon.take_last());
    polygon.press(&Flat, [5.0, 5.0], None);
    assert!(polygon.is_empty(), "a press off the ground lays nothing");
}

#[test]
fn a_point_drags_and_an_edge_takes_a_new_point() {
    let mut polygon = Polygon::default();
    for p in [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]] {
        click(&mut polygon, p);
    }
    drag(&mut polygon, [102.0, 98.0], [120.0, 130.0]);
    assert_eq!(
        polygon.points[2],
        [1200.0, 1300.0],
        "the point near the press moved"
    );
    assert_eq!(polygon.points.len(), 3);

    // On the edge from the first point to the second, so between them.
    drag(&mut polygon, [50.0, 3.0], [50.0, -20.0]);
    assert_eq!(polygon.points.len(), 4);
    assert_eq!(polygon.points[1], [500.0, -200.0]);

    // On the closing edge, from the last back to the first.
    click(&mut polygon, [60.0, 65.0]);
    assert_eq!(polygon.points.len(), 5);
    assert_eq!(polygon.points[4], [600.0, 650.0]);

    // Far from every edge, a point at the end.
    click(&mut polygon, [300.0, 300.0]);
    assert_eq!(polygon.points.last(), Some(&[3000.0, 3000.0]));
}
