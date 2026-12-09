//! The generated types read and write the JSON the Go server and the play client use.

use serde_json::json;
use wanderdelve_protocol::messages::{ClientMessage, ServerMessage, WelcomeFromServer};

#[test]
fn reads_a_move_as_the_client_sends_it() {
    let raw = r#"{"type":"move","t":12.5,"at":[1,2,3],"yaw":0.5,"move":{"forward":1,"gait":"run"}}"#;
    let ClientMessage::Move(m) = serde_json::from_str(raw).unwrap() else {
        panic!("not a move");
    };
    assert_eq!(m.at, [1.0, 2.0, 3.0]);
    let mv = m.r#move.unwrap();
    assert_eq!(mv.forward, 1);
    assert_eq!(mv.gait, "run");
    assert!(!mv.jump);
}

#[test]
fn reads_a_message_with_fields_missing_and_extra_as_go_does() {
    let ClientMessage::Move(m) = serde_json::from_str(r#"{"type":"move","later":true}"#).unwrap() else {
        panic!("not a move");
    };
    assert_eq!(m.at, [0.0; 3]);
    assert_eq!(m.r#move, None);
}

#[test]
fn refuses_a_type_it_doesnt_know() {
    assert!(serde_json::from_str::<ClientMessage>(r#"{"type":"nonsense"}"#).is_err());
}

#[test]
fn writes_the_type_and_leaves_out_empty_optional_fields() {
    let msg = ServerMessage::Welcome(WelcomeFromServer {
        layer: 2,
        ..Default::default()
    });
    let out = serde_json::to_value(&msg).unwrap();
    assert_eq!(out["type"], json!("welcome"));
    assert_eq!(out["layer"], json!(2));
    let you = out["you"].as_object().unwrap();
    assert!(
        !you.contains_key("title"),
        "an empty optional string is left out: {you:?}"
    );
    assert!(you.contains_key("at"), "a point is always written: {you:?}");
}

#[test]
fn reads_back_what_it_writes() {
    let msg = ServerMessage::Welcome(WelcomeFromServer {
        layer: 3,
        ..Default::default()
    });
    let back: ServerMessage = serde_json::from_str(&serde_json::to_string(&msg).unwrap()).unwrap();
    assert_eq!(back, msg);
}
