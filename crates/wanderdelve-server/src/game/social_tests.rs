//! chat_test.go's, allies_test.go's, friends_test.go's and party_test.go's tests: chat, emotes,
//! ignores, allies, friends and parties, between players in the test world.

use serde_json::Value;
use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::{People, Person};

use super::Game;
use super::tests::{Conn, at, character, enter, test_world};

/// A character of an account of its own, with a persona of its own.
fn person(id: i64, name: &str) -> Character {
    Character {
        persona_id: id * 10,
        user_id: id * 100,
        handle: format!("{}-acct", name.to_lowercase()),
        position: at("main", 100.0 + id as f64, 200.0),
        ..character(id, name)
    }
}

/// The game with Ada, Bob and Cy playing near each other, and Dee kept but away.
fn three() -> (Game, Conn, Conn, Conn) {
    let dee = Person {
        id: 4,
        name: "Dee".into(),
        persona: 40,
        user_id: 400,
        handle: "dee-acct".into(),
    };
    let people = People {
        characters: vec![dee],
        ..People::default()
    };
    let mut game = Game::new(test_world(), None).without_ground().with_people(people);
    let (_, mut a) = enter(&mut game, person(1, "Ada"));
    let (_, mut b) = enter(&mut game, person(2, "Bob"));
    let (_, mut c) = enter(&mut game, person(3, "Cy"));
    for conn in [&mut a, &mut b, &mut c] {
        conn.heard();
    }
    (game, a, b, c)
}

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

/// The texts of the chat lines it's heard.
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

/// The last thing it was told in its log, as "kind: text".
fn last_log(conn: &mut Conn) -> String {
    let heard = of_type(&conn.heard(), "log");
    let m = heard.last().expect("something in the log");
    format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap())
}

fn logs(conn: &mut Conn) -> Vec<String> {
    of_type(&conn.heard(), "log")
        .iter()
        .map(|m| format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect()
}

#[test]
fn say_reaches_those_near_and_yell_farther() {
    let (mut game, mut a, mut b, mut c) = three();
    game.player_mut(3).unwrap().at = [400.0, 10.0, 200.0];
    game.chat(1, "say", " hello\n", "");
    assert_eq!(chats(&mut a), ["say Ada: hello"]);
    assert_eq!(chats(&mut b), ["say Ada: hello"]);
    assert!(chats(&mut c).is_empty());
    game.chat(1, "yell", "HELLO", "");
    assert_eq!(chats(&mut c), ["yell Ada: HELLO"]);
    a.heard();
    game.chat(1, "shout", "what", "");
    assert!(chats(&mut a).is_empty());
}

#[test]
fn world_chat_reaches_everyone_and_zone_chat_needs_a_zone() {
    let (mut game, mut a, _b, mut c) = three();
    game.player_mut(3).unwrap().continent = "isle".into();
    game.chat(1, "world", "hi all", "");
    assert_eq!(chats(&mut c), ["world Ada: hi all"]);
    game.chat(1, "zone", "hi zone", "");
    assert_eq!(last_log(&mut a), "error: You're not in a zone.");
}

#[test]
fn a_whisper_reaches_one_by_name_and_those_ignoring_you_hear_nothing() {
    let (mut game, mut a, mut b, mut c) = three();
    game.chat(1, "whisper", "psst", "bob");
    assert_eq!(chats(&mut b), ["whisper Ada: psst"]);
    assert_eq!(of_type(&a.heard(), "chat")[0]["to"], "Bob");
    assert!(chats(&mut c).is_empty());
    game.chat(1, "whisper", "psst", "Zed");
    assert_eq!(last_log(&mut a), "error: No one called Zed is in this world.");
    game.chat(1, "whisper", "psst", "ada");
    assert_eq!(last_log(&mut a), "error: You can't whisper to yourself.");
    game.command(2, "/ignore Ada");
    assert_eq!(last_log(&mut b), "reply: You're ignoring Ada now.");
    game.chat(1, "whisper", "psst", "Bob");
    assert_eq!(last_log(&mut a), "error: Bob is ignoring you.");
    game.chat(1, "say", "hello", "");
    assert!(chats(&mut b).is_empty());
    assert_eq!(chats(&mut c), ["say Ada: hello"]);
}

#[test]
fn talking_too_fast_is_refused() {
    let (mut game, mut a, _b, _c) = three();
    for _ in 0..5 {
        game.chat(1, "say", "spam", "");
    }
    game.chat(1, "say", "spam", "");
    assert_eq!(last_log(&mut a), "error: You're talking too fast. Wait a moment.");
}

#[test]
fn an_emote_shows_to_those_near() {
    let (mut game, _a, mut b, _c) = three();
    game.emote(1, "smile");
    game.emote(1, "dance");
    let shown = of_type(&b.heard(), "emote");
    assert_eq!(shown.len(), 1);
    assert_eq!(
        (&shown[0]["expression"], &shown[0]["seconds"]),
        (&Value::from("smile"), &Value::from(10.0))
    );
}

#[test]
fn ignoring_lists_refuses_and_stops() {
    let (mut game, mut a, _b, _c) = three();
    game.command(1, "/ignore");
    assert_eq!(last_log(&mut a), "reply: You aren't ignoring anyone.");
    game.command(1, "/ignore ada");
    assert_eq!(last_log(&mut a), "error: You can't ignore yourself.");
    game.command(1, "/ignore Zed");
    assert_eq!(last_log(&mut a), "error: No one is called Zed.");
    game.command(1, "/ignore dee");
    let heard = a.heard();
    assert_eq!(of_type(&heard, "ignores")[0]["names"], serde_json::json!(["Dee"]));
    game.command(1, "/ignore");
    assert_eq!(last_log(&mut a), "reply: You're ignoring Dee.");
    game.command(1, "/unignore DEE");
    assert_eq!(logs(&mut a), ["reply: You're no longer ignoring Dee."]);
    game.command(1, "/unignore Dee");
    assert_eq!(last_log(&mut a), "error: You aren't ignoring anyone called Dee.");
}

#[test]
fn allies_show_who_is_online_with_notes_and_hear_them_come_and_go() {
    let (mut game, mut a, _b, _c) = three();
    game.command(1, "/ally Bob");
    let heard = a.heard();
    let rows = &of_type(&heard, "allies")[0]["allies"];
    assert_eq!(
        (&rows[0]["name"], &rows[0]["online"]),
        (&Value::from("Bob"), &Value::from(true))
    );
    game.command(1, "/ally bob");
    assert_eq!(last_log(&mut a), "error: bob is already your ally.");
    game.command(1, "/ally");
    assert_eq!(last_log(&mut a), "reply: Allies online: Bob ().");
    game.command(1, "/allynote Bob our tank");
    assert_eq!(last_log(&mut a), "reply: Your note on Bob: our tank");
    game.remove(2);
    let heard = a.heard();
    assert!(
        of_type(&heard, "log")
            .iter()
            .any(|m| m["text"] == "Bob has gone offline."),
        "{heard:?}"
    );
    assert_eq!(of_type(&heard, "allies")[0]["allies"][0]["online"], false);
    game.command(1, "/unally Bob");
    assert_eq!(last_log(&mut a), "reply: Bob is no longer your ally.");
}

#[test]
fn accounts_become_friends_when_both_ask_and_see_each_other_come_and_go() {
    let (mut game, mut a, mut b, _c) = three();
    game.command(1, "/friend bob-acct");
    assert_eq!(
        last_log(&mut a),
        "reply: You asked bob-acct to be friends. They can say /friend ada-acct to agree."
    );
    assert_eq!(
        last_log(&mut b),
        "status: ada-acct asks to be friends. Say /friend ada-acct to agree."
    );
    game.command(2, "/friend ADA-acct");
    assert_eq!(last_log(&mut b), "reply: You and ada-acct are friends now.");
    let heard = a.heard();
    let rows = &of_type(&heard, "friends")[0]["friends"];
    assert_eq!(
        (&rows[0]["handle"], &rows[0]["character"]),
        (&Value::from("bob-acct"), &Value::from("Bob"))
    );
    game.command(1, "/ignore Bob");
    assert!(last_log(&mut a).starts_with("error: You can't ignore Bob: they're your friend bob-acct's"));
    game.remove(2);
    assert!(logs(&mut a).contains(&"status: Your friend bob-acct has gone offline.".to_string()));
    let (_, mut b) = enter(&mut game, person(2, "Bob"));
    b.heard();
    assert!(
        logs(&mut a)
            .iter()
            .any(|l| l.starts_with("status: Your friend bob-acct has come online as Bob"))
    );
    game.command(1, "/unfriend bob-acct");
    assert_eq!(last_log(&mut a), "reply: bob-acct is no longer your friend.");
}

/// Ada leads a party with Bob in it.
fn partied() -> (Game, Conn, Conn, Conn) {
    let (mut game, mut a, mut b, c) = three();
    game.command(1, "/invite bob");
    let invite = of_type(&b.heard(), "partyInvite");
    assert_eq!(
        (&invite[0]["name"], &invite[0]["seconds"]),
        (&Value::from("Ada"), &Value::from(60.0))
    );
    game.command(2, "/accept");
    let heard = a.heard();
    assert!(
        of_type(&heard, "log")
            .iter()
            .any(|m| m["text"] == "Bob joins the party.")
    );
    let party = &of_type(&heard, "party")[0];
    assert_eq!(
        (&party["leader"], party["members"].as_array().unwrap().len()),
        (&Value::from(1), 2)
    );
    b.heard();
    (game, a, b, c)
}

#[test]
fn an_invite_accepted_starts_a_party_with_its_own_chat() {
    let (mut game, mut a, mut b, mut c) = partied();
    game.chat(2, "party", "ready", "");
    assert_eq!(chats(&mut a), ["party Bob: ready"]);
    assert!(chats(&mut c).is_empty());
    game.chat(3, "party", "me?", "");
    assert_eq!(last_log(&mut c), "error: You aren't in a party.");
    game.command(2, "/invite Cy");
    assert_eq!(last_log(&mut b), "error: Only your party's leader can invite.");
    assert_eq!(game.combat.state.parties.of.len(), 2);
}

#[test]
fn party_frames_go_to_the_rest_of_the_party() {
    let (mut game, _a, mut b, _c) = partied();
    game.tick();
    let frames = of_type(&b.heard(), "partyStatus");
    assert_eq!(frames[0]["id"], 1);
    game.tick();
    assert!(of_type(&b.heard(), "partyStatus").is_empty(), "nothing's changed");
}

#[test]
fn the_lead_passes_on_and_a_party_of_one_breaks_up() {
    let (mut game, mut a, mut b, _c) = partied();
    game.command(1, "/promote Bob");
    assert_eq!(last_log(&mut a), "status: Bob leads the party now.");
    game.command(1, "/kick Bob");
    assert_eq!(last_log(&mut a), "error: Only your party's leader can kick.");
    game.command(2, "/kick Ada");
    assert_eq!(last_log(&mut a), "status: You've been kicked from the party.");
    assert_eq!(last_log(&mut b), "status: Your party has broken up.");
    assert!(game.combat.state.parties.list.is_empty());
}

#[test]
fn a_leader_who_goes_passes_the_lead_and_the_party_waits_for_them() {
    let (mut game, mut a, mut b, mut c) = partied();
    game.command(1, "/invite Cy");
    game.command(3, "/accept");
    a.heard();
    game.remove(1);
    assert!(logs(&mut b).contains(&"status: Bob leads the party now.".to_string()));
    let (_, mut a) = enter(&mut game, person(1, "Ada"));
    let party = of_type(&a.heard(), "party");
    assert_eq!(party.last().unwrap()["leader"], 2);
    game.command(2, "/leave");
    game.command(3, "/leave");
    assert_eq!(last_log(&mut c), "status: You leave the party.");
    assert_eq!(last_log(&mut a), "status: Your party has broken up.");
}

#[test]
fn a_party_leader_sets_how_it_loots() {
    let (mut game, mut a, mut b, _c) = partied();
    game.command(1, "/loot round");
    assert_eq!(last_log(&mut b), "status: Loot is round-robin now.");
    game.command(1, "/loot group rare");
    assert_eq!(
        last_log(&mut a),
        "status: Loot is group loot, rolling for rare and better now."
    );
    game.command(1, "/loot free rare");
    assert!(last_log(&mut a).starts_with("error: Use /loot free"));
    game.command(2, "/loot free");
    assert_eq!(
        last_log(&mut b),
        "error: Only your party's leader can set how it loots."
    );
}

#[test]
fn commands_start_with_a_slash_and_help_lists_them() {
    let (mut game, mut a, _b, _c) = three();
    game.command(1, "ignore");
    assert_eq!(last_log(&mut a), "error: Commands start with /. Try /help.");
    game.command(1, "/dance");
    assert_eq!(last_log(&mut a), "error: There's no /dance. Try /help.");
    game.command(1, "/help");
    assert_eq!(logs(&mut a).len(), super::commands::COMMANDS.len());
}

#[test]
fn a_player_is_found_by_name_whichever_character_it_plays() {
    let (mut game, mut a, _b, _c) = three();
    // Dee's player plays another character now, which goes by the same name and persona.
    let dee = Character {
        persona_id: 40,
        user_id: 400,
        handle: "dee-acct".into(),
        position: at("main", 105.0, 200.0),
        ..character(5, "Dee")
    };
    let (_, mut d) = enter(&mut game, dee);
    d.heard();
    game.chat(1, "whisper", "psst", "dee");
    assert_eq!(chats(&mut d), ["whisper Ada: psst"]);
    game.command(1, "/ally Dee");
    let heard = a.heard();
    let rows = &of_type(&heard, "allies")[0]["allies"];
    assert_eq!(
        (&rows[0]["name"], &rows[0]["online"]),
        (&Value::from("Dee"), &Value::from(true))
    );
    game.command(1, "/ignore dee");
    assert_eq!(last_log(&mut a), "reply: You're ignoring Dee now.");
}

#[test]
fn a_party_takes_as_many_as_join() {
    let mut game = Game::new(test_world(), None).without_ground();
    let names = ["Ada", "Bob", "Cy", "Dee", "Eve", "Fay", "Gus", "Hal"];
    let mut conns: Vec<Conn> = names
        .iter()
        .enumerate()
        .map(|(k, name)| enter(&mut game, person(k as i64 + 1, name)).1)
        .collect();
    for (k, name) in names.iter().enumerate().skip(1) {
        game.command(1, &format!("/invite {}", name.to_lowercase()));
        game.command(k as i64 + 1, "/accept");
    }
    let heard = conns[0].heard();
    let party = of_type(&heard, "party");
    let last = party.last().expect("the party");
    assert_eq!(last["members"].as_array().unwrap().len(), names.len());
    assert!(
        !of_type(&heard, "log")
            .iter()
            .any(|m| m["text"].as_str().unwrap().contains("full")),
        "a party said it's full"
    );
    for conn in &mut conns {
        conn.heard();
    }
}
