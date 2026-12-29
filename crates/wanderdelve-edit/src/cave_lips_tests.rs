use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;

use super::{Triangle, lip_shapes, lips};

/// Ground at the height `f` says, with nothing in the way.
struct Heights(fn(f64, f64) -> f64);

impl NavGround for Heights {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        Ok(Some(Sample {
            ground: (self.0)(x, z),
            water: f64::NAN,
            ..Default::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// A level floor from x0 to x1 and z 0 to 10 at height y, as two triangles facing up.
fn floor(x0: f64, x1: f64, y: f64) -> [Triangle; 2] {
    [
        [[x0, y, 0.0], [x0, y, 10.0], [x1, y, 0.0]],
        [[x1, y, 0.0], [x0, y, 10.0], [x1, y, 10.0]],
    ]
}

/// A floor at 50 ft west of x = 10 and one `low` ft east of it, the ground as they are.
fn step_down(ground: fn(f64, f64) -> f64, low: f64) -> Vec<super::Lip> {
    let triangles: Vec<Triangle> = [floor(0.0, 10.0, 50.0), floor(10.0, 20.0, low)].concat();
    lips(&Heights(ground), &triangles)
}

#[test]
fn a_sheer_drop_is_a_lip_along_its_top_facing_out_over_it() {
    let found = step_down(|x, _| if x < 10.0 { 50.0 } else { 30.0 }, 30.0);
    assert!(!found.is_empty());
    for lip in &found {
        assert!(lip.from[0] == 10.0 && lip.to[0] == 10.0, "along x = 10: {lip:?}");
        assert_eq!(lip.from[1], 50.0, "at the top");
        assert_eq!(lip.out, [1.0, 0.0], "out over the drop");
    }
    let along: f64 = found.iter().map(|l| (l.to[2] - l.from[2]).abs()).sum();
    assert!((along - 10.0).abs() < 1e-9, "all of it: {along}");
}

#[test]
fn a_step_a_character_climbs_isnt_and_one_needing_a_jump_is() {
    let stepped = step_down(|x, _| if x < 10.0 { 50.0 } else { 49.0 }, 49.0);
    assert!(stepped.is_empty(), "{stepped:?}");
    let jumped = step_down(|x, _| if x < 10.0 { 50.0 } else { 46.5 }, 46.5);
    assert!(!jumped.is_empty(), "3.5 ft needs a jump");
}

#[test]
fn a_floors_edge_against_a_wall_or_another_floor_isnt() {
    // Walled in: past every edge the ground is higher than the floor.
    let walled = lips(&Heights(|_, _| 80.0), &floor(0.0, 10.0, 50.0));
    assert!(walled.is_empty(), "{walled:?}");
    // Two floors side by side at one height share their edge.
    let level = step_down(|x, _| if (0.0..20.0).contains(&x) { 50.0 } else { 80.0 }, 50.0);
    assert!(level.is_empty(), "{level:?}");
}

#[test]
fn a_slope_too_steep_to_walk_isnt_a_floor_to_judge() {
    let steep: Triangle = [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 20.0, 0.0]];
    assert!(lips(&Heights(|_, _| 0.0), &[steep]).is_empty());
}

#[test]
fn lips_are_drawn_as_one_red_shape() {
    assert!(lip_shapes(&[]).is_empty());
    let found = step_down(|x, _| if x < 10.0 { 50.0 } else { 30.0 }, 30.0);
    let shapes = lip_shapes(&found);
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].look.color[..3], super::RED);
}

/// Fragment 0.4's mine mouths, from the cluster's packages: e1's drop along (-620..-613, -1108)
/// and (-604..-603, -1117..-1120), and e2's from about 306 ft at (-1515, -1556..-1554).
#[test]
#[ignore = "reads the cluster's package releases; run by hand"]
fn fragment_0_4_s_mouths() {
    let (g, _) = crate::cave_floors::tests::fragment_0_4();
    let started = std::time::Instant::now();
    let found = super::cave_lips(&g).unwrap();
    eprintln!("{} stretches in {:?}", found.len(), started.elapsed());
    let near = |x0: f64, x1: f64, z0: f64, z1: f64| {
        found.iter().any(|l| {
            let m = [0, 2].map(|d| (l.from[d] + l.to[d]) / 2.0);
            (x0 - 2.0..=x1 + 2.0).contains(&m[0]) && (z0 - 2.0..=z1 + 2.0).contains(&m[1])
        })
    };
    for l in found
        .iter()
        .filter(|l| l.from[0] > -1530.0 && l.from[0] < -1500.0 && l.from[2] > -1570.0 && l.from[2] < -1540.0)
    {
        eprintln!("e2 area: {l:?}");
    }
    assert!(near(-620.0, -613.0, -1108.0, -1108.0), "e1's tube end");
    assert!(near(-604.0, -603.0, -1120.0, -1117.0), "e1's side");
    assert!(near(-1515.0, -1515.0, -1561.0, -1554.0), "e2");
}
