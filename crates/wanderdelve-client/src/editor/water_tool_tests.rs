use super::brush::Tool;
use super::water_tool::*;
use wanderdelve_edit::ops::Op;
use wanderdelve_edit::river::{Measured, Meets};

fn measured() -> Measured {
    Measured {
        level: 20.0,
        cells: 9,
        narrowest: Some(24.0),
        widest: Some(40.0),
        dry: 0.0,
        starts_after: 0.0,
        head: None,
        foot: None,
        drop: None,
        cut: None,
        fall: None,
    }
}

#[test]
fn a_river_with_no_water_at_its_ends_is_warned_of() {
    let says = river_says(&measured(), false);
    assert!(says.starts_with("24 ft to 40 ft wide."), "{says}");
    assert!(says.contains("NO WATER AT ITS HEAD") && says.contains("NO WATER AT ITS FOOT"));
    let meets = |kind, level| Some(Meets { kind, level });
    let m = Measured {
        head: meets("lake", 21.0),
        foot: meets("sea", 0.0),
        drop: Some(20.0),
        dry: 64.0,
        starts_after: 16.0,
        ..measured()
    };
    let says = river_says(&m, false);
    assert!(
        says.contains("Dry along 48 ft of its line: dig its bed"),
        "{says}"
    );
    assert!(
        says.contains("It leaves a lake, but it's dry for 16 ft"),
        "{says}"
    );
    assert!(says.contains("It drops 20 ft to the sea"), "{says}");
}

#[test]
fn the_level_follows_the_ground_till_its_set_by_hand() {
    let mut w = WaterTool::default();
    w.set_range(10.3, 40.2, 30.1);
    assert_eq!((w.range, w.level), ([10.0, 41.0], 30.0));
    w.set_range(10.0, 10.0, 9.0);
    assert_eq!(
        (w.range, w.level),
        ([10.0, 18.0], 10.0),
        "flat ground has a range too"
    );
    (w.level, w.level_set) = (15.0, true);
    w.set_range(0.0, 50.0, 30.0);
    assert_eq!(w.level, 15.0);
}

#[test]
fn a_touching_drag_leaves_no_gaps_and_runs_water_the_way_its_dragged() {
    let mut w = WaterTool::default();
    w.touch = Touch::Run;
    assert_eq!(w.touch_down([0.0, 0.0]), None, "there's no way to run yet");
    assert!(w.touch_to([0.0, 2.0]).is_empty(), "too short to tell which way");
    let ops = w.touch_to([0.0, 32.0]);
    assert_eq!(ops.len(), 4);
    let Op::WaterFlow {
        at, direction, speed, ..
    } = &ops[3]
    else {
        panic!("{ops:?}");
    };
    assert_eq!((*at, *direction, *speed), (Some([0.0, 32.0]), 90.0, 4.0));
    assert!(w.touch_up() && !w.touch_up());
    w.touch = Touch::Dry;
    assert!(matches!(
        w.touch_down([0.0, 0.0]),
        Some(Op::Wet { wet: false, .. })
    ));
}

#[test]
fn rivers_and_channels_are_lines_and_pools_roll_another_way_each_time() {
    let mut w = WaterTool::default();
    w.start_over(Tool::River);
    w.shape.points = vec![[0.0, 0.0], [100.0, 0.0]];
    assert!(w.ready());
    assert_eq!(w.river(Some(5.0), false).bed, None);
    w.digs_bed = true;
    assert_eq!(w.river(Some(5.0), false).bed, Some(4.0));
    assert_eq!(w.river(None, true).bed, None, "drying digs nothing");
    w.start_over(Tool::Lake);
    w.shape.points = vec![[0.0, 0.0], [100.0, 0.0]];
    assert!(!w.ready());
    assert_ne!(w.scatter([0.0; 2], 50.0), w.scatter([0.0; 2], 50.0));
}
