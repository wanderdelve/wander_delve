//! Talking to a game server: its status, and playing on it over a WebSocket, all over TLS with
//! the server's certificate pinned.
//!
//! A connection runs on its own thread. The screen sends messages and takes what it heard each
//! frame, so a slow server never freezes it.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use rustls::{ClientConnection, StreamOwned};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Message, WebSocket};
use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::create::{CharacterKeys, Created, Filed, NewCharacter, Owned, ProblemReport};
use wanderdelve_protocol::login::{Credentials, SHARED_HEADER};
use wanderdelve_protocol::messages::{ClientMessage, ServerMessage};
use wanderdelve_protocol::status::Status;
pub use wanderdelve_server::connection::Login;

use crate::pins::Pins;
use crate::worlds::CharacterEntry;

/// A connection to a server, encrypted.
type Tls = StreamOwned<ClientConnection, TcpStream>;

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

/// A bot plays over a connection as the app does.
impl wanderdelve_bots::Conn for Connection {
    fn read(&mut self) -> Vec<ServerMessage> {
        self.heard()
            .into_iter()
            .filter_map(|h| match h {
                Heard::Message(m) => Some(*m),
                Heard::Closed(_) => None,
            })
            .collect()
    }

    fn send(&mut self, m: ClientMessage) {
        Connection::send(self, m);
    }

    fn closed(&self) -> Option<String> {
        self.closed.clone()
    }

    /// Leaves: the connection's thread closes the WebSocket once nothing can send on it.
    fn close(&mut self) {
        self.tx = channel().0;
        self.closed.get_or_insert_with(|| "you left".into());
    }
}

/// Connects to the server at `addr`, a host and port, to play as `login` says, logging in as
/// `logs_in` if given. It connects on its own thread, so a failure comes as [`Heard::Closed`].
/// `wake` is called whenever there's something new to hear. Dropping the connection leaves the
/// game.
pub fn connect(
    addr: &str,
    pins: &Arc<Pins>,
    login: &Login,
    logs_in: Option<&Credentials>,
    wake: impl Fn() + Send + 'static,
) -> Connection {
    let (near, far) = Connection::pair();
    let who = match login {
        Login::Named(name) => format!("name={}", percent_encode(name)),
        Login::Player { name, character } => format!("name={}&character={character}", percent_encode(name)),
    };
    let url = format!("wss://{addr}/play?{who}&version={PROTOCOL_VERSION}");
    let headers = logs_in.map(login_headers);
    let (addr, pins) = (addr.to_string(), pins.clone());
    std::thread::spawn(move || {
        let request = url.into_client_request().map(|mut request| {
            for (name, value) in headers.into_iter().flatten() {
                if let Ok(value) = value.parse() {
                    request.headers_mut().insert(name, value);
                }
            }
            request
        });
        let why = match request.map_err(|e| e.to_string()).and_then(|request| {
            let tls = secure(&addr, &pins)?;
            tungstenite::client(request, tls).map_err(|e| e.to_string())
        }) {
            Ok((ws, _)) => run(ws, &far, &wake),
            Err(e) => format!("couldn't connect: {e}"),
        };
        let _ = far.tx.send(Heard::Closed(why));
        wake();
    });
    near
}

/// Passes messages both ways till one end is done, and says why it ended.
fn run(mut ws: WebSocket<Tls>, far: &Far, wake: &dyn Fn()) -> String {
    if let Err(e) = ws.get_mut().sock.set_read_timeout(Some(POLL)) {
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

/// An encrypted connection to the server at `addr`, which must be the one `pins` knows.
fn secure(addr: &str, pins: &Arc<Pins>) -> Result<Tls, String> {
    let unreachable = |e: &dyn std::fmt::Display| format!("couldn't reach {addr}: {e}");
    let to = addr
        .to_socket_addrs()
        .map_err(|e| unreachable(&e))?
        .next()
        .ok_or_else(|| format!("couldn't find {addr}"))?;
    let tcp = TcpStream::connect_timeout(&to, PATIENCE).map_err(|e| unreachable(&e))?;
    tcp.set_read_timeout(Some(PATIENCE))
        .map_err(|e| unreachable(&e))?;
    tcp.set_write_timeout(Some(PATIENCE))
        .map_err(|e| unreachable(&e))?;
    // The name is never checked: the pin is what says it's the server.
    let name = rustls::pki_types::ServerName::try_from("wanderdelve").expect("a valid name");
    let conn = ClientConnection::new(pins.client_config(addr), name).map_err(|e| e.to_string())?;
    let mut tls = StreamOwned::new(conn, tcp);
    while tls.conn.is_handshaking() {
        tls.conn.complete_io(&mut tls.sock).map_err(|e| {
            match e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()) {
                Some(rustls::Error::General(why)) => why.clone(),
                _ => unreachable(&e),
            }
        })?;
    }
    Ok(tls)
}

/// Asks the server at `addr` for `path`, sending `body` if given, and gives the status code and
/// what it answered, as text.
pub(crate) fn ask(
    addr: &str,
    pins: &Arc<Pins>,
    method: &str,
    path: &str,
    who: Option<&Credentials>,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    let body = body.map(|json| Body::new("application/json", json.as_bytes()));
    let (code, bytes) = ask_bytes(addr, pins, method, path, who, body, MAX_ANSWER, &|_| {})?;
    Ok((code, String::from_utf8_lossy(&bytes).into_owned()))
}

/// What a request sends: its type, its bytes, and who to tell how many have gone so far.
pub(crate) struct Body<'a> {
    pub kind: &'a str,
    pub bytes: &'a [u8],
    pub sent: &'a dyn Fn(u64),
}

impl<'a> Body<'a> {
    pub fn new(kind: &'a str, bytes: &'a [u8]) -> Body<'a> {
        Body {
            kind,
            bytes,
            sent: &|_| {},
        }
    }
}

/// The most an answer may hold, but a download.
pub(crate) const MAX_ANSWER: u64 = 16 << 20;

/// The most a download may hold.
pub const MAX_DOWNLOAD: u64 = 1 << 30;

/// Asks the server at `addr` for `path`, as [`ask`] does, giving its answer as bytes, refusing
/// one over `max` bytes, and telling `got` how many have come so far.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ask_bytes(
    addr: &str,
    pins: &Arc<Pins>,
    method: &str,
    path: &str,
    who: Option<&Credentials>,
    body: Option<Body<'_>>,
    max: u64,
    got: &dyn Fn(u64),
) -> Result<(u16, Vec<u8>), String> {
    let mut tls = secure(addr, pins)?;
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (name, value) in who.map(login_headers).into_iter().flatten() {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = &body {
        request.push_str(&format!(
            "Content-Type: {}\r\nContent-Length: {}\r\n",
            body.kind,
            body.bytes.len()
        ));
    }
    request.push_str("\r\n");
    let lost = |e: std::io::Error| format!("lost {addr}: {e}");
    tls.write_all(request.as_bytes()).map_err(lost)?;
    if let Some(body) = &body {
        let mut sent = 0;
        for piece in body.bytes.chunks(64 << 10) {
            tls.write_all(piece).map_err(lost)?;
            sent += piece.len() as u64;
            (body.sent)(sent);
        }
    }
    tls.flush().map_err(lost)?;
    let mut reply = Vec::new();
    let mut chunk = vec![0; 64 << 10];
    loop {
        match tls.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                reply.extend_from_slice(&chunk[..n]);
                if reply.len() as u64 > max + 64 * 1024 {
                    return Err(format!("{addr} sent more than it should"));
                }
                got(reply.len() as u64);
            }
            // Some servers hang up without saying goodbye; what they sent is all there is.
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(lost(e)),
        }
    }
    answer(&reply).ok_or_else(|| format!("{addr} isn't a game server"))
}

/// An HTTP reply's status code and body.
pub(crate) fn answer(reply: &[u8]) -> Option<(u16, Vec<u8>)> {
    let split = reply.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&reply[..split]).ok()?;
    let body = &reply[split + 4..];
    let code = head.split(' ').nth(1)?.parse().ok()?;
    let chunked = head
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.contains("chunked"));
    if !chunked {
        return Some((code, body.to_vec()));
    }
    let mut rest = body;
    let mut out = Vec::new();
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n")?;
        let size = usize::from_str_radix(std::str::from_utf8(&rest[..line]).ok()?.trim(), 16).ok()?;
        rest = &rest[line + 2..];
        if size == 0 {
            return Some((code, out));
        }
        out.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size + 2..)?;
    }
}

/// Downloads the content with `hash` from the server at `addr`, telling `got` how many bytes
/// have come so far.
pub fn download(addr: &str, pins: &Arc<Pins>, hash: &str, got: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
    let (code, bytes) = ask_bytes(
        addr,
        pins,
        "GET",
        &format!("/content/{hash}"),
        None,
        None,
        MAX_DOWNLOAD,
        got,
    )?;
    if code != 200 {
        return Err(String::from_utf8_lossy(&bytes).into_owned());
    }
    Ok(bytes)
}

/// A player's characters on the server at `addr`.
pub fn characters(
    addr: &str,
    pins: &Arc<Pins>,
    player: &str,
    who: Option<&Credentials>,
) -> Result<Vec<CharacterEntry>, String> {
    if player.trim().is_empty() {
        return Ok(Vec::new());
    }
    let path = format!("/characters?player={}", percent_encode(player.trim()));
    let (code, text) = ask(addr, pins, "GET", &path, who, None)?;
    if !(200..300).contains(&code) {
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
pub fn create(
    addr: &str,
    pins: &Arc<Pins>,
    new: &NewCharacter,
    who: Option<&Credentials>,
) -> Result<i64, String> {
    let body = serde_json::to_string(new).map_err(|e| e.to_string())?;
    let (_, text) = ask(addr, pins, "POST", "/characters", who, Some(&body))?;
    let created: Created = serde_json::from_str(&text).map_err(|_| format!("{addr} answered: {text}"))?;
    if created.id == 0 {
        return Err(created.error);
    }
    Ok(created.id)
}

/// A player's character's own keys on the server at `addr`, after keeping `set` if given.
pub fn keys(
    addr: &str,
    pins: &Arc<Pins>,
    player: &str,
    id: i64,
    who: Option<&Credentials>,
    set: Option<&CharacterKeys>,
) -> Result<CharacterKeys, String> {
    let path = format!("/characters/{id}/keys?player={}", percent_encode(player.trim()));
    let body = set
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| e.to_string())?;
    let method = if set.is_some() { "PUT" } else { "GET" };
    let (code, text) = ask(addr, pins, method, &path, who, body.as_deref())?;
    if !(200..300).contains(&code) {
        return Err(text);
    }
    serde_json::from_str(&text).map_err(|e| format!("{addr} answered oddly: {e}"))
}

/// Files `report` as `player` on the server at `addr`, giving its id.
pub fn file_report(
    addr: &str,
    pins: &Arc<Pins>,
    player: &str,
    who: Option<&Credentials>,
    report: &ProblemReport,
) -> Result<i64, String> {
    let path = format!("/reports?player={}", percent_encode(player.trim()));
    let body = serde_json::to_string(report).map_err(|e| e.to_string())?;
    let (code, text) = ask(addr, pins, "POST", &path, who, Some(&body))?;
    if !(200..300).contains(&code) {
        return Err(text);
    }
    let filed: Filed = serde_json::from_str(&text).map_err(|e| format!("{addr} answered oddly: {e}"))?;
    Ok(filed.id)
}

/// A server's status, and how long it took to answer.
pub fn status(addr: &str, pins: &Arc<Pins>) -> Result<(Status, Duration), String> {
    let start = Instant::now();
    let (_, text) = ask(addr, pins, "GET", "/status", None, None)?;
    let ping = start.elapsed();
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
