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
    touch.feed(events, &layout, false, false, 0.0, |_| false);
    touch.take(&layout, false)
}

#[test]
fn the_stick_runs_and_strafes_past_a_little_push() {
    let layout = Layout::on(SCREEN, 1.0);
    assert_eq!(layout.stick, pos2(88.0, 408.0));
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

    assert!(!layout.covers(layout.down, false, false));
    fingers.feed(
        &[touch(2, TouchPhase::Start, layout.down)],
        &layout,
        true,
        false,
        0.0,
        |_| false,
    );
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
    fingers.feed(&events, &layout, false, true, 0.0, |_| false);
    let moves = fingers.take(&layout, false);
    assert_eq!(moves.held, ["strafeRight"].into_iter().collect());
    assert!(!moves.turning, "touches are left to the mouse");
}

#[test]
fn the_controls_keep_their_size_however_small_the_interface() {
    let half = Layout::on(SCREEN, 2.0);
    assert_eq!(half.stick, pos2(176.0, 316.0));
    let mut fingers = Touch::default();
    fingers.feed(
        &[touch(1, TouchPhase::Start, half.stick + vec2(110.0, 0.0))],
        &half,
        false,
        false,
        0.0,
        |_| false,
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

#[test]
fn a_swipe_across_steps_one_way_or_the_other() {
    let from = pos2(300.0, 100.0);
    assert_eq!(swiped_across(from, from + vec2(-60.0, 10.0)), Some(1));
    assert_eq!(swiped_across(from, from + vec2(60.0, -10.0)), Some(-1));
    assert_eq!(swiped_across(from, from + vec2(-30.0, 0.0)), None, "too little");
    assert_eq!(
        swiped_across(from, from + vec2(-60.0, 50.0)),
        None,
        "too far down"
    );
}

fn fed_at(touch: &mut Touch, events: &[Event], now: f64) -> Moves {
    let layout = Layout::on(SCREEN, 1.0);
    touch.feed(events, &layout, false, false, now, |_| false);
    touch.take(&layout, false)
}

#[test]
fn a_register_flicked_fires_its_way_as_it_lifts_and_tapped_fires_its_tap() {
    let layout = Layout::on(SCREEN, 1.0);
    let at = layout.registers[1];
    let mut fingers = Touch::default();
    let moves = fed_at(
        &mut fingers,
        &[
            touch(1, TouchPhase::Start, at),
            touch(1, TouchPhase::Move, at + vec2(0.0, -60.0)),
        ],
        0.0,
    );
    assert!(
        moves.fired.is_empty() && !moves.turning,
        "nothing fires till it lifts"
    );
    let moves = fed_at(
        &mut fingers,
        &[touch(1, TouchPhase::End, at + vec2(0.0, -60.0))],
        0.5,
    );
    assert_eq!(moves.fired, [(1, 1)]);
    let moves = fed_at(
        &mut fingers,
        &[
            touch(2, TouchPhase::Start, at),
            touch(2, TouchPhase::End, at + vec2(3.0, 0.0)),
        ],
        1.0,
    );
    assert_eq!(moves.fired, [(1, 0)]);
    // Slow, it's no tap.
    fed_at(&mut fingers, &[touch(3, TouchPhase::Start, at)], 2.0);
    assert!(
        fed_at(&mut fingers, &[touch(3, TouchPhase::End, at)], 3.0)
            .fired
            .is_empty()
    );
}

#[test]
fn a_flick_that_comes_back_inside_the_ring_or_goes_far_fires_nothing() {
    let layout = Layout::on(SCREEN, 1.0);
    let at = layout.registers[0];
    let mut fingers = Touch::default();
    let events = [
        touch(1, TouchPhase::Start, at),
        touch(1, TouchPhase::Move, at + vec2(60.0, 0.0)),
        touch(1, TouchPhase::Move, at + vec2(5.0, 0.0)),
        touch(1, TouchPhase::End, at + vec2(5.0, 0.0)),
        touch(2, TouchPhase::Start, at),
        touch(2, TouchPhase::End, at + vec2(-200.0, 0.0)),
    ];
    assert!(fed_at(&mut fingers, &events, 0.1).fired.is_empty());
}

#[test]
fn shift_fires_each_register_s_second_bar() {
    let layout = Layout::on(SCREEN, 1.0);
    let at = layout.registers[0];
    let mut fingers = Touch::default();
    let flick = [
        touch(1, TouchPhase::Start, at),
        touch(1, TouchPhase::End, at + vec2(60.0, 0.0)),
    ];
    assert_eq!(fed_at(&mut fingers, &flick, 0.1).fired, [(0, 3)]);
    fed_at(&mut fingers, &[touch(5, TouchPhase::Start, layout.shift)], 0.2);
    assert_eq!(fed_at(&mut fingers, &flick, 0.3).fired, [(3, 3)]);
    let tapped = [touch(2, TouchPhase::Start, at), touch(2, TouchPhase::End, at)];
    assert_eq!(fed_at(&mut fingers, &tapped, 0.4).fired, [(3, 0)]);
}

#[test]
fn the_registers_sit_down_the_right_clear_of_jump_and_count_as_controls() {
    let layout = Layout::on(SCREEN, 1.0);
    assert_eq!(layout.registers[0], pos2(1000.0 - 93.0, 96.0));
    assert_eq!(layout.registers[2].y, 236.0);
    let gap = layout.registers[crate::registers::MORE].distance(layout.jump);
    assert!(gap > 2.0 * 28.0, "the fourth register and jump don't touch");
    assert!(layout.covers(layout.shift, false, false));
    assert!(layout.registers_left() < layout.registers[0].x && layout.top_right() == 952.0);
}

#[test]
fn while_you_arrange_the_bars_slots_and_registers_are_tapped_not_flicked() {
    let layout = Layout::on(SCREEN, 1.0);
    let mut fingers = Touch {
        binding: true,
        ..Default::default()
    };
    // The first register's row: up first, at its left end, right ending 10 left of the register.
    assert_eq!(layout.slot(0, 7).right(), layout.registers[0].x - 38.0);
    let up = layout.slot(0, 0).center();
    let at = layout.registers[1];
    // The slots count as controls, so a tap on one leaves the spellbook open.
    assert!(layout.covers(up, false, true));
    assert!(
        !layout.covers(up, false, false),
        "they're only there while you arrange the bars"
    );
    let events = [
        touch(1, TouchPhase::Start, up),
        touch(1, TouchPhase::End, up),
        touch(2, TouchPhase::Start, at),
        touch(2, TouchPhase::End, at + vec2(0.0, -60.0)),
    ];
    let moves = fed_at(&mut fingers, &events, 0.0);
    assert_eq!(moves.tapped, [(0, 1), (1, 0)]);
    assert!(moves.fired.is_empty(), "nothing fires");
    // Shift shows the shifted bars.
    fed_at(&mut fingers, &[touch(5, TouchPhase::Start, layout.shift)], 0.1);
    let moves = fed_at(
        &mut fingers,
        &[touch(3, TouchPhase::Start, at), touch(4, TouchPhase::Start, up)],
        0.2,
    );
    assert_eq!(moves.tapped, [(4, 0), (3, 1)]);
    // Or shown without holding it, since the spellbook covers shift.
    let mut fingers = Touch {
        binding: true,
        shift_shown: true,
        ..Default::default()
    };
    let moves = fed_at(&mut fingers, &[touch(6, TouchPhase::Start, up)], 0.3);
    assert_eq!(moves.tapped, [(3, 1)]);
    fingers.binding = false;
    let moves = fed_at(
        &mut fingers,
        &[touch(7, TouchPhase::Start, at), touch(7, TouchPhase::End, at)],
        0.4,
    );
    assert_eq!(moves.fired, [(1, 0)], "play fires the plain bars");
}

#[test]
fn a_finger_that_starts_on_a_window_is_left_to_it() {
    let layout = Layout::on(SCREEN, 1.0);
    let mut fingers = Touch::default();
    let on_window = pos2(500.0, 200.0);
    let events = [
        touch(1, TouchPhase::Start, on_window),
        touch(1, TouchPhase::Move, on_window + vec2(50.0, 0.0)),
    ];
    fingers.feed(&events, &layout, false, false, 0.0, |at| at.x > 400.0);
    let moves = fingers.take(&layout, false);
    assert_eq!((moves.turn, moves.turning), (None, false));
}

/// What two fingers, from 400 and 500 across and 250 down, do by moving `a` and `b`.
fn two_moved(a: egui::Vec2, b: egui::Vec2) -> (Touch, Moves) {
    let mut fingers = Touch::default();
    let (from_a, from_b) = (pos2(400.0, 250.0), pos2(500.0, 250.0));
    fed(
        &mut fingers,
        &[
            touch(1, TouchPhase::Start, from_a),
            touch(2, TouchPhase::Start, from_b),
        ],
    );
    let moves = fed(
        &mut fingers,
        &[
            touch(1, TouchPhase::Move, from_a + a),
            touch(2, TouchPhase::Move, from_b + b),
        ],
    );
    (fingers, moves)
}

#[test]
fn two_fingers_swiping_together_open_something_by_their_way() {
    for (by, action) in [
        (vec2(5.0, 80.0), "chat"),
        (vec2(5.0, -80.0), "quickMap"),
        (vec2(80.0, 5.0), "spellbook"),
        (vec2(-80.0, 5.0), "bags"),
    ] {
        let (mut fingers, moves) = two_moved(by, by + vec2(10.0, 0.0));
        assert_eq!(moves.swiped, Some(action));
        assert_eq!(
            (moves.turn, moves.pinch),
            (None, None),
            "it turns and zooms nothing"
        );
        // Once, however much further they go.
        let on = [touch(2, TouchPhase::Move, pos2(500.0, 250.0) + by * 2.0)];
        let moves = fed(&mut fingers, &on);
        assert_eq!((moves.swiped, moves.turn, moves.pinch), (None, None, None));
    }
}

#[test]
fn two_fingers_going_a_little_slantwise_or_apart_dont_swipe() {
    let swiped = |a, b| two_moved(a, b).1.swiped;
    let little = vec2(0.0, 60.0);
    assert_eq!(swiped(little, little), None);
    let slant = vec2(60.0, 80.0);
    assert_eq!(swiped(slant, slant), None);
    let (mut fingers, moves) = two_moved(vec2(0.0, 80.0), vec2(45.0, 80.0));
    assert_eq!(moves.swiped, None, "they're pinching");
    // Having pinched, they can't swipe by coming back together.
    let back = [touch(2, TouchPhase::Move, pos2(500.0, 330.0))];
    assert_eq!(fed(&mut fingers, &back).swiped, None);
}

#[test]
fn a_swipe_from_the_screen_s_edge_or_with_a_finger_on_a_control_opens_nothing() {
    let layout = Layout::on(SCREEN, 1.0);
    for start in [pos2(400.0, 10.0), pos2(30.0, 100.0), layout.jump] {
        let mut fingers = Touch::default();
        let other = pos2(500.0, 250.0);
        let by = vec2(0.0, 90.0);
        let events = [
            touch(1, TouchPhase::Start, start),
            touch(2, TouchPhase::Start, other),
            touch(1, TouchPhase::Move, start + by),
            touch(2, TouchPhase::Move, other + by),
        ];
        assert_eq!(fed(&mut fingers, &events).swiped, None);
    }
}

#[test]
fn only_what_sits_down_the_bottom_of_a_side_is_near_enough_to_start_a_back_swipe() {
    let layout = Layout::on(SCREEN, 1.0);
    let round = |at: Pos2, radius: f32| Rect::from_center_size(at, egui::Vec2::splat(2.0 * radius));
    let more = layout.registers[crate::registers::MORE];
    let controls = [
        round(layout.stick, STICK_RADIUS),
        round(layout.jump, JUMP_RADIUS),
        round(layout.down, DOWN_RADIUS),
        round(layout.shift, SHIFT_RADIUS),
        round(more, REGISTER_RADIUS),
        round(layout.registers[0], REGISTER_RADIUS),
        round(layout.registers[1], REGISTER_RADIUS),
        round(layout.registers[2], REGISTER_RADIUS),
    ];
    for (k, at) in controls.iter().enumerate() {
        let kept = at.top() >= SCREEN.bottom() - KEPT;
        let clear = at.left() >= SIDE && at.right() <= SCREEN.right() - SIDE;
        assert!(kept || clear, "control {k} at {at:?}");
        assert!(at.bottom() <= SCREEN.bottom() - EDGE, "control {k} at {at:?}");
        for other in &controls[k + 1..] {
            assert!(
                at.center().distance(other.center()) >= (at.width() + other.width()) / 2.0,
                "{at:?} and {other:?} touch"
            );
        }
    }
}

#[test]
fn a_party_grid_cell_flicked_casts_on_its_member_and_a_tap_or_a_hold_is_left_to_the_frame() {
    let cell = Rect::from_min_size(pos2(120.0, 80.0), vec2(64.0, 44.0));
    let mut fingers = Touch {
        cells: vec![(cell, 7)],
        ..Default::default()
    };
    // From a corner of it, as the way's measured from where the finger touched.
    let at = cell.left_top() + vec2(4.0, 4.0);
    let moves = fed_at(
        &mut fingers,
        &[
            touch(1, TouchPhase::Start, at),
            touch(1, TouchPhase::Move, at + vec2(60.0, 0.0)),
        ],
        0.0,
    );
    assert!(moves.cast.is_empty() && !moves.turning && moves.turn.is_none());
    let moves = fed_at(
        &mut fingers,
        &[touch(1, TouchPhase::End, at + vec2(60.0, 0.0))],
        0.1,
    );
    assert_eq!(moves.cast, [(7, (3, 3))], "bar 4's slot for right");
    assert!(moves.fired.is_empty());

    let tap = [touch(2, TouchPhase::Start, at), touch(2, TouchPhase::End, at)];
    let moves = fed_at(&mut fingers, &tap, 1.0);
    assert!(moves.cast.is_empty() && moves.fired.is_empty());

    // Held, it opened the member's menu, so flicking on does nothing.
    fed_at(&mut fingers, &[touch(3, TouchPhase::Start, at)], 2.0);
    fingers.let_go();
    let lifted = [touch(3, TouchPhase::End, at + vec2(60.0, 0.0))];
    assert!(fed_at(&mut fingers, &lifted, 3.0).cast.is_empty());

    // Without the option there are no cells, and it turns you.
    fingers.cells.clear();
    let drag = [
        touch(4, TouchPhase::Start, at),
        touch(4, TouchPhase::Move, at + vec2(60.0, 0.0)),
    ];
    assert!(fed_at(&mut fingers, &drag, 4.0).turning);
}

#[test]
fn only_one_flick_goes_at_a_time_registers_and_cells_alike() {
    let layout = Layout::on(SCREEN, 1.0);
    let cell = Rect::from_min_size(pos2(120.0, 80.0), vec2(64.0, 44.0));
    let mut fingers = Touch {
        cells: vec![(cell, 7)],
        ..Default::default()
    };
    let events = [
        touch(1, TouchPhase::Start, layout.registers[0]),
        touch(2, TouchPhase::Start, cell.center()),
        touch(2, TouchPhase::End, cell.center() + vec2(0.0, -60.0)),
    ];
    assert!(fed_at(&mut fingers, &events, 0.1).cast.is_empty());
}

#[test]
fn shift_keeps_clear_of_the_stick_with_the_menu_over_it_and_down_over_that() {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(851.0, 393.0));
    let layout = crate::touch::Layout::on(screen, 1.0);
    // The stick's 60 round, shift 26, the menu 17 to a side and down 26.
    let stick_to_shift = layout.shift.x - layout.stick.x - 60.0 - 26.0;
    assert!(stick_to_shift >= 35.0, "only {stick_to_shift} between");
    assert_eq!(layout.menu.x, layout.shift.x);
    assert!(layout.shift.y - 26.0 - (layout.menu.y + 17.0) >= 8.0);
    assert!(layout.menu.y - 17.0 - (layout.down.y + 26.0) >= 8.0);
}

#[test]
fn a_stick_lifted_while_play_isnt_shown_stops_you_and_a_register_fires_nothing() {
    let layout = Layout::on(SCREEN, 1.0);
    let mut fingers = Touch::default();
    let pushed = layout.stick + vec2(0.0, -60.0);
    let register = layout.registers[1];
    let moves = fed(
        &mut fingers,
        &[
            touch(1, TouchPhase::Start, pushed),
            touch(2, TouchPhase::Start, register),
        ],
    );
    assert!(!moves.held.is_empty(), "the stick pushed up runs");
    // A portal's load: the lifts come while the view isn't drawn to take them.
    fingers.hear_lifts(&[
        touch(1, TouchPhase::End, pushed),
        touch(2, TouchPhase::End, register),
    ]);
    let moves = fed(&mut fingers, &[]);
    assert!(moves.held.is_empty(), "still running after the stick was let go");
    assert!(moves.fired.is_empty(), "a lift unseen fired its register");
}
