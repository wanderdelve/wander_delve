use wanderdelve_edit::biomes::paint::Shape;

use super::biome_tool::{BiomeTool, How};

#[test]
fn the_brush_dabs_where_pressed_then_each_third_of_its_radius_moved() {
    let mut tool = BiomeTool::default();
    assert_eq!(
        tool.dab([0.0, 0.0], 90.0),
        Some(Shape::Circle {
            at: [0.0, 0.0],
            radius: 90.0
        })
    );
    assert_eq!(tool.dab([20.0, 0.0], 90.0), None);
    assert!(tool.dab([30.0, 0.0], 90.0).is_some());
    tool.lift();
    assert!(tool.dab([30.0, 0.0], 90.0).is_some(), "pressed again");
}

#[test]
fn it_paints_its_biome_or_none_kept_to_the_ground_asked() {
    let mut tool = BiomeTool::default();
    assert_eq!(tool.painted(), None, "none gives the ground back to its climate");
    tool.biome = Some("stock-objects:forest".into());
    tool.sparse = true;
    assert_eq!(tool.painted(), Some(("stock-objects:forest", true)));
    tool.slope = Some([0.0, 20.0]);
    tool.water = Some(-100.0);
    let only = tool.only();
    assert_eq!(
        (only.slope, only.height, only.water),
        (Some([0.0, 20.0]), None, Some(-100.0))
    );
    assert_eq!(tool.area_shape(), None);
    tool.area.points = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
    assert!(matches!(tool.area_shape(), Some(Shape::Area(p)) if p.len() == 3));
    assert_eq!(How::ALL.map(How::name), ["Brush", "Area", "Fill"]);
}
