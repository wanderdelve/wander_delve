//! A player's WebSocket (`GET /play?name=`): finds its character in the save file, enters it into
//! the game, then hands the game what the client says and writes out what the game sends, pinging
//! to keep the connection alive. Logins are by name alone for now (plans/native-server.md). A
//! client on another protocol version (`&version=`) is refused, told which this server runs; one
//! that doesn't say, as the browser client doesn't, is let in.
//!
//! The play itself runs over [`Frame`]s, so the app's own server plays the same over channels in
//! memory ([`in_memory`]).

use axum::extract::Query;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::HeaderMap;
use axum::response::Response;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use serde::Deserialize;
use std::collections::HashSet;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::timeout;
use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::login::{Credentials, Mode};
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
    /// The character to play, the player `name`'s. Without it, `name` is the character's.
    character: Option<i64>,
    /// The protocol version the client speaks.
    version: Option<u32>,
}

/// Who a client plays as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// The character with this name, as the browser client asks.
    Named(String),
    /// A player's character, by its id, as the app asks. It goes by its player's name, and a
    /// player plays one character at a time.
    Player { name: String, character: i64 },
}

impl PlayQuery {
    fn login(&self) -> Login {
        match self.character {
            Some(character) => Login::Player {
                name: self.name.clone(),
                character,
            },
            None => Login::Named(self.name.clone()),
        }
    }
}

pub async fn play(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Query(q): Query<PlayQuery>,
    state: AppState,
) -> Response {
    let gate = Gate::Socket(crate::auth::credentials(&headers));
    ws.max_message_size(READ_LIMIT)
        .on_upgrade(move |socket| async move {
            let (sink, stream) = frames(socket);
            play_over(sink, stream, q.login(), q.version, gate, state).await
        })
}

/// What vouches for a client.
#[derive(Debug, Clone)]
pub enum Gate {
    /// It's the app the server runs in, playing alone.
    Inside,
    /// It's come over the network, with the login it gave, if it gave one.
    Socket(Option<Credentials>),
}

/// Who a client plays as, once its login's checked as the server's mode says.
async fn vouch(state: &AppState, gate: Gate, login: Login) -> Result<Login, String> {
    let Gate::Socket(given) = gate else {
        return Ok(login);
    };
    match login {
        Login::Player { name, character } => Ok(Login::Player {
            name: state.player(given, &name).await?,
            character,
        }),
        // The browser client plays a character by its name, with no player to check.
        Login::Named(_) if given.is_none() && state.about.login == Mode::Trusted => Ok(login),
        Login::Named(_) if given.is_none() => Err("log in with your name and password".into()),
        Login::Named(_) => Err("pick one of your characters to play".into()),
    }
}

/// What passes between a client and the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Text(String),
    /// Something that only keeps the connection alive, such as a ping.
    Ping,
}

/// Where the server writes frames to a client.
pub type FrameSink = Pin<Box<dyn Sink<Frame, Error = ()> + Send>>;
/// What the server reads from a client, ending as the client goes.
pub type FrameStream = Pin<Box<dyn Stream<Item = Frame> + Send>>;

/// A WebSocket as frames.
fn frames(socket: WebSocket) -> (FrameSink, FrameStream) {
    let (sink, stream) = socket.split();
    let sink = sink.sink_map_err(|_| ()).with(|frame: Frame| async move {
        Ok::<_, ()>(match frame {
            Frame::Text(t) => Message::Text(t.into()),
            Frame::Ping => Message::Ping(Default::default()),
        })
    });
    let stream = stream
        .take_while(|m| std::future::ready(matches!(m, Ok(m) if !matches!(m, Message::Close(_)))))
        .map(|m| match m {
            Ok(Message::Text(t)) => Frame::Text(t.to_string()),
            _ => Frame::Ping,
        });
    (Box::pin(sink), Box::pin(stream))
}

/// A client's end of a connection in memory: what it sends the server, and what it hears.
pub struct Client {
    pub tx: mpsc::Sender<Frame>,
    pub rx: mpsc::Receiver<Frame>,
}

/// Plays as `login` over channels in memory, as the app's own server does. The play runs on the
/// current tokio runtime till the client drops its end.
pub fn in_memory(state: AppState, login: Login) -> Client {
    let (to_server, from_client) = mpsc::channel::<Frame>(SEND_QUEUE);
    let (to_client, from_server) = mpsc::channel::<Frame>(SEND_QUEUE);
    let sink = futures_util::sink::unfold(to_client, |tx, frame: Frame| async move {
        tx.send(frame).await.map_err(|_| ())?;
        Ok::<_, ()>(tx)
    });
    let stream = futures_util::stream::unfold(from_client, |mut rx| async move {
        rx.recv().await.map(|frame| (frame, rx))
    });
    tokio::spawn(play_over(
        Box::pin(sink),
        Box::pin(stream),
        login,
        Some(PROTOCOL_VERSION),
        Gate::Inside,
        state,
    ));
    Client {
        tx: to_server,
        rx: from_server,
    }
}

/// Plays a client over frames: checks its version, finds its character, and plays it till the
/// client goes.
pub async fn play_over(
    mut sink: FrameSink,
    stream: FrameStream,
    login: Login,
    version: Option<u32>,
    gate: Gate,
    state: AppState,
) {
    match version {
        Some(v) if v != PROTOCOL_VERSION => refuse(&mut sink, &other_version(v)).await,
        _ => connection(sink, stream, login, gate, state).await,
    }
}

/// The players with a character in play, by id.
#[derive(Clone, Default)]
pub struct Online(Arc<Mutex<HashSet<i64>>>);

impl Online {
    /// Marks a player as playing, till the claim drops, unless they're playing already.
    pub fn claim(&self, player: i64) -> Option<Claim> {
        let mut online = self.0.lock().unwrap_or_else(|e| e.into_inner());
        online.insert(player).then(|| Claim {
            online: self.clone(),
            player,
        })
    }
}

/// A player playing, till it drops.
pub struct Claim {
    online: Online,
    player: i64,
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut online = self.online.0.lock().unwrap_or_else(|e| e.into_inner());
        online.remove(&self.player);
    }
}

/// Why a client on another protocol version can't play here.
pub fn other_version(theirs: u32) -> String {
    format!(
        "this server runs version {} (protocol {PROTOCOL_VERSION}), and yours speaks protocol {theirs}",
        env!("CARGO_PKG_VERSION")
    )
}

async fn connection(mut sink: FrameSink, mut stream: FrameStream, login: Login, gate: Gate, state: AppState) {
    // The app's own client may say nothing for as long as its game's paused. It can't be lost, since
    // its end closes as the app lets go of it.
    let patience = (!matches!(gate, Gate::Inside)).then_some(READ_WAIT);
    let login = match vouch(&state, gate, login).await {
        Ok(login) => login,
        Err(why) => return refuse(&mut sink, &why).await,
    };
    let found = match &login {
        Login::Named(name) => state.saver.by_name(name.trim()).await,
        Login::Player { name, character } => state.saver.to_play(name, *character).await,
    };
    let character = match (found, &login) {
        (Ok(Some(c)), _) => c,
        (Ok(None), Login::Named(name) | Login::Player { name, .. }) if name.trim().is_empty() => {
            return refuse(&mut sink, "give a name to play as").await;
        }
        (Ok(None), Login::Named(name)) => {
            return refuse(&mut sink, &format!("no character here is named {}", name.trim())).await;
        }
        (Ok(None), Login::Player { name, .. }) => {
            return refuse(&mut sink, &format!("{} has no such character here", name.trim())).await;
        }
        (Err(e), _) => return refuse(&mut sink, &format!("couldn't find your character: {e}")).await,
    };
    // A player plays one character at a time, since it goes by their name.
    let claim = match login {
        Login::Player { .. } => match state.online.claim(character.user_id) {
            Some(claim) => Some(claim),
            None => {
                let why = format!("{} is playing here already", character.name);
                return refuse(&mut sink, &why).await;
            }
        },
        Login::Named(_) => None,
    };
    let id = character.id;
    let mut character = character;
    let classes = classes_to_pick(&state.world, &character);
    if !classes.is_empty() {
        match pick_class(&mut sink, &mut stream, &state, &character, classes, patience).await {
            Ok(Some(class)) => character.class = Some(class),
            Ok(None) => return, // it left without choosing
            Err(why) => return refuse(&mut sink, &why).await,
        }
    }
    let Some(seat) = state.playing.sit(state.about.max_players) else {
        let max = state.about.max_players;
        return refuse(
            &mut sink,
            &format!("the server is full: {max} of {max} are playing"),
        )
        .await;
    };
    let (out, rx) = mpsc::channel(SEND_QUEUE);
    let session = match state.game.enter(character, out).await {
        Ok(s) => s,
        Err(why) => {
            tracing::warn!(character = id, %why, "couldn't enter");
            return refuse(&mut sink, &why).await;
        }
    };
    tracing::info!(character = id, "entered");

    let writer = tokio::spawn(write(sink, rx));
    loop {
        let raw = match hear(&mut stream, patience).await {
            Some(Frame::Text(t)) => t,
            None => break,
            Some(Frame::Ping) => continue,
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
    drop(claim);
    // The game lets go of the player's outbox as it leaves, which ends the writer.
    let _ = timeout(WRITE_WAIT, writer).await;
    tracing::info!(character = id, "left");
}

/// The next frame a client sends, or none once it's gone, or silent for longer than `patience`.
async fn hear(stream: &mut FrameStream, patience: Option<Duration>) -> Option<Frame> {
    match patience {
        Some(patience) => timeout(patience, stream.next()).await.ok().flatten(),
        None => stream.next().await,
    }
}

/// Writes what the game sends, and pings, till the game's done with the player or the client can't
/// be reached.
async fn write(mut sink: FrameSink, mut rx: mpsc::Receiver<Out>) {
    let mut ping = tokio::time::interval(PING_PERIOD);
    ping.tick().await;
    loop {
        tokio::select! {
            m = rx.recv() => match m {
                Some(Out::Text(t)) => {
                    if !matches!(timeout(WRITE_WAIT, sink.send(Frame::Text(t))).await, Ok(Ok(()))) {
                        return;
                    }
                }
                Some(Out::Close(last)) => {
                    if let Some(last) = last {
                        let _ = timeout(WRITE_WAIT, sink.send(Frame::Text(last))).await;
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
                if !matches!(timeout(WRITE_WAIT, sink.send(Frame::Ping)).await, Ok(Ok(()))) {
                    return;
                }
            }
        }
    }
}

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
    sink: &mut FrameSink,
    stream: &mut FrameStream,
    state: &AppState,
    c: &Character,
    classes: Vec<String>,
    patience: Option<Duration>,
) -> Result<Option<String>, String> {
    let ask = ServerMessage::PickClass(PickClassFromServer { classes });
    let text = serde_json::to_string(&ask).map_err(|e| e.to_string())?;
    if !matches!(
        timeout(WRITE_WAIT, sink.send(Frame::Text(text))).await,
        Ok(Ok(()))
    ) {
        return Ok(None);
    }
    loop {
        let raw = match hear(stream, patience).await {
            Some(Frame::Text(t)) => t,
            None => return Ok(None),
            Some(Frame::Ping) => continue,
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
async fn refuse(sink: &mut FrameSink, why: &str) {
    if let Ok(text) = serde_json::to_string(&ServerMessage::Error(ErrorFromServer { message: why.into() })) {
        let _ = timeout(WRITE_WAIT, sink.send(Frame::Text(text))).await;
    }
    let _ = timeout(WRITE_WAIT, sink.close()).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_silent_client_is_given_up_on_unless_its_the_apps_own() {
        let silent = || -> FrameStream { Box::pin(futures_util::stream::pending()) };
        let briefly = Duration::from_millis(5);
        assert!(hear(&mut silent(), Some(briefly)).await.is_none());
        let own = timeout(briefly * 10, hear(&mut silent(), None)).await;
        assert!(own.is_err(), "it's still waiting");
        let mut gone: FrameStream = Box::pin(futures_util::stream::empty());
        assert!(hear(&mut gone, None).await.is_none());
    }
}
