//! leaving_test.go's tests: logging off, which anything you do calls off, and lingering after a
//! connection ends.

use serde_json::Value;
use wanderdelve_combat::SECOND;

use super::leaving::{LINGER_FOR, LOG_OFF_WAIT};
use super::tests::{Conn, character, client, enter, test_world};
use super::{Event, Game};

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

fn playing() -> (Game, u64, Conn) {
    let mut game = Game::new(test_world(), None).without_ground();
    let (session, mut a) = enter(&mut game, character(1, "Ada"));
    a.heard();
    (game, session.unwrap(), a)
}

fn say(game: &mut Game, session: u64, json: &str) {
    game.handle(Event::Message {
        id: 1,
        session,
        message: client(json),
    });
}

#[test]
fn logging_off_takes_a_while_and_closes_the_connection() {
    let (mut game, session, mut a) = playing();
    say(&mut game, session, r#"{"type": "logOff"}"#);
    assert_eq!(of_type(&a.heard(), "loggingOff")[0]["seconds"], 20.0);
    game.leavings(game.time().add(LOG_OFF_WAIT - SECOND));
    assert_eq!(game.playing(), 1, "not yet");
    game.leavings(game.time().add(LOG_OFF_WAIT));
    assert_eq!(of_type(&a.heard(), "loggedOff").len(), 1);
    assert_eq!(game.playing(), 0);
}

#[test]
fn staying_or_acting_calls_logging_off_off() {
    let (mut game, session, mut a) = playing();
    say(&mut game, session, r#"{"type": "logOff"}"#);
    say(&mut game, session, r#"{"type": "cancelLogOff"}"#);
    assert_eq!(of_type(&a.heard(), "logOffStopped")[0]["why"], "you stayed");
    say(&mut game, session, r#"{"type": "logOff"}"#);
    wanderdelve_combat::CombatState::acted(&mut game.combat.state, 1, "you moved");
    assert_eq!(of_type(&a.heard(), "logOffStopped")[0]["why"], "you moved");
    game.leavings(game.time().add(LOG_OFF_WAIT));
    assert_eq!(game.playing(), 1);
}

#[test]
fn a_character_lingers_after_its_connection_ends() {
    let (mut game, session, _a) = playing();
    game.handle(Event::Leave { id: 1, session });
    game.leavings(game.time().add(LINGER_FOR - SECOND));
    assert_eq!(game.playing(), 1, "it's still there to be hit");
    game.leavings(game.time().add(LINGER_FOR));
    assert_eq!(game.playing(), 0);
}
