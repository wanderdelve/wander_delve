//! Speech bubbles: what they hold, and how long.

use wanderdelve_protocol::messages::{ChatFromServer, ServerMessage, WelcomeFromServer};

use crate::bubbles::{Bubbles, STAYS_S, opacity, seconds};

fn said(id: i64, kind: &str, text: &str) -> ServerMessage {
    ServerMessage::Chat(ChatFromServer {
        kind: kind.into(),
        id,
        name: "Bob".into(),
        text: text.into(),
        ..Default::default()
    })
}

#[test]
fn a_bubble_stays_as_long_as_its_line_takes_to_read_and_fades_at_the_end() {
    assert_eq!(seconds("hi"), STAYS_S[0]);
    assert_eq!(seconds(&"a".repeat(1000)), STAYS_S[1]);
    assert!((seconds(&"a".repeat(150)) - 9.0).abs() < 1e-9);
    assert_eq!(opacity(1.0, 5.0), 1.0);
    assert_eq!(opacity(4.75, 5.0), 0.5);
    assert_eq!(opacity(6.0, 5.0), 0.0);
}

#[test]
fn each_speaker_has_one_bubble_for_what_they_say_or_yell() {
    let mut b = Bubbles::default();
    b.hear(&said(2, "say", "hello"), 1, 0.0, true);
    b.hear(&said(2, "yell", "sh1t, run"), 1, 1.0, true);
    b.hear(&said(3, "party", "not out loud"), 1, 1.0, true);
    b.hear(&said(1, "say", "sh1t"), 1, 1.0, true);
    let shown = b.at(2.0);
    assert_eq!(shown.len(), 2);
    assert!(shown[&2].yell);
    assert_eq!(shown[&2].text, "s***, run");
    assert_eq!(shown[&1].text, "sh1t", "yours isn't masked");
    assert_eq!(b.at(5.5).len(), 2, "both stay five seconds");
    assert!(b.at(6.5).is_empty());
    b.hear(&said(2, "say", "back"), 1, 7.0, false);
    b.hear(
        &ServerMessage::Welcome(WelcomeFromServer::default()),
        1,
        7.0,
        false,
    );
    assert!(b.at(7.0).is_empty());
}
