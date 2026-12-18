use egui::vec2;

use super::Way::*;
use super::{FAR, MORE, MORE_WAYS, flick_way, is_tap, pointed, slot_at, tap_at, ways_of};
use crate::bars::{PHONE_EXTRA, PHONE_MORE};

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
    // The fourth register can't flick down: down-left is nearest left.
    assert_eq!(flick_way(vec2(-40.0, 40.0), &MORE_WAYS), Some(Left));
}

#[test]
fn straight_flicks_fire_the_pairs_first_bar_and_diagonals_its_second() {
    assert_eq!(slot_at(0, Up, 0, false), (0, 0));
    assert_eq!(slot_at(0, Left, 0, false), (0, 3));
    assert_eq!(slot_at(1, UpRight, 0, false), (1, 4));
    assert_eq!(slot_at(2, UpLeft, 0, false), (1, 11));
    assert_eq!(slot_at(2, Down, 1, false), (2, 10));
    // Shift fires the other pair.
    assert_eq!(slot_at(0, Right, 0, true), (2, 1));
    assert_eq!(slot_at(0, Right, 1, true), (0, 1));
}

#[test]
fn the_fourth_register_fires_the_sixth_bar_and_taps_fire_the_fifth() {
    assert_eq!(slot_at(MORE, Left, 1, false), (PHONE_MORE, 0));
    assert_eq!(slot_at(MORE, Right, 0, true), (PHONE_MORE, 9));
    assert_eq!(tap_at(0, false), (PHONE_EXTRA, 4));
    assert_eq!(tap_at(MORE, false), (PHONE_EXTRA, 7));
    assert_eq!(tap_at(2, true), (PHONE_EXTRA, 10));
}

#[test]
fn a_tap_is_quick_and_never_leaves_the_ring() {
    assert!(is_tap(false, 0.2));
    assert!(!is_tap(true, 0.2));
    assert!(!is_tap(false, 0.6));
}
