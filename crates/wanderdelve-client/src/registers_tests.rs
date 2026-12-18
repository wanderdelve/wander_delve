use egui::vec2;

use super::Way::*;
use super::{BARS, FAR, MORE, MORE_WAYS, bar_len, flick_way, is_tap, pointed, slot_at, tap_at, ways_of};

#[test]
fn a_flick_picks_the_nearest_way_once_it_leaves_the_ring_and_none_past_far() {
    let all = ways_of(0);
    assert_eq!(flick_way(vec2(0.0, -60.0), all), Some(Up));
    assert_eq!(flick_way(vec2(50.0, 45.0), all), Some(DownRight));
    assert_eq!(flick_way(vec2(-60.0, 5.0), all), Some(Left));
    assert_eq!(flick_way(vec2(10.0, -10.0), all), None);
    assert_eq!(flick_way(vec2(0.0, -FAR - 1.0), all), None);
    assert_eq!(
        pointed(vec2(0.0, -FAR - 100.0), all),
        Some(Up),
        "past far it still shows"
    );
    // The utility register can't flick down: down-left is nearest left.
    assert_eq!(flick_way(vec2(-40.0, 40.0), &MORE_WAYS), Some(Left));
}

#[test]
fn each_register_fires_its_own_bar_its_tap_first_then_its_ways_clockwise() {
    assert_eq!(tap_at(0, false), (0, 0));
    assert_eq!(slot_at(0, Up, false), (0, 1));
    assert_eq!(slot_at(1, UpLeft, false), (1, 8));
    assert_eq!(slot_at(2, Down, false), (2, 5));
    // Shift fires each one's second bar, after the three.
    assert_eq!(tap_at(2, true), (5, 0));
    assert_eq!(slot_at(0, Right, true), (3, 3));
}

#[test]
fn the_utility_register_fires_a_bar_of_six_after_them_and_two_more_are_kept() {
    assert_eq!(tap_at(MORE, false), (6, 0));
    assert_eq!(slot_at(MORE, Left, false), (6, 1));
    assert_eq!(slot_at(MORE, Right, true), (7, 5));
    assert_eq!(BARS, 10);
    let lens: Vec<usize> = (0..BARS).map(bar_len).collect();
    assert_eq!(lens, [9, 9, 9, 9, 9, 9, 6, 6, 6, 6]);
}

#[test]
fn a_tap_is_quick_and_never_leaves_the_ring() {
    assert!(is_tap(false, 0.2));
    assert!(!is_tap(true, 0.2));
    assert!(!is_tap(false, 0.6));
}
