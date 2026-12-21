//! mail_test.go's tests: letters between players at a mailbox, what's taken from them, sent back,
//! paid for on delivery, and why mail is refused.

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_combat::professions::ProfessionWorld;
use wanderdelve_protocol::messages::SendMailFromClient;
use wanderdelve_protocol::rails::{Character, Entry};
use wanderdelve_saves::KeptLetter;
use wanderdelve_world::gathering::Station;

use super::Game;
use super::mail::{COD_LIFETIME, POSTAGE};
use super::tests::{Conn, at, character, clocked, enter};

const CLOTH: &str = "stock-gameplay:linen-cloth";

/// Ada and Bob at the mailbox at (100, 100) on main, Ada with 1000 copper and three cloth, and
/// what moves the clock on.
fn posting() -> (Game, Conn, Conn, Arc<std::sync::Mutex<f64>>) {
    let (mut game, clock) = clocked();
    let mut pw = ProfessionWorld::default();
    pw.stations.insert(
        "main".into(),
        vec![Station {
            id: String::new(),
            tags: vec!["mailbox".into()],
            x: 100.0,
            z: 100.0,
            edge: 1.0,
        }],
    );
    game.combat.set_profession_world(Arc::new(pw));
    let ada = Character {
        gold: 1000,
        backpack: vec![Some(Entry {
            item: CLOTH.into(),
            count: 3,
            ..Entry::default()
        })],
        position: at("main", 105.0, 100.0),
        ..character(1, "Ada")
    };
    let bob = Character {
        position: at("main", 100.0, 105.0),
        ..character(2, "Bob")
    };
    let (_, mut a) = enter(&mut game, ada);
    let (_, mut b) = enter(&mut game, bob);
    a.heard();
    b.heard();
    (game, a, b, clock)
}

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

fn logs(heard: &[Value]) -> Vec<String> {
    of_type(heard, "log")
        .iter()
        .map(|m| format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect()
}

/// Its letters, as the last mail it was shown has them: from, subject, gold and items' names.
fn letters(heard: &[Value]) -> Vec<String> {
    let mail = of_type(heard, "mail");
    let last = mail.last().expect("mail shown");
    last["letters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let items: Vec<&str> = l["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["name"].as_str().unwrap())
                .collect();
            format!(
                "{} {} {} {items:?}",
                l["from"].as_str().unwrap(),
                l["subject"].as_str().unwrap(),
                l["gold"]
            )
        })
        .collect()
}

fn letter(to: &str, subject: &str, gold: i64, items: &[&str]) -> SendMailFromClient {
    SendMailFromClient {
        to: to.into(),
        subject: subject.into(),
        gold,
        items: items.iter().map(|s| s.to_string()).collect(),
        ..SendMailFromClient::default()
    }
}

fn gold(game: &Game, id: i64) -> i64 {
    game.combat.bags(id).gold
}

#[test]
fn a_letter_goes_from_one_to_another() {
    let (mut game, mut a, mut b, _) = posting();
    game.use_mailbox(1, "mailbox:0");
    assert!(letters(&a.heard()).is_empty());
    game.send_mail(1, &letter("bob", "Cloth", 100, &["bag:0"]));
    let heard = a.heard();
    assert_eq!(logs(&heard), ["reply: Your letter to Bob is on its way."]);
    assert_eq!(of_type(&heard, "mail")[0]["sent"], true);
    assert_eq!(gold(&game, 1), 1000 - 100 - POSTAGE);
    assert!(game.combat.bags(1).at("bag:0").is_none());
    let heard = b.heard();
    assert_eq!(of_type(&heard, "newMail")[0]["unread"], 1);
    assert_eq!(logs(&heard), ["status: You have new mail."]);
    game.use_mailbox(2, "mailbox:0");
    assert_eq!(letters(&b.heard()), [r#"Ada Cloth 100 ["Linen Cloth"]"#]);
    game.take_mail(2, 1, "all");
    assert_eq!(letters(&b.heard()), ["Ada Cloth 0 []"]);
    let cloth = game.combat.bags(2).at("bag:0").expect("cloth in Bob's bags");
    assert_eq!(
        (cloth.item.as_str(), cloth.count, gold(&game, 2)),
        (CLOTH, 3, 100)
    );
    game.mail_letter(2, 1, "delete");
    assert!(letters(&b.heard()).is_empty());
    game.close_mail(2);
    assert_eq!(of_type(&b.heard(), "mail")[0]["open"], false);
}

#[test]
fn mail_says_why_not() {
    let (mut game, mut a, _b, _) = posting();
    game.send_mail(1, &letter("Bob", "Hi", 0, &[]));
    assert_eq!(logs(&a.heard()), ["error: Your mail isn't open."]);
    game.use_mailbox(1, "mailbox:0");
    for (l, want) in [
        (letter("", "Hi", 0, &[]), "error: Say who it's for."),
        (
            letter("ada", "Hi", 0, &[]),
            "error: You can't send mail to yourself.",
        ),
        (letter("Bob", " ", 0, &[]), "error: Give it a subject."),
        (
            letter("Bob", "Hi", 990, &[]),
            "error: You don't have enough money. Postage is 30 copper.",
        ),
        (
            letter("Bob", "Hi", 0, &["bag:5"]),
            "error: That item isn't in your bags.",
        ),
        (letter("Nobody", "Hi", 0, &[]), "error: No one is called Nobody."),
        (
            SendMailFromClient {
                cod: 200,
                ..letter("Bob", "Hi", 5, &["bag:0"])
            },
            "error: A letter cash on delivery needs items, and carries no money.",
        ),
    ] {
        a.heard();
        game.send_mail(1, &l);
        assert_eq!(logs(&a.heard()), [want], "to {:?}", l.to);
    }
    assert_eq!(gold(&game, 1), 1000);
    for n in 0..super::mail::INBOX as i64 {
        game.combat.state.mail.post(KeptLetter {
            id: n,
            from_name: "Spam".into(),
            recipient: 2,
            ..KeptLetter::default()
        });
    }
    game.send_mail(1, &letter("Bob", "Hi", 0, &["bag:0"]));
    assert_eq!(logs(&a.heard()), ["error: Bob's mailbox is full."]);
    assert!(game.combat.bags(1).at("bag:0").is_some());
}

#[test]
fn mail_closes_as_you_walk_away() {
    let (mut game, mut a, _b, _) = posting();
    game.use_mailbox(1, "mailbox:0");
    a.heard();
    game.player_mut(1).unwrap().at[0] += 100.0;
    game.combat.get_mut(1).unwrap().body.at[0] += 100.0;
    game.tick();
    assert_eq!(of_type(&a.heard(), "mail")[0]["open"], false);
    game.use_mailbox(1, "mailbox:0");
    assert_eq!(
        logs(&a.heard()),
        ["error: You're too far away to check your mail."]
    );
}

#[test]
fn entering_shows_the_mailboxes_and_unread_mail() {
    let (mut game, _a, _b, _) = posting();
    game.combat.state.mail.post(KeptLetter {
        from_name: "Old Tom".into(),
        recipient: 3,
        subject: "Hi".into(),
        ..KeptLetter::default()
    });
    let (_, mut c) = enter(
        &mut game,
        Character {
            position: at("main", 100.0, 100.0),
            ..character(3, "Cy")
        },
    );
    let heard = c.heard();
    assert_eq!(
        of_type(&heard, "mailboxes")[0]["mailboxes"][0]["key"],
        "mailbox:0"
    );
    assert_eq!(of_type(&heard, "newMail")[0]["unread"], 1);
    assert!(logs(&heard).contains(&"status: You have unread mail.".to_string()));
}

#[test]
fn a_letter_sent_back_goes_to_its_sender() {
    let (mut game, mut a, mut b, _) = posting();
    game.use_mailbox(1, "mailbox:0");
    game.send_mail(1, &letter("Bob", "Cloth", 0, &["bag:0"]));
    game.use_mailbox(2, "mailbox:0");
    b.heard();
    a.heard();
    game.mail_letter(2, 1, "return");
    assert_eq!(logs(&b.heard()), ["reply: You sent the letter back to Ada."]);
    let heard = a.heard();
    assert!(logs(&heard).contains(&"status: You have new mail.".to_string()));
    assert_eq!(letters(&heard), [r#"Bob Cloth 0 ["Linen Cloth"]"#]);
    game.mail_letter(1, 1, "return");
    assert_eq!(logs(&a.heard()), ["error: That letter can't be sent back."]);
}

#[test]
fn a_letter_can_ask_to_be_paid_for_on_delivery() {
    let (mut game, mut a, mut b, _) = posting();
    game.combat.add_gold(2, 500);
    game.use_mailbox(1, "mailbox:0");
    game.send_mail(
        1,
        &SendMailFromClient {
            cod: 200,
            ..letter("Bob", "Cloth", 0, &["bag:0"])
        },
    );
    game.use_mailbox(2, "mailbox:0");
    b.heard();
    game.take_mail(2, 1, "all");
    assert_eq!(logs(&b.heard()), ["error: Pay for it first."]);
    a.heard();
    game.mail_letter(2, 1, "pay");
    assert_eq!(gold(&game, 2), 300);
    game.take_mail(2, 1, "all");
    assert!(game.combat.bags(2).at("bag:0").is_some(), "Bob took the cloth");
    let paid = game.combat.state.mail.letters_of(1, game.time());
    assert_eq!(
        (paid[0].gold, paid[0].subject.as_str()),
        (200, "Paid on delivery: Cloth")
    );
    assert!(logs(&a.heard()).contains(&"status: You have new mail.".to_string()));
}

#[test]
fn an_unpaid_letter_goes_back_once_its_time_is_up() {
    let (mut game, mut a, _b, clock) = posting();
    game.use_mailbox(1, "mailbox:0");
    game.send_mail(
        1,
        &SendMailFromClient {
            cod: 200,
            ..letter("Bob", "Cloth", 0, &["bag:0"])
        },
    );
    a.heard();
    *clock.lock().unwrap() += COD_LIFETIME as f64 + 61.0;
    game.tick();
    let back = game.combat.state.mail.letters_of(1, game.time());
    assert_eq!((back.len(), back[0].returned, back[0].cod), (1, true, 0));
    assert!(logs(&a.heard()).contains(&"status: You have new mail.".to_string()));
}

#[test]
fn a_quest_mails_its_reward_once_its_delay_is_up() {
    let (mut game, mut a, _b, clock) = posting();
    let m = wanderdelve_world::quests::RewardMail {
        from: "Old Tom".into(),
        subject: "Thanks".into(),
        money: 50,
        delay: 60,
        ..Default::default()
    };
    game.combat.state.send_reward_mail(1, &m);
    assert_eq!(logs(&a.heard()), ["status: Old Tom will send you a letter."]);
    game.tick();
    assert!(of_type(&a.heard(), "newMail").is_empty(), "not yet");
    *clock.lock().unwrap() += 61.0;
    game.tick();
    let heard = a.heard();
    assert_eq!(of_type(&heard, "newMail")[0]["unread"], 1);
    game.use_mailbox(1, "mailbox:0");
    let shown = a.heard();
    assert_eq!(letters(&shown), ["Old Tom Thanks 50 []"]);
    assert_eq!(of_type(&shown, "mail")[0]["letters"][0]["fromNpc"], true);
}

#[test]
fn a_players_characters_share_one_mailbox() {
    use wanderdelve_saves::{PLAYER_PERSONAS, People, Person};
    let (game, mut a, _b, _) = posting();
    let persona = PLAYER_PERSONAS + 9;
    let other = Person {
        id: 4,
        name: "Nev".into(),
        persona,
        user_id: 9,
        handle: "Nev".into(),
    };
    let people = People {
        characters: vec![other],
        ..People::default()
    };
    let mut game = game.with_people(people);
    let nev = Character {
        persona_id: persona,
        user_id: 9,
        handle: "Nev".into(),
        position: at("main", 100.0, 100.0),
        ..character(3, "Nev")
    };
    let (_, mut n) = enter(&mut game, nev);
    n.heard();
    game.use_mailbox(1, "mailbox:0");
    game.send_mail(1, &letter("nev", "Hi", 0, &[]));
    assert_eq!(logs(&a.heard()), ["reply: Your letter to Nev is on its way."]);
    assert_eq!(logs(&n.heard()), ["status: You have new mail."]);
    let now = game.time();
    let for_nev = |id| game.combat.state.mail.letters_of(id, now).len();
    assert_eq!((for_nev(3), for_nev(4)), (1, 1));

    game.use_mailbox(3, "mailbox:0");
    game.send_mail(3, &letter("NEV", "Me", 0, &[]));
    assert_eq!(logs(&n.heard()), ["error: You can't send mail to yourself."]);
}
