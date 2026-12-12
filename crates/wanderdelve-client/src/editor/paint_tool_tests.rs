use wanderdelve_edit::painting::Reach;

use super::paint_tool::PaintTool;

#[test]
fn the_brush_dabs_where_pressed_then_each_third_of_its_radius_moved() {
    let mut tool = PaintTool::default();
    assert_eq!(tool.dab([0.0, 0.0], 60.0), Some(Reach::brush([0.0, 0.0], 60.0)));
    assert_eq!(tool.dab([10.0, 0.0], 60.0), None);
    assert!(tool.dab([20.0, 0.0], 60.0).is_some());
    tool.lift();
    assert!(tool.dab([20.0, 0.0], 60.0).is_some(), "pressed again");
}

#[test]
fn the_biomes_looks_come_first_then_the_rest() {
    let all = ["grass", "dirt", "rock", "sand"].map(String::from);
    let first = ["rock", "grass"].map(String::from);
    assert_eq!(
        PaintTool::choices(&first, &all),
        ["rock", "grass", "dirt", "sand"]
    );
}
