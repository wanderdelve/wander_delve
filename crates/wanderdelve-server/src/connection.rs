//! A player's WebSocket (`GET /play?name=`): finds its character in the save file, enters it into
//! the game, then hands the game what the client says and writes out what the game sends, pinging
//! to keep the connection alive. Logins are by name alone for now (plans/native-server.md).

use axum::extract::ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::timeout;
use wanderdelve_protocol::messages::{ClientMessage, ErrorFromServer, ServerMessage};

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
}

pub async fn play(
    ws: WebSocketUpgrade,
    Query(q): Query<PlayQuery>,
    State(state): State<AppState>,
) -> Response {
    ws.max_message_size(READ_LIMIT)
        .on_upgrade(move |socket| connection(socket, q.name, state))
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
    let (out, rx) = mpsc::channel(SEND_QUEUE);
    let session = match state.game.enter(character, out).await {
        Ok(s) => s,
        Err(why) => {
            tracing::warn!(character = id, %why, "couldn't enter");
            return refuse(socket, &why).await;
        }
    };
    tracing::info!(character = id, "entered");

    let (sink, mut stream) = socket.split();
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
async fn refuse(mut socket: WebSocket, why: &str) {
    if let Ok(text) = serde_json::to_string(&ServerMessage::Error(ErrorFromServer { message: why.into() })) {
        let _ = timeout(WRITE_WAIT, socket.send(Message::Text(Utf8Bytes::from(text)))).await;
    }
    let _ = timeout(WRITE_WAIT, socket.close()).await;
}
