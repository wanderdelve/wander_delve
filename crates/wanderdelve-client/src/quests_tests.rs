//! Your quests as the server says them, and how they read.

use wanderdelve_protocol::messages::{
    QuestEntry, QuestFromServer, QuestLogFromServer, QuestMomentFromServer, ServerMessage,
};

use crate::quests::{self, MOMENT_S, Quests};

#[test]
fn it_keeps_your_log_your_finished_quests_and_the_one_you_look_at() {
    let mut q = Quests::default();
    q.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: vec![QuestEntry {
                id: "a".into(),
                ..Default::default()
            }],
            finished: vec!["b".into()],
        }),
        0.0,
    );
    assert!(q.in_log("a") && !q.in_log("b"));
    assert!(q.finished.contains("b"));
    q.hear(
        &ServerMessage::Quest(QuestFromServer {
            id: "c".into(),
            ..Default::default()
        }),
        0.0,
    );
    assert_eq!(q.open.as_ref().unwrap().id, "c");
}

#[test]
fn moments_show_for_a_while() {
    let mut q = Quests::default();
    q.hear(
        &ServerMessage::QuestMoment(QuestMomentFromServer {
            quest: "a".into(),
            name: "Wolves".into(),
            text: "The wolves are thinned.".into(),
        }),
        10.0,
    );
    assert_eq!(q.moments_at(10.0 + MOMENT_S - 0.1).len(), 1);
    assert!(q.moments_at(10.0 + MOMENT_S).is_empty());
}

#[test]
fn objectives_marks_and_states_read_as_they_should() {
    assert_eq!(quests::objective_line("Wolf pelts", 7, 5), "Wolf pelts: 5/5");
    assert_eq!(quests::objective_line("Find the cave", 0, 1), "Find the cave");
    assert_eq!(quests::mark_of("offer").unwrap().0, "!");
    assert_eq!(quests::mark_of("active").unwrap().0, "?");
    assert_eq!(quests::mark_of("repeatReady").unwrap().0, "?");
    assert!(quests::mark_of("").is_none());
    assert_eq!(quests::state_words("ready"), "ready to hand in");
    assert_eq!(quests::state_words("offer"), "new");
}
