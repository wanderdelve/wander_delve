//! guild_test.go's tests of guild chat, and the /guild commands that stand in for the guild
//! pages: founding, applying, leading and leaving.

use serde_json::Value;
use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Seen;

use super::Game;
use super::tests::{Conn, at, character, clocked, enter};

fn person(id: i64, name: &str) -> Character {
    Character {
        persona_id: id * 10,
        user_id: id * 100,
        handle: format!("{}-acct", name.to_lowercase()),
        position: at("main", 100.0 + id as f64, 200.0),
        ..character(id, name)
    }
}

/// Ada, Bob and Cy playing, each of an account of its own, and what moves the clock on.
fn three() -> (Game, Conn, Conn, Conn, std::sync::Arc<std::sync::Mutex<f64>>) {
    let (mut game, clock) = clocked();
    let (_, mut a) = enter(&mut game, person(1, "Ada"));
    let (_, mut b) = enter(&mut game, person(2, "Bob"));
    let (_, mut c) = enter(&mut game, person(3, "Cy"));
    for conn in [&mut a, &mut b, &mut c] {
        conn.heard();
    }
    (game, a, b, c, clock)
}

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

fn logs(conn: &mut Conn) -> Vec<String> {
    of_type(&conn.heard(), "log")
        .iter()
        .map(|m| format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect()
}

fn chats(conn: &mut Conn) -> Vec<String> {
    of_type(&conn.heard(), "chat")
        .iter()
        .map(|m| {
            format!(
                "{} {}: {}",
                m["kind"].as_str().unwrap(),
                m["name"].as_str().unwrap(),
                m["text"].as_str().unwrap()
            )
        })
        .collect()
}

/// Ada founds the Lantern Bearers and Bob joins, while Cy stays out.
fn guild_of_two(game: &mut Game, a: &mut Conn, b: &mut Conn) {
    game.command(1, "/guild found Lantern  Bearers");
    assert_eq!(logs(a), ["reply: You founded Lantern Bearers."]);
    game.command(2, "/guild apply lantern bearers");
    assert_eq!(logs(b), ["reply: You applied to Lantern Bearers."]);
    assert_eq!(logs(a), ["status: bob-acct applied to join Lantern Bearers."]);
    game.command(1, "/guild accept bob-acct");
    assert_eq!(logs(a), ["reply: bob-acct joined Lantern Bearers."]);
    assert_eq!(logs(b), ["status: You joined Lantern Bearers."]);
}

#[test]
fn guild_chat_reaches_its_members_and_ignoring_doesnt_hide_it() {
    let (mut game, mut a, mut b, mut c, _) = three();
    guild_of_two(&mut game, &mut a, &mut b);
    game.command(2, "/ignore Ada");
    b.heard();
    game.chat(1, "guild", "hello guild", "");
    assert_eq!(chats(&mut a), ["guild Ada: hello guild"]);
    assert_eq!(chats(&mut b), ["guild Ada: hello guild"]);
    assert!(chats(&mut c).is_empty());
    game.chat(3, "guild", "me too", "");
    assert_eq!(logs(&mut c), ["error: You aren't in a guild."]);
    game.send_guild_chat(2);
    let shown = of_type(&b.heard(), "guildChat");
    assert_eq!(shown[0]["guild"], "Lantern Bearers");
    assert_eq!(shown[0]["lines"][0]["text"], "hello guild");
    game.send_guild_chat(3);
    let shown = of_type(&c.heard(), "guildChat");
    assert_eq!(
        (&shown[0]["guild"], shown[0]["lines"].as_array().unwrap().len()),
        (&Value::from(""), 0)
    );
}

#[test]
fn guild_commands_say_why_not() {
    let (mut game, mut a, mut b, mut c, _) = three();
    game.command(1, "/guild found Tiny");
    assert_eq!(logs(&mut a), ["error: A guild's name is 7 to 40 characters."]);
    guild_of_two(&mut game, &mut a, &mut b);
    game.command(3, "/guild found LANTERN bearers");
    assert_eq!(
        logs(&mut c),
        ["error: There's a guild called LANTERN bearers already."]
    );
    game.command(2, "/guild found Other Guild");
    assert_eq!(logs(&mut b), ["error: You're in a guild already."]);
    game.command(2, "/guild remove ada-acct");
    assert_eq!(logs(&mut b), ["error: Only your guild's leader can do that."]);
    game.command(1, "/guild leave");
    assert_eq!(
        logs(&mut a),
        ["error: The leader can't leave before passing leadership on."]
    );
    game.command(3, "/guild accept cy-acct");
    assert_eq!(logs(&mut c), ["error: You aren't in a guild."]);
    game.command(3, "/guild nonsense");
    assert_eq!(logs(&mut c).len(), 1, "it says how to use it");
}

#[test]
fn the_leader_passes_it_on_and_leaves() {
    let (mut game, mut a, mut b, _c, _) = three();
    guild_of_two(&mut game, &mut a, &mut b);
    game.command(1, "/guild lead bob-acct");
    assert_eq!(logs(&mut a), ["reply: bob-acct leads Lantern Bearers now."]);
    assert_eq!(logs(&mut b), ["status: You lead Lantern Bearers now."]);
    game.command(1, "/guild leave");
    assert_eq!(logs(&mut a), ["reply: You left Lantern Bearers."]);
    game.command(2, "/guild");
    assert_eq!(
        logs(&mut b),
        [
            "reply: Lantern Bearers, led by bob-acct.",
            "reply: Members: bob-acct."
        ]
    );
}

#[test]
fn a_member_takes_over_once_the_leader_is_long_away() {
    let (mut game, mut a, mut b, _c, clock) = three();
    guild_of_two(&mut game, &mut a, &mut b);
    game.command(2, "/guild takeover");
    assert_eq!(
        logs(&mut b),
        ["error: Only once the leader hasn't played in 30 days."]
    );
    game.social.players.remove(&1);
    let seen_at = crate::stamps::stamp(game.time());
    game.social.seen.insert(
        100,
        Seen {
            character: "Ada".into(),
            seen_at,
            ..Seen::default()
        },
    );
    *clock.lock().unwrap() += 31.0 * 24.0 * 3600.0;
    game.command(2, "/guild takeover");
    assert_eq!(logs(&mut b), ["reply: You lead Lantern Bearers now."]);
}
