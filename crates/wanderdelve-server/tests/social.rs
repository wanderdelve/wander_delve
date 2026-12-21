//! Two bots over real sockets that say hello, form a party and whisper in it, with an ally kept in
//! the save file once they've gone.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

/// What comes until a message of a type, that one last.
async fn until(ws: &mut Ws, t: &str) -> Vec<Value> {
    let mut got = Vec::new();
    loop {
        let m = tokio::time::timeout(std::time::Duration::from_secs(60), ws.next())
            .await
            .unwrap_or_else(|_| panic!("no {t} came: heard {got:?}"));
        let Some(Ok(Message::Text(text))) = m else {
            continue;
        };
        let v: Value = serde_json::from_str(&text).unwrap();
        let done = v["type"] == t;
        got.push(v);
        if done {
            return got;
        }
    }
}

fn last_of<'a>(heard: &'a [Value], t: &str) -> &'a Value {
    heard
        .iter()
        .rev()
        .find(|m| m["type"] == t)
        .unwrap_or_else(|| panic!("no {t} in {heard:?}"))
}

async fn send(ws: &mut Ws, m: Value) {
    ws.send(Message::Text(m.to_string().into())).await.unwrap();
}

/// Hears till a message of a type comes that has a field set as asked.
async fn until_with(ws: &mut Ws, t: &str, key: &str, want: Value) -> Value {
    loop {
        let heard = until(ws, t).await;
        let m = last_of(&heard, t);
        if m[key] == want {
            return m.clone();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_bots_talk_and_form_a_party() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("saves.sqlite");
    let saves = Saves::open(&path).unwrap();
    for (id, name) in [(1, "Ada"), (2, "Bea")] {
        saves
            .import_character(&Character {
                id,
                name: name.into(),
                origin: Some("stock-gameplay:human".into()),
                class: Some("stock-gameplay:warrior".into()),
                level: 5,
                ..Default::default()
            })
            .unwrap();
    }
    let world = wanderdelve_world::World::read_package(
        wanderdelve_source::testing::fixture_set(),
        wanderdelve_source::testing::FIXTURE,
    )
    .unwrap();
    let world = std::sync::Arc::new(world);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let state = wanderdelve_server::AppState::start(world, saves);
    let task = tokio::spawn(wanderdelve_server::serve(listener, state, async {
        let _ = stopped.await;
    }));
    let connect = |name: &str| tokio_tungstenite::connect_async(format!("ws://{addr}/play?name={name}"));
    let (mut ada, _) = connect("Ada").await.unwrap();
    until(&mut ada, "inventory").await;
    let (mut bea, _) = connect("Bea").await.unwrap();
    until(&mut bea, "inventory").await;

    // Ada says hello, and Bea, at the same spawn, hears it.
    send(&mut ada, json!({"type": "chat", "kind": "say", "text": "hello"})).await;
    let said = until_with(&mut bea, "chat", "text", json!("hello")).await;
    assert_eq!((&said["name"], &said["kind"]), (&json!("Ada"), &json!("say")));

    // Ada invites Bea, who accepts, and both are shown the party.
    send(&mut ada, json!({"type": "command", "line": "/invite bea"})).await;
    until(&mut bea, "partyInvite").await;
    send(&mut bea, json!({"type": "command", "line": "/accept"})).await;
    let party = loop {
        let heard = until(&mut ada, "party").await;
        let p = last_of(&heard, "party").clone();
        if p["members"].as_array().is_some_and(|m| m.len() == 2) {
            break p;
        }
    };
    assert!(party.to_string().contains("Bea"), "{party}");
    send(
        &mut bea,
        json!({"type": "chat", "kind": "party", "text": "ready"}),
    )
    .await;
    let said = until_with(&mut ada, "chat", "text", json!("ready")).await;
    assert_eq!(said["kind"], "party");

    // Ada keeps Bea as an ally, which the save file keeps.
    send(&mut ada, json!({"type": "command", "line": "/ally bea"})).await;
    until(&mut ada, "log").await;

    drop(ada);
    drop(bea);
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    let kept = Saves::open(&path).unwrap().character(1).unwrap().unwrap();
    assert!(kept.allies.iter().any(|a| a.name == "Bea"), "{:?}", kept.allies);
}
