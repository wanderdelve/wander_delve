//! The objects you can use and read, and a readable's pages.

use wanderdelve_protocol::messages::{
    DialogueEndFromServer, DialogueFromServer, FlagsFromServer, PoolObject, QuestObject,
    QuestObjectsFromServer, ReadTextFromServer, ReadableSpot, ReadablesFromServer, ServerMessage,
};

use crate::objects::{Block, Objects, pages_of, use_words};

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

#[test]
fn your_flags_are_those_last_told() {
    let mut o = Objects::default();
    for flags in [
        vec!["cellar".to_string(), "thanked".into()],
        vec!["thanked".into()],
    ] {
        o.hear(&ServerMessage::Flags(FlagsFromServer { flags }));
    }
    assert_eq!(o.flags.iter().collect::<Vec<_>>(), ["thanked"]);
    o.hear(&ServerMessage::Welcome(Default::default()));
    assert!(o.flags.is_empty(), "entering again, none till told");
}

#[test]
fn an_object_says_what_using_it_does_by_its_label_or_its_kind() {
    let o = objects();
    let words: Vec<String> = o.quest.iter().map(use_words).collect();
    assert_eq!(words, ["Use Stone well", "Open Notice board"]);
    let labelled = QuestObject {
        label: "Pick a herb".into(),
        ..Default::default()
    };
    assert_eq!(use_words(&labelled), "Pick a herb");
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

#[test]
fn your_quests_objects_and_the_nodes_near_you_are_drawn_till_theyre_used() {
    use wanderdelve_protocol::messages::{GatherNode, PoolObject};
    let mut objects = Objects::default();
    let pooled = PoolObject {
        r#type: "w:rush".into(),
        at: [4.0, 5.0],
        y: Some(9.0),
        yaw: 1.3,
        scale: 2.0,
        colors: serde_json::json!(["#aa2020"]),
        ..Default::default()
    };
    objects.hear(&ServerMessage::QuestObjects(QuestObjectsFromServer {
        objects: vec![],
        pooled: vec![pooled],
    }));
    let node = |x: f64| GatherNode {
        r#type: "w:sage".into(),
        at: [x, 2.0],
        ..Default::default()
    };
    let shown = objects.shown(&[node(1.0), node(3.0)]);
    assert_eq!(shown.len(), 3);
    let rush = &shown[0];
    assert_eq!((&*rush.kind, rush.x, rush.z, rush.y), ("w:rush", 4.0, 5.0, 9.0));
    assert!(rush.absolute && (rush.yaw, rush.scale) == (1.3, 2.0));
    assert_eq!(rush.looks().unwrap().colors, ["#aa2020"]);
    let (sage, other) = (&shown[1], &shown[2]);
    assert!(!sage.absolute && sage.looks().is_none());
    assert_eq!(sage.scale, 1.6);
    assert!((0.0..std::f64::consts::TAU).contains(&sage.yaw) && sage.yaw != other.yaw);

    objects.hear(&ServerMessage::QuestObjects(Default::default()));
    assert!(objects.shown(&[]).is_empty());
}

#[test]
fn an_object_you_havent_lit_is_out() {
    let mut objects = Objects::default();
    let lamp = |x: f64, unlit: bool| QuestObject {
        r#type: "w:lamp".into(),
        at: [x, 2.0],
        unlit,
        ..Default::default()
    };
    objects.hear(&ServerMessage::QuestObjects(QuestObjectsFromServer {
        objects: vec![lamp(1.0, true), lamp(5.0, false)],
        pooled: vec![],
    }));
    assert_eq!(objects.out(), [("w:lamp".to_string(), [1.0, 2.0])]);
}
