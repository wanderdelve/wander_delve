//! The load test: bots playing against a server run as its own process, to see what each player
//! costs it in CPU, memory and bytes sent.
//!
//! It makes a save file with a character for each bot, serves the world from it in a child
//! process, and has each bot enter, wander near the spawn, run at mobs it sees and fight them,
//! and talk now and then. Once a second it reads the server's CPU time and memory from `ps`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use wanderdelve_ground::Ground;
use wanderdelve_protocol::rails::Character;
use wanderdelve_world::World;

/// How far from its spawn a bot wanders, in feet.
const WANDER_FT: f64 = 150.0;
/// How far a bot runs to a mob it sees, in feet.
const CHASE_FT: f64 = 120.0;
/// How near a mob a bot stops to fight it, in feet.
const FIGHT_FT: f64 = 6.0;
/// A bot's speed, a little under a run so reports stay inside what the server allows.
const SPEED_FT: f64 = 18.0;
/// How often a bot moves and reports, as the play client reports twice a second on the move.
const STEP: Duration = Duration::from_millis(100);
const REPORT_EVERY: f64 = 0.5;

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
}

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
    let world = Arc::new(
        World::open(&t.world).with_context(|| format!("can't read the world at {}", t.world.display()))?,
    );
    let class = world.classes.first().map(|c| c.id.clone());
    let dir = std::env::temp_dir().join(format!("wanderdelve-load-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let saves_path = dir.join("saves.sqlite");
    let _ = std::fs::remove_file(&saves_path);
    let names = make_bots(&saves_path, t.bots, class, t.level)?;

    let mut server = tokio::process::Command::new(&t.server)
        .args(["serve", "--world"])
        .arg(&t.world)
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
    let deadline = Instant::now() + Duration::from_secs(t.secs) + Duration::from_secs(5);
    let mut bots = Vec::new();
    for (i, name) in names.into_iter().enumerate() {
        let (world, counts, port) = (world.clone(), counts.clone(), t.port);
        bots.push(tokio::spawn(async move {
            play(port, name, i, world, counts, deadline).await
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
            origin: Some("stock/human".into()),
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

/// What a bot knows of a mob it's seen.
struct Seen {
    at: [f64; 3],
    hostile: bool,
}

/// Plays one bot till the deadline.
async fn play(
    port: u16,
    name: String,
    i: usize,
    world: Arc<World>,
    counts: Arc<Counts>,
    deadline: Instant,
) -> anyhow::Result<()> {
    let (ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/play?name={name}"))
        .await
        .with_context(|| format!("{name} couldn't connect"))?;
    // Reading and writing go on apart, so a server slow to read never stops the bot reading.
    let (mut sink, mut stream) = ws.split();
    let welcome = loop {
        let m = next_text(&mut stream, &counts)
            .await?
            .with_context(|| format!("{name} was closed on entering"))?;
        if m["type"] == "welcome" {
            break m;
        }
        if m["type"] == "error" {
            bail!("{name} was refused: {}", m["message"]);
        }
    };
    counts.entered.fetch_add(1, Ordering::Relaxed);
    counts.playing.fetch_add(1, Ordering::Relaxed);
    let _still = Playing(counts.clone());
    let (heard_tx, mut heard) = tokio::sync::mpsc::unbounded_channel::<anyhow::Result<Value>>();
    let reading = counts.clone();
    tokio::spawn(async move {
        loop {
            let m = next_text(&mut stream, &reading).await;
            let done = !matches!(m, Ok(Some(_)));
            let _ = heard_tx.send(m.and_then(|m| m.context("disconnected")));
            if done {
                return;
            }
        }
    });
    let (out, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let writer = tokio::spawn(async move {
        while let Some(m) = outgoing.recv().await {
            if sink.send(Message::Text(m.to_string().into())).await.is_err() {
                return;
            }
        }
        let _ = sink.close().await;
    });
    let you = &welcome["you"];
    let mut continent = you["continent"].as_str().unwrap_or("main").to_string();
    let mut ground = Ground::new(world.files.clone(), &continent);
    let mut at = three(&you["at"]);
    let home = at;
    let start = Instant::now();
    let clock = |s: Instant| s.elapsed().as_secs_f64();
    let mut mobs: HashMap<i64, Seen> = HashMap::new();
    let mut fighting: Option<i64> = None;
    let mut goal = wander_to(home, i, 0);
    let mut legs = 0;
    let (mut last_report, mut last_swing, mut next_say) = (0.0, 0.0, 10.0 + (i % 20) as f64);
    let mut dead = false;
    let mut step = tokio::time::interval(STEP);
    let ability = world.classes.first().and_then(|c| {
        c.abilities
            .iter()
            .find(|a| a.target == "enemy")
            .map(|a| a.id.clone())
    });
    while Instant::now() < deadline {
        tokio::select! {
            m = heard.recv() => {
                let Some(m) = m else { bail!("{name} was disconnected") };
                let m = m.with_context(|| format!("{name} was dropped"))?;
                match m["type"].as_str().unwrap_or("") {
                    "appear" => see(&mut mobs, &m["character"]),
                    "snapshot" => for c in m["characters"].as_array().into_iter().flatten() { see(&mut mobs, c) },
                    "moved" => if let Some(s) = mobs.get_mut(&m["id"].as_i64().unwrap_or(0)) { s.at = three(&m["at"]) },
                    "vanish" => { mobs.remove(&m["id"].as_i64().unwrap_or(0)); }
                    "died" => {
                        let id = m["id"].as_i64().unwrap_or(0);
                        mobs.remove(&id);
                        if fighting == Some(id) { fighting = None; }
                        if id == i as i64 + 1 {
                            dead = true;
                            let _ = out.send(json!({"type": "release"}));
                        }
                    }
                    "correct" => {
                        // Something's in the way: go somewhere else.
                        at = three(&m["at"]);
                        fighting = None;
                        legs += 1;
                        goal = wander_to(home, i, legs);
                    }
                    "teleport" => {
                        at = three(&m["at"]);
                        if let Some(c) = m["continent"].as_str().filter(|c| *c != continent) {
                            continent = c.to_string();
                            ground = Ground::new(world.files.clone(), &continent);
                        }
                        mobs.clear();
                        fighting = None;
                    }
                    "error" => bail!("{name} was dropped: {}", m["message"]),
                    _ => {}
                }
            }
            _ = step.tick() => {
                let t = clock(start);
                if fighting.is_none() && !dead {
                    fighting = nearest(&mobs, at).map(|(id, _)| id);
                }
                let target = fighting.and_then(|id| mobs.get(&id).map(|s| s.at)).unwrap_or(goal);
                let (dx, dz) = (target[0] - at[0], target[2] - at[2]);
                let dist = dx.hypot(dz);
                let stop = if fighting.is_some() { FIGHT_FT } else { 3.0 };
                let yaw = dx.atan2(dz);
                if dist > stop {
                    let go = (SPEED_FT * STEP.as_secs_f64()).min(dist - stop);
                    let (x, z) = (at[0] + dx / dist * go, at[2] + dz / dist * go);
                    at = ground.standing(x, z).unwrap_or([x, at[1], z]);
                } else if fighting.is_none() {
                    legs += 1;
                    goal = wander_to(home, i, legs);
                }
                if t - last_report >= REPORT_EVERY {
                    last_report = t;
                    let moving = dist > stop;
                    let _ = out.send(json!({"type": "move", "t": t * 1000.0, "at": at, "yaw": yaw,
                        "move": {"forward": i64::from(moving), "gait": "run"}}));
                }
                if let (Some(id), Some(a)) = (fighting, &ability)
                    && dist <= stop + 4.0 && t - last_swing >= 1.5
                {
                    last_swing = t;
                    let _ = out.send(json!({"type": "attack", "target": id}));
                    let _ = out.send(json!({"type": "use", "ability": a, "target": id}));
                }
                if t >= next_say {
                    next_say = t + 30.0;
                    let _ = out.send(json!({"type": "chat", "kind": "say", "text": format!("{name} passing through")}));
                }
            }
        }
    }
    drop(out);
    let _ = writer.await;
    Ok(())
}

/// Counts a bot out of those playing as it stops.
struct Playing(Arc<Counts>);

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.playing.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Notes a unit a bot sees, if it's a mob that's alive.
fn see(mobs: &mut HashMap<i64, Seen>, c: &Value) {
    let id = c["id"].as_i64().unwrap_or(0);
    if id >= 0 || c["dead"].as_bool().unwrap_or(false) {
        return;
    }
    let hostile = c["reaction"].as_str().is_none_or(|r| r != "friendly");
    mobs.insert(
        id,
        Seen {
            at: three(&c["at"]),
            hostile,
        },
    );
}

/// The nearest hostile mob near enough to run at.
fn nearest(mobs: &HashMap<i64, Seen>, at: [f64; 3]) -> Option<(i64, f64)> {
    mobs.iter()
        .filter(|(_, s)| s.hostile)
        .map(|(&id, s)| (id, (s.at[0] - at[0]).hypot(s.at[2] - at[2])))
        .filter(|&(_, d)| d <= CHASE_FT)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Where a bot wanders next: a spot near its spawn, different for each bot and leg.
fn wander_to(home: [f64; 3], bot: usize, leg: usize) -> [f64; 3] {
    let seed = (bot as f64 * 2.399 + leg as f64 * 1.618) % std::f64::consts::TAU;
    let r = WANDER_FT * (0.3 + 0.7 * ((bot * 7 + leg * 13) % 10) as f64 / 10.0);
    [home[0] + r * seed.cos(), home[1], home[2] + r * seed.sin()]
}

fn three(v: &Value) -> [f64; 3] {
    let n = |i: usize| v[i].as_f64().unwrap_or(0.0);
    [n(0), n(1), n(2)]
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
    fn bots_wander_near_their_spawn() {
        for leg in 0..20 {
            let at = wander_to([100.0, 5.0, 200.0], 3, leg);
            assert!((at[0] - 100.0).hypot(at[2] - 200.0) <= WANDER_FT);
        }
    }
}
