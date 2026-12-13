use super::outline_tool::{Act, OutlineTool, Outlines, snap_at};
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

/// A zone "a", a square from 0 to 100.
fn one() -> Outlines {
    Outlines {
        own: vec![(
            "a".into(),
            vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
        )],
        others: Vec::new(),
    }
}

/// Whether `a` and `b` are the same points, to a thousandth of a foot.
fn close(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| (p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3)
}

fn click(tool: &mut OutlineTool, o: &Outlines, at: [f64; 2]) -> Option<Act> {
    let px = [at[0] as f32, at[1] as f32];
    let act = tool.press(o, px, Some(at), &Down);
    act.or_else(|| tool.release())
}

#[test]
fn clicks_draw_an_outline_closed_on_its_first_point() {
    let o = Outlines::default();
    let mut tool = OutlineTool::default();
    for at in [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]] {
        assert_eq!(click(&mut tool, &o, at), None);
    }
    assert_eq!(
        click(&mut tool, &o, [100.0, 102.0]),
        None,
        "a second click on the last"
    );
    assert_eq!(
        click(&mut tool, &o, [2.0, 1.0]),
        Some(Act::Add(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]]))
    );
    assert!(tool.draft.is_none());
}

#[test]
fn points_snap_to_outlines_and_two_on_one_trace_along_it() {
    let o = one();
    let snap = snap_at(&o, [104.0, 50.0], &Down).unwrap();
    assert_eq!(snap.at, [100.0, 50.0], "onto its edge");
    assert_eq!(
        snap_at(&o, [103.0, 97.0], &Down).unwrap().at,
        [100.0, 100.0],
        "a point first"
    );
    let mut tool = OutlineTool::default();
    click(&mut tool, &o, [105.0, 10.0]);
    click(&mut tool, &o, [104.0, 98.0]);
    assert!(
        close(tool.draft.as_ref().unwrap(), &[[100.0, 10.0], [100.0, 100.0]]),
        "the edge between"
    );
    click(&mut tool, &o, [50.0, 103.0]);
    click(&mut tool, &o, [200.0, 200.0]);
    assert!(close(
        tool.draft.as_ref().unwrap(),
        &[[100.0, 10.0], [100.0, 100.0], [50.0, 100.0], [200.0, 200.0]]
    ));
    assert!(tool.escape());
    assert_eq!(
        tool.draft.as_ref().unwrap().len(),
        3,
        "Escape takes back the last"
    );
    assert_eq!(tool.close().map(|a| matches!(a, Act::Add(_))), Some(true));
}

#[test]
fn a_click_in_a_zone_picks_it_and_its_points_drag_and_go() {
    let o = one();
    let mut tool = OutlineTool::default();
    assert_eq!(click(&mut tool, &o, [50.0, 50.0]), None);
    assert_eq!(tool.picked.as_deref(), Some("a"));
    assert!(tool.on_picked(&o, [101.0, 40.0], &Down));
    assert!(!tool.on_picked(&o, [50.0, 50.0], &Down));
    tool.press(&o, [100.0, 100.0], Some([100.0, 100.0]), &Down);
    tool.drag(&o, [101.0, 100.0], Some([101.0, 100.0]));
    assert!(tool.moving.is_none(), "not yet");
    tool.drag(&o, [140.0, 130.0], Some([140.0, 130.0]));
    assert_eq!(
        tool.release(),
        Some(Act::Reshape(
            "a".into(),
            vec![[0.0, 0.0], [100.0, 0.0], [140.0, 130.0], [0.0, 100.0]]
        ))
    );
    assert_eq!(tool.point, Some(2));
    assert_eq!(
        tool.remove_point(&o),
        Some(Act::Reshape(
            "a".into(),
            vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]]
        ))
    );
    let mut tool = OutlineTool::default();
    click(&mut tool, &o, [50.0, 50.0]);
    assert_eq!(
        click(&mut tool, &o, [50.0, 2.0]),
        Some(Act::Reshape(
            "a".into(),
            vec![
                [0.0, 0.0],
                [50.0, 2.0],
                [100.0, 0.0],
                [100.0, 100.0],
                [0.0, 100.0]
            ]
        )),
        "a press on its edge adds a point"
    );
    assert!(tool.escape());
    assert!(tool.picked.is_none());
    assert!(!tool.escape());
}

#[test]
fn a_stretch_runs_the_shorter_way_round_between_two_clicks_on_the_edge() {
    let o = one();
    let mut tool = OutlineTool::default();
    click(&mut tool, &o, [50.0, 50.0]);
    tool.start_stretch();
    assert_eq!(click(&mut tool, &o, [50.0, 50.0]), None, "not on its edge");
    assert_eq!(click(&mut tool, &o, [101.0, 60.0]), None);
    let Some(Act::Stretch(id, from, to)) = click(&mut tool, &o, [101.0, 20.0]) else {
        panic!("a stretch")
    };
    assert_eq!(id, "a");
    assert!(
        close(&[from, to], &[[100.0, 20.0], [100.0, 60.0]]),
        "{from:?} {to:?}"
    );
    assert!(tool.stretching.is_none());
}
