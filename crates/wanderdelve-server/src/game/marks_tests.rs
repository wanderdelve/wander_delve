//! Marks over targets, shared by a party or kept alone.

use serde_json::Value;
use wanderdelve_protocol::rails::Character;

use super::tests::{Conn, at, character, client, enter, test_world};
use super::{Event, Game};

/// The training dummy's id.
const GOBLIN: i64 = -9;

fn person(id: i64, name: &str) -> Character {
    Character {
        position: at("main", 100.0 + id as f64, 200.0),
        ..character(id, name)
    }
}

/// Ada and Bob in a party Ada leads, and Cy alone, with a training dummy near. Keep every
/// connection: one dropped is a player gone.
fn party() -> (Game, Conn, Conn, Conn) {
    let mut game = Game::new(test_world(), None).without_ground();
    let (_, mut a) = enter(&mut game, person(1, "Ada"));
    let (_, mut b) = enter(&mut game, person(2, "Bob"));
    let (_, mut c) = enter(&mut game, person(3, "Cy"));
    game.command(1, "/invite bob");
    game.command(2, "/accept");
    game.combat.add_dummy(GOBLIN, "main", [104.0, 10.0, 200.0]);
    for conn in [&mut a, &mut b, &mut c] {
        conn.heard();
    }
    (game, a, b, c)
}

/// The marks it was last told, as "mark target", or None if it wasn't told any.
fn marks(conn: &mut Conn) -> Option<Vec<String>> {
    let heard: Vec<Value> = conn
        .heard()
        .into_iter()
        .filter(|m| m["type"] == "marks")
        .collect();
    heard.last().map(|m| {
        m["marks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| format!("{} {}", k["mark"].as_str().unwrap(), k["target"]))
            .collect()
    })
}

fn errors(conn: &mut Conn) -> Vec<String> {
    conn.heard()
        .into_iter()
        .filter(|m| m["type"] == "log" && m["kind"] == "error")
        .map(|m| m["text"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_mark_shows_for_the_whole_party_and_no_one_else() {
    let (mut game, mut a, mut b, mut c) = party();
    let session = game.session_of(2).unwrap();
    game.handle(Event::Message {
        id: 2,
        session,
        message: client(r#"{"type": "mark", "target": -9, "mark": "1"}"#),
    });
    assert_eq!(marks(&mut a), Some(vec!["1 -9".to_string()]));
    assert_eq!(marks(&mut b), Some(vec!["1 -9".to_string()]));
    assert_eq!(marks(&mut c), None, "Cy's in no party with them");
    game.tick();
    assert_eq!(marks(&mut a), None, "nothing's changed, so nothing's said");
}

#[test]
fn a_mark_moves_to_its_new_target_and_a_target_has_one_mark() {
    let (mut game, mut a, _b, _c) = party();
    game.mark(1, GOBLIN, "1");
    game.mark(1, 3, "1");
    assert_eq!(marks(&mut a), Some(vec!["1 3".to_string()]));
    game.mark(1, 3, "skull");
    game.mark(1, GOBLIN, "2");
    assert_eq!(
        marks(&mut a),
        Some(vec!["2 -9".to_string(), "skull 3".to_string()])
    );
}

#[test]
fn marks_clear_one_target_at_a_time_or_all_at_once() {
    let (mut game, mut a, _b, _c) = party();
    game.mark(1, GOBLIN, "1");
    game.mark(1, 3, "star");
    game.mark(2, GOBLIN, "");
    assert_eq!(marks(&mut a), Some(vec!["star 3".to_string()]));
    game.mark(1, GOBLIN, "1");
    game.mark(2, 0, "");
    assert_eq!(marks(&mut a), Some(vec![]));
}

#[test]
fn only_the_leader_orders_an_attack() {
    let (mut game, mut a, mut b, _c) = party();
    game.mark(2, GOBLIN, "attack");
    assert_eq!(errors(&mut b), ["Only your party's leader can order an attack."]);
    assert_eq!(marks(&mut a), None);
    game.mark(1, GOBLIN, "attack");
    assert_eq!(marks(&mut b), Some(vec!["attack -9".to_string()]));
}

#[test]
fn a_player_alone_marks_for_themself_and_can_order_an_attack() {
    let (mut game, mut a, _b, mut c) = party();
    game.mark(3, GOBLIN, "attack");
    assert_eq!(marks(&mut c), Some(vec!["attack -9".to_string()]));
    assert_eq!(marks(&mut a), None);
}

#[test]
fn no_such_mark_and_nothing_to_mark_are_refused() {
    let (mut game, mut a, _b, _c) = party();
    game.mark(1, GOBLIN, "banana");
    game.mark(1, -404, "1");
    assert_eq!(errors(&mut a), ["There's no such mark.", "You can't mark that."]);
}

#[test]
fn a_mark_goes_when_its_target_dies_or_goes() {
    let (mut game, mut a, _b, _c) = party();
    game.mark(1, GOBLIN, "1");
    game.mark(1, 3, "2");
    marks(&mut a);
    game.combat.get_mut(GOBLIN).unwrap().body.dead = true;
    game.tick();
    assert_eq!(marks(&mut a), Some(vec!["2 3".to_string()]));
    game.combat.remove(3);
    game.tick();
    assert_eq!(marks(&mut a), Some(vec![]));
}

#[test]
fn joining_a_party_trades_your_own_marks_for_its_and_leaving_drops_them() {
    let (mut game, mut a, _b, mut c) = party();
    game.mark(3, 3, "moon");
    game.mark(1, GOBLIN, "1");
    assert_eq!(marks(&mut c), Some(vec!["moon 3".to_string()]));
    game.command(1, "/invite cy");
    game.command(3, "/accept");
    game.tick();
    assert_eq!(marks(&mut c), Some(vec!["1 -9".to_string()]));
    marks(&mut a);
    game.command(3, "/leave");
    game.tick();
    assert_eq!(marks(&mut c), Some(vec![]));
    assert_eq!(marks(&mut a), None, "the party keeps its marks");
}

#[test]
fn a_party_s_marks_go_when_it_breaks_up() {
    let (mut game, mut a, mut b, _c) = party();
    game.mark(1, GOBLIN, "1");
    marks(&mut b);
    game.command(2, "/leave");
    game.tick();
    assert_eq!(marks(&mut a), Some(vec![]));
    assert_eq!(marks(&mut b), Some(vec![]));
    game.mark(1, GOBLIN, "3");
    assert_eq!(marks(&mut a), Some(vec!["3 -9".to_string()]));
}
