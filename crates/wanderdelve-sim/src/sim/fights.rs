//! Fights two ways: read back from a combat log, the game server's or a sim's, to say how they
//! went and to sim them again with the same setup (the combatcompare command); and described
//! (docs/schema/fight.schema.json), one pull for a group to be timed against (the fight command).

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use wanderdelve_combat::combatlog::{LogLine, LoggedUnit};
use wanderdelve_combat::typical::Typical;
use wanderdelve_rules::combat::base_line;
use wanderdelve_rules::rotation;
use wanderdelve_world::World;

use super::{Member, Run, Setup, Unit};
use wanderdelve_bots::Config as BotConfig;

/// One fight from a combat log.
#[derive(Clone, Debug, Default)]
pub struct LoggedFight {
    pub id: i64,
    pub world: String,
    /// Seconds since the Unix epoch.
    pub began: f64,
    pub end: f64,
    /// "killed" or "reset", "merged" when it went on in another fight, or "" when the log stops
    /// first.
    pub why: String,
    /// The units in it as they joined, by id, and the ids in the order they did.
    pub who: BTreeMap<i64, LoggedUnit>,
    pub order: Vec<i64>,
    pub events: Vec<Value>,
    pub wheres: Vec<LogLine>,
}

/// Reads every fight in a combat log, in the order they began.
pub fn read_fights(r: impl BufRead) -> Result<Vec<LoggedFight>, String> {
    let mut out: Vec<LoggedFight> = Vec::new();
    // Each fight's place in out, by id: the latest to begin with it.
    let mut by_id: BTreeMap<i64, usize> = BTreeMap::new();
    for line in r.lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let line: LogLine = serde_json::from_str(&line).map_err(|e| format!("a line of the log: {e}"))?;
        let i = match by_id.get(&line.fight) {
            Some(i) if line.kind != "begin" => *i,
            _ => {
                out.push(LoggedFight {
                    id: line.fight,
                    began: line.t,
                    ..LoggedFight::default()
                });
                by_id.insert(line.fight, out.len() - 1);
                out.len() - 1
            }
        };
        let f = &mut out[i];
        f.end = line.t;
        match line.kind.as_str() {
            "begin" => f.world = line.world.clone(),
            "who" => {
                if let Some(u) = &line.unit {
                    f.who.insert(u.id, u.clone());
                    f.order.push(u.id);
                }
            }
            "event" => f.events.extend(line.event.clone()),
            "where" => f.wheres.push(line),
            "end" => f.why = line.why.clone(),
            _ => {}
        }
    }
    Ok(out)
}

/// How a fight went for one player in it, as once reports a sim's, with what a sim can't know:
/// how long it stood about since its last fight, and how long it was moving.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Played {
    pub run: Run,
    pub downtime: f64,
    pub moving: f64,
}

impl LoggedFight {
    /// The ids of the players in the fight, in the order they joined it.
    pub fn players(&self) -> Vec<i64> {
        self.order.iter().copied().filter(|id| *id >= 0).collect()
    }

    /// The ids of the mobs in it, in the order they joined it.
    pub fn mobs(&self) -> Vec<i64> {
        self.order.iter().copied().filter(|id| *id < 0).collect()
    }

    /// How the fight went for a player in it, given the fight it had before.
    pub fn played_by(&self, player: i64, before: Option<&LoggedFight>) -> Played {
        let mut out = Played {
            run: Run {
                won: self.why == "killed",
                ..Run::default()
            },
            ..Played::default()
        };
        let r = &mut out.run;
        let text = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let int = |m: &Value, k: &str| m.get(k).and_then(Value::as_i64).unwrap_or(0);
        let num = |m: &Value, k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        for m in &self.events {
            match text(m, "type").as_str() {
                "hit" => {
                    let missed = m.get("missed").and_then(Value::as_bool).unwrap_or(false);
                    if missed || !text(m, "avoided").is_empty() || text(m, "effect") != "damage" {
                        continue;
                    }
                    if int(m, "on") == player {
                        r.damage_taken += num(m, "amount");
                    } else if int(m, "from") == player {
                        r.damage_dealt += num(m, "amount");
                        let with = [text(m, "ticked"), text(m, "ability")]
                            .into_iter()
                            .find(|s| !s.is_empty())
                            .unwrap_or_else(|| "swing".into());
                        *r.by_ability.entry(with).or_default() += num(m, "amount");
                    }
                }
                "used" if int(m, "id") == player => {
                    for c in m.get("cost").and_then(Value::as_array).into_iter().flatten() {
                        *r.spent.entry(text(c, "resource")).or_default() += num(c, "amount");
                    }
                }
                "died" => {
                    let id = int(m, "id");
                    if id < 0 {
                        r.kills += 1;
                    } else if id == player {
                        r.died = true;
                    }
                }
                _ => {}
            }
        }
        // The where lines give the time, health, resources and movement. Health lost counts from
        // where it began the fight.
        let mut last: Option<(&LoggedUnit, f64)> = None;
        let mut began: Option<f64> = None;
        for w in &self.wheres {
            for u in w.units.iter().filter(|u| u.id == player) {
                let from = *began.get_or_insert(u.health);
                if u.max_health > 0.0 {
                    r.health_lost = r.health_lost.max((from - u.health) / u.max_health);
                }
                for (k, v) in &u.resources {
                    if last.is_none() {
                        r.start.insert(k.clone(), *v);
                    }
                    r.end.insert(k.clone(), *v);
                }
                if let Some((was, t)) = last
                    && (u.moving || (u.at[0] - was.at[0]).hypot(u.at[2] - was.at[2]) > 1.0)
                {
                    out.moving += w.t - t;
                }
                last = Some((u, w.t));
            }
        }
        r.time_to_kill = self.end - self.began;
        if r.time_to_kill > 0.0 {
            r.dps = r.damage_dealt / r.time_to_kill;
        }
        if let Some(before) = before {
            out.downtime = self.began - before.end;
        }
        out
    }

    /// A sim of the fight as a player had it: its character, and anyone else's, in their gear,
    /// against the mobs that joined it at their levels, placed as they stood when they did, in
    /// the world given (which should be the one the fight was in).
    pub fn setup_of(&self, player: i64, world: Arc<World>) -> Result<Setup, String> {
        let me = self
            .who
            .get(&player)
            .filter(|u| !u.class.is_empty())
            .ok_or_else(|| format!("fight {} has no player {player}", self.id))?;
        let mobs = self.mobs();
        let Some(lead) = mobs.first().and_then(|id| self.who.get(id)) else {
            return Err(format!("fight {} has no mobs", self.id));
        };
        let mut s = Setup {
            class: me.class.clone(),
            level: me.level,
            specialization: me.spec.clone(),
            talents: me.talents.clone(),
            // What it wore, even nothing.
            gear: Some(me.gear.clone()),
            creature: lead.creature.clone(),
            creature_level: lead.level,
            distance: (me.at[0] - lead.at[0]).hypot(me.at[2] - lead.at[2]).max(5.0),
            limit: (3.0 * (self.end - self.began)).max(300.0),
            ..Setup::new(world)
        };
        let mut reach = s.distance;
        for m in mobs.iter().filter_map(|id| self.who.get(id)) {
            let at = [m.at[0] - lead.at[0], m.at[2] - lead.at[2]];
            reach = reach.max(at[0].hypot(at[1]));
            s.units.push(Unit {
                creature: m.creature.clone(),
                level: m.level,
                at,
                pack: if m.pack.is_empty() {
                    "fight".into()
                } else {
                    m.pack.clone()
                },
                cc: false,
                ..Unit::default()
            });
        }
        s.arena = (reach + 50.0).max(200.0);
        for o in self
            .players()
            .iter()
            .filter(|id| **id != player)
            .filter_map(|id| self.who.get(id))
        {
            s.group.push(Member {
                name: o.name.clone(),
                class: o.class.clone(),
                level: o.level,
                specialization: o.spec.clone(),
                talents: o.talents.clone(),
                gear: Some(o.gear.clone()).filter(|g| !g.is_empty()),
                ..Member::default()
            });
        }
        Ok(s)
    }

    /// What the design says a fight like this should come to (docs/balance.md's base line): the
    /// time to kill and the share of health lost, for its mobs one after another, at the
    /// player's level. Elites and the like aren't judged here.
    pub fn target(&self, player: i64) -> (f64, f64) {
        let level = self.who.get(&player).map_or(1, |u| u.level.max(1));
        let t = base_line(level);
        let n = self.mobs().len() as f64;
        (t.kill_time * n, t.health_per_kill() * n)
    }
}

/// Where a value sits among values, from 0 (under them all) to 100 (over them all).
pub fn percentile(values: &[f64], v: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let under = values.iter().filter(|x| **x < v).count();
    let same = values.iter().filter(|x| **x == v).count();
    100.0 * (under as f64 + same as f64 / 2.0) / values.len() as f64
}

/// A described fight.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FightFile {
    pub name: String,
    pub about: String,
    /// Everyone's level, the mobs' and the group's, unless they say their own.
    pub level: i64,
    /// The group's gear tier: a quality and item levels over typical, as "uncommon+10".
    pub gear: String,
    /// The pack, in kill order.
    pub mobs: Vec<FightMob>,
    pub group: Vec<FightMember>,
    /// How many seconds a fight may go before it's called off (300 when 0).
    pub limit: f64,
    /// Its one player fights as in a dungeon for one, holding the solo buffs.
    pub alone: bool,
}

/// One mob of the pack: a creature of the world's at a level, its health and damage times what
/// the creature's say, and whether it's marked for crowd control (members with it keep it on,
/// and the rest leave it be while there's anything else). The creature says whether it's melee
/// or a caster, and what it casts.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FightMob {
    pub creature: String,
    pub level: i64,
    pub health: f64,
    pub damage: f64,
    pub cc: bool,
}

/// One of the group: its role (tank, healer or damage), class, specialization, the rotation it
/// plays from its class's rotations file ("full" when blank), and its gear tier (the
/// fight's when blank).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FightMember {
    pub role: String,
    pub class: String,
    pub spec: String,
    pub rotation: String,
    pub gear: String,
}

/// The roles a member can play.
const FIGHT_ROLES: &[&str] = &["tank", "healer", "damage"];

/// How far the pack stand round its middle, and how far off the group starts, in feet.
const FIGHT_PACK_SPACING: f64 = 8.0;
const FIGHT_DISTANCE: f64 = 30.0;

/// Reads a fight description, named for its file when it doesn't name itself.
pub fn read_fight(path: &Path) -> Result<FightFile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut f: FightFile = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if f.name.is_empty() {
        f.name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    f.check().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(f)
}

/// Finds a class's rotations file, which has a spec's rotation by name, or None when it has
/// none (the bot then plays every ability it knows in its class's order).
pub type Rotations = Box<dyn FnMut(&str, &str, &str) -> Result<Option<PathBuf>, String>>;

/// Finds rotations in the classes' rotations files under dir, as stock-gameplay/rotations/knight.json for
/// stock-gameplay:warrior.
pub fn rotations_in(dir: &Path) -> Rotations {
    let dir = dir.to_path_buf();
    let mut files: BTreeMap<String, Option<(PathBuf, rotation::File)>> = BTreeMap::new();
    Box::new(move |class, spec, name| {
        if !files.contains_key(class) {
            let (place, base) = class.rsplit_once(['/', ':']).unwrap_or(("", class));
            let path = dir.join(place).join("rotations").join(format!("{base}.json"));
            let file = if path.exists() {
                Some((path.clone(), rotation::read(&path).map_err(|e| e.to_string())?))
            } else {
                None
            };
            files.insert(class.to_string(), file);
        }
        Ok(files
            .get(class)
            .and_then(Option::as_ref)
            .filter(|(_, f)| f.named(spec, name).is_some())
            .map(|(p, _)| p.clone()))
    })
}

impl FightFile {
    fn check(&self) -> Result<(), String> {
        if self.level < 1 {
            return Err("a fight needs a level".into());
        }
        if self.mobs.is_empty() || self.group.is_empty() || self.group.len() > 5 {
            return Err("a fight needs mobs and a group of 1 to 5".into());
        }
        for (i, m) in self.group.iter().enumerate() {
            if !FIGHT_ROLES.contains(&m.role.as_str()) || m.class.is_empty() {
                return Err(format!(
                    "member {} needs a class and a role, one of {}",
                    i + 1,
                    FIGHT_ROLES.join(", ")
                ));
            }
        }
        for (i, m) in self.mobs.iter().enumerate() {
            if m.creature.is_empty() || m.health < 0.0 || m.damage < 0.0 {
                return Err(format!(
                    "mob {} needs a creature, and no health or damage under 0",
                    i + 1
                ));
            }
        }
        Ok(())
    }

    /// The fight as a group sim in a world: the first size members of its group (all of it when
    /// 0), the first of them the setup's own character, every bot picking by focus, so the
    /// damage dealers kill the mobs in the order given.
    pub fn setup(
        &self,
        world: &World,
        mut rotations: Option<Rotations>,
        size: usize,
    ) -> Result<Setup, String> {
        let group = if size > 0 {
            &self.group[..size.min(self.group.len())]
        } else {
            &self.group[..]
        };
        let mut members = Vec::new();
        for m in group {
            let tier = [&m.gear, &self.gear]
                .into_iter()
                .find(|g| !g.is_empty())
                .map_or("uncommon", |g| g.as_str());
            let mut member = Member {
                class: m.class.clone(),
                level: self.level,
                specialization: m.spec.clone(),
                role: m.role.clone(),
                typical: Some(tier_of(tier)?),
                ..Member::default()
            };
            if let Some(find) = rotations.as_mut() {
                let name = if m.rotation.is_empty() {
                    "full"
                } else {
                    &m.rotation
                };
                if let Some(path) = find(&m.class, &m.spec, name)? {
                    member.bot = BotConfig::from_iter([
                        ("rotation".to_string(), Value::from(name)),
                        (
                            "rotations".to_string(),
                            Value::from(path.to_string_lossy().into_owned()),
                        ),
                    ]);
                }
            }
            members.push(member);
        }
        let (world, units) = self.place(world)?;
        let own = members.remove(0);
        Ok(Setup {
            class: own.class,
            level: self.level,
            specialization: own.specialization,
            typical: own.typical.unwrap_or_default(),
            role: own.role,
            bot: own.bot,
            group: members,
            units,
            distance: FIGHT_DISTANCE,
            targeting: "focus".into(),
            limit: self.limit,
            alone: self.alone,
            ..Setup::new(Arc::new(world))
        })
    }

    /// The world with a creature of its own for each mob whose health or damage differ from its
    /// creature's, and the pack placed round the middle in kill order.
    fn place(&self, w: &World) -> Result<(World, Vec<Unit>), String> {
        let mut out = w.clone();
        let mut units = Vec::new();
        let or_one = |n: f64| if n == 0.0 { 1.0 } else { n };
        for (i, m) in self.mobs.iter().enumerate() {
            let Some(c) = w.creature(&m.creature) else {
                return Err(format!("the world has no creature {:?}", m.creature));
            };
            let mut id = c.id.clone();
            if or_one(m.health) != 1.0 || or_one(m.damage) != 1.0 {
                let mut copied = (**c).clone();
                copied.id = format!("{}~fight{}", c.id, i + 1);
                copied.health = or_one(c.health) * or_one(m.health);
                copied.damage = or_one(c.damage) * or_one(m.damage);
                id = copied.id.clone();
                out.creatures.push(Arc::new(copied));
            }
            let a = 2.0 * PI * i as f64 / self.mobs.len() as f64;
            units.push(Unit {
                creature: id,
                level: if m.level == 0 { self.level } else { m.level },
                at: [a.sin() * FIGHT_PACK_SPACING, a.cos() * FIGHT_PACK_SPACING],
                pack: "fight".into(),
                cc: m.cc,
                ..Unit::default()
            });
        }
        out.creatures.sort_by(|a, b| a.id.cmp(&b.id));
        Ok((out, units))
    }
}

/// A gear tier's typical gear: a quality, and item levels over typical after a "+".
fn tier_of(tier: &str) -> Result<Typical, String> {
    let (quality, over) = tier.split_once('+').unwrap_or((tier, ""));
    let levels = if over.is_empty() {
        0
    } else {
        over.parse()
            .map_err(|_| format!("gear {tier:?}: item levels after the + aren't a number"))?
    };
    Ok(Typical {
        quality: quality.into(),
        levels,
        ..Typical::default()
    })
}

#[cfg(test)]
#[path = "fights_tests.rs"]
mod tests;
