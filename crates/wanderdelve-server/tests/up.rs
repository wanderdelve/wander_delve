//! The server over a real socket: the health check, and playing over the WebSocket.

use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_protocol::rails::Character;

struct Server {
    addr: std::net::SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<std::io::Result<()>>,
    _dir: tempfile::TempDir,
}

async fn start() -> Server {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("world.json"),
        r#"{"version": 2, "continents": [{"key": "main"}],
            "origins": [{"origin": "stock/human", "spawns": [{"continent": "main", "at": [10, 20]}]}]}"#,
    )
    .unwrap();
    let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
    for (id, name) in [(1, "Ada"), (2, "Bob")] {
        saves
            .import_character(&Character {
                id,
                name: name.into(),
                origin: Some("stock/human".into()),
                ..Default::default()
            })
            .unwrap();
    }
    let world = Arc::new(wanderdelve_world::World::open(dir.path()).unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let state = wanderdelve_server::AppState::start(world, saves);
    let task = tokio::spawn(wanderdelve_server::serve(listener, state, async {
        let _ = stopped.await;
    }));
    Server {
        addr,
        stop,
        task,
        _dir: dir,
    }
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn connect(addr: std::net::SocketAddr, name: &str) -> Ws {
    tokio_tungstenite::connect_async(format!("ws://{addr}/play?name={name}"))
        .await
        .unwrap()
        .0
}

async fn next(ws: &mut Ws) -> serde_json::Value {
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
            .await
            .unwrap()
        {
            Some(Ok(Message::Text(t))) => return serde_json::from_str(&t).unwrap(),
            Some(Ok(Message::Close(_))) | None => return serde_json::json!({"type": "<closed>"}),
            Some(Ok(_)) => continue,
            Some(Err(e)) => panic!("{e}"),
        }
    }
}

#[tokio::test]
async fn up_answers_ok_and_stopping_ends_serving() {
    let server = start().await;
    let mut conn = TcpStream::connect(server.addr).await.unwrap();
    conn.write_all(b"GET /up HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.ends_with("ok"), "{reply}");

    server.stop.send(()).unwrap();
    server.task.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_character_enters_by_name_and_sees_another_come_and_go() {
    let server = start().await;
    let mut ada = connect(server.addr, "ada").await;
    let welcome = next(&mut ada).await;
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["you"]["name"], "Ada");
    // The world has no plates, so it's all sea: the spawn swims, a swimming depth under the surface.
    assert_eq!(welcome["you"]["at"], serde_json::json!([10.0, -4.5, 20.0]));
    assert_eq!(next(&mut ada).await["type"], "snapshot");
    assert_eq!(next(&mut ada).await["type"], "inventory");

    let mut bob = connect(server.addr, "Bob").await;
    assert_eq!(next(&mut bob).await["type"], "welcome");
    assert_eq!(next(&mut bob).await["characters"][0]["name"], "Ada");
    assert_eq!(next(&mut bob).await["type"], "inventory");
    assert_eq!(next(&mut ada).await["character"]["name"], "Bob");

    bob.send(Message::Text(r#"{"type":"ping"}"#.into()))
        .await
        .unwrap();
    assert_eq!(next(&mut bob).await["type"], "pong");

    bob.close(None).await.unwrap();
    assert_eq!(
        next(&mut ada).await,
        serde_json::json!({"type": "vanish", "id": 2})
    );
}

#[tokio::test]
async fn refuses_a_name_it_doesnt_know_and_drops_a_bad_message() {
    let server = start().await;
    let mut nobody = connect(server.addr, "Nobody").await;
    let refused = next(&mut nobody).await;
    assert_eq!(refused["type"], "error");
    assert_eq!(refused["message"], "no character here is named Nobody");
    assert_eq!(next(&mut nobody).await["type"], "<closed>");

    let mut ada = connect(server.addr, "Ada").await;
    for _ in ["welcome", "snapshot", "inventory"] {
        next(&mut ada).await;
    }
    ada.send(Message::Text(r#"{"type":"nonsense"}"#.into()))
        .await
        .unwrap();
    assert_eq!(next(&mut ada).await["message"], "bad message");
    assert_eq!(next(&mut ada).await["type"], "<closed>");
}
