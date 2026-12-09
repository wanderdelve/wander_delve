//! Talking to a game server: its status, and playing on it over a WebSocket.
//!
//! A connection runs on its own thread. The screen sends messages and takes what it heard each
//! frame, so a slow server never freezes it.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};
use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::create::{Created, NewCharacter, Owned};
use wanderdelve_protocol::login::{Credentials, SHARED_HEADER};
use wanderdelve_protocol::messages::{ClientMessage, ServerMessage};
use wanderdelve_protocol::status::Status;
pub use wanderdelve_server::connection::Login;

use crate::worlds::CharacterEntry;

/// How long the connection thread waits for the server before seeing to what the screen sends.
const POLL: Duration = Duration::from_millis(10);

/// How long a server has to answer before we give up on it.
const PATIENCE: Duration = Duration::from_secs(10);

/// What a connection heard.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Message(Box<ServerMessage>),
    /// The connection ended, and why.
    Closed(String),
}

/// A way to play on a server: send messages to it, and take what it said.
pub struct Connection {
    tx: Sender<ClientMessage>,
    rx: Receiver<Heard>,
    closed: Option<String>,
}

/// The server's end of a connection made with [`Connection::pair`].
pub struct Far {
    pub rx: Receiver<ClientMessage>,
    pub tx: Sender<Heard>,
}

impl Connection {
    /// A connection and its far end, both in memory.
    pub fn pair() -> (Connection, Far) {
        let (to_far, from_near) = channel();
        let (to_near, from_far) = channel();
        let near = Connection {
            tx: to_far,
            rx: from_far,
            closed: None,
        };
        (
            near,
            Far {
                rx: from_near,
                tx: to_near,
            },
        )
    }

    /// Sends a message, unless the connection has ended.
    pub fn send(&self, message: ClientMessage) {
        let _ = self.tx.send(message);
    }

    /// Everything heard since last asked. Once the connection ends, the last is why.
    pub fn heard(&mut self) -> Vec<Heard> {
        let mut heard = Vec::new();
        if self.closed.is_some() {
            return heard;
        }
        loop {
            match self.rx.try_recv() {
                Ok(Heard::Closed(why)) => {
                    self.closed = Some(why.clone());
                    heard.push(Heard::Closed(why));
                    break;
                }
                Ok(h) => heard.push(h),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let why = "the connection ended".to_string();
                    self.closed = Some(why.clone());
                    heard.push(Heard::Closed(why));
                    break;
                }
            }
        }
        heard
    }

    /// Why the connection ended, once it has.
    pub fn closed(&self) -> Option<&str> {
        self.closed.as_deref()
    }
}

/// Connects to the server at `addr`, a host and port, to play as `login` says, logging in as
/// `logs_in` if given. It connects on its own thread, so a failure comes as [`Heard::Closed`].
/// `wake` is called whenever there's something new to hear. Dropping the connection leaves the
/// game.
pub fn connect(
    addr: &str,
    login: &Login,
    logs_in: Option<&Credentials>,
    wake: impl Fn() + Send + 'static,
) -> Connection {
    let (near, far) = Connection::pair();
    let who = match login {
        Login::Named(name) => format!("name={}", percent_encode(name)),
        Login::Player { name, character } => format!("name={}&character={character}", percent_encode(name)),
    };
    let url = format!("ws://{addr}/play?{who}&version={PROTOCOL_VERSION}");
    let headers = logs_in.map(login_headers);
    std::thread::spawn(move || {
        let request = url.into_client_request().map(|mut request| {
            for (name, value) in headers.into_iter().flatten() {
                if let Ok(value) = value.parse() {
                    request.headers_mut().insert(name, value);
                }
            }
            request
        });
        let why = match request.and_then(tungstenite::connect) {
            Ok((ws, _)) => run(ws, &far, &wake),
            Err(e) => format!("couldn't connect: {e}"),
        };
        let _ = far.tx.send(Heard::Closed(why));
        wake();
    });
    near
}

/// Passes messages both ways till one end is done, and says why it ended.
fn run(mut ws: WebSocket<MaybeTlsStream<TcpStream>>, far: &Far, wake: &dyn Fn()) -> String {
    if let MaybeTlsStream::Plain(stream) = ws.get_mut()
        && let Err(e) = stream.set_read_timeout(Some(POLL))
    {
        return format!("couldn't set up the connection: {e}");
    }
    // The last error the server gave, which is why it closes.
    let mut refused = None;
    loop {
        loop {
            match far.rx.try_recv() {
                Ok(message) => {
                    let Ok(text) = serde_json::to_string(&message) else {
                        continue;
                    };
                    if let Err(e) = ws.send(Message::text(text)) {
                        return format!("lost the connection: {e}");
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return "you left".into();
                }
            }
        }
        match ws.read() {
            Ok(Message::Text(text)) => match serde_json::from_str::<ServerMessage>(&text) {
                Ok(message) => {
                    if let ServerMessage::Error(e) = &message {
                        refused = Some(e.message.clone());
                    }
                    if far.tx.send(Heard::Message(Box::new(message))).is_err() {
                        return "you left".into();
                    }
                    wake();
                }
                Err(e) => tracing::debug!("skipped a message the app doesn't know: {e}"),
            },
            Ok(Message::Close(frame)) => {
                return refused
                    .or(frame.map(|f| f.reason.to_string()).filter(|r| !r.is_empty()))
                    .unwrap_or_else(|| "the server closed the connection".into());
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                // Nothing yet. Answering the server's pings happens as we read.
                let _ = ws.flush();
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                return refused.unwrap_or_else(|| "the server closed the connection".into());
            }
            Err(e) => return refused.unwrap_or_else(|| format!("lost the connection: {e}")),
        }
    }
}

/// The headers that give a login: basic auth, and the shared password.
fn login_headers(who: &Credentials) -> [(&'static str, String); 2] {
    use base64::Engine;
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", who.name, who.password));
    [
        ("authorization", format!("Basic {basic}")),
        (SHARED_HEADER, who.shared.clone()),
    ]
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(PATIENCE))
        .http_status_as_error(false)
        .build()
        .into()
}

/// A player's characters on the server at `addr`.
pub fn characters(
    addr: &str,
    player: &str,
    who: Option<&Credentials>,
) -> Result<Vec<CharacterEntry>, String> {
    if player.trim().is_empty() {
        return Ok(Vec::new());
    }
    let url = format!(
        "http://{addr}/characters?player={}",
        percent_encode(player.trim())
    );
    let mut request = agent().get(url);
    for (name, value) in who.map(login_headers).into_iter().flatten() {
        request = request.header(name, value);
    }
    let mut reply = request
        .call()
        .map_err(|e| format!("couldn't reach {addr}: {e}"))?;
    let text = reply.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if !reply.status().is_success() {
        return Err(text);
    }
    let owned: Vec<Owned> = serde_json::from_str(&text).map_err(|e| format!("{addr} answered oddly: {e}"))?;
    Ok(owned
        .into_iter()
        .map(|c| CharacterEntry {
            id: c.id,
            class: c.class,
            specialization: c.specialization,
            level: c.level,
        })
        .collect())
}

/// Asks the server at `addr` to make a character, giving its id.
pub fn create(addr: &str, new: &NewCharacter, who: Option<&Credentials>) -> Result<i64, String> {
    let body = serde_json::to_string(new).map_err(|e| e.to_string())?;
    let mut request = agent().post(format!("http://{addr}/characters"));
    for (name, value) in who.map(login_headers).into_iter().flatten() {
        request = request.header(name, value);
    }
    let mut reply = request
        .header("Content-Type", "application/json")
        .send(body)
        .map_err(|e| format!("couldn't reach {addr}: {e}"))?;
    let text = reply.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let created: Created = serde_json::from_str(&text).map_err(|_| format!("{addr} answered: {text}"))?;
    if created.id == 0 {
        return Err(created.error);
    }
    Ok(created.id)
}

/// A server's status, and how long it took to answer.
pub fn status(addr: &str) -> Result<(Status, Duration), String> {
    let start = Instant::now();
    let mut reply = agent()
        .get(format!("http://{addr}/status"))
        .call()
        .map_err(|e| format!("couldn't reach {addr}: {e}"))?;
    let ping = start.elapsed();
    let text = reply
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("couldn't read {addr}'s status: {e}"))?;
    let status = serde_json::from_str(&text).map_err(|e| format!("{addr} isn't a game server: {e}"))?;
    Ok((status, ping))
}

/// `text` made safe for a URL's query.
pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
