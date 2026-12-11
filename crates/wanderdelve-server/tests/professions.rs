//! A bot over a real socket that learns first aid from a trainer, buys cloth from its shop, makes
//! a bandage of it, and has the profession kept in the save file once it's gone.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

mod support;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

/// What comes until a message of a type, that one last.
async fn until(ws: &mut Ws, t: &str) -> Vec<Value> {
    let mut got = Vec::new();
    loop {
        let m = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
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

/// Says something with an ask, and hears till it's answered, checking it wasn't refused.
async fn ask(ws: &mut Ws, mut m: Value, n: i64) -> Vec<Value> {
    m["ask"] = json!(n);
    ws.send(Message::Text(m.to_string().into())).await.unwrap();
    let heard = until(ws, "answered").await;
    assert_eq!(
        last_of(&heard, "answered")["refused"],
        Value::Null,
        "{m}: {heard:?}"
    );
    heard
}

fn last_of<'a>(heard: &'a [Value], t: &str) -> &'a Value {
    heard
        .iter()
        .rev()
        .find(|m| m["type"] == t)
        .unwrap_or_else(|| panic!("no {t} in {heard:?}"))
}

/// The id of the first character shown with something to talk about.
fn talker(v: &Value) -> Option<i64> {
    match v {
        Value::Object(o) if o.contains_key("talk") => o["id"].as_i64(),
        Value::Object(o) => o.values().find_map(talker),
        Value::Array(a) => a.iter().find_map(talker),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bot_learns_a_profession_and_makes_something() {
    // The fixture world, which has ground, with a trainer by its spawn in place of its mobs.
    let (dir, world) = support::fixture_with(|world| {
        wanderdelve_source::testing::set_setting(world, "classes", json!(["stock-system:knight"]));
        wanderdelve_source::testing::set_setting(
            world,
            "professions",
            json!({"first-aid": "stock-system:first-aid"}),
        );
        support::clear(world, "main", "spawns");
        support::clear(world, "main", "spawn-areas");
        support::put_records(
            world,
            &[
                (
                    "npcs",
                    "medi0001",
                    r#"{"id": "medi0001", "name": "Healer Brin", "look": {"body": "human"}}"#,
                ),
                (
                    "main/spawns",
                    "brin",
                    r#"{"id": "brin", "npc": "medi0001", "at": [260, 0, 55], "levels": 5,
                    "trains": {"profession": "first-aid", "upTo": "Apprentice"},
                    "vendor": {"sells": ["stock-items:linen-cloth"]}}"#,
                ),
            ],
        );
    });
    let path = dir.path().join("saves.sqlite");
    let saves = Saves::open(&path).unwrap();
    saves
        .import_character(&Character {
            id: 1,
            name: "Ada".into(),
            origin: Some("stock-system:human".into()),
            class: Some("stock-system:knight".into()),
            level: 5,
            gold: 1000,
            // Right on the spawn, by the trainer, rather than anywhere arrivals there land.
            position: Some(wanderdelve_protocol::rails::Position {
                continent: "main".into(),
                at: [256.0, 44.15, 51.2],
                yaw: 0.0,
            }),
            ..Default::default()
        })
        .unwrap();
    assert!(world.professions.contains_key("first-aid"), "first aid's read");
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
    let mut heard = heard;
    let npc = loop {
        if let Some(n) = heard.iter().find_map(talker) {
            break n;
        }
        heard = until(&mut ws, "appear").await;
    };

    // It has the trainer train it in first aid's first rank.
    ask(&mut ws, json!({"type": "talk", "id": npc}), 1).await;
    let heard = ask(&mut ws, json!({"type": "talkDo", "id": npc, "do": "train"}), 2).await;
    let trainer = last_of(&heard, "trainer");
    assert_eq!(trainer["ranks"][0]["name"], "Apprentice", "{trainer}");
    let heard = ask(
        &mut ws,
        json!({"type": "train", "id": npc, "rank": "Apprentice"}),
        3,
    )
    .await;
    let shown = &last_of(&heard, "professions")["professions"][0];
    assert_eq!(
        (&shown["id"], &shown["skill"]),
        (&json!("first-aid"), &json!(1)),
        "{shown}"
    );
    assert_eq!(shown["recipes"], json!(["linen-bandage"]), "{shown}");

    // It buys cloth and makes a bandage of it.
    ask(&mut ws, json!({"type": "talk", "id": npc}), 4).await;
    ask(&mut ws, json!({"type": "talkDo", "id": npc, "do": "vendor"}), 5).await;
    ask(
        &mut ws,
        json!({"type": "buy", "id": npc, "slot": "vendor:0", "count": 1}),
        6,
    )
    .await;
    ws.send(Message::Text(
        json!({"type": "craft", "recipe": "first-aid/linen-bandage", "count": 1})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let made = loop {
        let heard = until(&mut ws, "inventory").await;
        let inv = last_of(&heard, "inventory").to_string();
        if inv.contains("first-aid/linen-bandage") {
            break inv;
        }
    };
    assert!(
        !made.contains("stock-items:linen-cloth"),
        "the cloth's used: {made}"
    );

    drop(ws);
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    let kept = Saves::open(&path).unwrap().character(1).unwrap().unwrap();
    let k = kept
        .professions
        .iter()
        .find(|k| k.id == "first-aid")
        .expect("first aid's kept");
    assert_eq!(
        (k.rank.as_str(), k.recipes.clone()),
        ("Apprentice", vec!["linen-bandage".to_string()])
    );
    assert!(k.skill >= 1);
}
