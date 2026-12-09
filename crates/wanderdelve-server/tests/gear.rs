//! A bot over a real socket that's been given items: it equips them and uses them, and what it
//! has is in the save file once it's gone.

use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_protocol::rails::{Character, Entry};
use wanderdelve_saves::Saves;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

/// What comes until a message of a type, that one last.
async fn until(ws: &mut Ws, t: &str) -> Vec<serde_json::Value> {
    let mut got = Vec::new();
    loop {
        let m = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
            .await
            .unwrap_or_else(|_| panic!("no {t} came: heard {got:?}"));
        let Some(Ok(Message::Text(text))) = m else {
            continue;
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let done = v["type"] == t;
        got.push(v);
        if done {
            return got;
        }
    }
}

async fn say(ws: &mut Ws, json: serde_json::Value) {
    ws.send(Message::Text(json.to_string().into())).await.unwrap();
}

/// The item an inventory message shows at a place.
fn placed<'a>(inv: &'a serde_json::Value, at: &str) -> Option<&'a serde_json::Value> {
    inv["items"].as_array()?.iter().find(|it| it["at"] == at)
}

fn last_of<'a>(heard: &'a [serde_json::Value], t: &str) -> &'a serde_json::Value {
    heard.iter().rev().find(|m| m["type"] == t).expect(t)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bot_equips_and_uses_what_its_given() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("world.json"),
        r#"{"version": 2, "continents": [{"key": "main"}], "stockClasses": ["stock/knight"],
            "origins": [{"origin": "stock/human", "spawns": [{"continent": "main", "at": [10, 20]}]}]}"#,
    )
    .unwrap();
    let path = dir.path().join("saves.sqlite");
    let saves = Saves::open(&path).unwrap();
    let given = |item: &str, count| {
        Some(Entry {
            item: item.into(),
            count,
            ..Default::default()
        })
    };
    saves
        .import_character(&Character {
            id: 1,
            name: "Ada".into(),
            origin: Some("stock/human".into()),
            class: Some("stock/knight".into()),
            level: 5,
            backpack: vec![
                given("stock/trainee-greatsword", 0),
                given("stock/small-health-potion", 2),
            ],
            ..Default::default()
        })
        .unwrap();
    let world = Arc::new(wanderdelve_world::World::open(dir.path()).unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let state = wanderdelve_server::AppState::start(world, saves);
    let task = tokio::spawn(wanderdelve_server::serve(listener, state, async {
        let _ = stopped.await;
    }));

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/play?name=Ada"))
        .await
        .unwrap();
    let heard = until(&mut ws, "inventory").await;
    let inv = last_of(&heard, "inventory");
    // Its starting gear is on, and what it was given is in its backpack.
    assert_eq!(placed(inv, "offHand").unwrap()["name"], "Trainee's Shield");
    assert!(placed(inv, "chest").is_some(), "{inv}");
    let potions = inv["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|it| it["name"] == "Small Health Potion")
        .expect("the potions")["at"]
        .as_str()
        .unwrap()
        .to_string();

    // It equips the greatsword, which takes the shield off.
    say(
        &mut ws,
        serde_json::json!({"type": "moveItem", "ask": 1, "from": "bag:0", "to": "mainHand"}),
    )
    .await;
    let heard = until(&mut ws, "answered").await;
    assert_eq!(
        last_of(&heard, "answered")["refused"],
        serde_json::Value::Null,
        "{heard:?}"
    );
    let inv = last_of(&heard, "inventory");
    assert_eq!(placed(inv, "mainHand").unwrap()["name"], "Trainee's Greatsword");
    assert!(placed(inv, "offHand").is_none());
    assert_eq!(last_of(&heard, "gear")["look"]["weapon"], "greatsword");

    // And drinks a potion.
    say(
        &mut ws,
        serde_json::json!({"type": "useItem", "slot": potions, "target": 0}),
    )
    .await;
    let heard = until(&mut ws, "inventory").await;
    assert_eq!(
        last_of(&heard, "used")["ability"],
        "item:stock/small-health-potion"
    );
    let inv = last_of(&heard, "inventory");
    assert_eq!(placed(inv, &potions).unwrap()["count"], 1);

    drop(ws);
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    let kept = Saves::open(&path).unwrap().character(1).unwrap().unwrap();
    assert_eq!(kept.equipment["mainHand"].item, "stock/trainee-greatsword");
    assert!(kept.starting_given);
    let left: i64 = kept
        .backpack
        .iter()
        .flatten()
        .filter(|e| e.item == "stock/small-health-potion")
        .map(|e| e.count.max(1))
        .sum();
    assert_eq!(left, 1);
}
