//! An object's quests and the reading window.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    ClientMessage, DialogueFromServer, NpcQuest, QuestAcceptFromClient, QuestOpenFromClient,
    ReadTextFromServer, ServerMessage,
};

use crate::objects::Objects;
use crate::objects_view::windows;

type Shown = (Objects, Vec<ClientMessage>);

fn harness(objects: Objects) -> Harness<'static, Shown> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (objects, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                sent.extend(windows(ui.ctx(), objects));
            },
            (objects, Vec::new()),
        );
    h.run();
    h
}

fn sent(h: &mut Harness<'static, Shown>) -> Vec<ClientMessage> {
    std::mem::take(&mut h.state_mut().1)
}

#[test]
fn an_object_with_quests_shows_them() {
    let mut h = harness(Objects::default());
    h.state_mut().0.hear(&ServerMessage::Dialogue(DialogueFromServer {
        object: "main:board".into(),
        quests: vec![NpcQuest {
            id: "wolf0001".into(),
            name: "Wolves".into(),
            state: "offer".into(),
        }],
        ..Default::default()
    }));
    h.run();
    h.get_by_label("Wolves (new)").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![ClientMessage::QuestOpen(QuestOpenFromClient {
            object: "main:board".into(),
            quest: "wolf0001".into(),
            ..Default::default()
        })]
    );
}

#[test]
fn reading_turns_pages_and_accepts_the_quest_on_the_last() {
    let mut objects = Objects::default();
    objects.hear(&ServerMessage::ReadText(ReadTextFromServer {
        kind: "old-stone".into(),
        object: "main:stone".into(),
        text: "First page\n---\nLast page".into(),
        quest: "stone001".into(),
        ..Default::default()
    }));
    let mut h = harness(objects);
    h.get_by_label("Old stone");
    h.get_by_label("First page");
    assert!(h.query_by_label("Accept").is_none());
    h.get_by_label("On").click();
    h.run();
    h.get_by_label("Last page");
    h.get_by_label("Page 2 of 2");
    h.get_by_label("Accept").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![ClientMessage::QuestAccept(QuestAcceptFromClient {
            object: "main:stone".into(),
            quest: "stone001".into(),
            ..Default::default()
        })]
    );
    assert!(h.state().0.reading.is_none());
}
