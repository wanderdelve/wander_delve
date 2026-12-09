//! The combat log and the combat meter (game/combatlog.go's wiring and meter.go): with the log
//! on, the layer passes on what it tells of each unit, and the log records each fight. With the
//! meter on, as each fight ends, each player in it hears how it went, for play's meter to show.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use wanderdelve_combat::Time;
use wanderdelve_combat::combatlog::{CombatLog, DailyFiles, Encounter, LogLayer};
use wanderdelve_protocol::messages::{FightSource, FightSummaryFromServer, ServerMessage};

use super::Game;

/// How many top sources of damage taken and dealt a summary lists.
pub const METER_SOURCES: usize = 3;

/// Where the combat log goes, a file a day in `dir`, and whether players hear how each fight went.
#[derive(Debug, Clone, Default)]
pub struct Logging {
    pub dir: Option<PathBuf>,
    pub meter: bool,
}

/// The combat log, the fights it's ended that the meter has yet to tell of, and when each
/// player's last fight ended.
pub struct Logged {
    pub log: CombatLog,
    pub ended: Arc<Mutex<Vec<Encounter>>>,
    pub last_fight: HashMap<i64, Time>,
}

impl Game {
    /// Logs fights as `logging` asks, if it asks for anything.
    pub fn with_logging(mut self, logging: &Logging) -> Game {
        if logging.dir.is_none() && !logging.meter {
            return self;
        }
        let out = logging
            .dir
            .as_ref()
            .map(|d| Box::new(DailyFiles::new(d.clone(), "combat")) as Box<dyn std::io::Write + Send>);
        let mut log = CombatLog::new(out);
        let ended = Arc::new(Mutex::new(Vec::new()));
        if logging.meter {
            let keep = ended.clone();
            log.ended = Some(Box::new(move |_, e: &Encounter| {
                if let Ok(mut v) = keep.lock() {
                    v.push(e.clone());
                }
            }));
        }
        self.combat.state.logging = Some(Vec::new());
        self.logged = Some(Logged {
            log,
            ended,
            last_fight: HashMap::new(),
        });
        self
    }

    /// Passes what the layer told of units to the log.
    pub(super) fn log_told(&mut self) {
        let Some(told) = self.combat.state.logging.as_mut().map(std::mem::take) else {
            return;
        };
        let now = self.time();
        let Some(l) = self.logged.as_mut() else { return };
        let layer = LogLayer {
            number: 1,
            world: self.world.name.clone(),
            cm: &self.combat,
        };
        for b in told {
            l.log.saw(&layer, &b, now);
        }
    }

    /// Logs where everyone fighting is, ends the fights that are over, and tells players in those
    /// how they went.
    pub(super) fn tick_log(&mut self, now: Time) {
        self.log_told();
        let Some(l) = self.logged.as_mut() else { return };
        let layer = LogLayer {
            number: 1,
            world: self.world.name.clone(),
            cm: &self.combat,
        };
        l.log.tick(&layer, now);
        let ended = l
            .ended
            .lock()
            .map(|mut v| std::mem::take(&mut *v))
            .unwrap_or_default();
        for e in ended {
            self.tell_meter(&e);
        }
    }

    /// Sends each player in a fight that's ended its summary.
    fn tell_meter(&mut self, e: &Encounter) {
        let end = e.lines.last().map_or(e.began, |l| Time((l.t * 1e9) as i64));
        for &id in &e.units {
            let Some(u) = self.combat.get(id).filter(|u| u.player) else {
                continue;
            };
            let mut s = summary_of(e, id);
            (s.health_end, s.max_health) = (u.health, u.max_health);
            s.resources_end = u
                .fighter
                .as_ref()
                .map(|f| f.resources.clone())
                .unwrap_or_default();
            let Some(l) = self.logged.as_mut() else { return };
            if let Some(before) = l.last_fight.insert(id, end) {
                s.downtime = wanderdelve_combat::time::secs(e.began.sub(before));
            }
            self.send(id, &ServerMessage::FightSummary(s));
        }
    }
}

/// What the meter reads of a hit.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Hit {
    r#type: String,
    effect: String,
    ability: String,
    ticked: String,
    avoided: String,
    from: i64,
    on: i64,
    amount: f64,
    missed: bool,
}

/// How a fight went for one player in it, from what it logged.
pub fn summary_of(e: &Encounter, player: i64) -> FightSummaryFromServer {
    let mut s = FightSummaryFromServer {
        fight: e.id,
        ..FightSummaryFromServer::default()
    };
    let mut names: HashMap<i64, String> = HashMap::new();
    let (mut taken, mut dealt): (BTreeMap<String, f64>, BTreeMap<String, f64>) = Default::default();
    let (mut first, mut last) = (0.0, 0.0);
    for line in &e.lines {
        last = line.t;
        match line.kind.as_str() {
            "who" => {
                let Some(u) = &line.unit else { continue };
                names.insert(u.id, u.name.clone());
                if u.id == player {
                    (s.health_start, s.max_health, s.resources_start) =
                        (u.health, u.max_health, u.resources.clone());
                } else if u.id < 0 {
                    s.mobs.push(u.name.clone());
                }
            }
            "end" => s.why = line.why.clone(),
            "event" => {
                let Some(m) = line
                    .event
                    .clone()
                    .and_then(|v| serde_json::from_value::<Hit>(v).ok())
                else {
                    continue;
                };
                if m.r#type != "hit" || m.effect != "damage" || m.missed || !m.avoided.is_empty() {
                    continue;
                }
                if first == 0.0 && (m.from == player || m.on == player) {
                    first = line.t;
                }
                let with = [&m.ticked, &m.ability]
                    .into_iter()
                    .find(|w| !w.is_empty())
                    .map_or("swing", |w| w.as_str());
                if m.on == player {
                    s.taken += m.amount;
                    let who = names.get(&m.from).map_or("someone", |n| n.as_str());
                    *taken.entry(format!("{who}: {with}")).or_default() += m.amount;
                } else if m.from == player {
                    s.dealt += m.amount;
                    *dealt.entry(with.to_string()).or_default() += m.amount;
                }
            }
            _ => {}
        }
    }
    if first > 0.0 {
        s.seconds = last - first;
    }
    (s.taken_from, s.dealt_with) = (top_sources(&taken), top_sources(&dealt));
    s
}

/// The sources that did most, most first.
fn top_sources(by: &BTreeMap<String, f64>) -> Vec<FightSource> {
    let mut all: Vec<(&String, &f64)> = by.iter().collect();
    all.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
    all.into_iter()
        .take(METER_SOURCES)
        .map(|(name, amount)| FightSource {
            name: name.clone(),
            amount: *amount,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wanderdelve_combat::combatlog::{LogLine, LoggedUnit};

    use super::*;

    fn who(t: f64, id: i64, name: &str) -> LogLine {
        LogLine {
            t,
            kind: "who".into(),
            unit: Some(LoggedUnit {
                id,
                name: name.into(),
                health: 80.0,
                max_health: 100.0,
                ..LoggedUnit::default()
            }),
            ..LogLine::default()
        }
    }

    fn event(t: f64, v: serde_json::Value) -> LogLine {
        LogLine {
            t,
            kind: "event".into(),
            event: Some(v),
            ..LogLine::default()
        }
    }

    #[test]
    fn a_summary_says_what_a_player_took_and_dealt_and_from_what() {
        let e = Encounter {
            id: 7,
            lines: vec![
                who(10.0, 1, "Ada"),
                who(10.0, -2, "Goblin"),
                event(
                    11.0,
                    json!({"type": "hit", "effect": "damage", "from": 1, "on": -2, "amount": 30, "ability": "bolt"}),
                ),
                event(
                    12.0,
                    json!({"type": "hit", "effect": "damage", "from": -2, "on": 1, "amount": 8}),
                ),
                event(
                    12.5,
                    json!({"type": "hit", "effect": "damage", "from": -2, "on": 1, "amount": 4, "missed": true}),
                ),
                event(
                    13.0,
                    json!({"type": "hit", "effect": "damage", "from": 1, "on": -2, "amount": 5, "ticked": "chill"}),
                ),
                LogLine {
                    t: 14.0,
                    kind: "end".into(),
                    why: "killed".into(),
                    ..LogLine::default()
                },
            ],
            ..Encounter::default()
        };
        let s = summary_of(&e, 1);
        assert_eq!((s.fight, s.why.as_str(), s.seconds), (7, "killed", 3.0));
        assert_eq!((s.taken, s.dealt, s.health_start), (8.0, 35.0, 80.0));
        assert_eq!(s.mobs, ["Goblin"]);
        assert_eq!(s.taken_from[0].name, "Goblin: swing");
        let dealt: Vec<&str> = s.dealt_with.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(dealt, ["bolt", "chill"]);
    }
}
