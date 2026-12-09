//! The Talk, Quest and Quest log windows: what they show and what they send.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{
    Character, ClientMessage, NpcQuest, NpcTalk, QuestAbandonFromClient, QuestEntry, QuestFromServer,
    QuestHandInFromClient, QuestLogFromServer, QuestMark, QuestMarksFromServer, QuestObjective,
    QuestOpenFromClient, ServerMessage, ShownItem, TalkFromClient,
};

use crate::quest_view::{QuestWindows, talk_window};
use crate::quests::Quests;
use crate::talk::Talking;

type Shown = (QuestWindows, Option<Talking>, Quests, Vec<ClientMessage>);

fn harness(talking: Option<Talking>, quests: Quests) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (windows, talking, quests, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                sent.extend(talk_window(ui.ctx(), talking, quests));
                sent.extend(windows.show(ui.ctx(), quests, 1));
            },
            (QuestWindows::default(), talking, quests, Vec::new()),
        );
    harness.run();
    harness
}

fn quest(state: &str, choice: Vec<ShownItem>) -> ServerMessage {
    ServerMessage::Quest(QuestFromServer {
        npc: 7,
        id: "potn0001".into(),
        name: "A Potion".into(),
        state: state.into(),
        text: "Bring me a potion.".into(),
        money: 500,
        xp: 120,
        choice,
        ..Default::default()
    })
}

fn sword() -> Vec<ShownItem> {
    ["Sword", "Shield"]
        .iter()
        .map(|n| ShownItem {
            name: (*n).into(),
            quality: "common".into(),
            ..Default::default()
        })
        .collect()
}

#[test]
fn the_talk_shows_its_quests_and_asks_about_one() {
    let mut quests = Quests::default();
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
            }],
        }),
        0.0,
    );
    let npc = Character {
        id: 7,
        name: "Captain Hollis".into(),
        talk: Some(NpcTalk {
            says: vec!["Hm?".into()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let (t, _) = Talking::start(&npc, &Default::default(), &quests, |_| 0).unwrap();
    let mut h = harness(Some(t), quests);
    h.get_by_label("Hm?");
    h.get_by_label("A Potion (new)").click();
    h.run();
    assert_eq!(
        h.state().3,
        vec![ClientMessage::QuestOpen(QuestOpenFromClient {
            id: 7,
            quest: "potn0001".into(),
            ..Default::default()
        })]
    );
    h.get_by_label("Goodbye").click();
    h.run();
    assert!(h.state().1.is_none());
    assert_eq!(
        h.state().3.last(),
        Some(&ClientMessage::Talk(TalkFromClient::default()))
    );
}

#[test]
fn a_quest_with_a_choice_hands_in_once_you_pick_one() {
    let mut quests = Quests::default();
    quests.hear(&quest("ready", sword()), 0.0);
    let mut h = harness(None, quests);
    h.get_by_label("120 experience, 5s");
    assert!(h.get_by_label("Complete").accesskit_node().is_disabled());
    h.get_by_label("Shield").click();
    h.run();
    h.get_by_label("Complete").click();
    h.run();
    assert_eq!(
        h.state().3,
        vec![ClientMessage::QuestHandIn(QuestHandInFromClient {
            id: 7,
            quest: "potn0001".into(),
            choice: 1,
            ..Default::default()
        })]
    );
    assert!(h.state().2.open.is_none(), "the window closes");
}

#[test]
fn an_offered_quest_is_accepted() {
    let mut quests = Quests::default();
    quests.hear(&quest("offer", vec![]), 0.0);
    let mut h = harness(None, quests);
    h.get_by_label("Accept").click();
    h.run();
    assert!(
        matches!(&h.state().3[..], [ClientMessage::QuestAccept(a)] if a.quest == "potn0001" && a.id == 7)
    );
}

#[test]
fn the_log_shows_your_quests_and_asks_before_you_give_one_up() {
    let mut quests = Quests::default();
    quests.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: vec![QuestEntry {
                id: "wolf0001".into(),
                name: "Wolves".into(),
                level: 3,
                turn_in: "Captain Hollis".into(),
                objectives: vec![QuestObjective {
                    text: "Wolf pelts".into(),
                    have: 2,
                    need: 5,
                }],
                ..Default::default()
            }],
            finished: vec![],
        }),
        0.0,
    );
    let mut h = harness(None, quests);
    h.state_mut().0.log_open = true;
    h.run();
    h.get_by_label("[3] Wolves");
    h.get_by_label("• Wolf pelts: 2/5");
    h.get_by_label("Hand it in to Captain Hollis.");
    h.get_by_label("Abandon").click();
    h.run();
    h.get_by_label("Keep it").click();
    h.run();
    assert!(h.state().3.is_empty());
    h.get_by_label("Abandon").click();
    h.run();
    h.get_by_label("Give it up").click();
    h.run();
    assert_eq!(
        h.state().3,
        vec![ClientMessage::QuestAbandon(QuestAbandonFromClient {
            quest: "wolf0001".into(),
            ..Default::default()
        })]
    );
}
