use super::area::Area;

#[test]
fn an_area_is_ready_with_three_points_or_the_whole_land() {
    let mut area = Area::default();
    assert_eq!(area.ring(), None);
    area.click([0.0, 0.0]);
    area.click([100.0, 0.0]);
    assert_eq!(area.ring(), None, "two points make no ring");
    area.click([0.0, 100.0]);
    assert_eq!(
        area.ring(),
        Some(Some(vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]]))
    );
    assert!(area.take_last());
    assert_eq!(area.ring(), None);

    area.whole = true;
    assert_eq!(area.ring(), Some(None), "the whole Land, whatever points");
    area.click([5.0, 5.0]);
    assert_eq!(area.points.len(), 2, "no points laid over the whole Land");
    area.clear();
    assert!(!area.take_last());
}
