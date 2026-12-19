use super::*;
use crate::solo::Lan;
use std::time::Duration;

/// Playing the fixture World alone, and the folder it's in.
fn alone() -> (tempfile::TempDir, Session) {
    let dir = tempfile::tempdir().unwrap();
    let mut world = wanderdelve_source::testing::fixture();
    let game = crate::testing::game_of(dir.path(), "fixture", "Fixture", &mut world);
    let host = Host::start(&game, &game.join(wanderdelve_game::SAVE_FILE)).unwrap();
    let (conn, _far) = Connection::pair();
    let session = Session::new(String::new(), conn, Readings::of(None), Some(host));
    (dir, session)
}

#[test]
fn alone_the_world_stops_while_the_menus_open_and_your_clocks_with_it() {
    let (_dir, mut session) = alone();
    let began = session.began;
    session.menu.open = true;
    session.pause_if_open();
    let stopped = session.moment();
    std::thread::sleep(Duration::from_millis(20));
    session.pause_if_open();
    assert_eq!(session.moment(), stopped, "it stands still");
    session.menu.open = false;
    session.pause_if_open();
    assert!(session.paused.is_none());
    let behind = session.began - began;
    assert!(behind >= Duration::from_millis(20), "{behind:?}");
    session.pause_if_open();
    assert_eq!(session.began - began, behind);
}

#[test]
fn the_full_map_pauses_too_but_not_the_quick_one_nor_while_you_log_off() {
    let (_dir, mut session) = alone();
    session.maps.quick = true;
    session.pause_if_open();
    assert!(session.paused.is_none());
    session.maps.open = true;
    session.pause_if_open();
    assert!(session.paused.is_some());
    session.menu.logging_off = Some(20.0);
    session.pause_if_open();
    assert!(session.paused.is_none());
}

#[test]
fn open_to_the_network_the_world_goes_on_behind_the_menu() {
    let (_dir, mut session) = alone();
    session.menu.open = true;
    session.pause_if_open();
    assert!(session.paused.is_some());
    session.lan = Some(Lan::unheard());
    session.pause_if_open();
    assert!(session.paused.is_none(), "opening it starts it again");
    session.menu.open = false;
    session.left_window(true);
    assert!(session.paused.is_none() && !session.menu.open);
}

#[test]
fn leaving_the_window_pauses_at_once_unless_youve_chosen_not_to_or_are_logging_off() {
    let (_dir, mut session) = alone();
    session.left_window(false);
    assert!(!session.menu.open);
    session.menu.logging_off = Some(20.0);
    session.left_window(true);
    assert!(!session.menu.open);
    session.menu.logging_off = None;
    session.left_window(true);
    assert!(session.menu.open && session.paused.is_some());
}
