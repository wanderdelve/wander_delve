use crate::road_route::{Grid, Way, route};

const TRAIL: Way = Way {
    grade: 0.3,
    corner: 48.0,
    span: 30.0,
};

fn inside(grid: &Grid, p: [f64; 2]) -> usize {
    let (i, j) = (
        ((p[0] - grid.x0) / 8.0) as usize,
        ((p[1] - grid.z0) / 8.0) as usize,
    );
    j * grid.w + i
}

#[test]
fn a_route_over_open_flat_ground_runs_nearly_straight() {
    let grid = Grid::new(0.0, 0.0, 100, 100);
    let r = route(&grid, [20.0, 20.0], [700.0, 380.0], TRAIL).unwrap();
    assert!(r.found);
    assert_eq!(
        (r.points[0], *r.points.last().unwrap()),
        ([20.0, 20.0], [700.0, 380.0])
    );
    let straight = 680.0_f64.hypot(360.0);
    assert!(r.length < straight * 1.05, "{} against {straight}", r.length);
    assert!(r.steep.is_empty() && r.bridges.is_empty());
    assert!(
        route(&grid, [20.0, 20.0], [900.0, 20.0], TRAIL).is_err(),
        "an end off the grid"
    );
}

#[test]
fn a_route_goes_round_structures_and_says_where_it_is_too_steep() {
    // A wall of structure across the middle, open only at its south end.
    let mut grid = Grid::new(0.0, 0.0, 100, 100);
    for j in 0..80 {
        grid.blocked[j * 100 + 50] = true;
    }
    let r = route(&grid, [100.0, 100.0], [700.0, 100.0], TRAIL).unwrap();
    assert!(r.found);
    assert!(r.length > 900.0, "it went round: {}", r.length);
    for w in r.points.windows(2) {
        for n in 0..=20 {
            let u = f64::from(n) / 20.0;
            let p = [
                w[0][0] + (w[1][0] - w[0][0]) * u,
                w[0][1] + (w[1][1] - w[0][1]) * u,
            ];
            assert!(!grid.blocked[inside(&grid, p)], "{p:?} is on the wall");
        }
    }

    // A hill across the whole way: crossed, and said to be steep.
    let mut hill = Grid::new(0.0, 0.0, 100, 40);
    for j in 0..40 {
        for i in 0..100 {
            hill.height[j * 100 + i] = (i as f32 * 8.0 - 400.0).abs().min(40.0) * -2.0;
        }
    }
    let r = route(&hill, [100.0, 160.0], [700.0, 160.0], TRAIL).unwrap();
    assert!(r.found && !r.steep.is_empty(), "{r:?}");
}

#[test]
fn water_is_crossed_only_by_a_bridge_no_longer_than_the_span() {
    let mut grid = Grid::new(0.0, 0.0, 100, 100);
    // A stream 3 cells wide, all the way across.
    for j in 0..100 {
        for i in 48..51 {
            grid.water[j * 100 + i] = true;
        }
    }
    let r = route(&grid, [100.0, 400.0], [700.0, 400.0], TRAIL).unwrap();
    assert!(r.found);
    assert_eq!(r.bridges.len(), 1, "{r:?}");
    let footpath = Way { span: 0.0, ..TRAIL };
    let r = route(&grid, [100.0, 400.0], [700.0, 400.0], footpath).unwrap();
    assert!(!r.found, "no way over it");
    assert_eq!(r.points, vec![[100.0, 400.0], [700.0, 400.0]]);
}
