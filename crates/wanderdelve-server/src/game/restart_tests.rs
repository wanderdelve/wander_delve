//! restart_test.go's tests: warning everyone playing before a restart.

use wanderdelve_combat::SECOND;

use super::Game;
use super::tests::{character, enter, test_world};

#[test]
fn everyone_playing_hears_the_restart_coming() {
    let mut game = Game::new(test_world(), None).without_ground();
    assert_eq!(game.restarting(60), 0, "no one to warn");
    let (_, mut a) = enter(&mut game, character(1, "Ada"));
    a.heard();
    assert_eq!(game.restarting(65), 1);
    let said = |heard: Vec<serde_json::Value>| -> Vec<i64> {
        heard
            .iter()
            .filter(|m| m["type"] == "restarting")
            .map(|m| m["in"].as_i64().unwrap())
            .collect()
    };
    assert_eq!(said(a.heard()), [65], "at once, with what's left");
    let now = game.time();
    game.warn_of_restart(now.add(6 * SECOND));
    assert_eq!(said(a.heard()), [60]);
    game.warn_of_restart(now.add(64 * SECOND + SECOND / 2));
    assert_eq!(said(a.heard()), [30, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
}
