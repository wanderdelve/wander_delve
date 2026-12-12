use wanderdelve_edit::brushes::Op;

use super::brush::{Brush, Tool, radii};

#[test]
fn its_size_runs_from_a_thirtieth_to_a_third_of_the_screen_and_never_under_three_cells() {
    assert_eq!(radii(3000.0), (50.0, 500.0));
    assert_eq!(radii(300.0), (12.0, 50.0));
    assert_eq!(radii(30.0), (12.0, 24.0));
    assert_eq!(radii(60000.0), (1000.0, 5280.0), "a mile at most");
}

#[test]
fn a_dab_is_stronger_the_longer_it_is_held() {
    let brush = Brush {
        radius: 40.0,
        strength: 0.5,
        ..Brush::default()
    };
    let at = [100.0, 5.0, 200.0];
    assert_eq!(
        brush.dab(at, 0.1),
        Some(Op::Raise {
            at: [100.0, 200.0],
            radius: 40.0,
            height: 2.0
        })
    );
    let lower = Brush {
        tool: Tool::Lower,
        ..brush.clone()
    };
    assert!(matches!(lower.dab(at, 0.2), Some(Op::Lower { height, .. }) if height == 4.0));
    let smooth = Brush {
        tool: Tool::Smooth,
        ..brush.clone()
    };
    assert!(matches!(smooth.dab(at, 0.1), Some(Op::Smooth { share, .. }) if (share - 0.3).abs() < 1e-12));
    assert!(matches!(smooth.dab(at, 1.0), Some(Op::Smooth { share, .. }) if share == 1.0));
}

#[test]
fn flatten_keeps_to_the_height_its_stroke_started_at() {
    let mut brush = Brush {
        tool: Tool::Flatten,
        ..Brush::default()
    };
    assert_eq!(brush.dab([0.0, 30.0, 0.0], 0.1), None, "no stroke yet");
    brush.start([0.0, 30.0, 0.0]);
    assert!(matches!(brush.dab([50.0, 80.0, 0.0], 0.1), Some(Op::Flatten { to, .. }) if to == 30.0));
}

#[test]
fn a_ramp_takes_two_clicks_and_choosing_a_tool_forgets_a_half_made_one() {
    let mut brush = Brush {
        tool: Tool::Ramp,
        radius: 20.0,
        ..Brush::default()
    };
    assert_eq!(brush.dab([0.0, 0.0, 0.0], 0.1), None);
    assert_eq!(brush.click([0.0, 10.0, 0.0]), None);
    let ramp = brush.click([100.0, 30.0, 0.0]).unwrap();
    assert_eq!(
        ramp,
        Op::Ramp {
            from: [0.0, 0.0],
            to: [100.0, 0.0],
            width: 20.0,
            from_height: Some(10.0),
            to_height: Some(30.0)
        }
    );
    assert_eq!(brush.ramp_from, None);
    brush.click([0.0, 10.0, 0.0]);
    brush.pick(Tool::Ramp);
    assert_eq!(brush.ramp_from, None);
    let mut raise = Brush::default();
    assert_eq!(raise.click([0.0, 0.0, 0.0]), None);
}
