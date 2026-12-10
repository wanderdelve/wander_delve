//! The objects you can use and read, and a readable's pages.

use wanderdelve_protocol::messages::{
    DialogueEndFromServer, DialogueFromServer, PoolObject, QuestObject, QuestObjectsFromServer,
    ReadTextFromServer, ReadableSpot, ReadablesFromServer, ServerMessage,
};

use crate::objects::{Block, InReach, Objects, pages_of};

fn objects() -> Objects {
    let mut o = Objects::default();
    o.hear(&ServerMessage::QuestObjects(QuestObjectsFromServer {
        objects: vec![
            QuestObject {
                key: "main:well".into(),
                r#type: "stone-well".into(),
                at: [30.0, 0.0],
                reach: 20.0,
                ..Default::default()
            },
            QuestObject {
                key: "main:board".into(),
                r#type: "notice-board".into(),
                at: [0.0, 60.0],
                reach: 18.0,
                quests: vec![Default::default()],
                ..Default::default()
            },
        ],
        pooled: vec![PoolObject {
            key: "pool:1".into(),
            r#type: "crate".into(),
            at: [-10.0, 0.0],
            ..Default::default()
        }],
    }));
    o.hear(&ServerMessage::Readables(ReadablesFromServer {
        readables: vec![ReadableSpot {
            key: "read:stone".into(),
            at: [0.0, -12.0],
        }],
    }));
    o
}

fn reach(words: &str, key: &str) -> Option<InReach> {
    Some(InReach {
        words: words.into(),
        key: key.into(),
    })
}

#[test]
fn the_nearest_in_its_reach_is_used_or_read() {
    let o = objects();
    assert_eq!(o.in_reach([0.0, 0.0, 0.0]), reach("Use Crate", "pool:1"));
    assert_eq!(o.in_reach([0.0, 0.0, -10.0]), reach("Read", "read:stone"));
    assert_eq!(o.in_reach([40.0, 0.0, 0.0]), reach("Use Stone well", "main:well"));
    assert_eq!(
        o.in_reach([0.0, 0.0, 50.0]),
        reach("Open Notice board", "main:board")
    );
    assert_eq!(o.in_reach([200.0, 0.0, 200.0]), None);
}

#[test]
fn an_objects_quests_open_and_close_and_reading_starts_on_its_first_page() {
    let mut o = objects();
    o.hear(&ServerMessage::Dialogue(DialogueFromServer {
        object: "main:board".into(),
        quests: vec![Default::default()],
        ..Default::default()
    }));
    assert_eq!(o.open_quests().len(), 1);
    o.hear(&ServerMessage::DialogueEnd(DialogueEndFromServer { npc: 0 }));
    assert!(o.open.is_none());
    o.page = 3;
    o.hear(&ServerMessage::ReadText(ReadTextFromServer {
        text: "Hi".into(),
        ..Default::default()
    }));
    assert_eq!(o.page, 0);
}

#[test]
fn a_readables_text_splits_into_pages_of_headings_and_paragraphs() {
    let text = "# The Well\n\nDug in **spring**.\nBy many hands.\n\n---\n\n## Second\nMore\n---\n\n";
    assert_eq!(
        pages_of(text),
        vec![
            vec![
                Block::Heading(1, "The Well".into()),
                Block::Paragraph(vec!["Dug in spring.".into(), "By many hands.".into()]),
            ],
            vec![
                Block::Heading(2, "Second".into()),
                Block::Paragraph(vec!["More".into()])
            ],
        ]
    );
    assert_eq!(
        pages_of("#hashtag"),
        vec![vec![Block::Paragraph(vec!["#hashtag".into()])]]
    );
}
