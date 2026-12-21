//! A bot over a real socket that buys from an NPC's shop, takes the NPC's quest, hands it in
//! with what it bought, and has the quest kept in the save file once it's gone.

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
async fn a_bot_buys_from_an_npc_and_does_its_quest() {
    // The fixture world, which has ground, with a captain by its spawn in place of its mobs.
    let (dir, world) = support::fixture_with(|world| {
        wanderdelve_source::testing::set_setting(world, "classes", json!(["stock-gameplay:warrior"]));
        support::clear(world, "main", "spawns");
        support::clear(world, "main", "spawn-areas");
        support::clear(world, "main", "quests");
        support::put_records(
            world,
            &[
                (
                    "npcs",
                    "capt0001",
                    r#"{"id": "capt0001", "name": "Captain Hollis", "look": {"body": "human"}}"#,
                ),
                (
                    "main/spawns",
                    "hols",
                    r#"{"id": "hols", "npc": "capt0001", "at": [260, 0, 55], "levels": 5,
                    "vendor": {"sells": ["stock-gameplay:small-health-potion"]}}"#,
                ),
                (
                    "main/quests",
                    "potn0001",
                    r#"{"id": "potn0001", "name": "A Potion for the Captain", "giver": "hols",
                    "text": {"offer": "Bring me a potion.", "done": "Thanks."},
                    "objectives": [{"id": "a", "bring": "stock-gameplay:small-health-potion", "count": 1}],
                    "rewards": {"money": 500}}"#,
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
            origin: Some("stock-gameplay:human".into()),
            class: Some("stock-gameplay:warrior".into()),
            level: 5,
            gold: 1000,
            // By the captain.
            position: support::on_the_fixture_spawn(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(world.quests.by_id.len(), 1, "the quest's read");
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
    let heard = until(&mut ws, "questMarks").await;
    let npc = heard.iter().find_map(talker).expect("the captain");
    let shown = heard.iter().find(|m| talker(m).is_some()).unwrap().to_string();
    assert!(
        shown.contains("stock-gameplay:small-health-potion"),
        "its wares: {shown}"
    );
    let marks = &last_of(&heard, "questMarks")["marks"];
    assert_eq!(marks[0]["quests"][0]["id"], "potn0001", "{marks}");

    // It talks to the captain, whose shop it was shown with.
    ask(&mut ws, json!({"type": "talk", "id": npc}), 1).await;

    // It buys a potion.
    ask(&mut ws, json!({"type": "talkDo", "id": npc, "do": "vendor"}), 2).await;
    let heard = ask(
        &mut ws,
        json!({"type": "buy", "id": npc, "slot": "vendor:0", "count": 1}),
        3,
    )
    .await;
    let inv = last_of(&heard, "inventory");
    let paid = 1000 - inv["gold"].as_i64().unwrap();
    assert!(paid > 0, "{inv}");

    // It talks again, leaving the shop, takes the quest, which its potion meets, and hands it in.
    ask(&mut ws, json!({"type": "talk", "id": npc}), 6).await;
    let heard = ask(
        &mut ws,
        json!({"type": "questAccept", "id": npc, "quest": "potn0001"}),
        4,
    )
    .await;
    let log = last_of(&heard, "questLog");
    assert_eq!(log["quests"][0]["ready"], true, "{log}");
    let heard = ask(
        &mut ws,
        json!({"type": "questHandIn", "id": npc, "quest": "potn0001"}),
        5,
    )
    .await;
    let inv = last_of(&heard, "inventory");
    assert_eq!(inv["gold"], 1000 - paid + 500, "{inv}");

    drop(ws);
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    let kept = Saves::open(&path).unwrap().character(1).unwrap().unwrap();
    assert_eq!(kept.gold, 1000 - paid + 500);
    let q = kept
        .quests
        .iter()
        .find(|q| q.quest == "potn0001")
        .expect("the quest's kept");
    assert!(q.completed);
}
