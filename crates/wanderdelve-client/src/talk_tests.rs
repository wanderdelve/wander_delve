//! Walking an NPC's talk: openings and choices by your quests, offers with no dialogue, and what
//! each choice sends.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{
    Character, ClientMessage, NpcOffer, NpcQuest, NpcTalk, QuestEntry, QuestLogFromServer, QuestMark,
    QuestMarksFromServer, ServerMessage, TalkDoFromClient, TalkFromClient,
};
use wanderdelve_world::dialogues::Dialogue;

use crate::quests::Quests;
use crate::talk::{Act, Talking, can_talk, holds, opening};

fn dialogue() -> Dialogue {
    serde_json::from_value(serde_json::json!({
        "id": "hols", "start": "hello",
        "openings": [{"line": "back", "when": {"finished": ["potn0001"]}}],
        "lines": {
            "hello": {"text": "Well met.", "choices": [
                {"text": "Tell me more.", "next": "more"},
                {"text": "Show me your wares.", "do": "vendor"},
                {"text": "About the potion.", "next": "more", "when": {"inLog": ["potn0001"]}},
                {"text": "Patch me up.", "next": "more", "restore": true},
                {"text": "Bye.", "do": "close"}
            ]},
            "more": {"text": "That's all."},
            "back": {"text": "You again."}
        }
    }))
    .unwrap()
}

fn captain(dialogue: &str, offers: &[(&str, &str)]) -> Character {
    Character {
        id: 7,
        name: "Captain Hollis".into(),
        at: [10.0, 0.0, 0.0],
        talk: Some(NpcTalk {
            dialogue: dialogue.into(),
            says: vec!["Hm?".into(), "Yes?".into()],
            offers: offers
                .iter()
                .map(|(d, t)| NpcOffer {
                    r#do: (*d).into(),
                    text: (*t).into(),
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn dialogues() -> BTreeMap<String, Dialogue> {
    BTreeMap::from([("hols".to_string(), dialogue())])
}

fn on(log: &[&str], finished: &[&str]) -> Quests {
    let mut q = Quests::default();
    q.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: log
                .iter()
                .map(|id| QuestEntry {
                    id: (*id).into(),
                    ..Default::default()
                })
                .collect(),
            finished: finished.iter().map(|s| s.to_string()).collect(),
        }),
        0.0,
    );
    q
}

fn talk_do(what: &str) -> ClientMessage {
    ClientMessage::TalkDo(TalkDoFromClient {
        id: 7,
        r#do: what.into(),
        ..Default::default()
    })
}

fn talk(id: i64) -> ClientMessage {
    ClientMessage::Talk(TalkFromClient {
        id,
        ..Default::default()
    })
}

#[test]
fn whens_hold_of_your_quests() {
    let d = dialogue();
    let when = d.lines["hello"].choices[2].when.clone().unwrap();
    assert!(!holds(&when, &on(&[], &[])));
    assert!(holds(&when, &on(&["potn0001"], &[])));
    assert_eq!(opening(&d, &on(&[], &[])), "hello");
    assert_eq!(opening(&d, &on(&[], &["potn0001"])), "back");
}

#[test]
fn you_talk_to_living_npcs_within_reach() {
    let c = captain("hols", &[]);
    assert!(can_talk(&c, [0.0, 0.0, 0.0]));
    assert!(!can_talk(&c, [-15.0, 0.0, 0.0]), "25 ft off");
    let dead = Character {
        dead: true,
        ..c.clone()
    };
    assert!(!can_talk(&dead, [0.0, 0.0, 0.0]));
    let mute = Character { talk: None, ..c };
    assert!(!can_talk(&mute, [0.0, 0.0, 0.0]));
}

#[test]
fn a_dialogue_offers_the_choices_your_quests_open() {
    let quests = on(&[], &[]);
    let (t, send) = Talking::start(&captain("hols", &[]), &dialogues(), &quests, |_| 0).unwrap();
    assert_eq!(send, vec![talk(7)]);
    assert_eq!(t.text(), "Well met.");
    let texts: Vec<String> = t.choices(&quests).into_iter().map(|c| c.text).collect();
    assert_eq!(
        texts,
        ["Tell me more.", "Show me your wares.", "Patch me up.", "Bye."]
    );
    let quests = on(&["potn0001"], &[]);
    assert_eq!(t.choices(&quests).len(), 5);
}

#[test]
fn choices_go_on_restore_open_shops_and_end() {
    let quests = on(&[], &[]);
    let start = || {
        Talking::start(&captain("hols", &[]), &dialogues(), &quests, |_| 0)
            .unwrap()
            .0
    };
    let pick = |t: &Talking, n: usize| t.choices(&quests)[n].act.clone();

    let mut t = start();
    assert_eq!(t.choose(&pick(&t, 0)), (vec![], false));
    assert_eq!(t.text(), "That's all.");
    assert!(t.choices(&quests).is_empty());

    let mut t = start();
    assert_eq!(t.choose(&pick(&t, 1)), (vec![talk_do("vendor")], false));
    assert!(!t.shown, "the shop hides the talk");

    let mut t = start();
    assert_eq!(t.choose(&pick(&t, 2)), (vec![talk_do("restore")], false));
    assert_eq!(t.text(), "That's all.");

    let mut t = start();
    assert_eq!(t.choose(&pick(&t, 3)), (vec![talk(0)], true));
}

#[test]
fn with_no_dialogue_it_says_something_and_offers_what_it_does() {
    let quests = on(&[], &[]);
    let npc = captain(
        "",
        &[
            ("vendor", "Browse goods"),
            ("home", "Make this your home"),
            ("hirelings", "Who's looking for work?"),
        ],
    );
    let (mut t, send) = Talking::start(&npc, &dialogues(), &quests, |n| n - 1).unwrap();
    assert_eq!(send, vec![talk(7)]);
    assert_eq!(t.text(), "Yes?");
    let choices = t.choices(&quests);
    assert_eq!(choices[1].act, Act::Offer("home".into()));
    assert_eq!(t.choose(&choices[1].act), (vec![talk_do("home")], true));
    assert_eq!(
        t.choose(&choices[2].act),
        (vec![talk_do("hirelings")], true),
        "a Tavern's roster ends the talk"
    );
}

#[test]
fn with_one_offer_and_no_quests_it_does_that_at_once() {
    let mut quests = on(&[], &[]);
    let npc = captain("", &[("vendor", "Browse goods")]);
    let (t, send) = Talking::start(&npc, &dialogues(), &quests, |_| 0).unwrap();
    assert_eq!(send, vec![talk(7), talk_do("vendor")]);
    assert!(!t.shown);

    quests.hear(
        &ServerMessage::QuestMarks(QuestMarksFromServer {
            marks: vec![QuestMark {
                npc: 7,
                mark: "offer".into(),
                quests: vec![NpcQuest {
                    id: "potn0001".into(),
                    name: "A Potion".into(),
                    state: "offer".into(),
                }],
                ..Default::default()
            }],
        }),
        0.0,
    );
    let (t, send) = Talking::start(&npc, &dialogues(), &quests, |_| 0).unwrap();
    assert_eq!(send, vec![talk(7)], "its quest keeps the talk open");
    assert!(t.shown);
    assert_eq!(t.quests(&quests)[0].id, "potn0001");
}
