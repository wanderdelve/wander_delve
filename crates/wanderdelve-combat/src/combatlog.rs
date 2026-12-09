//! The combat log (combatlog.go) records fights, as JSON lines, so fights people played can be
//! set beside the sims, which log the same way. It's off unless the server asks for it; nothing a
//! player sends turns it on.
//!
//! A fight is an encounter: it begins when a mob takes someone on, takes in everyone who joins it
//! (the mob's pack, those they hit or are hit by), and ends when its last mob dies or gives up.
//! Each line is one of:
//!
//!   - "begin": a fight's id, and its world and layer;
//!   - "who": a unit that joined it: a player's class, level, build and gear, or a mob's
//!     creature, level and pack, with where it is;
//!   - "event": one of the game's own messages about it (used, swung, hit, died, aggro, statusOn,
//!     statusGone, stopped), as players were sent it;
//!   - "where": once a second, everyone in it: where they are, their health, and a player's
//!     resources and whether it's moving;
//!   - "end": why it ended, "killed" or "reset", or "merged" when someone in it joined another
//!     fight, which takes it in: its units and mobs go on in that one, joining it anew.
//!
//! Go keeps a log's open fights by layer pointer; here a layer is its number. The meter that the
//! `ended` hook feeds (meter.go) isn't part of combat.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wanderdelve_rules::combat::Build;
use wanderdelve_rules::items::Item;

use crate::combat::Combat;
use crate::state::CombatState;
use crate::time::{SECOND, Time};

/// One line of the combat log.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LogLine {
    /// Seconds since the Unix epoch.
    pub t: f64,
    pub fight: i64,
    #[serde(rename = "type")]
    pub kind: String,
    /// begin: repo@sha.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub world: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub layer: i64,
    /// who
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<LoggedUnit>,
    /// event
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<Value>,
    /// where
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<LoggedUnit>,
    /// end
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// A unit as the combat log has it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LoggedUnit {
    pub id: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A player's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub level: i64,
    #[serde(rename = "specialization", skip_serializing_if = "String::is_empty")]
    pub spec: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub talents: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gear: Vec<Item>,
    /// A mob's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub creature: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pack: String,
    pub at: [f64; 3],
    pub health: f64,
    pub max_health: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub resources: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub most: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub moving: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dead: bool,
}

/// An open fight.
#[derive(Debug, Clone, Default)]
pub struct Encounter {
    pub id: i64,
    pub began: Time,
    /// Those still fighting.
    pub mobs: BTreeSet<i64>,
    /// Everyone in it.
    pub units: BTreeSet<i64>,
    /// When everyone's places were last logged.
    pub where_at: Time,
    /// What it's logged, for the meter.
    pub lines: Vec<LogLine>,
    pub keep_all: bool,
    /// Why it's over, once its last mob's gone, till the tick ends it.
    pub ending: String,
}

/// The layer a message was told on: its number, its world's repo@sha, and its combat, which
/// finds the units the log describes.
pub struct LogLayer<'a, S: CombatState> {
    pub number: i64,
    pub world: String,
    pub cm: &'a Combat<S>,
}

/// What `ended` is told: the layer and the fight that ended.
pub type Ended = Box<dyn FnMut(i64, &Encounter) + Send>;

/// Writes the combat log. Go's lock is the caller's: it's used under its layer's.
pub struct CombatLog {
    out: Option<Box<dyn Write + Send>>,
    next: i64,
    /// The open fights, by id.
    encounters: BTreeMap<i64, Encounter>,
    /// The open fights on each layer, by each unit in them.
    pub fights: BTreeMap<i64, BTreeMap<i64, i64>>,
    /// When set, is told each fight as it ends, with its lines (the combat meter).
    pub ended: Option<Ended>,
}

/// The messages the combat log keeps, by their type.
const LOGGED: [&str; 8] = [
    "used",
    "swung",
    "hit",
    "died",
    "aggro",
    "statusOn",
    "statusGone",
    "stopped",
];

/// What the log reads of a message.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Seen {
    id: i64,
    target: i64,
    from: i64,
    on: i64,
    effect: String,
}

impl CombatLog {
    /// Logs fights to out, or nowhere with none, as for the meter alone.
    pub fn new(out: Option<Box<dyn Write + Send>>) -> CombatLog {
        CombatLog {
            out,
            next: 0,
            encounters: BTreeMap::new(),
            fights: BTreeMap::new(),
            ended: None,
        }
    }

    /// An open fight.
    pub fn encounter(&self, id: i64) -> Option<&Encounter> {
        self.encounters.get(&id)
    }

    /// Is told each message the layer tells of a unit.
    pub fn saw<S: CombatState>(&mut self, l: &LogLayer<S>, b: &[u8], now: Time) {
        let kind = message_type(b);
        if !LOGGED.contains(&kind.as_str()) {
            return;
        }
        let Ok(event) = serde_json::from_slice::<Value>(b) else {
            return;
        };
        let m: Seen = serde_json::from_value(event.clone()).unwrap_or_default();
        let open = self.fights.entry(l.number).or_default().clone();
        let line = || LogLine {
            kind: "event".into(),
            event: Some(event.clone()),
            ..LogLine::default()
        };
        match kind.as_str() {
            "aggro" => {
                if !l.cm.unit(m.id, "").is_some_and(|u| u.mob.is_some()) {
                    return;
                }
                let e = open.get(&m.id).copied();
                if m.target == 0 {
                    // It gave up.
                    if let Some(e) = e {
                        self.write(e, line(), now);
                        if let Some(enc) = self.encounters.get_mut(&e) {
                            enc.mobs.remove(&m.id);
                            end_if_over(enc, "reset");
                        }
                    }
                    return;
                }
                let e = match e.or_else(|| open.get(&m.target).copied()) {
                    Some(e) => e,
                    None => self.begin(l, now),
                };
                let e = self.join(l, e, m.id, now);
                let e = self.join(l, e, m.target, now);
                if let Some(enc) = self.encounters.get_mut(&e) {
                    enc.mobs.insert(m.id);
                    enc.ending.clear();
                }
                self.write(e, line(), now);
            }
            "died" => {
                let Some(e) = open.get(&m.id).copied() else {
                    return;
                };
                self.write(e, line(), now);
                if let Some(enc) = self.encounters.get_mut(&e) {
                    enc.mobs.remove(&m.id);
                    end_if_over(enc, "killed");
                }
            }
            "hit" => {
                let mut e = open.get(&m.from).or_else(|| open.get(&m.on)).copied();
                if e.is_none() {
                    // A player's first hit on a mob, before it's turned on them, starts the fight.
                    let (Some(from), Some(on)) = (l.cm.unit(m.from, ""), l.cm.unit(m.on, "")) else {
                        return;
                    };
                    let creature = |u: &crate::Unit| u.mob.as_ref().is_some_and(|d| d.creature.is_some());
                    if m.effect != "damage"
                        || dead(from)
                        || dead(on)
                        || from.mob.is_none() == on.mob.is_none()
                        || (from.mob.is_some() && !creature(from))
                        || (on.mob.is_some() && !creature(on))
                    {
                        return;
                    }
                    let mob = if from.mob.is_some() { from.id } else { on.id };
                    let begun = self.begin(l, now);
                    if let Some(enc) = self.encounters.get_mut(&begun) {
                        enc.mobs.insert(mob);
                    }
                    e = Some(begun);
                }
                let e = self.join(l, e.expect("a fight"), m.from, now);
                let e = self.join(l, e, m.on, now);
                self.write(e, line(), now);
            }
            _ => {
                if let Some(e) = open.get(&m.id).copied() {
                    self.write(e, line(), now);
                }
            }
        }
    }

    fn begin<S: CombatState>(&mut self, l: &LogLayer<S>, now: Time) -> i64 {
        self.next += 1;
        let id = self.next;
        self.encounters.insert(
            id,
            Encounter {
                id,
                began: now,
                keep_all: self.ended.is_some(),
                ..Encounter::default()
            },
        );
        let line = LogLine {
            kind: "begin".into(),
            world: l.world.clone(),
            layer: l.number,
            ..LogLine::default()
        };
        self.write(id, line, now);
        id
    }

    /// Puts a unit in a fight, saying who it is. A unit already in another fight brings that
    /// fight in with it. It says the fight the unit's in now: Go's pointer stays the same one,
    /// as does this id.
    fn join<S: CombatState>(&mut self, l: &LogLayer<S>, e: i64, id: i64, now: Time) -> i64 {
        if id == 0 || self.encounters.get(&e).is_none_or(|enc| enc.units.contains(&id)) {
            return e;
        }
        if let Some(other) = self.fights.get(&l.number).and_then(|f| f.get(&id)).copied()
            && other != e
        {
            self.merge(l, other, e, now);
            return e;
        }
        let Some(u) = l.cm.unit(id, "") else {
            return e;
        };
        if let Some(enc) = self.encounters.get_mut(&e) {
            enc.units.insert(id);
        }
        self.fights.entry(l.number).or_default().insert(id, e);
        let mut who = logged_unit(l, u);
        if let (true, Some(f)) = (u.player, u.fighter.as_ref())
            && let Some(class) = &f.class
        {
            who.class = class.id.clone();
            who.level = f.level;
            let Build {
                specialization,
                talents,
            } = f.build.clone();
            who.spec = specialization;
            who.talents = talents;
            who.gear = f.gear.clone();
        }
        if let Some(m) = &u.mob
            && let Some(c) = &m.creature
        {
            who.creature = c.id.clone();
            who.level = u.body.level;
            who.pack = m.placing.pack.clone();
        }
        let line = LogLine {
            kind: "who".into(),
            unit: Some(who),
            ..LogLine::default()
        };
        self.write(e, line, now);
        e
    }

    /// Ends one open fight, from, as part of another, into: everyone in it joins into, its mobs
    /// still fighting fight on in into, and into keeps its lines for the meter.
    fn merge<S: CombatState>(&mut self, l: &LogLayer<S>, from: i64, into: i64, now: Time) {
        let lines = self
            .encounters
            .get(&from)
            .map(|enc| enc.lines.clone())
            .unwrap_or_default();
        let end = LogLine {
            kind: "end".into(),
            why: "merged".into(),
            ..LogLine::default()
        };
        self.write(from, end, now);
        let Some(gone) = self.encounters.remove(&from) else {
            return;
        };
        if let Some(open) = self.fights.get_mut(&l.number) {
            for id in &gone.units {
                open.remove(id);
            }
        }
        for id in &gone.units {
            self.join(l, into, *id, now);
        }
        let Some(enc) = self.encounters.get_mut(&into) else {
            return;
        };
        enc.mobs.extend(gone.mobs.iter().copied());
        if !gone.mobs.is_empty() {
            enc.ending.clear();
        }
        if gone.began.before(enc.began) {
            enc.began = gone.began;
        }
        if enc.keep_all {
            enc.lines.extend(lines);
            // Rust's sort is stable, as Go's SortStableFunc.
            enc.lines.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
    }

    /// Ends a fight.
    fn end<S: CombatState>(&mut self, l: &LogLayer<S>, e: i64, why: &str, now: Time) {
        self.log_where(l, e, now);
        let line = LogLine {
            kind: "end".into(),
            why: why.into(),
            ..LogLine::default()
        };
        self.write(e, line, now);
        let Some(enc) = self.encounters.remove(&e) else {
            return;
        };
        if let Some(open) = self.fights.get_mut(&l.number) {
            for id in &enc.units {
                if open.get(id) == Some(&e) {
                    open.remove(id);
                }
            }
        }
        if let Some(ended) = self.ended.as_mut() {
            ended(l.number, &enc);
        }
    }

    /// Drops a layer that's gone, with any fight still open on it.
    pub fn forget(&mut self, layer: i64) {
        if let Some(open) = self.fights.remove(&layer) {
            for e in open.values() {
                self.encounters.remove(e);
            }
        }
    }

    /// Logs where everyone in each fight on the layer is, once a second, and ends the fights
    /// that are over.
    pub fn tick<S: CombatState>(&mut self, l: &LogLayer<S>, now: Time) {
        let open = self.fights.get(&l.number).cloned().unwrap_or_default();
        let mut seen = BTreeSet::new();
        for e in open.values() {
            // One gone with a fight that ended this tick is passed over.
            let Some(enc) = self.encounters.get(e) else {
                continue;
            };
            if !seen.insert(*e) {
                continue;
            }
            if !enc.ending.is_empty() {
                let why = enc.ending.clone();
                self.end(l, *e, &why, now);
            } else if now.sub(enc.where_at) >= SECOND {
                self.log_where(l, *e, now);
            }
        }
    }

    fn log_where<S: CombatState>(&mut self, l: &LogLayer<S>, e: i64, now: Time) {
        let Some(enc) = self.encounters.get_mut(&e) else {
            return;
        };
        enc.where_at = now;
        let units = enc
            .units
            .iter()
            .filter_map(|id| l.cm.unit(*id, ""))
            .map(|u| logged_unit(l, u))
            .collect();
        let line = LogLine {
            kind: "where".into(),
            units,
            ..LogLine::default()
        };
        self.write(e, line, now);
    }

    fn write(&mut self, e: i64, mut line: LogLine, now: Time) {
        line.t = now.0.div_euclid(1_000_000) as f64 / 1000.0;
        line.fight = e;
        if let Some(enc) = self.encounters.get_mut(&e)
            && enc.keep_all
        {
            enc.lines.push(line.clone());
        }
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let Ok(mut b) = serde_json::to_vec(&line) else {
            return;
        };
        b.push(b'\n');
        let _ = out.write_all(&b);
    }
}

fn dead(u: &crate::Unit) -> bool {
    u.body.dead || (u.player && u.death.fallen())
}

fn logged_unit<S: CombatState>(l: &LogLayer<S>, u: &crate::Unit) -> LoggedUnit {
    let mut out = LoggedUnit {
        id: u.id,
        name: u.body.name.clone(),
        at: u.body.at,
        health: u.health,
        max_health: u.max_health,
        dead: dead(u),
        moving: u.body.mv.forward != 0 || u.body.mv.strafe != 0,
        ..LoggedUnit::default()
    };
    if let (true, Some(f)) = (u.player, u.fighter.as_ref()) {
        out.resources = f.resources.clone();
        out.most = l.cm.most(u.id);
    }
    out
}

/// Marks a fight over once it has no mobs left, for the tick to end, so what lands in the same
/// moment, as the hit that killed the last, goes in it.
fn end_if_over(e: &mut Encounter, why: &str) {
    if e.mobs.is_empty() {
        e.ending = why.to_string();
    }
}

/// A message's type, from the start of its JSON, as the game encodes them.
pub fn message_type(b: &[u8]) -> String {
    const HEAD: &[u8] = br#"{"type":""#;
    let Some(rest) = b.strip_prefix(HEAD) else {
        return String::new();
    };
    match rest.iter().position(|&c| c == b'"') {
        Some(i) => String::from_utf8_lossy(&rest[..i]).into_owned(),
        None => String::new(),
    }
}

/// Writes to a file a day in a folder, `<name>-<date>.jsonl` by the UTC date, appending, and
/// drops what it can't write (combatlog.go's DailyFiles).
pub struct DailyFiles {
    dir: PathBuf,
    name: String,
    open: Mutex<Option<(String, File)>>,
}

impl DailyFiles {
    pub fn new(dir: impl Into<PathBuf>, name: &str) -> DailyFiles {
        DailyFiles {
            dir: dir.into(),
            name: name.to_string(),
            open: Mutex::new(None),
        }
    }
}

impl Write for DailyFiles {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let day = utc_day(std::time::SystemTime::now());
        let open = self.open.get_mut().map_err(|_| io::Error::other("poisoned"))?;
        if open.as_ref().is_none_or(|(d, _)| *d != day) {
            *open = None;
            std::fs::create_dir_all(&self.dir)?;
            let path = self.dir.join(format!("{}-{day}.jsonl", self.name));
            let f = OpenOptions::new().create(true).append(true).open(path)?;
            *open = Some((day, f));
        }
        open.as_mut().expect("a file").1.write(b)
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.open.get_mut().map_err(|_| io::Error::other("poisoned"))? {
            Some((_, f)) => f.flush(),
            None => Ok(()),
        }
    }
}

/// The UTC date of a moment, as 2006-01-02.
fn utc_day(t: std::time::SystemTime) -> String {
    let secs = t
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// The proleptic Gregorian date of a count of days since 1970-01-01 (Howard Hinnant's
/// civil_from_days).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_come_out_as_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
