use crate::editor::brush::Tool;
use crate::editor::picked::Picked;
use crate::screens::edit::objects::tests::placing_a_ladder;

#[test]
fn a_picked_ladder_s_spot_put_on_the_ground_puts_climbers_there_and_is_undone_at_once() {
    let (_d, mut screen) = placing_a_ladder();
    screen.place_object(Some([100.0, 127.0]), Some([100.0, 10.0, 127.0]), true);
    screen.place_object(Some([100.0, 126.0]), Some([100.0, 20.0, 126.0]), true);
    let editing = screen.editing.as_mut().unwrap();
    let ladder = editing.objects_near([100.0, 127.0], 4.0).remove(0);
    screen.brush.tool = Tool::Pick;
    screen.pick.picked = vec![Picked::Object(ladder)];
    let (_, before) = screen.picked_ladder().unwrap();
    screen.put_spot(true, [101.0, 20.0, 123.0], false);
    screen.put_spot(true, [100.0, 20.0, 122.0], true);
    let (p, after) = screen.picked_ladder().unwrap();
    let spot = after.top_spot;
    assert!(
        (spot[0] - 100.0).abs() < 0.02 && (spot[2] - 122.0).abs() < 0.02,
        "{spot:?}"
    );
    assert!((spot[1] - 20.0).abs() < 0.02, "{spot:?}");
    assert_eq!(after.foot_spot, before.foot_spot, "its foot's is as it was");
    assert!(p.spots.is_some(), "its own spots now");
    let editing = screen.editing.as_mut().unwrap();
    editing.undo();
    let undone = editing.objects_near([100.0, 127.0], 4.0).remove(0);
    assert_eq!(undone.spots, None, "both moves undo as one");
}
