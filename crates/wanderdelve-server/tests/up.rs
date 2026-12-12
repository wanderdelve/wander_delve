//! The server over a real socket: the health check, and playing over the WebSocket.

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_protocol::rails::Character;

mod support;

struct Server {
    addr: std::net::SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<std::io::Result<()>>,
    state: wanderdelve_server::AppState,
    server: wanderdelve_server::server::Server,
    _dir: tempfile::TempDir,
}

/// The settings of a world of sea, humans spawning in it, its one Land main.
const PLAIN: &str = r#"{
    "origins": [{"origin": "stock-system:human", "spawns": [{"continent": "main", "at": [10, 20]}]}]}"#;

async fn start() -> Server {
    start_in(PLAIN).await
}

/// The server on a World of these settings, with Ada and Bob, humans of no class.
async fn start_in(world: &str) -> Server {
    start_taking(world, wanderdelve_server::status::MAX_PLAYERS).await
}

/// That server, taking at most max players.
async fn start_taking(world: &str, max: usize) -> Server {
    start_with(world, max, |_| {}).await
}

/// That server, its save file set up by `setup` first.
async fn start_with(world: &str, max: usize, setup: impl FnOnce(&wanderdelve_saves::Saves)) -> Server {
    // The save file sits beside the World's folder, not in it, as the World's files are hashed.
    let (dir, world) = support::package_world(world, &["main"], &[]);
    let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
    setup(&saves);
    for (id, name) in [(1, "Ada"), (2, "Bob")] {
        saves
            .import_character(&Character {
                id,
                name: name.into(),
                origin: Some("stock-system:human".into()),
                ..Default::default()
            })
            .unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut about = wanderdelve_server::status::About::of(&world, "saves");
    about.max_players = max;
    let state = wanderdelve_server::AppState::start_about(world, saves, &Default::default(), about);
    let server = wanderdelve_server::server::Server::running(state.clone());
    let task = tokio::spawn(wanderdelve_server::serve(listener, server.clone(), async {
        let _ = stopped.await;
    }));
    Server {
        addr,
        stop,
        task,
        state,
        server,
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
async fn a_character_enters_by_name_and_sees_another_come() {
    let server = start().await;
    let mut ada = connect(server.addr, "ada").await;
    let welcome = next(&mut ada).await;
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["you"]["name"], "Ada");
    // The world has no plates, so it's all sea: the spawn swims, a swimming depth under the surface.
    assert_eq!(welcome["you"]["at"], serde_json::json!([10.0, -4.5, 20.0]));
    // Past welcome, ticks send more, such as breath at sea, so each read waits for its kind.
    next_of(&mut ada, &["snapshot"]).await;
    next_of(&mut ada, &["inventory"]).await;

    let mut bob = connect(server.addr, "Bob").await;
    assert_eq!(next(&mut bob).await["type"], "welcome");
    let snapshot = next_of(&mut bob, &["snapshot"]).await;
    assert_eq!(snapshot["characters"][0]["name"], "Ada");
    next_of(&mut bob, &["inventory"]).await;
    assert_eq!(next_of(&mut ada, &["appear"]).await["character"]["name"], "Bob");

    bob.send(Message::Text(r#"{"type":"ping"}"#.into()))
        .await
        .unwrap();
    next_of(&mut bob, &["pong"]).await;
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
    next_of(&mut ada, &["inventory"]).await;
    ada.send(Message::Text(r#"{"type":"nonsense"}"#.into()))
        .await
        .unwrap();
    assert_eq!(next_of(&mut ada, &["error"]).await["message"], "bad message");
    next_of(&mut ada, &["<closed>"]).await;
}

/// A world whose humans can be knights, and nothing else.
const KNIGHTS: &str = r#"{
    "classes": ["stock-system:knight", "stock-system:monk"],
    "origins": [{"origin": "stock-system:human", "classes": ["stock-system:knight"], "spawns": [{"continent": "main", "at": [10, 20]}]}]}"#;

async fn send(ws: &mut Ws, text: &str) {
    ws.send(Message::Text(text.into())).await.unwrap();
}

#[tokio::test]
async fn status_says_what_the_server_runs_and_how_many_play() {
    let server = start().await;
    let status = || async {
        let mut conn = TcpStream::connect(server.addr).await.unwrap();
        conn.write_all(b"GET /status HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut reply = String::new();
        conn.read_to_string(&mut reply).await.unwrap();
        assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
        let body = reply.split_once("\r\n\r\n").unwrap().1;
        serde_json::from_str::<serde_json::Value>(body).unwrap()
    };
    let s = status().await;
    assert_eq!(s["protocol"], wanderdelve_protocol::PROTOCOL_VERSION);
    assert_eq!(
        (s["players"].as_u64(), s["maxPlayers"].as_u64()),
        (Some(0), Some(40))
    );
    assert_eq!(s["world"]["hash"].as_str().map(str::len), Some(64));
    assert_eq!(s["packages"][0], s["world"]);
    assert_eq!(
        s["downloads"], false,
        "a World served from its folder hands out nothing"
    );
    let mut ada = connect(server.addr, "Ada").await;
    assert_eq!(next(&mut ada).await["type"], "welcome");
    assert_eq!(status().await["players"], 1);
    drop(ada);
    for _ in 0..100 {
        if status().await["players"] == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("a player who left is still counted");
}

#[tokio::test]
async fn a_full_server_refuses_another() {
    let server = start_taking(PLAIN, 1).await;
    let mut ada = connect(server.addr, "Ada").await;
    assert_eq!(next(&mut ada).await["type"], "welcome");
    let mut bob = connect(server.addr, "Bob").await;
    let refused = next(&mut bob).await;
    assert_eq!(refused["message"], "the server is full: 1 of 1 are playing");
}

#[tokio::test]
async fn a_client_on_another_protocol_version_is_refused_saying_which_this_runs() {
    let server = start().await;
    let theirs = wanderdelve_protocol::PROTOCOL_VERSION + 1;
    let mut ada = connect(server.addr, &format!("Ada&version={theirs}")).await;
    let refused = next(&mut ada).await;
    assert_eq!(refused["type"], "error");
    assert_eq!(
        refused["message"],
        wanderdelve_server::connection::other_version(theirs)
    );
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .starts_with("this server runs version ")
    );
    assert_eq!(next(&mut ada).await["type"], "<closed>");
    let same = wanderdelve_protocol::PROTOCOL_VERSION;
    let mut ada = connect(server.addr, &format!("Ada&version={same}")).await;
    assert_eq!(next(&mut ada).await["type"], "welcome");
}

#[tokio::test]
async fn a_character_with_no_class_picks_one_and_keeps_it() {
    let server = start_in(KNIGHTS).await;
    let mut ada = connect(server.addr, "Ada").await;
    let ask = next(&mut ada).await;
    assert_eq!(ask["type"], "pickClass");
    assert_eq!(ask["classes"], serde_json::json!(["stock-system:knight"]));
    send(&mut ada, r#"{"type":"heartbeat","t":0,"at":[0,0,0]}"#).await;
    send(&mut ada, r#"{"type":"pick","class":"stock-system:knight"}"#).await;
    let welcome = next(&mut ada).await;
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["you"]["class"], "stock-system:knight");
    drop(ada);

    let mut again = connect(server.addr, "Ada").await;
    assert_eq!(next(&mut again).await["type"], "welcome", "it kept the class");
}

#[tokio::test]
async fn a_class_its_origin_cant_take_is_refused() {
    let server = start_in(KNIGHTS).await;
    let mut bob = connect(server.addr, "Bob").await;
    assert_eq!(next(&mut bob).await["type"], "pickClass");
    send(&mut bob, r#"{"type":"pick","class":"stock-system:monk"}"#).await;
    let refused = next(&mut bob).await;
    assert_eq!(
        refused["message"],
        "your character's origin can't take \"stock-system:monk\" here"
    );
    assert_eq!(next(&mut bob).await["type"], "<closed>");
}

#[tokio::test]
async fn a_client_in_memory_plays_the_same() {
    use wanderdelve_server::connection::{Frame, Login, in_memory};
    let server = start().await;
    let state = server.state.clone();
    let mut ada = in_memory(state.clone(), Login::Named("Ada".into()));
    let Some(Frame::Text(welcome)) = ada.rx.recv().await else {
        panic!("no welcome")
    };
    assert!(welcome.contains(r#""type":"welcome""#), "{welcome}");
    assert_eq!(state.playing.count(), 1);
    ada.tx
        .send(Frame::Text(r#"{"type":"ping"}"#.into()))
        .await
        .unwrap();
    loop {
        match ada.rx.recv().await {
            Some(Frame::Text(t)) if t.contains(r#""type":"pong""#) => break,
            Some(_) => continue,
            None => panic!("closed before the pong"),
        }
    }

    drop(ada.tx);
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.playing.count() != 0 {
        assert!(tokio::time::Instant::now() < deadline, "Ada is still playing");
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    let mut nobody = in_memory(state, Login::Named("Nobody".into()));
    let Some(Frame::Text(refused)) = nobody.rx.recv().await else {
        panic!("no refusal")
    };
    assert!(refused.contains("no character here is named Nobody"), "{refused}");
    assert_eq!(nobody.rx.recv().await, None);
}

/// What the server answers a GET of `path`, as JSON.
async fn get(addr: std::net::SocketAddr, path: &str) -> serde_json::Value {
    get_as(addr, path, "").await
}

/// The headers that log in as `name` with `password`, and give the shared password `shared`.
fn login(name: &str, password: &str, shared: &str) -> String {
    use base64::Engine;
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("{name}:{password}"));
    format!("Authorization: Basic {basic}\r\nwanderdelve-shared-password: {shared}\r\n")
}

/// What the server answers a GET of `path` with these headers: its JSON, or its plain text.
async fn get_as(addr: std::net::SocketAddr, path: &str, headers: &str) -> serde_json::Value {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\n{headers}Connection: close\r\n\r\n");
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    let (_, body) = reply.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap_or_else(|_| serde_json::json!(body))
}

/// Asks the server to make a character, giving its answer.
async fn create(addr: std::net::SocketAddr, new: serde_json::Value) -> serde_json::Value {
    create_as(addr, new, "").await
}

/// Asks the server to make a character with these headers, giving its answer.
async fn create_as(addr: std::net::SocketAddr, new: serde_json::Value, headers: &str) -> serde_json::Value {
    let body = new.to_string();
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = format!(
        "POST /characters HTTP/1.1\r\nHost: x\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    let (_, json) = reply.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(json).unwrap()
}

#[tokio::test]
async fn a_player_makes_characters_and_plays_one_at_a_time_by_their_name() {
    let server = start_in(KNIGHTS).await;
    let knight = serde_json::json!({"player": " Nev ", "origin": "stock-system:human", "class": "stock-system:knight", "look": {}});
    let first = create(server.addr, knight.clone()).await;
    assert_eq!(first["error"], "");
    let second = create(server.addr, knight.clone()).await;
    let (first, second) = (first["id"].as_i64().unwrap(), second["id"].as_i64().unwrap());
    assert_ne!(first, second);

    let listed = get(server.addr, "/characters?player=NEV").await;
    assert_eq!(
        listed,
        serde_json::json!([
            {"id": first, "class": "stock-system:knight", "specialization": null, "level": 1},
            {"id": second, "class": "stock-system:knight", "specialization": null, "level": 1},
        ])
    );

    let monk = create(
        server.addr,
        serde_json::json!({"player": "Nev", "origin": "stock-system:human", "class": "stock-system:monk"}),
    )
    .await;
    assert_eq!(monk["id"], 0);
    assert_eq!(monk["error"], "that origin can't take \"stock-system:monk\" here");
    let nameless = create(
        server.addr,
        serde_json::json!({"player": " ", "origin": "stock-system:human", "class": "stock-system:knight"}),
    )
    .await;
    assert_eq!(nameless["error"], "give your name");

    let play = |name: &str, id: i64| {
        format!(
            "ws://{}/play?name={name}&character={id}&version={}",
            server.addr,
            wanderdelve_protocol::PROTOCOL_VERSION
        )
    };
    let mut nev = tokio_tungstenite::connect_async(play("nev", first))
        .await
        .unwrap()
        .0;
    let welcome = next(&mut nev).await;
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["you"]["name"], "Nev");

    let mut again = tokio_tungstenite::connect_async(play("Nev", second))
        .await
        .unwrap()
        .0;
    let refused = next(&mut again).await;
    assert_eq!(refused["message"], "Nev is playing here already");

    let mut someone = tokio_tungstenite::connect_async(play("Someone", second))
        .await
        .unwrap()
        .0;
    assert_eq!(
        next(&mut someone).await["message"],
        "Someone has no such character here"
    );
}

#[tokio::test]
async fn an_open_server_lets_in_only_those_who_log_in() {
    let server = start_with(KNIGHTS, 40, |saves| {
        wanderdelve_server::auth::set_mode(saves, wanderdelve_protocol::login::Mode::Open, Some("letmein"))
            .unwrap();
    })
    .await;
    assert_eq!(get(server.addr, "/status").await["login"], "open");
    assert_eq!(
        get(server.addr, "/characters?player=Nev").await,
        "log in with your name and password"
    );

    let knight = serde_json::json!({"origin": "stock-system:human", "class": "stock-system:knight"});
    let refused = create_as(server.addr, knight.clone(), &login("Nev", "secret1", "wrong")).await;
    assert_eq!(
        refused["error"],
        "Nev is new here: give the server's password too"
    );
    let made = create_as(server.addr, knight, &login("Nev", "secret1", "letmein")).await;
    let id = made["id"].as_i64().unwrap();
    assert!(id > 0, "{made}");
    let listed = get_as(server.addr, "/characters", &login("nev", "secret1", "")).await;
    assert_eq!(listed[0]["id"], id);

    let play = |name: &str, password: &str| {
        use base64::Engine;
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let url = format!(
            "ws://{}/play?character={id}&version={}",
            server.addr,
            wanderdelve_protocol::PROTOCOL_VERSION
        );
        let mut request = url.into_client_request().unwrap();
        let basic = base64::engine::general_purpose::STANDARD.encode(format!("{name}:{password}"));
        request
            .headers_mut()
            .insert("authorization", format!("Basic {basic}").parse().unwrap());
        request
    };
    let mut wrong = tokio_tungstenite::connect_async(play("Nev", "secret2"))
        .await
        .unwrap()
        .0;
    assert_eq!(next(&mut wrong).await["message"], "that's not Nev's password");
    let mut ada = connect(server.addr, "Ada").await;
    assert_eq!(
        next(&mut ada).await["message"],
        "log in with your name and password"
    );

    let mut nev = tokio_tungstenite::connect_async(play("Nev", "secret1"))
        .await
        .unwrap()
        .0;
    let welcome = next(&mut nev).await;
    assert_eq!(welcome["you"]["name"], "Nev", "{welcome}");
}

/// What the server answers a GET of `path`: its status code and body.
async fn get_raw(addr: std::net::SocketAddr, path: &str) -> (u16, Vec<u8>) {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    conn.read_to_end(&mut reply).await.unwrap();
    let split = reply.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&reply[..split]).to_string();
    let code = head.split(' ').nth(1).unwrap().parse().unwrap();
    (code, reply[split + 4..].to_vec())
}

#[tokio::test]
async fn a_server_running_a_world_from_its_folder_hands_out_nothing() {
    let server = start_taking(KNIGHTS, 40).await;
    let status = get(server.addr, "/status").await;
    assert_eq!(status["downloads"], false);
    assert_eq!(status["world"]["release"], false);
    let hash = status["world"]["hash"].as_str().unwrap().to_string();
    let (code, _) = get_raw(server.addr, &format!("/content/{hash}")).await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn on_a_trusted_server_a_player_who_sets_a_password_needs_it_after() {
    let server = start_taking(KNIGHTS, 40).await;
    assert_eq!(
        get(server.addr, "/characters?player=Nev").await,
        serde_json::json!([])
    );
    let mine = get_as(server.addr, "/characters", &login("Nev", "secret1", "")).await;
    assert_eq!(mine, serde_json::json!([]));
    assert_eq!(
        get(server.addr, "/characters?player=Nev").await,
        "Nev has a password: log in with it"
    );
    assert_eq!(
        get_as(server.addr, "/characters", &login("Nev", "secret1", "")).await,
        serde_json::json!([])
    );
}

/// What the server answers a request: its status code and body.
async fn ask(addr: std::net::SocketAddr, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    let code = reply.split(' ').nth(1).unwrap().parse().unwrap();
    let body = reply.split_once("\r\n\r\n").unwrap().1.to_string();
    (code, body)
}

#[tokio::test]
async fn a_player_keeps_keys_for_their_character_till_it_goes_back_to_theirs() {
    let server = start_taking(KNIGHTS, 40).await;
    let made = ask(
        server.addr,
        "POST",
        "/characters",
        r#"{"player": "Nev", "origin": "stock-system:human", "class": "stock-system:knight"}"#,
    )
    .await;
    let id = serde_json::from_str::<serde_json::Value>(&made.1).unwrap()["id"]
        .as_i64()
        .unwrap();
    assert!(id > 0, "{made:?}");
    let path = format!("/characters/{id}/keys?player=Nev");
    let json = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap_or_else(|e| panic!("{e}: {s}"));
    let (code, body) = ask(server.addr, "GET", &path, "").await;
    assert_eq!(
        (code, json(&body)),
        (200, serde_json::json!({"own": false, "keys": {}}))
    );

    let own = r#"{"own": true, "keys": {"jump": "KeyF"}}"#;
    let (code, body) = ask(server.addr, "PUT", &path, own).await;
    assert_eq!((code, json(&body)), (200, json(own)));
    assert_eq!(json(&ask(server.addr, "GET", &path, "").await.1), json(own));

    let (code, _) = ask(
        server.addr,
        "PUT",
        &path,
        r#"{"own": false, "keys": {"jump": "KeyF"}}"#,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(json(&ask(server.addr, "GET", &path, "").await.1)["own"], false);

    // Only its player may.
    let (code, body) = ask(
        server.addr,
        "PUT",
        &format!("/characters/{id}/keys?player=Sam"),
        own,
    )
    .await;
    assert_eq!((code, body.as_str()), (404, "Sam has no such character here"));
    let (code, _) = ask(server.addr, "GET", "/characters/1/keys?player=Nev", "").await;
    assert_eq!(code, 404, "Ada's isn't Nev's");
}

#[tokio::test]
async fn a_player_files_problem_reports_up_to_a_limit_an_hour() {
    let server = start_taking(KNIGHTS, 40).await;
    let report =
        r#"{"kind": "bug", "note": "fell through", "place": "main 1 2 3", "screenshot": "/9j/anBlZw=="}"#;
    let json = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap_or_else(|e| panic!("{e}: {s}"));
    let (code, body) = ask(server.addr, "POST", "/reports?player=Nev", report).await;
    assert_eq!(code, 200, "{body}");
    assert!(json(&body)["id"].as_i64().unwrap() > 0);

    let (code, body) = ask(server.addr, "POST", "/reports?player=Nev", r#"{"kind": "bug"}"#).await;
    assert_eq!((code, body.as_str()), (422, "say what went wrong"));

    for _ in 1..wanderdelve_server::reports::PER_HOUR {
        assert_eq!(
            ask(server.addr, "POST", "/reports?player=Nev", report).await.0,
            200
        );
    }
    let (code, body) = ask(server.addr, "POST", "/reports?player=Nev", report).await;
    assert_eq!(code, 429);
    assert!(body.contains("this hour"), "{body}");
    // Another player isn't held up.
    assert_eq!(
        ask(server.addr, "POST", "/reports?player=Ada", report).await.0,
        200
    );
}

#[tokio::test]
async fn a_stopped_game_says_so_and_refuses_all_but_its_status() {
    let server = start().await;
    assert_eq!(get(server.addr, "/status").await["state"], "running");
    server.server.stop_game().await;
    assert_eq!(get(server.addr, "/status").await["state"], "stopped");
    assert_eq!(get(server.addr, "/status").await["players"], 0);
    assert_eq!(
        get(server.addr, "/characters?name=ada").await,
        "the Game is stopped"
    );
    assert_eq!(get(server.addr, "/up").await, "ok");
    server.stop.send(()).unwrap();
    server.task.await.unwrap().unwrap();
}

/// The next message that isn't one of the steady stream play sends.
async fn next_of(ws: &mut Ws, kinds: &[&str]) -> serde_json::Value {
    loop {
        let m = next(ws).await;
        if kinds.contains(&m["type"].as_str().unwrap_or("")) {
            return m;
        }
    }
}

#[tokio::test]
async fn stopping_warns_those_playing_lets_no_one_new_in_then_sends_them_off() {
    let server = start().await;
    let mut ada = connect(server.addr, "ada").await;
    assert_eq!(next(&mut ada).await["type"], "welcome");
    let stopping = tokio::spawn({
        let s = server.server.clone();
        async move { s.stop_in(1).await }
    });
    let warned = next_of(&mut ada, &["restarting"]).await;
    assert_eq!(warned["in"], 1);
    assert_eq!(get(server.addr, "/status").await["state"], "stopping");
    assert_eq!(
        get(server.addr, "/characters?name=bob").await,
        "the Game is stopping"
    );
    // Sent off with no reason given, so play tries to enter again till the Game's back.
    assert_eq!(
        next_of(&mut ada, &["error", "<closed>"]).await["type"],
        "<closed>"
    );
    stopping.await.unwrap().unwrap();
    assert_eq!(get(server.addr, "/status").await["state"], "stopped");
    assert_eq!(
        server.server.stop_in(1).await.unwrap_err(),
        "the Game is stopped",
        "a stopped Game can't stop"
    );
    server.stop.send(()).unwrap();
    server.task.await.unwrap().unwrap();
}

/// What starts a Game again for a test: the plain World afresh, on a save file in `dir`, taking
/// `game`'s lock; or, once `broken`, failing.
fn starter(
    dir: &std::path::Path,
    game: &wanderdelve_game::Game,
    broken: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> wanderdelve_server::server::Starter {
    let (saves, game) = (dir.join("again.sqlite"), game.clone());
    let (keep, world) = support::package_world(PLAIN, &["main"], &[]);
    let keep = std::sync::Mutex::new(keep);
    std::sync::Arc::new(move || {
        let _world_dir = keep.lock().unwrap();
        if broken.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("its World doesn't read".into());
        }
        let lock = game.lock().map_err(|e| e.to_string())?;
        let saves = wanderdelve_saves::Saves::open(&saves).map_err(|e| e.to_string())?;
        let about = wanderdelve_server::status::About::of(&world, "again");
        let state =
            wanderdelve_server::AppState::start_about(world.clone(), saves, &Default::default(), about);
        Ok((state, lock))
    })
}

#[tokio::test]
async fn a_game_lets_go_of_its_lock_as_it_stops_and_takes_it_again_as_it_starts() {
    let dir = tempfile::tempdir().unwrap();
    support::game_in(dir.path(), "mine", "Mine");
    let game = wanderdelve_game::Game::read(&dir.path().join("games/mine")).unwrap();
    let broken = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let running = start().await;
    let server = wanderdelve_server::server::Server::of_game(
        running.state.clone(),
        game.lock().unwrap(),
        starter(dir.path(), &game, broken.clone()),
    );
    assert!(game.is_running() && server.holds_lock());
    assert_eq!(server.start().await.unwrap_err(), "the Game is running");
    server.stop_in(5).await.unwrap();
    assert!(
        !game.is_running() && !server.holds_lock(),
        "no one playing, so at once"
    );

    // Manage holding the lock keeps it from starting, and it says so.
    let managing = game.lock().unwrap();
    assert!(server.start().await.unwrap_err().contains("running"));
    assert_eq!(server.state(), wanderdelve_protocol::status::GameState::Stopped);
    drop(managing);
    broken.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(server.start().await.unwrap_err(), "its World doesn't read");
    assert_eq!(server.why(), "its World doesn't read");

    broken.store(false, std::sync::atomic::Ordering::Relaxed);
    server.start().await.unwrap();
    assert_eq!(server.state(), wanderdelve_protocol::status::GameState::Running);
    assert!(game.is_running() && server.holds_lock() && server.why().is_empty());
    assert_eq!(server.status().game, "again", "the Game as it starts again");
    server.stop_game().await;
}

/// What the admin routes at `addr` answer `method path` with `auth` as its Authorization: the
/// status code and body.
async fn admin(addr: std::net::SocketAddr, method: &str, path: &str, auth: &str) -> (u16, serde_json::Value) {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    let code = reply[9..12].parse().unwrap();
    let (_, body) = reply.split_once("\r\n\r\n").unwrap();
    (
        code,
        serde_json::from_str(body).unwrap_or_else(|_| serde_json::json!(body)),
    )
}

/// Asks the admin routes the Game's state till it's `state`.
async fn until_state(addr: std::net::SocketAddr, auth: &str, state: &str) {
    for _ in 0..200 {
        if admin(addr, "GET", "/admin/state", auth).await.1["state"] == state {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("never {state}");
}

#[tokio::test]
async fn the_admin_routes_take_the_games_token_and_stop_and_start_it() {
    let dir = tempfile::tempdir().unwrap();
    support::game_in(dir.path(), "mine", "Mine");
    let folder = dir.path().join("games/mine");
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let running = start().await;
    let server = wanderdelve_server::server::Server::of_game(
        running.state.clone(),
        game.lock().unwrap(),
        starter(dir.path(), &game, Default::default()),
    );
    let serving = wanderdelve_server::admin::serve(server.clone(), &folder)
        .await
        .unwrap();
    let file = wanderdelve_server::admin::AdminFile::read(&folder).unwrap();
    assert_eq!(file.port, serving.addr.port());
    assert!(serving.addr.ip().is_loopback());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(folder.join("admin.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "its owner's alone");
    }
    let bearer = format!("Bearer {}", file.token);
    let (addr, token) = (serving.addr, bearer.as_str());

    assert_eq!(admin(addr, "GET", "/admin/state", "Bearer wrong").await.0, 401);
    let (code, shown) = admin(addr, "GET", "/admin/state", token).await;
    assert_eq!((code, shown["state"].as_str()), (200, Some("running")));
    let (code, shown) = admin(addr, "POST", "/admin/stop?in=0", token).await;
    assert_eq!(code, 202);
    assert_ne!(shown["state"], "running");
    until_state(addr, token, "stopped").await;
    assert!(!game.is_running());
    let (code, why) = admin(addr, "POST", "/admin/stop", token).await;
    assert_eq!((code, why.as_str()), (409, Some("the Game is stopped")));

    let (code, shown) = admin(addr, "POST", "/admin/start", token).await;
    assert_eq!(code, 202);
    assert!(
        ["starting", "running"].contains(&shown["state"].as_str().unwrap()),
        "{shown}"
    );
    until_state(addr, token, "running").await;
    assert!(game.is_running());

    drop(serving);
    assert!(
        wanderdelve_server::admin::AdminFile::read(&folder).is_err(),
        "gone with the server"
    );
    server.stop_game().await;
}

/// The Authorization that logs in as `name` with `password`.
fn basic(name: &str, password: &str) -> String {
    use base64::Engine;
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("{name}:{password}"));
    format!("Basic {basic}")
}

/// A Game, Mine, in `dir`, with Nev its admin, whose password is secret1, served with admin
/// logins: the address, the server, the Game, and the server the test plays on.
async fn admins_game(
    dir: &std::path::Path,
) -> (
    std::net::SocketAddr,
    wanderdelve_server::server::Server,
    wanderdelve_game::Game,
    Server,
) {
    admins_game_at(dir, Some("play.example.com:443")).await
}

/// As `admins_game`, its server reached by friends at `address`.
async fn admins_game_at(
    dir: &std::path::Path,
    address: Option<&str>,
) -> (
    std::net::SocketAddr,
    wanderdelve_server::server::Server,
    wanderdelve_game::Game,
    Server,
) {
    support::game_in(dir, "mine", "Mine");
    let folder = dir.join("games/mine");
    wanderdelve_server::manage::make_admin(&folder, "Nev", Some("secret1")).unwrap();
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let running = start().await;
    let server = wanderdelve_server::server::Server::of_game(
        running.state.clone(),
        game.lock().unwrap(),
        starter(dir, &game, Default::default()),
    )
    .in_game(folder, dir.join("packages"))
    .with_admin_logins()
    .reached_at(address.map(str::to_string));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(wanderdelve_server::serve_until(
        listener,
        server.clone(),
        std::future::pending(),
    ));
    (addr, server, game, running)
}

#[tokio::test]
async fn an_admin_logs_in_on_the_servers_own_port_to_stop_and_start_its_game() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, server, game, running) = admins_game(dir.path()).await;
    assert_eq!(
        admin(running.addr, "GET", "/admin/state", &basic("Nev", "secret1"))
            .await
            .0,
        404,
        "a server without admin logins has no admin routes on its port"
    );

    assert_eq!(admin(addr, "GET", "/admin/state", "").await.0, 401);
    let (code, why) = admin(addr, "GET", "/admin/state", &basic("Nev", "wrong1")).await;
    assert_eq!(
        (code, why.as_str()),
        (401, Some("that isn't an admin's name and password"))
    );
    let nev = basic("nev", "secret1");
    let (code, shown) = admin(addr, "GET", "/admin/state", &nev).await;
    assert_eq!((code, shown["state"].as_str()), (200, Some("running")));
    assert_eq!(get(addr, "/status").await["state"], "running", "it plays as ever");

    assert_eq!(admin(addr, "POST", "/admin/stop?in=0", &nev).await.0, 202);
    until_state(addr, &nev, "stopped").await;
    assert!(!game.is_running(), "logging in doesn't hold the Game");
    assert_eq!(admin(addr, "POST", "/admin/start", &nev).await.0, 202);
    until_state(addr, &nev, "running").await;

    // Failing again and again, a name waits, even with the right password.
    for _ in 0..wanderdelve_server::admin::FAILS_FREE {
        assert_eq!(
            admin(addr, "GET", "/admin/state", &basic("Nev", "guess")).await.0,
            401
        );
    }
    let (code, why) = admin(addr, "GET", "/admin/state", &nev).await;
    assert_eq!(code, 429);
    assert!(
        why.as_str().unwrap().starts_with("too many failed logins as nev"),
        "{why}"
    );
    server.stop_game().await;
}

#[tokio::test]
async fn an_admin_manages_the_stopped_game_as_manage_does_one_on_its_machine() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, server, _game, _running) = admins_game(dir.path()).await;
    let folder = dir.path().join("games/mine");
    let nev = basic("Nev", "secret1");

    let (code, shown) = admin(addr, "GET", "/admin/game", &nev).await;
    assert_eq!((code, shown["name"].as_str()), (200, Some("Mine")));
    assert_eq!(shown["world"], "small");
    assert_eq!(shown["packages"][0][1], true, "installed: {shown}");
    let (code, why) = admin(addr, "GET", "/admin/users", &nev).await;
    assert_eq!(code, 409, "not while it's running: {why}");

    server.stop_in(0).await.unwrap();
    support::players_in(&folder, &[("Ada", "stock-system:knight")]);
    let (code, users) = admin(addr, "GET", "/admin/users", &nev).await;
    assert_eq!((code, users["mode"].as_str()), (200, Some("trusted")));
    let names: Vec<&str> = users["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Ada", "Nev"]);
    let ada = users["players"][0]["id"].as_i64().unwrap();
    let me = users["players"][1]["id"].as_i64().unwrap();
    let (code, characters) = admin(addr, "GET", &format!("/admin/players/{ada}/characters"), &nev).await;
    assert_eq!(
        (code, characters[0]["class"].as_str()),
        (200, Some("stock-system:knight"))
    );

    let ban = serde_json::json!({"ban": ada}).to_string();
    assert_eq!(admin_with(addr, "POST", "/admin/change", &nev, &ban).await.0, 200);
    let users = admin(addr, "GET", "/admin/users", &nev).await.1;
    assert!(users["players"][0]["banned_at"].is_string(), "{users}");
    let unadmin = serde_json::json!({"unadmin": me}).to_string();
    let (code, why) = admin_with(addr, "POST", "/admin/change", &nev, &unadmin).await;
    assert_eq!(
        (code, why.as_str()),
        (
            409,
            Some("you can't stop being an admin while you're managing the Game")
        )
    );
    let (code, reports) = admin(addr, "GET", "/admin/reports", &nev).await;
    assert_eq!((code, reports), (200, serde_json::json!([])));
    assert_eq!(
        admin(addr, "GET", "/admin/reports/1/screenshot", &nev).await.0,
        404
    );

    // A player who knows their password hears they aren't an admin, and isn't made to wait.
    wanderdelve_server::manage::change(&folder, &wanderdelve_server::manage::Change::Unban(ada)).unwrap();
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    wanderdelve_server::auth::set_password(
        &wanderdelve_saves::Saves::open(game.save()).unwrap(),
        "Ada",
        "secret2",
    )
    .unwrap();
    for _ in 0..=wanderdelve_server::admin::FAILS_FREE {
        let (code, why) = admin(addr, "GET", "/admin/state", &basic("Ada", "secret2")).await;
        assert_eq!(
            (code, why.as_str()),
            (403, Some("Ada isn't an admin of this Game"))
        );
    }
    server.stop_game().await;
}

/// What the admin routes at `addr` answer `method path` with `auth`, sending JSON `body`.
async fn admin_with(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    auth: &str,
    body: &str,
) -> (u16, serde_json::Value) {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    let code = reply[9..12].parse().unwrap();
    let (_, body) = reply.split_once("\r\n\r\n").unwrap();
    (
        code,
        serde_json::from_str(body).unwrap_or_else(|_| serde_json::json!(body)),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_game_command_says_stops_and_starts_a_game_its_server_runs() {
    use wanderdelve_server::cli::{GameAction, GameArgs, Root};
    let dir = tempfile::tempdir().unwrap();
    support::game_in(dir.path(), "mine", "Mine");
    let root = dir.path().to_path_buf();
    let run = move |action: GameAction| {
        let args = GameArgs {
            root: Root { root: root.clone() },
            action,
        };
        tokio::task::spawn_blocking(move || wanderdelve_server::manage_cli::game(&args))
    };
    let said = run(GameAction::State { game: "mine".into() }).await.unwrap();
    assert!(said.unwrap_err().starts_with("no server is running this Game"));

    let folder = dir.path().join("games/mine");
    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let running = start().await;
    let server = wanderdelve_server::server::Server::of_game(
        running.state.clone(),
        game.lock().unwrap(),
        starter(dir.path(), &game, Default::default()),
    );
    let _serving = wanderdelve_server::admin::serve(server.clone(), &folder)
        .await
        .unwrap();
    let said = run(GameAction::State { game: "mine".into() }).await.unwrap();
    assert_eq!(said.unwrap(), "It's running, with 0 playing.");
    let said = run(GameAction::Stop {
        game: "mine".into(),
        secs: 0,
    })
    .await
    .unwrap();
    assert_eq!(said.unwrap(), "It's stopped.");
    let said = run(GameAction::Start { game: "mine".into() }).await.unwrap();
    assert_eq!(said.unwrap(), "It's running, with 0 playing.");
    let said = run(GameAction::Start { game: "mine".into() }).await.unwrap();
    assert_eq!(said.unwrap_err(), "the Game is running");
    server.stop_game().await;
}

/// Sends `body` to the admin routes as raw bytes.
async fn admin_bytes(addr: std::net::SocketAddr, path: &str, auth: &str, body: &[u8]) -> (u16, String) {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    conn.write_all(head.as_bytes()).await.unwrap();
    conn.write_all(body).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    let code = reply[9..12].parse().unwrap();
    (code, reply.split_once("\r\n\r\n").unwrap().1.to_string())
}

#[tokio::test]
async fn an_admin_supplies_a_stopped_games_missing_package_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, server, game, _running) = admins_game(dir.path()).await;
    let nev = basic("Nev", "secret1");
    let world = dir
        .path()
        .join("packages")
        .join(game.world_pin().unwrap().file_name());
    let zip = std::fs::read(&world).unwrap();
    let mut writable = std::fs::metadata(&world).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&world, writable).unwrap();
    std::fs::remove_file(&world).unwrap();

    let (code, why) = admin_bytes(addr, "/admin/packages", &nev, &zip).await;
    assert_eq!(code, 409, "not while it's running: {why}");
    server.stop_in(0).await.unwrap();
    let junk = vec![7u8; 3 << 20];
    let (code, why) = admin_bytes(addr, "/admin/packages", &nev, &junk).await;
    assert_eq!(
        code, 409,
        "past axum's usual 2 MB, and refused for what it is: {why}"
    );
    assert!(why.contains("isn't one of the packages"), "{why}");
    // A login that's refused is answered before the body's read, and the connection closed, so
    // a big body might reset it before the answer's read: a small one shows the refusal.
    let (code, _) = admin_bytes(addr, "/admin/packages", "Basic eA==", b"x").await;
    assert_eq!(code, 401, "only an admin");

    let (code, why) = admin_bytes(addr, "/admin/packages", &nev, &zip).await;
    assert_eq!(code, 200, "{why}");
    assert!(world.is_file());
    let (_, shown) = admin(addr, "GET", "/admin/game", &nev).await;
    assert_eq!(shown["packages"][0][1], true, "installed: {shown}");
}

#[tokio::test]
async fn an_admin_makes_an_invite_whose_link_says_where_the_server_is() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, server, _game, _running) = admins_game(dir.path()).await;
    let nev = basic("Nev", "secret1");
    let (code, why) = admin(addr, "POST", "/admin/invites", &nev).await;
    assert_eq!(code, 409, "not while it's running: {why}");

    server.stop_in(0).await.unwrap();
    let folder = dir.path().join("games/mine");
    wanderdelve_server::manage::change(&folder, &wanderdelve_server::manage::Change::ByInvite).unwrap();
    let (code, made) = admin(addr, "POST", "/admin/invites", &nev).await;
    assert_eq!(code, 200, "{made}");
    let link = made["link"].as_str().unwrap();
    let rest = link
        .strip_prefix("wanderdelve://play.example.com:443/invite/")
        .expect(link);
    let (invite, fingerprint) = rest.split_once("?fingerprint=").unwrap();
    assert!(!fingerprint.is_empty());

    let game = wanderdelve_game::Game::read(&folder).unwrap();
    let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
    let ada = wanderdelve_protocol::login::Credentials {
        name: "Ada".into(),
        password: invite.into(),
        ..Default::default()
    };
    wanderdelve_server::auth::log_in(&saves, &ada).expect("the link's code lets a friend in");
}

#[tokio::test]
async fn a_server_not_told_its_hostname_makes_no_invites() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, server, _game, _running) = admins_game_at(dir.path(), None).await;
    server.stop_in(0).await.unwrap();
    let (code, why) = admin(addr, "POST", "/admin/invites", &basic("Nev", "secret1")).await;
    assert_eq!(code, 409);
    assert!(why.as_str().unwrap().contains("--hostname"), "{why}");
}
