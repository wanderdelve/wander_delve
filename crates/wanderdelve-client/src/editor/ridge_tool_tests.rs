use super::ridge::Side;
use super::ridge_tool::{HEIGHT_PX, Outcome, RING_PX, RidgeTool, View};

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

/// A press and release at screen point `p`, over the ground there.
fn click(tool: &mut RidgeTool, p: [f32; 2]) -> Outcome {
    let hit = [f64::from(p[0]) * 10.0, f64::from(p[1]) * 10.0];
    let pressed = tool.press(&Flat, p, Some(hit));
    let released = tool.release(&Flat, p);
    if released == Outcome::Changed {
        released
    } else {
        pressed
    }
}

/// A drag from `from` to `to` on the screen.
fn drag(tool: &mut RidgeTool, from: [f32; 2], to: [f32; 2]) -> Outcome {
    let at = |p: [f32; 2]| Some([f64::from(p[0]) * 10.0, f64::from(p[1]) * 10.0]);
    tool.press(&Flat, from, at(from));
    tool.drag_to(&Flat, to, at(to));
    tool.release(&Flat, to)
}

/// Three points laid along a line, 40 points apart, and stopped.
fn laid() -> RidgeTool {
    let mut tool = RidgeTool::default();
    for x in [10.0, 50.0, 90.0] {
        click(&mut tool, [x, 50.0]);
    }
    tool.stop();
    tool
}

#[test]
fn clicks_lay_points_till_stopped_and_the_third_raises_a_ridge() {
    let mut tool = RidgeTool::default();
    assert_eq!(click(&mut tool, [10.0, 50.0]), Outcome::Nothing);
    assert_eq!(click(&mut tool, [50.0, 50.0]), Outcome::Nothing);
    assert_eq!(click(&mut tool, [90.0, 50.0]), Outcome::Changed);
    assert_eq!(tool.ridge.nodes.len(), 3);
    assert_eq!(tool.ridge.height(1), 110.0);
    assert_eq!(tool.stop(), (true, Outcome::Nothing));
    assert!(tool.drawing.is_none());
    assert_eq!(tool.stop(), (false, Outcome::Nothing));
}

#[test]
fn stopping_with_no_peak_drops_the_points() {
    let mut tool = RidgeTool::default();
    click(&mut tool, [10.0, 50.0]);
    click(&mut tool, [50.0, 50.0]);
    assert_eq!(tool.stop(), (true, Outcome::Changed));
    assert!(!tool.active());
}

#[test]
fn a_point_clicked_is_selected_and_its_ring_grows_a_crest() {
    let mut tool = laid();
    assert_eq!(click(&mut tool, [90.0, 50.0]), Outcome::Nothing);
    assert_eq!(tool.selected, Some(2));
    // The ring, to the right of the end.
    click(&mut tool, [90.0 + RING_PX, 50.0]);
    assert_eq!(tool.drawing, Some(Some(2)));
    assert_eq!(click(&mut tool, [130.0, 50.0]), Outcome::Changed);
    assert_eq!(tool.ridge.crests_at(2), 2, "the old end's now a peak");
    assert_eq!(tool.ridge.height(2), 110.0);
}

#[test]
fn a_peaks_ring_branches_and_three_crests_at_most_meet() {
    let mut tool = laid();
    click(&mut tool, [50.0, 50.0]);
    click(&mut tool, [50.0, 50.0 + RING_PX]);
    click(&mut tool, [50.0, 90.0]);
    tool.stop();
    assert_eq!(tool.ridge.crests_at(1), 3);
    click(&mut tool, [50.0, 50.0]);
    assert!(tool.ring(&Flat).is_none(), "no ring with three crests");
}

#[test]
fn dragging_a_point_moves_it_and_dropping_it_on_a_neighbour_takes_it_away() {
    let mut tool = laid();
    assert_eq!(drag(&mut tool, [50.0, 50.0], [50.0, 70.0]), Outcome::Changed);
    assert_eq!(tool.ridge.nodes[1].at, [500.0, 700.0]);
    assert_eq!(drag(&mut tool, [90.0, 50.0], [52.0, 70.0]), Outcome::Changed);
    assert_eq!(tool.ridge.nodes.len(), 2);
    assert!(tool.ridge.op().is_none());
}

#[test]
fn a_click_on_a_crest_adds_a_point_there() {
    let mut tool = laid();
    assert_eq!(click(&mut tool, [30.0, 51.0]), Outcome::Changed);
    assert_eq!(tool.ridge.nodes.len(), 4);
    assert_eq!(tool.selected, Some(3));
    assert_eq!(tool.ridge.nodes[3].at, [300.0, 500.0]);
    assert_eq!(tool.ridge.height(3), 60.0);
}

#[test]
fn a_selected_peaks_handles_raise_it_and_steepen_its_sides() {
    let mut tool = laid();
    click(&mut tool, [50.0, 50.0]);
    let (_, handle) = tool.height_handle(&Flat).unwrap();
    assert_eq!(handle, [50.0, 50.0 - HEIGHT_PX]);
    // 5 points up, at 10 ft a point: 50 ft higher.
    drag(&mut tool, handle, [handle[0], handle[1] - 5.0]);
    assert_eq!(tool.ridge.height(1), 160.0);

    let sides = tool.side_handles(&Flat);
    assert_eq!(sides.len(), 4, "two crests, two sides each");
    let &(c, i, side, at) = sides.iter().find(|h| h.2 == Side::Left).unwrap();
    // Dragged out, it softens.
    let before = tool.ridge.sides_at(c, i)[side as usize];
    drag(&mut tool, at, [at[0], at[1] - 10.0]);
    assert!(tool.ridge.sides_at(c, i)[side as usize] < before);
    assert!(tool.ridge.op().unwrap().check().is_ok());
}

#[test]
fn clicking_away_lets_go_then_starts_a_new_ridge() {
    let mut tool = laid();
    click(&mut tool, [50.0, 50.0]);
    assert_eq!(click(&mut tool, [50.0, 150.0]), Outcome::Nothing);
    assert_eq!(tool.selected, None);
    assert_eq!(click(&mut tool, [50.0, 150.0]), Outcome::NewRidge);
    assert_eq!(tool.ridge.nodes.len(), 1);
    assert!(tool.drawing.is_some());
}
