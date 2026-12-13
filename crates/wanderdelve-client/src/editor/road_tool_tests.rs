use super::road_tool::{Act, Line, RoadTool};
use super::view::View;

/// Looking straight down: a foot a point, x across and z down the screen.
struct Down;

impl View for Down {
    fn screen(&self, at: [f64; 2], _y: f64) -> Option<[f32; 2]> {
        Some([at[0] as f32, at[1] as f32])
    }
    fn ground(&self, _at: [f64; 2]) -> f64 {
        0.0
    }
    fn feet_per_point(&self, _at: [f64; 2], _y: f64) -> f64 {
        1.0
    }
}

/// Road "a" from 0,0 by way of 50,0 to 100,0, and on to 100,100.
fn one() -> Vec<Line> {
    vec![Line {
        id: "a".into(),
        points: vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
        pins: vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
    }]
}

fn click(tool: &mut RoadTool, roads: &[Line], at: [f64; 2]) -> Option<Act> {
    let px = [at[0] as f32, at[1] as f32];
    tool.press(roads, px, Some(at), &Down).or_else(|| tool.release())
}

#[test]
fn clicks_lay_a_new_road_s_pins_kept_by_a_click_on_the_last() {
    let mut tool = RoadTool::default();
    assert_eq!(click(&mut tool, &[], [0.0, 200.0]), None);
    assert!(tool.wanted().is_none(), "one pin routes nothing");
    click(&mut tool, &[], [100.0, 200.0]);
    assert_eq!(tool.wanted().map(Vec::len), Some(2));
    click(&mut tool, &[], [100.0, 300.0]);
    assert!(tool.escape());
    assert_eq!(
        click(&mut tool, &[], [102.0, 201.0]),
        Some(Act::Keep(None, vec![[0.0, 200.0], [100.0, 200.0]]))
    );
    assert!(tool.draft.is_none());
    assert!(tool.close().is_none());
}

#[test]
fn a_click_on_a_road_picks_it_and_its_pins_drag_add_and_go() {
    let roads = one();
    let mut tool = RoadTool::default();
    click(&mut tool, &roads, [30.0, 3.0]);
    assert_eq!(tool.picked.as_deref(), Some("a"));
    tool.press(&roads, [100.0, 100.0], Some([100.0, 100.0]), &Down);
    tool.drag(&roads, [101.0, 100.0], Some([101.0, 100.0]));
    assert!(tool.moving.is_none(), "not yet");
    tool.drag(&roads, [150.0, 120.0], Some([150.0, 120.0]));
    assert_eq!(tool.wanted().map(Vec::len), Some(3), "it routes as it's dragged");
    assert_eq!(
        tool.release(),
        Some(Act::Keep(
            Some("a".into()),
            vec![[0.0, 0.0], [100.0, 0.0], [150.0, 120.0]]
        ))
    );
    tool.moving = None;
    assert_eq!(
        click(&mut tool, &roads, [100.0, 50.0]),
        Some(Act::Keep(
            Some("a".into()),
            vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [100.0, 100.0]]
        )),
        "a press on its line adds a pin in the stretch pressed"
    );
    tool.moving = None;
    click(&mut tool, &roads, [0.0, 0.0]);
    assert_eq!(tool.pin, Some(0));
    assert_eq!(
        tool.remove_pin(&roads),
        Some(Act::Keep(Some("a".into()), vec![[100.0, 0.0], [100.0, 100.0]]))
    );
    assert!(tool.escape());
    assert!(tool.picked.is_none());
    assert!(!tool.escape());
}
