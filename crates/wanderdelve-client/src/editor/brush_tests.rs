use wanderdelve_edit::ops::Op;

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

#[test]
fn water_fills_at_the_level_set_and_drains_with_a_click() {
    let mut brush = Brush {
        tool: Tool::Fill,
        ..Brush::default()
    };
    assert!(Tool::Fill.clicks() && Tool::Drain.clicks() && Tool::Ramp.clicks() && !Tool::Raise.clicks());
    assert_eq!(brush.click([10.0, 5.0, 20.0]), None, "no level yet");
    brush.level = Some(12.0);
    brush.kind = wanderdelve_edit::water::Kind::Pond;
    assert_eq!(
        brush.click([10.0, 5.0, 20.0]),
        Some(Op::Fill {
            at: [10.0, 20.0],
            level: 12.0,
            kind: wanderdelve_edit::water::Kind::Pond
        })
    );
    assert_eq!(brush.dab([10.0, 5.0, 20.0], 0.1), None);
    brush.pick(Tool::Drain);
    assert_eq!(
        brush.click([10.0, 5.0, 20.0]),
        Some(Op::Drain { at: [10.0, 20.0] })
    );
}

#[test]
fn the_level_road_brush_levels_round_where_it_s_held_and_nothing_else_does() {
    let mut brush = Brush {
        tool: Tool::LevelRoad,
        radius: 20.0,
        strength: 0.5,
        ..Brush::default()
    };
    let (at, radius, share) = brush.road_level([10.0, 5.0, 30.0], 0.1).unwrap();
    assert_eq!((at, radius), ([10.0, 30.0], 20.0));
    assert!(share > 0.0 && share <= 1.0);
    assert!(
        brush.dab([10.0, 5.0, 30.0], 0.1).is_none(),
        "no ground op of its own"
    );
    brush.pick(Tool::Smooth);
    assert!(brush.road_level([10.0, 5.0, 30.0], 0.1).is_none());
}

#[test]
fn every_tool_is_in_one_group() {
    let mut grouped: Vec<_> = Tool::GROUPS.iter().flat_map(|(_, tools)| *tools).collect();
    assert_eq!(grouped.len(), Tool::ALL.len());
    grouped.retain(|t| !Tool::ALL.contains(t));
    assert!(grouped.is_empty(), "{grouped:?}");
    for tool in Tool::ALL {
        let groups = Tool::GROUPS.iter().filter(|(_, tools)| tools.contains(&tool));
        assert_eq!(groups.count(), 1, "{tool:?}");
    }
}
