//! A bot's behaviors, built by name from their config.

use std::fmt;

use serde_json::{Map, Value};

use super::controls::Controls;
use super::state::{State, distance};

/// A bot's behavior. The runner calls tick about ten times a second once the bot has entered,
/// with the time in seconds.
pub trait Strategy: Send {
    fn tick(&mut self, s: &mut State, c: &mut Controls, now: f64);

    /// The fight strategy, when this is one, for a sim to set and read.
    fn fight(&mut self) -> Option<&mut super::fight::Fight> {
        None
    }

    /// The hireling strategy, when this is one, for the game to direct.
    fn hireling(&mut self) -> Option<&mut super::hireling::Hireling> {
        None
    }
}

/// A strategy's config that doesn't make sense.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bad strategy config: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

pub type Config = Map<String, Value>;

/// The strategies a bot can run, by name.
const STRATEGIES: &[&str] = &["chat", "fight", "follow", "null", "route"];

/// Makes the strategy with that name from its config.
pub fn build(name: &str, config: &Config) -> Result<Box<dyn Strategy>, ConfigError> {
    match name {
        "null" => Ok(Box::new(Null)),
        "follow" => Ok(Box::new(Follow::new(config)?)),
        "chat" => Ok(Box::new(Chat::new(config)?)),
        "fight" => Ok(Box::new(super::fight::Fight::new(config)?)),
        "route" => Ok(Box::new(Route::new(config)?)),
        _ => Err(ConfigError(format!(
            "unknown strategy {name:?} (have: {})",
            STRATEGIES.join(", ")
        ))),
    }
}

/// Stands still.
pub struct Null;

impl Strategy for Null {
    fn tick(&mut self, _: &mut State, _: &mut Controls, _: f64) {}
}

/// Reads a config's start_at, [x, z] in continent feet, or None without one.
pub(super) fn start_at(config: &Config) -> Result<Option<[f64; 2]>, ConfigError> {
    let Some(v) = config.get("start_at") else {
        return Ok(None);
    };
    match v
        .as_array()
        .map(|a| a.iter().map(Value::as_f64).collect::<Vec<_>>())
    {
        Some(xz) if xz.len() == 2 && xz.iter().all(Option::is_some) => {
            Ok(Some([xz[0].unwrap_or(0.0), xz[1].unwrap_or(0.0)]))
        }
        _ => Err(ConfigError("start_at must be [x, z] in continent feet".into())),
    }
}

/// Says a line every so often, standing still, or first running to start_at, [x, z] in
/// continent feet. Config: {"text": "<line>", "kind": "say", "to": "<name, for a whisper>",
/// "every": 5, "start_at": [x, z]}, with every in seconds.
pub struct Chat {
    kind: String,
    text: String,
    to: String,
    every: f64,
    last: f64,
    start: Option<[f64; 2]>,
    going: bool,
}

impl Chat {
    fn new(config: &Config) -> Result<Chat, ConfigError> {
        let text = text_of(config, "text");
        if text.is_empty() {
            return Err(ConfigError("chat needs text".into()));
        }
        let kind = Some(text_of(config, "kind")).filter(|k| !k.is_empty());
        let every = config.get("every").and_then(Value::as_f64).filter(|e| *e > 0.0);
        let every = every.unwrap_or(5.0);
        Ok(Chat {
            kind: kind.unwrap_or_else(|| "say".into()),
            text,
            to: text_of(config, "to"),
            every,
            last: -every,
            start: start_at(config)?,
            going: false,
        })
    }
}

impl Strategy for Chat {
    fn tick(&mut self, _: &mut State, c: &mut Controls, now: f64) {
        if let Some([x, z]) = self.start {
            if !self.going {
                // It starts moving on the next step, so it waits a tick to see.
                c.move_toward(x, z, 3.0, None);
                self.going = true;
                return;
            }
            if c.forward != 0 {
                return;
            }
        }
        if now - self.last >= self.every {
            self.last = now;
            c.chat(&self.kind, &self.text, &self.to);
        }
    }
}

/// Runs toward another character once they're within notice feet, stopping stop feet away, and
/// stands still otherwise. Config: {"target": "<character name>", "notice_feet": 100,
/// "stop_feet": 5}. It runs by the way the server finds.
pub struct Follow {
    pub target: String,
    pub notice: f64,
    pub stop: f64,
}

impl Follow {
    fn new(config: &Config) -> Result<Follow, ConfigError> {
        let target = text_of(config, "target");
        if target.trim().is_empty() {
            return Err(ConfigError("follow needs a target (a character name)".into()));
        }
        let notice = number(config, "notice_feet", 100.0)?;
        let stop = number(config, "stop_feet", 5.0)?;
        if stop >= notice {
            return Err(ConfigError("stop_feet must be less than notice_feet".into()));
        }
        Ok(Follow { target, notice, stop })
    }
}

impl Strategy for Follow {
    fn tick(&mut self, s: &mut State, c: &mut Controls, _: f64) {
        match s.named(&self.target) {
            Some(t) if distance(c.at, t.at) <= self.notice => c.walk_to(t.at, self.stop),
            _ => c.stop(),
        }
    }
}

/// Runs to each of its points in turn, by the server's way, and quits at the last, or starts over
/// with loop. Config: {"to": [[x, z], ...], "loop": false, "stop_feet": 3}, the points in
/// continent feet.
pub struct Route {
    points: Vec<[f64; 2]>,
    looping: bool,
    stop: f64,
    next: usize,
}

impl Route {
    fn new(config: &Config) -> Result<Route, ConfigError> {
        let bad = || ConfigError("route needs to: a list of [x, z] points in continent feet".into());
        let points = config
            .get("to")
            .and_then(Value::as_array)
            .ok_or_else(bad)?
            .iter()
            .map(|p| {
                match p
                    .as_array()
                    .map(|a| a.iter().map(Value::as_f64).collect::<Vec<_>>())
                {
                    Some(xz) if xz.len() == 2 => Some([xz[0]?, xz[1]?]),
                    _ => None,
                }
            })
            .collect::<Option<Vec<[f64; 2]>>>()
            .filter(|points| !points.is_empty())
            .ok_or_else(bad)?;
        let stop = number(config, "stop_feet", 3.0)?;
        let looping = config.get("loop").and_then(Value::as_bool).unwrap_or(false);
        Ok(Route {
            points,
            looping,
            stop,
            next: 0,
        })
    }
}

impl Strategy for Route {
    fn tick(&mut self, _: &mut State, c: &mut Controls, _: f64) {
        let [x, z] = self.points[self.next];
        let to = [x, c.at[1], z];
        if distance(c.at, to) <= self.stop {
            self.next += 1;
            if self.next == self.points.len() {
                if !self.looping {
                    c.stop();
                    return c.quit("it's walked its route");
                }
                self.next = 0;
            }
            return;
        }
        // Asked to stop just as near as counts, it can stop a hair short and never count it.
        c.walk_to(to, self.stop / 2.0);
    }
}

fn text_of(config: &Config, key: &str) -> String {
    config
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Reads a config number, zero or more, as a number or a string: feet, a share or a rate.
pub fn number(config: &Config, key: &str, fallback: f64) -> Result<f64, ConfigError> {
    let Some(v) = config.get(key) else {
        return Ok(fallback);
    };
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    };
    match n {
        Some(n) if n >= 0.0 => Ok(n),
        _ => Err(ConfigError(format!("{key} must be a number, zero or more"))),
    }
}

/// Reads a config true or false, or the fallback when the key isn't there.
pub fn flag(config: &Config, key: &str, fallback: bool) -> Result<bool, ConfigError> {
    match config.get(key) {
        None => Ok(fallback),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(ConfigError(format!("{key} must be true or false"))),
    }
}
