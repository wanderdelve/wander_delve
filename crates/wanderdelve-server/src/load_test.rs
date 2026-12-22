//! The load test: bots playing against a server run as its own process, to see what each player
//! costs it in CPU, memory and bytes sent.
//!
//! It makes a save file with a character for each bot, serves the world from it in a child
//! process, and has each bot enter, wander near the spawn, run at mobs it sees and fight them,
//! and talk now and then. The bots are `wanderdelve-bots`', finding their way by the server's. Once a second it reads the server's CPU time and memory from `ps`.
//!
//! It can hold each message back on its way to and from the server, as a server far off does,
//! have the bots press one ability over and over as a player mashing it does, and write down when
//! each bot pressed and what it heard of its casts.

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_bots::{Config, Conn, Controls, Fight, Runner, State, Strategy, TICK, distance};
use wanderdelve_ground::Ground;
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{ClientMessage, ServerMessage};
use wanderdelve_protocol::rails::Character;
use wanderdelve_world::World;

/// How far from its spawn a bot wanders, in feet.
const WANDER_FT: f64 = 150.0;
/// How far a bot runs to a mob it sees, in feet.
const CHASE_FT: f64 = 120.0;

/// What the load test is asked for.
#[derive(Debug, Clone)]
pub struct LoadTest {
    pub world: PathBuf,
    pub bots: usize,
    pub secs: u64,
    pub port: u16,
    pub level: i64,
    /// The server to run: this program, unless the test says another.
    pub server: PathBuf,
    /// Where the server's log goes, or nowhere.
    pub server_log: Option<PathBuf>,
    /// Where the packages a World package depends on are, handed to the server too.
    pub packages: Option<PathBuf>,
    /// How long each message takes each way between a bot and the server, on top of the network's.
    pub lag: Duration,
    /// Has the bots fight with only this ability, pressing it this many times a second while they
    /// wait for it, or play as they would with None.
    pub spam: Option<(String, f64)>,
    /// Where to write each bot's presses and what it heard of its casts, or nowhere.
    pub casts: Option<PathBuf>,
}

/// Where the bots write their presses and casts, and since when.
type CastLog = Arc<(Instant, Mutex<std::fs::File>)>;

/// What the server took while the bots played.
#[derive(Debug, Default)]
pub struct Report {
    pub bots: usize,
    pub entered: usize,
    pub secs: f64,
    /// Share of one CPU the server used over the run.
    pub cpu: f64,
    /// Share of one CPU at its busiest second.
    pub cpu_peak: f64,
    pub rss_mb_start: f64,
    pub rss_mb_end: f64,
    /// Bytes the server sent, per player per second.
    pub bytes_per_player_sec: f64,
    pub messages_per_player_sec: f64,
    /// Share of one CPU each second.
    pub timeline: Vec<f64>,
    /// How many bots were playing each second.
    pub playing: Vec<u64>,
    /// Bots the server dropped, and why.
    pub dropped: Vec<String>,
}

impl Report {
    /// Share of one CPU over the run's second half, once the ground near everyone is made.
    pub fn settled(&self) -> f64 {
        let half = &self.timeline[self.timeline.len() / 2..];
        if half.is_empty() {
            return self.cpu;
        }
        half.iter().sum::<f64>() / half.len() as f64
    }

    /// How many were playing over the run's second half, on average.
    pub fn settled_players(&self) -> f64 {
        let half = &self.playing[self.playing.len() / 2..];
        if half.is_empty() {
            return self.entered as f64;
        }
        half.iter().sum::<u64>() as f64 / half.len() as f64
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        writeln!(
            f,
            "bots:       {} asked, {} entered, for {:.0} s",
            self.bots, self.entered, self.secs
        )?;
        writeln!(
            f,
            "cpu:        {:.1}% of one core settled, {:.1}% over the whole run, {:.1}% at its busiest second",
            self.settled() * 100.0,
            self.cpu * 100.0,
            self.cpu_peak * 100.0
        )?;
        writeln!(
            f,
            "memory:     {:.1} MB after entering, {:.1} MB at the end",
            self.rss_mb_start, self.rss_mb_end
        )?;
        writeln!(
            f,
            "sent:       {:.0} bytes and {:.1} messages a second to each player",
            self.bytes_per_player_sec, self.messages_per_player_sec
        )?;
        let players = self.settled_players();
        if players > 0.0 {
            let per = self.settled() / players;
            writeln!(
                f,
                "per player: {:.2}% of a core, settled, with {players:.1} playing",
                per * 100.0
            )?;
        }
        let line: Vec<String> = self
            .timeline
            .iter()
            .map(|c| format!("{:.0}", c * 100.0))
            .collect();
        writeln!(f, "each second, % of a core: {}", line.join(" "))?;
        for d in &self.dropped {
            writeln!(f, "dropped:    {d}")?;
        }
        Ok(())
    }
}

/// Runs the load test and reports what the server took.
pub async fn run(t: &LoadTest) -> anyhow::Result<Report> {
    let world = match &t.packages {
        Some(dir) => World::open_among(&t.world, dir),
        None => World::open(&t.world),
    };
    let world = Arc::new(world.with_context(|| format!("can't read the world at {}", t.world.display()))?);
    let class = world.classes.first().map(|c| c.id.clone());
    let dir = std::env::temp_dir().join(format!("wanderdelve-load-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let saves_path = dir.join("saves.sqlite");
    let _ = std::fs::remove_file(&saves_path);
    let names = make_bots(&saves_path, t.bots, class, t.level)?;

    let mut command = tokio::process::Command::new(&t.server);
    command.args(["serve", "--world"]).arg(&t.world);
    if let Some(dir) = &t.packages {
        command.arg("--packages").arg(dir);
    }
    let mut server = command
        .arg("--saves")
        .arg(&saves_path)
        .args(["--port", &t.port.to_string()])
        .arg("--no-tls")
        .stdout(match &t.server_log {
            Some(p) => Stdio::from(std::fs::File::create(p).context("can't make the server's log")?),
            None => Stdio::null(),
        })
        .kill_on_drop(true)
        .spawn()
        .context("can't start the server")?;
    let pid = server.id().context("the server has no pid")?;
    wait_for_up(t.port).await?;

    let counts = Arc::new(Counts::default());
    let casts: Option<CastLog> = match &t.casts {
        Some(p) => Some(Arc::new((
            Instant::now(),
            Mutex::new(std::fs::File::create(p).context("can't make the casts' log")?),
        ))),
        None => None,
    };
    let deadline = Instant::now() + Duration::from_secs(t.secs) + Duration::from_secs(5);
    let mut bots = Vec::new();
    for (i, name) in names.into_iter().enumerate() {
        let (world, counts, port) = (world.clone(), counts.clone(), t.port);
        let (lag, spam, casts) = (t.lag, t.spam.clone(), casts.clone());
        bots.push(tokio::spawn(async move {
            let way = Way { lag, spam, casts };
            play(port, name, i, world, counts, deadline, way).await
        }));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // Everyone gets a few seconds to enter and settle before measuring.
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (cpu_start, rss_start) = sample(pid).await?;
    let bytes_start = counts.bytes.load(Ordering::Relaxed);
    let messages_start = counts.messages.load(Ordering::Relaxed);
    let began = Instant::now();
    let (mut last_cpu, mut last_at, mut peak) = (cpu_start, Instant::now(), 0.0f64);
    let mut rss_end = rss_start;
    let mut timeline = Vec::new();
    let mut playing = Vec::new();
    while Instant::now() < deadline {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let (cpu, rss) = sample(pid).await?;
        let now = Instant::now();
        let share = (cpu - last_cpu) / now.duration_since(last_at).as_secs_f64();
        timeline.push(share);
        playing.push(counts.playing.load(Ordering::Relaxed));
        peak = peak.max(share);
        (last_cpu, last_at, rss_end) = (cpu, now, rss);
    }
    let secs = began.elapsed().as_secs_f64();
    let entered = counts.entered.load(Ordering::Relaxed) as usize;
    let per = |n: u64| n as f64 / secs / entered.max(1) as f64;
    let report = Report {
        bots: t.bots,
        entered,
        secs,
        cpu: (last_cpu - cpu_start) / secs,
        cpu_peak: peak,
        rss_mb_start: rss_start,
        rss_mb_end: rss_end,
        bytes_per_player_sec: per(counts.bytes.load(Ordering::Relaxed) - bytes_start),
        messages_per_player_sec: per(counts.messages.load(Ordering::Relaxed) - messages_start),
        timeline,
        playing,
        dropped: Vec::new(),
    };
    let mut dropped = Vec::new();
    for b in bots {
        if let Ok(Err(e)) = b.await {
            dropped.push(format!("{e:#}"));
        }
    }
    let _ = server.kill().await;
    let _ = std::fs::remove_dir_all(&dir);
    dropped.sort();
    dropped.dedup();
    Ok(Report { dropped, ..report })
}

/// Bytes and messages the server sent the bots, and how many entered.
#[derive(Default)]
struct Counts {
    bytes: AtomicU64,
    messages: AtomicU64,
    entered: AtomicU64,
    /// Those that entered and haven't been dropped.
    playing: AtomicU64,
}

/// Puts a character for each bot in a new save file, and names them.
fn make_bots(saves: &Path, n: usize, class: Option<String>, level: i64) -> anyhow::Result<Vec<String>> {
    let saves = wanderdelve_saves::Saves::open(saves)?;
    let names: Vec<String> = (0..n).map(bot_name).collect();
    for (i, name) in names.iter().enumerate() {
        saves.import_character(&Character {
            id: i as i64 + 1,
            name: name.clone(),
            origin: Some("stock-gameplay:human".into()),
            class: class.clone(),
            level,
            ..Default::default()
        })?;
    }
    Ok(names)
}

/// A bot's name: letters only, as names are.
fn bot_name(i: usize) -> String {
    let mut s = String::from("Bot");
    let mut n = i;
    loop {
        s.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
        if n == 0 {
            return s;
        }
    }
}

/// Waits till the server answers its health check.
async fn wait_for_up(port: u16) -> anyhow::Result<()> {
    for _ in 0..600 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    bail!("the server didn't start listening on {port}")
}

/// The server's CPU seconds so far, and its memory in MB, from `ps`.
async fn sample(pid: u32) -> anyhow::Result<(f64, f64)> {
    let out = tokio::process::Command::new("ps")
        .args(["-o", "time=,rss=", "-p", &pid.to_string()])
        .output()
        .await
        .context("can't run ps")?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text.split_whitespace();
    let (Some(time), Some(rss)) = (parts.next(), parts.next()) else {
        bail!("the server stopped");
    };
    Ok((cpu_secs(time), rss.parse::<f64>().unwrap_or(0.0) / 1024.0))
}

/// Seconds from ps's time: [[dd-]hh:]mm:ss[.frac].
fn cpu_secs(time: &str) -> f64 {
    let (days, rest) = time
        .split_once('-')
        .map_or((0.0, time), |(d, r)| (d.parse().unwrap_or(0.0), r));
    rest.split(':')
        .fold(0.0, |acc, p| acc * 60.0 + p.parse::<f64>().unwrap_or(0.0))
        + days * 86_400.0
}

/// How a bot plays and talks to the server, past what every bot does.
struct Way {
    lag: Duration,
    spam: Option<(String, f64)>,
    casts: Option<CastLog>,
}

/// Plays one bot till the deadline: the bots' own runner, roaming near its spawn and fighting what
/// it finds, over the WebSocket.
async fn play(
    port: u16,
    name: String,
    i: usize,
    world: Arc<World>,
    counts: Arc<Counts>,
    deadline: Instant,
    way: Way,
) -> anyhow::Result<()> {
    let Way { lag, spam, casts } = way;
    let (ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/play?name={name}"))
        .await
        .with_context(|| format!("{name} couldn't connect"))?;
    // Reading and writing go on apart, so a server slow to read never stops the bot reading.
    let (mut sink, mut stream) = ws.split();
    let (heard_tx, heard) = tokio::sync::mpsc::unbounded_channel::<Heard>();
    let reading = counts.clone();
    tokio::spawn(async move {
        loop {
            let m = next_text(&mut stream, &reading).await;
            let done = !matches!(m, Ok(Some(_)));
            let _ = heard_tx.send((Instant::now(), m.and_then(|m| m.context("disconnected"))));
            if done {
                return;
            }
        }
    });
    let (out, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<(Instant, ClientMessage)>();
    let writer = tokio::spawn(async move {
        while let Some((sent, m)) = outgoing.recv().await {
            tokio::time::sleep_until((sent + lag).into()).await;
            let Ok(text) = serde_json::to_string(&m) else {
                continue;
            };
            if sink.send(Message::Text(text.into())).await.is_err() {
                return;
            }
        }
        let _ = sink.close().await;
    });
    // A runner isn't Send, so each plays on a thread of its own, a tick at a time.
    let played = tokio::task::spawn_blocking(move || {
        let mut runner = Runner::new(Box::new(Roam::new(i, &name, spam.as_ref())?));
        let grounds: Mutex<HashMap<String, Arc<dyn NavGround>>> = Mutex::new(HashMap::new());
        let (source, dungeons) = (world.source.clone(), world.dungeons.clone());
        runner.ground = Box::new(move |continent| {
            let mut grounds = grounds.lock().unwrap_or_else(|e| e.into_inner());
            let ground = grounds
                .entry(continent.to_string())
                .or_insert_with(|| Arc::new(Ground::of_place(source.clone(), &dungeons, continent)));
            Some(ground.clone())
        });
        let classes = world.classes.clone();
        runner.class = Box::new(move |id| classes.iter().find(|c| c.id == id).cloned());
        let mut conn = Channels {
            heard,
            waiting: VecDeque::new(),
            lag,
            out,
            closed: None,
            counts,
            entered: false,
            me: 0,
            casts,
            name: name.clone(),
        };
        let start = Instant::now();
        while Instant::now() < deadline {
            runner.step(&mut conn, start.elapsed().as_secs_f64());
            if let Some(why) = &conn.closed {
                bail!("{name} was dropped: {why}");
            }
            std::thread::sleep(Duration::from_secs_f64(TICK));
        }
        Ok(())
    })
    .await
    .context("a bot stopped")?;
    let _ = writer.await;
    played
}

/// A message the WebSocket's reader heard, and when.
type Heard = (Instant, anyhow::Result<Value>);

/// A bot's connection: what the WebSocket's reader heard, held back by `lag`, and what's to
/// write. It counts the bot in to those playing as it enters, and out as it goes, and writes down
/// its presses and what it hears of its casts.
struct Channels {
    heard: tokio::sync::mpsc::UnboundedReceiver<Heard>,
    waiting: VecDeque<Heard>,
    lag: Duration,
    out: tokio::sync::mpsc::UnboundedSender<(Instant, ClientMessage)>,
    closed: Option<String>,
    counts: Arc<Counts>,
    entered: bool,
    /// The bot's character, once it's welcomed.
    me: i64,
    casts: Option<CastLog>,
    name: String,
}

impl Channels {
    /// Writes down `what` happened to the bot now, if its casts are being written down.
    fn note(&self, what: &str) {
        let Some(log) = &self.casts else { return };
        let (since, file) = &**log;
        if let Ok(mut file) = file.lock() {
            let _ = writeln!(file, "{:.3} {} {what}", since.elapsed().as_secs_f64(), self.name);
        }
    }

    /// Writes down what the bot heard of its own casts.
    fn hear(&mut self, m: &Value) {
        let kind = m["type"].as_str().unwrap_or("");
        if kind == "welcome" {
            self.me = m["you"]["id"].as_i64().unwrap_or(0);
        }
        let ability = m["ability"].as_str().unwrap_or("");
        let mine = match kind {
            "used" | "stopped" => m["id"].as_i64() == Some(self.me),
            "hit" => m["from"].as_i64() == Some(self.me) && !ability.is_empty(),
            "queued" => true,
            "refused" => !ability.is_empty(),
            _ => false,
        };
        if mine {
            let why = m["why"].as_str().unwrap_or("");
            self.note(format!("{kind} {ability} {why}").trim_end());
        }
    }
}

impl Conn for Channels {
    fn read(&mut self) -> Vec<ServerMessage> {
        use tokio::sync::mpsc::error::TryRecvError;
        let mut heard = Vec::new();
        loop {
            match self.heard.try_recv() {
                Ok(h) => self.waiting.push_back(h),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.waiting.is_empty() {
                        self.closed = Some("disconnected".into());
                    }
                    break;
                }
            }
        }
        while self.closed.is_none() {
            let due = self
                .waiting
                .front()
                .is_some_and(|(at, _)| at.elapsed() >= self.lag);
            let next = if due {
                self.waiting.pop_front().map(|(_, m)| m)
            } else {
                None
            };
            match next.ok_or(TryRecvError::Empty) {
                Ok(Ok(m)) => {
                    self.hear(&m);
                    match m["type"].as_str() {
                        Some("welcome") if !self.entered => {
                            self.entered = true;
                            self.counts.entered.fetch_add(1, Ordering::Relaxed);
                            self.counts.playing.fetch_add(1, Ordering::Relaxed);
                        }
                        Some("error") => self.closed = Some(m["message"].to_string()),
                        _ => {}
                    }
                    if let Ok(m) = serde_json::from_value(m) {
                        heard.push(m);
                    }
                }
                Ok(Err(e)) => self.closed = Some(format!("{e:#}")),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.closed = Some("disconnected".into()),
            }
        }
        heard
    }

    fn send(&mut self, m: ClientMessage) {
        if let ClientMessage::Use(u) = &m {
            self.note(&format!("press {}", u.ability));
        }
        let _ = self.out.send((Instant::now(), m));
    }

    fn closed(&self) -> Option<String> {
        self.closed.clone()
    }

    fn close(&mut self) {
        self.closed.get_or_insert_with(|| "it left".into());
    }
}

impl Drop for Channels {
    fn drop(&mut self) {
        if self.entered {
            self.counts.playing.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// How a load test bot plays: it fights mobs within CHASE_FT, wanders near its spawn while there
/// are none, and talks every 30 s.
struct Roam {
    fight: Fight,
    name: String,
    bot: usize,
    home: Option<[f64; 3]>,
    leg: usize,
    next_say: f64,
}

impl Roam {
    /// One that fights as its class does, or with only one ability, pressing it as `spam` says.
    fn new(bot: usize, name: &str, spam: Option<&(String, f64)>) -> anyhow::Result<Roam> {
        let config = match spam {
            Some((ability, rate)) => json!({"notice_feet": CHASE_FT, "abilities": [ability], "spam": rate}),
            None => json!({"notice_feet": CHASE_FT}),
        };
        let config: Config = serde_json::from_value(config)?;
        Ok(Roam {
            fight: Fight::new(&config).map_err(|e| anyhow::anyhow!("{e}"))?,
            name: name.to_string(),
            bot,
            home: None,
            leg: 0,
            next_say: 10.0 + (bot % 20) as f64,
        })
    }
}

impl Strategy for Roam {
    fn tick(&mut self, s: &mut State, c: &mut Controls, now: f64) {
        if s.me.is_none() {
            return;
        }
        let home = *self.home.get_or_insert(c.at);
        self.fight.tick(s, c, now);
        if !self.fight.is_fighting() {
            let mut goal = wander_to(home, self.bot, self.leg);
            if distance(c.at, goal) <= 3.0 {
                self.leg += 1;
                goal = wander_to(home, self.bot, self.leg);
            }
            c.walk_to(goal, 3.0);
        }
        if now >= self.next_say {
            self.next_say = now + 30.0;
            c.chat("say", &format!("{} passing through", self.name), "");
        }
    }
}

/// Where a bot wanders next: a spot near its spawn, different for each bot and leg.
fn wander_to(home: [f64; 3], bot: usize, leg: usize) -> [f64; 3] {
    let seed = (bot as f64 * 2.399 + leg as f64 * 1.618) % std::f64::consts::TAU;
    let r = WANDER_FT * (0.3 + 0.7 * ((bot * 7 + leg * 13) % 10) as f64 / 10.0);
    [home[0] + r * seed.cos(), home[1], home[2] + r * seed.sin()]
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// The next message the server sends, counted, or None once it's closed.
async fn next_text(
    ws: &mut futures_util::stream::SplitStream<Ws>,
    counts: &Counts,
) -> anyhow::Result<Option<Value>> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(t))) => {
                counts.bytes.fetch_add(t.len() as u64, Ordering::Relaxed);
                counts.messages.fetch_add(1, Ordering::Relaxed);
                return Ok(Some(serde_json::from_str(&t).unwrap_or(Value::Null)));
            }
            Some(Ok(Message::Binary(b))) => {
                counts.bytes.fetch_add(b.len() as u64, Ordering::Relaxed);
            }
            Some(Ok(Message::Close(_))) | None => return Ok(None),
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cpu_time_as_ps_gives_it() {
        assert_eq!(cpu_secs("0:01.50"), 1.5);
        assert_eq!(cpu_secs("01:02:03"), 3723.0);
        assert_eq!(cpu_secs("1-00:00:01"), 86_401.0);
    }

    #[test]
    fn bot_names_are_letters_and_differ() {
        let names: Vec<String> = (0..60).map(bot_name).collect();
        assert!(names.iter().all(|n| n.chars().all(|c| c.is_ascii_alphabetic())));
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }

    #[test]
    fn settled_is_the_second_half() {
        let r = Report {
            timeline: vec![2.0, 2.0, 0.3, 0.5],
            playing: vec![2, 2, 2, 2],
            entered: 2,
            ..Report::default()
        };
        assert_eq!(r.settled(), 0.4);
        assert!(
            r.to_string()
                .contains("per player: 20.00% of a core, settled, with 2.0 playing"),
            "{r}"
        );
    }

    #[test]
    fn a_lagging_bot_hears_nothing_till_the_lag_is_over_and_notes_its_casts() {
        let (tx, heard) = tokio::sync::mpsc::unbounded_channel();
        let (out, _outgoing) = tokio::sync::mpsc::unbounded_channel();
        let path = std::env::temp_dir().join(format!("casts-{}.log", std::process::id()));
        let mut conn = Channels {
            heard,
            waiting: VecDeque::new(),
            lag: Duration::from_millis(60),
            out,
            closed: None,
            counts: Arc::new(Counts::default()),
            entered: false,
            me: 0,
            casts: Some(Arc::new((
                Instant::now(),
                Mutex::new(std::fs::File::create(&path).unwrap()),
            ))),
            name: "Bot".into(),
        };
        let welcome = json!({"type": "welcome", "you": {"id": 7}});
        let used = json!({"type": "used", "id": 7, "ability": "bolt"});
        tx.send((Instant::now(), Ok(welcome))).unwrap();
        tx.send((Instant::now(), Ok(used))).unwrap();
        assert!(conn.read().is_empty(), "still on its way");
        std::thread::sleep(Duration::from_millis(80));
        assert_eq!(conn.read().len(), 2);
        assert_eq!(conn.me, 7);
        let noted = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(noted.trim_end().ends_with("Bot used bolt"), "{noted}");
    }

    #[test]
    fn bots_wander_near_their_spawn() {
        for leg in 0..20 {
            let at = wander_to([100.0, 5.0, 200.0], 3, leg);
            assert!((at[0] - 100.0).hypot(at[2] - 200.0) <= WANDER_FT);
        }
    }
}
