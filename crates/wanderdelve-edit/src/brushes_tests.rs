use std::collections::BTreeMap;

use wanderdelve_source::edit::Corner;
use wanderdelve_source::land::{Chunk, Ground};

use crate::brushes::{Op, fade};

/// One chunk of ground, flat at 10 ft.
fn ground() -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    ground
}

/// What `op` does to `ground`: the new heights in feet, by corner.
fn heights(op: Op, ground: &Ground) -> BTreeMap<Corner, f64> {
    op.heights(ground)
        .unwrap()
        .into_iter()
        .map(|(c, h)| (c, f64::from(h) / 4.0))
        .collect()
}

#[test]
fn a_brush_is_full_over_its_core_and_eases_to_nothing_at_its_edge() {
    assert_eq!(fade(0.0, 0.0), 1.0);
    assert_eq!(fade(0.5, 0.0), 0.5);
    assert_eq!(fade(1.0, 0.0), 0.0);
    assert_eq!(fade(0.4, 0.5), 1.0);
    assert_eq!(fade(0.75, 0.5), 0.5);
    assert!(fade(0.9, 0.0) < 0.1 && fade(0.9, 0.0) > 0.0);
}

#[test]
fn raise_makes_a_dome_and_lower_a_bowl() {
    let g = ground();
    let up = heights(
        Op::Raise {
            at: [800.0, 800.0],
            radius: 80.0,
            height: 20.0,
        },
        &g,
    );
    assert_eq!(up[&(100, 100)], 30.0, "the middle, 20 ft up");
    assert_eq!(up[&(105, 100)], 20.0, "halfway out, half as high");
    assert!(!up.contains_key(&(110, 100)), "the edge is left");
    assert!(!up.contains_key(&(108, 108)), "outside the circle");
    let down = heights(
        Op::Lower {
            at: [800.0, 800.0],
            radius: 80.0,
            height: 20.0,
        },
        &g,
    );
    assert_eq!(down[&(100, 100)], -10.0);
    assert_eq!(down[&(105, 100)], 0.0);
}

#[test]
fn smooth_brings_a_spike_down_and_leaves_flat_ground() {
    let mut g = ground();
    assert!(
        heights(
            Op::Smooth {
                at: [800.0, 800.0],
                radius: 40.0,
                share: 1.0
            },
            &g
        )
        .is_empty()
    );
    g.set_height(100, 100, 400);
    let smoothed = heights(
        Op::Smooth {
            at: [800.0, 800.0],
            radius: 40.0,
            share: 1.0,
        },
        &g,
    );
    assert_eq!(
        smoothed[&(100, 100)],
        10.0,
        "all the way to its neighbours' average"
    );
    assert!(
        smoothed[&(101, 100)] > 10.0,
        "a neighbour rises a little toward it"
    );
    let half = heights(
        Op::Smooth {
            at: [800.0, 800.0],
            radius: 40.0,
            share: 0.5,
        },
        &g,
    );
    assert_eq!(half[&(100, 100)], 55.0);
}

#[test]
fn flatten_is_exact_over_its_inner_half_and_eases_beyond() {
    let g = ground();
    let flat = heights(
        Op::Flatten {
            at: [800.0, 800.0],
            radius: 80.0,
            to: 50.0,
        },
        &g,
    );
    for c in [(100, 100), (104, 100), (100, 105)] {
        assert_eq!(flat[&c], 50.0, "{c:?}");
    }
    let eased = flat[&(108, 100)];
    assert!(eased > 10.0 && eased < 50.0, "{eased}");
    assert!(!flat.contains_key(&(110, 100)));
}

#[test]
fn a_ramp_slopes_straight_between_its_ends_and_fades_out_at_its_sides() {
    let g = ground();
    let op = Op::Ramp {
        from: [800.0, 800.0],
        to: [1600.0, 800.0],
        width: 32.0,
        from_height: None,
        to_height: Some(110.0),
    };
    let ramp = heights(op, &g);
    assert!(
        !ramp.contains_key(&(100, 100)),
        "the start is at the ground's height already"
    );
    assert_eq!(ramp[&(150, 100)], 60.0, "halfway along, halfway up");
    assert_eq!(ramp[&(200, 100)], 110.0);
    assert_eq!(ramp[&(150, 102)], 60.0, "16 ft aside is still on it");
    let side = ramp[&(150, 103)];
    assert!(side > 10.0 && side < 60.0, "24 ft aside fades: {side}");
    assert!(!ramp.contains_key(&(150, 104)), "32 ft aside is past it");
    assert!(!ramp.contains_key(&(201, 100)), "past its end");
}

#[test]
fn brushes_change_only_the_ground_there_is() {
    let g = ground();
    let up = heights(
        Op::Raise {
            at: [0.0, 0.0],
            radius: 40.0,
            height: 8.0,
        },
        &g,
    );
    assert!(up.keys().all(|&(gx, gz)| gx >= 0 && gz >= 0));
    assert!(!up.is_empty());
    let off = Op::Ramp {
        from: [-800.0, 0.0],
        to: [80.0, 0.0],
        width: 16.0,
        from_height: None,
        to_height: None,
    };
    assert!(off.heights(&g).unwrap_err().contains("give its height"));
}

#[test]
fn brushes_refuse_what_cannot_be_done() {
    let round = |radius: f64| Op::Raise {
        at: [0.0, 0.0],
        radius,
        height: 1.0,
    };
    assert!(round(5281.0).check().unwrap_err().contains("a mile"));
    assert!(round(0.0).check().is_err());
    assert!(round(f64::NAN).check().is_err());
    assert!(
        Op::Lower {
            at: [0.0, 0.0],
            radius: 9.0,
            height: -1.0
        }
        .check()
        .is_err()
    );
    assert!(
        Op::Smooth {
            at: [0.0, 0.0],
            radius: 9.0,
            share: 1.5
        }
        .check()
        .is_err()
    );
    assert!(
        Op::Flatten {
            at: [0.0, 0.0],
            radius: 9.0,
            to: f64::INFINITY
        }
        .check()
        .is_err()
    );
    let short = Op::Ramp {
        from: [0.0, 0.0],
        to: [4.0, 0.0],
        width: 8.0,
        from_height: None,
        to_height: None,
    };
    assert!(short.check().is_err());
}

#[test]
fn operations_read_from_json_by_their_op() {
    let ops: Vec<Op> = serde_json::from_str(
        r#"[{"op": "smooth", "at": [1, 2], "radius": 30},
            {"op": "ramp", "from": [0, 0], "to": [100, 0], "width": 12, "to_height": 40}]"#,
    )
    .unwrap();
    assert_eq!(
        ops[0],
        Op::Smooth {
            at: [1.0, 2.0],
            radius: 30.0,
            share: 0.5
        }
    );
    assert!(matches!(
        ops[1],
        Op::Ramp {
            from_height: None,
            to_height: Some(40.0),
            ..
        }
    ));
    assert!(
        serde_json::from_str::<Op>(r#"{"op": "raise", "at": [0, 0], "radius": 9, "height": 1, "hight": 2}"#)
            .is_err()
    );
}
