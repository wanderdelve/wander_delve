//! A player's WebSocket (`GET /play?name=`): finds its character in the save file, enters it into
//! the game, then hands the game what the client says and writes out what the game sends, pinging
//! to keep the connection alive. Logins are by name alone for now (plans/native-server.md). A
//! client on another protocol version (`&version=`) is refused, told which this server runs; one
//! that doesn't say, as the browser client doesn't, is let in.

use axum::extract::ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::timeout;
use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::messages::{ClientMessage, ErrorFromServer, PickClassFromServer, ServerMessage};
use wanderdelve_protocol::rails::Character;
use wanderdelve_world::World;

use crate::AppState;
use crate::game::{Event, Out, SEND_QUEUE};

/// The most a client's message may hold.
pub const READ_LIMIT: usize = 4096;
/// A client sends a heartbeat at least every second; one silent this long is gone.
pub const READ_WAIT: Duration = Duration::from_secs(30);
pub const WRITE_WAIT: Duration = Duration::from_secs(10);
pub const PING_PERIOD: Duration = Duration::from_secs(20);

#[derive(Deserialize)]
pub struct PlayQuery {
    #[serde(default)]
    name: String,
    /// The protocol version the client speaks.
    version: Option<u32>,
}

pub async fn play(
    ws: WebSocketUpgrade,
    Query(q): Query<PlayQuery>,
    State(state): State<AppState>,
) -> Response {
    ws.max_message_size(READ_LIMIT)
        .on_upgrade(move |socket| async move {
            match q.version {
                Some(v) if v != PROTOCOL_VERSION => refuse(socket, &other_version(v)).await,
                _ => connection(socket, q.name, state).await,
            }
        })
}

/// Why a client on another protocol version can't play here.
pub fn other_version(theirs: u32) -> String {
    format!(
        "this server runs version {} (protocol {PROTOCOL_VERSION}), and yours speaks protocol {theirs}",
        env!("CARGO_PKG_VERSION")
    )
}

async fn connection(socket: WebSocket, name: String, state: AppState) {
    let name = name.trim().to_string();
    let character = match state.saver.by_name(&name).await {
        Ok(Some(c)) => c,
        Ok(None) if name.is_empty() => return refuse(socket, "give a name to play as").await,
        Ok(None) => return refuse(socket, &format!("no character here is named {name}")).await,
        Err(e) => return refuse(socket, &format!("couldn't find your character: {e}")).await,
    };
    let id = character.id;
    let mut character = character;
    let (mut sink, mut stream) = socket.split();
    let classes = classes_to_pick(&state.world, &character);
    if !classes.is_empty() {
        match pick_class(&mut sink, &mut stream, &state, &character, classes).await {
            Ok(Some(class)) => character.class = Some(class),
            Ok(None) => return, // it left without choosing
            Err(why) => return refuse_split(sink, &why).await,
        }
    }
    let Some(seat) = state.playing.sit(state.about.max_players) else {
        let max = state.about.max_players;
        return refuse_split(sink, &format!("the server is full: {max} of {max} are playing")).await;
    };
    let (out, rx) = mpsc::channel(SEND_QUEUE);
    let session = match state.game.enter(character, out).await {
        Ok(s) => s,
        Err(why) => {
            tracing::warn!(character = id, %why, "couldn't enter");
            return refuse_split(sink, &why).await;
        }
    };
    tracing::info!(character = id, "entered");

    let writer = tokio::spawn(write(sink, rx));
    loop {
        let raw = match timeout(READ_WAIT, stream.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => t,
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) | Err(_) => break,
            Ok(Some(Ok(_))) => continue, // pings, pongs and binary frames
        };
        match serde_json::from_str::<ClientMessage>(&raw) {
            Ok(message) => {
                if !state.game.send(Event::Message { id, session, message }) {
                    break;
                }
            }
            Err(_) => {
                state.game.send(Event::Drop {
                    id,
                    session,
                    why: "bad message".into(),
                });
                break;
            }
        }
    }
    state.game.send(Event::Leave { id, session });
    drop(seat);
    // The game lets go of the player's outbox as it leaves, which ends the writer.
    let _ = timeout(WRITE_WAIT, writer).await;
    tracing::info!(character = id, "left");
}

/// Writes what the game sends, and pings, till the game's done with the player or the client can't
/// be reached.
async fn write(mut sink: futures_util::stream::SplitSink<WebSocket, Message>, mut rx: mpsc::Receiver<Out>) {
    let mut ping = tokio::time::interval(PING_PERIOD);
    ping.tick().await;
    loop {
        tokio::select! {
            m = rx.recv() => match m {
                Some(Out::Text(t)) => {
                    if !matches!(timeout(WRITE_WAIT, sink.send(Message::Text(t.into()))).await, Ok(Ok(()))) {
                        return;
                    }
                }
                Some(Out::Close(last)) => {
                    if let Some(last) = last {
                        let _ = timeout(WRITE_WAIT, sink.send(Message::Text(last.into()))).await;
                    }
                    let _ = timeout(WRITE_WAIT, sink.close()).await;
                    return;
                }
                None => {
                    let _ = timeout(WRITE_WAIT, sink.close()).await;
                    return;
                }
            },
            _ = ping.tick() => {
                if !matches!(timeout(WRITE_WAIT, sink.send(Message::Ping(Default::default()))).await, Ok(Ok(()))) {
                    return;
                }
            }
        }
    }
}

/// Tells the client why it can't play, and closes.
type Sink = futures_util::stream::SplitSink<WebSocket, Message>;
type Stream = futures_util::stream::SplitStream<WebSocket>;

/// The ids of the classes a character entering has to choose from: none if it has a class the
/// world still has, or the world has no classes. Only those its origin allows here.
pub fn classes_to_pick(world: &World, c: &Character) -> Vec<String> {
    if c.class.as_deref().is_some_and(|id| world.class(id).is_some()) {
        return Vec::new();
    }
    let origin = c.origin.clone().unwrap_or_default();
    world
        .classes
        .iter()
        .filter(|k| world.allows(&origin, &k.id))
        .map(|k| k.id.clone())
        .collect()
}

/// Asks a character with no class here to choose one, waits for the answer, and keeps it. The
/// client sends heartbeats while its player makes up their mind; everything else waits. None if
/// it leaves without choosing.
async fn pick_class(
    sink: &mut Sink,
    stream: &mut Stream,
    state: &AppState,
    c: &Character,
    classes: Vec<String>,
) -> Result<Option<String>, String> {
    let ask = ServerMessage::PickClass(PickClassFromServer { classes });
    let text = serde_json::to_string(&ask).map_err(|e| e.to_string())?;
    if !matches!(
        timeout(WRITE_WAIT, sink.send(Message::Text(Utf8Bytes::from(text)))).await,
        Ok(Ok(()))
    ) {
        return Ok(None);
    }
    loop {
        let raw = match timeout(READ_WAIT, stream.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => t,
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) | Err(_) => return Ok(None),
            Ok(Some(Ok(_))) => continue,
        };
        let Ok(ClientMessage::Pick(m)) = serde_json::from_str::<ClientMessage>(&raw) else {
            continue;
        };
        if state.world.class(&m.class).is_none() {
            return Err(format!("this world has no class \"{}\"", m.class));
        }
        if !state.world.allows(c.origin.as_deref().unwrap_or(""), &m.class) {
            return Err(format!("your character's origin can't take \"{}\" here", m.class));
        }
        state.saver.save_class(c.id, m.class.clone());
        return Ok(Some(m.class));
    }
}

/// Tells a client why it can't play, and closes its connection.
async fn refuse_split(mut sink: Sink, why: &str) {
    if let Ok(text) = serde_json::to_string(&ServerMessage::Error(ErrorFromServer { message: why.into() })) {
        let _ = timeout(WRITE_WAIT, sink.send(Message::Text(Utf8Bytes::from(text)))).await;
    }
    let _ = timeout(WRITE_WAIT, sink.close()).await;
}

async fn refuse(mut socket: WebSocket, why: &str) {
    if let Ok(text) = serde_json::to_string(&ServerMessage::Error(ErrorFromServer { message: why.into() })) {
        let _ = timeout(WRITE_WAIT, socket.send(Message::Text(Utf8Bytes::from(text)))).await;
    }
    let _ = timeout(WRITE_WAIT, socket.close()).await;
}
