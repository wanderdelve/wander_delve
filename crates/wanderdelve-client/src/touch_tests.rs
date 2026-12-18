use egui::{Event, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};

use super::*;

const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1000.0, 500.0));

fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

fn fed(touch: &mut Touch, events: &[Event]) -> Moves {
    let layout = Layout::on(SCREEN, 1.0);
    touch.feed(events, &layout, false, false);
    touch.take(&layout, false)
}

#[test]
fn the_stick_runs_and_strafes_past_a_little_push() {
    let layout = Layout::on(SCREEN, 1.0);
    assert_eq!(layout.stick, pos2(112.0, 388.0));
    let mut fingers = Touch::default();
    let at = layout.stick;
    let moves = fed(&mut fingers, &[touch(1, TouchPhase::Start, at + vec2(5.0, -5.0))]);
    assert!(moves.held.is_empty(), "a little push does nothing");
    let moves = fed(
        &mut fingers,
        &[touch(1, TouchPhase::Move, at + vec2(-40.0, -90.0))],
    );
    assert_eq!(moves.held, ["forward", "strafeLeft"].into_iter().collect());
    assert_eq!(moves.turn, None, "the stick turns nothing");
    let moves = fed(&mut fingers, &[touch(1, TouchPhase::End, at)]);
    assert!(moves.held.is_empty());
}

#[test]
fn a_finger_off_the_controls_turns_while_the_stick_runs() {
    let layout = Layout::on(SCREEN, 1.0);
    let mut fingers = Touch::default();
    let moves = fed(
        &mut fingers,
        &[
            touch(1, TouchPhase::Start, layout.stick),
            touch(1, TouchPhase::Move, layout.stick + vec2(0.0, -50.0)),
            touch(2, TouchPhase::Start, pos2(600.0, 200.0)),
            touch(2, TouchPhase::Move, pos2(630.0, 190.0)),
        ],
    );
    assert!(moves.held.contains("forward"));
    assert_eq!(moves.turn, Some(vec2(30.0, -10.0)));
    assert!(moves.turning);
    let moves = fed(&mut fingers, &[]);
    assert_eq!(moves.turn, None, "each turn's told once");
    assert!(
        moves.turning,
        "a finger resting on the view still holds the camera"
    );
}

#[test]
fn two_fingers_on_the_view_pinch_and_dont_turn() {
    let mut fingers = Touch::default();
    fed(
        &mut fingers,
        &[
            touch(1, TouchPhase::Start, pos2(400.0, 200.0)),
            touch(2, TouchPhase::Start, pos2(500.0, 200.0)),
        ],
    );
    let moves = fed(&mut fingers, &[touch(2, TouchPhase::Move, pos2(600.0, 200.0))]);
    assert_eq!(moves.pinch, Some((100.0, 200.0)));
    assert_eq!(moves.turn, None);
    assert!(!moves.turning);
    let moves = fed(&mut fingers, &[touch(2, TouchPhase::End, pos2(600.0, 200.0))]);
    assert_eq!(moves.pinch, None);
    let moves = fed(&mut fingers, &[touch(1, TouchPhase::Move, pos2(410.0, 200.0))]);
    assert_eq!(moves.turn, Some(vec2(10.0, 0.0)), "the finger left turns again");
}

#[test]
fn jump_is_held_while_touched_and_down_only_while_swimming() {
    let layout = Layout::on(SCREEN, 1.0);
    let mut fingers = Touch::default();
    let moves = fed(&mut fingers, &[touch(1, TouchPhase::Start, layout.jump)]);
    assert_eq!(moves.held, ["jump"].into_iter().collect());
    assert!(!moves.turning);
    fed(&mut fingers, &[touch(1, TouchPhase::End, layout.jump)]);

    assert!(!layout.covers(layout.down, false));
    fingers.feed(&[touch(2, TouchPhase::Start, layout.down)], &layout, true, false);
    assert_eq!(fingers.take(&layout, true).held, ["sit"].into_iter().collect());
    assert!(
        fingers.take(&layout, false).held.is_empty(),
        "out of the water it lets go"
    );
}

#[test]
fn in_phone_mode_on_a_desktop_the_mouse_is_a_finger() {
    let layout = Layout::on(SCREEN, 1.0);
    let mut fingers = Touch::default();
    let events = [
        Event::PointerButton {
            pos: layout.stick,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
        Event::PointerMoved(layout.stick + vec2(50.0, 0.0)),
        touch(7, TouchPhase::Start, pos2(600.0, 200.0)),
    ];
    fingers.feed(&events, &layout, false, true);
    let moves = fingers.take(&layout, false);
    assert_eq!(moves.held, ["strafeRight"].into_iter().collect());
    assert!(!moves.turning, "touches are left to the mouse");
}

#[test]
fn the_controls_keep_their_size_however_small_the_interface() {
    let half = Layout::on(SCREEN, 2.0);
    assert_eq!(half.stick, pos2(224.0, 276.0));
    let mut fingers = Touch::default();
    fingers.feed(
        &[touch(1, TouchPhase::Start, half.stick + vec2(110.0, 0.0))],
        &half,
        false,
        false,
    );
    assert!(
        fingers.take(&half, false).held.contains("strafeRight"),
        "the stick reaches twice as far"
    );
}

#[test]
fn a_swipe_up_goes_far_and_more_up_than_across() {
    let from = pos2(300.0, 200.0);
    assert!(swiped_up(from, from + vec2(10.0, -80.0)));
    assert!(!swiped_up(from, from + vec2(0.0, -30.0)), "too little");
    assert!(!swiped_up(from, from + vec2(90.0, -80.0)), "more across");
    assert!(!swiped_up(from, from + vec2(0.0, 80.0)), "down");
}
