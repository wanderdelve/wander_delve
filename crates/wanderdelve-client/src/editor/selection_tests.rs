use super::selection::{Selection, holds};

#[test]
fn a_click_picks_what_its_on_and_shift_click_adds_it_or_takes_it_away() {
    let mut s = Selection::default();
    assert!(s.press([0.0, 0.0], Some('a'), false));
    assert!(s.press([0.0, 0.0], Some('b'), true));
    assert_eq!(s.picked, ['a', 'b']);
    assert!(s.press([0.0, 0.0], Some('a'), false), "drags with the rest");
    assert_eq!(s.picked, ['a', 'b']);
    assert!(!s.press([0.0, 0.0], Some('b'), true));
    assert_eq!(s.picked, ['a']);
    assert!(s.press([0.0, 0.0], Some('c'), false));
    assert_eq!(s.picked, ['c'], "another in place of those picked");
    assert!(!s.press([0.0, 0.0], None, true));
    s.release(|_| vec!['z']);
    assert_eq!(s.picked, ['c'], "a box too small to count picks nothing");
    s.press([0.0, 0.0], None, false);
    s.release(|_| vec!['z']);
    assert!(s.is_empty(), "a click on nothing lets go of everything");
}

#[test]
fn a_box_picks_whats_in_it_added_with_shift() {
    let mut s = Selection::default();
    s.press([0.0, 0.0], Some('a'), false);
    s.press([10.0, 10.0], None, true);
    s.drag_to([12.0, 11.0]);
    assert!(s.boxed().is_none(), "not far enough yet");
    s.drag_to([40.0, -20.0]);
    let corners = s.boxed().unwrap();
    assert!(holds(corners, [20.0, 0.0]) && !holds(corners, [5.0, 0.0]));
    s.release(|c| {
        assert_eq!(c, [[10.0, 10.0], [40.0, -20.0]]);
        vec!['a', 'b']
    });
    assert_eq!(s.picked, ['a', 'b']);
    assert!(s.boxed().is_none());
    s.press([0.0, 0.0], None, false);
    s.drag_to([50.0, 50.0]);
    s.release(|_| vec!['c']);
    assert_eq!(s.picked, ['c']);
}
