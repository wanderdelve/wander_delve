use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::budget::{Budget, Part};

/// A clock the test moves, in seconds.
#[derive(Default)]
struct Cell(AtomicU64);

impl Cell {
    fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn set(&self, t: f64) {
        self.0.store(t.to_bits(), Ordering::Relaxed);
    }
}

/// A budget on a clock the test moves.
fn budget() -> (Budget, Arc<Cell>) {
    let t = Arc::new(Cell::default());
    let clock = t.clone();
    (Budget::with_clock(move || clock.get()), t)
}

/// One turn of `part`'s, each piece taking `piece_ms`, at most `most` of them. Gives the ms it took.
fn go(budget: &mut Budget, t: &Cell, part: Part, piece_ms: f64, most: usize) -> f64 {
    let from = t.get();
    let mut turn = budget.turn(part);
    let mut n = 0;
    while n < most && turn.more() {
        t.set(t.get() + piece_ms);
        n += 1;
    }
    drop(turn);
    t.get() - from
}

#[test]
fn every_part_goes_on_outside_the_frame_loop() {
    let (mut budget, t) = budget();
    let part = budget.share("anything", 1.0);
    let mut turn = budget.turn(part);
    t.set(1000.0);
    assert!(turn.more());
}

#[test]
fn a_frame_is_shared_among_the_busy_parts_by_their_weights() {
    let (mut budget, t) = budget();
    let (big, small) = (budget.share("big", 3.0), budget.share("small", 1.0));
    let (mut took_big, mut took_small) = (0.0, 0.0);
    for _ in 0..200 {
        budget.begin_frame();
        took_big += go(&mut budget, &t, big, 0.5, usize::MAX);
        took_small += go(&mut budget, &t, small, 0.5, usize::MAX);
    }
    assert!(
        (took_big / took_small - 3.0).abs() < 0.5,
        "{took_big} {took_small}"
    );
    assert!(((took_big + took_small) / 200.0 - 12.0).abs() < 0.5);
}

#[test]
fn a_part_alone_gets_the_whole_frame_and_one_with_nothing_to_do_gets_none() {
    let (mut budget, t) = budget();
    let busy = budget.share("busy", 1.0);
    budget.share("idle", 5.0);
    let mut took = 0.0;
    for _ in 0..100 {
        budget.begin_frame();
        took += go(&mut budget, &t, busy, 0.5, usize::MAX);
    }
    assert!((took / 100.0 - 12.0).abs() < 0.5);
}

#[test]
fn no_part_is_held_off_for_good_however_long_those_before_it_run() {
    let (mut budget, t) = budget();
    let (hog, late) = (budget.share("hog", 1.0), budget.share("late", 1.0));
    let mut pieces = 0;
    for _ in 0..100 {
        budget.begin_frame();
        // The hog's every piece takes 40 ms, far past the frame.
        go(&mut budget, &t, hog, 40.0, usize::MAX);
        if go(&mut budget, &t, late, 1.0, usize::MAX) > 0.0 {
            pieces += 1;
        }
    }
    assert!(pieces > 90, "{pieces}");
}

#[test]
fn a_part_that_ran_over_sits_out_till_its_paid_it_back() {
    let (mut budget, t) = budget();
    let (slow, other) = (budget.share("slow", 1.0), budget.share("other", 1.0));
    let mut goes = 0;
    for _ in 0..20 {
        budget.begin_frame();
        // Each 30 ms piece is five frames of its 6 ms share.
        if go(&mut budget, &t, slow, 30.0, 1) > 0.0 {
            goes += 1;
        }
        go(&mut budget, &t, other, 0.5, usize::MAX);
    }
    assert!((3..=5).contains(&goes), "{goes}");
}

#[test]
fn no_more_than_two_frames_share_is_kept() {
    let (mut budget, t) = budget();
    let part = budget.share("saver", 1.0);
    // Busy every frame without spending anything.
    for _ in 0..50 {
        budget.begin_frame();
        budget.turn(part).more();
    }
    budget.begin_frame();
    assert!(go(&mut budget, &t, part, 1.0, usize::MAX) <= 25.0);
}

#[test]
fn frames_get_more_time_while_scaled() {
    let (mut budget, t) = budget();
    let part = budget.share("scaled", 1.0);
    budget.scale(3.0);
    let mut took = 0.0;
    for _ in 0..50 {
        budget.begin_frame();
        took += go(&mut budget, &t, part, 0.5, usize::MAX);
    }
    assert!((took / 50.0 - 36.0).abs() < 0.5, "{}", took / 50.0);
    assert_eq!(budget.name(part), "scaled");
}
