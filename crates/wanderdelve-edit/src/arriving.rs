//! Where players arrive in the place that's open, out of its portals and by its Linkstones, and the
//! mobs that could attack them there: there's never meant to be a fight where you arrive.

use std::f64::consts::TAU;
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_combat::{AGGRO_MOST_FT, WANDER_FT, creature_aggro};
use wanderdelve_ground::Ground;
use wanderdelve_nav::{distance, horizontal, reaches, standing_on, walk_line};
use wanderdelve_server::game::LINKSTONE_REACH_FT;
use wanderdelve_source::records::Texts;
use wanderdelve_world::dungeons::End;
use wanderdelve_world::source::Source;
use wanderdelve_world::{Creature, Levels};

use crate::Editing;
use crate::ready::Found;
use crate::units::Unit;

/// How near a Linkstone's middle someone by it stands, ft, and how many ways round it are looked at.
const BY_FT: f64 = 4.0;
const ROUND: usize = 8;
/// How far apart the places a patrol goes through are looked at, ft.
const STEP_FT: f64 = 5.0;

/// Somewhere players arrive: what brings them, as a sentence has it, and the places they can come out
/// at.
struct Arrival {
    by: String,
    at: Vec<[f64; 3]>,
}

/// The places round a Linkstone standing at `at` that one who clicked another can come out at: as far
/// from it as a click reaches, where they can walk to it.
pub(crate) fn places_round(ground: &Ground, at: [f64; 3]) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for n in 0..ROUND {
        let (sin, cos) = (TAU * n as f64 / ROUND as f64).sin_cos();
        let off = |ft: f64| stood(ground, [at[0] + sin * ft, at[1], at[2] + cos * ft]);
        let Some(near) = off(BY_FT).filter(|p| (p[1] - at[1]).abs() <= BY_FT) else {
            continue;
        };
        out.push(near);
        out.extend(
            off(LINKSTONE_REACH_FT).filter(|&far| reaches(ground, near, far) && reaches(ground, far, near)),
        );
    }
    out
}

/// `at` with its feet on what there is to stand on there.
fn stood(ground: &Ground, at: [f64; 3]) -> Option<[f64; 3]> {
    let sample = ground.at(at[0], at[2]).ok()?;
    Some([at[0], standing_on(ground, &sample, at[1]), at[2]])
}

/// The places a mob at home at `home` is at peace: there, and along its patrol or as far as it wanders.
fn haunts(ground: &Ground, u: &Unit, home: [f64; 3]) -> Vec<[f64; 3]> {
    let mut out = vec![home];
    let mut points = u.patrol_points();
    if points.is_empty() {
        let wander = u
            .settings
            .get("wander")
            .and_then(Value::as_f64)
            .unwrap_or(WANDER_FT);
        for n in (0..ROUND).filter(|_| wander > 0.0) {
            let (sin, cos) = (TAU * n as f64 / ROUND as f64).sin_cos();
            let to = [home[0] + sin * wander, home[1], home[2] + cos * wander];
            out.push(walk_line(ground, home, to).0);
        }
        return out;
    }
    let goes_round = u
        .settings
        .get("patrol")
        .and_then(|p| p.get("loop"))
        .and_then(Value::as_bool);
    if goes_round == Some(true) {
        points.push(points[0]);
    }
    let mut feet = home[1];
    for leg in points.windows(2) {
        let [[ax, az], [bx, bz]] = [leg[0], leg[1]];
        let steps = ((bx - ax).hypot(bz - az) / STEP_FT).ceil().max(1.0) as usize;
        for n in 0..=steps {
            let t = n as f64 / steps as f64;
            let Some(at) = stood(ground, [ax + (bx - ax) * t, feet, az + (bz - az) * t]) else {
                continue;
            };
            feet = at[1];
            out.push(at);
        }
    }
    out
}

impl Editing {
    /// The Land's ground as it's edited, what's placed on it and its caves unsaved too, as the game
    /// would walk it, and its dungeon settings on an instanced Land.
    pub(crate) fn ground_as_edited(
        &self,
    ) -> Result<(Ground, Option<wanderdelve_world::dungeons::Dungeon>), String> {
        let source = Arc::new(self.source_as_edited()?);
        let dungeon = wanderdelve_world::dungeons::dungeons_in(&source).remove(self.land());
        let placed = self
            .terrain()
            .read_placed(wanderdelve_source::placements::Placements::clone);
        let caves = self.package.lands[&self.land].caves.clone();
        Ok((
            Ground::of_placed(source, self.land(), placed).with_caves(caves),
            dungeon,
        ))
    }

    /// The Land's ground as it's edited, for a check of its own to walk, such as the cave tools'
    /// lips: its caves and what's placed on it unsaved too.
    pub fn cave_ground(&self) -> Result<Ground, String> {
        Ok(self.ground_as_edited()?.0)
    }

    /// The Land that's open as the game reads it: its records and the package's own as they stand,
    /// such as a structure not yet saved, and the rest as it's saved.
    pub(crate) fn source_as_edited(&self) -> Result<Source, String> {
        let set = self.surface.as_ref().and_then(|s| s.set.clone());
        let set = set.ok_or("the packages haven't been read")?;
        let records = Texts::from(&self.package.lands[&self.land].records);
        let mut source = Source::package(Arc::new(set), self.slug()).map_err(|e| e.to_string())?;
        source.records = Arc::new(Texts::from(&self.package.records));
        Ok(source.with_land(self.land(), records))
    }

    /// Where players arrive here on `ground`.
    fn arriving(&self, ground: &Ground) -> Vec<Arrival> {
        let portals = self.portals_seen().into_iter().filter(|e| e.joined.is_some());
        let portals = portals.map(|e| Arrival {
            by: format!("out of portal {}", e.portal.name),
            at: vec![End::new(e.portal.at, e.portal.yaw).clear()],
        });
        let stones = self.stones_arrived_at().into_iter().map(|s| Arrival {
            by: format!("by Linkstone {}", s.name),
            at: places_round(ground, s.at),
        });
        portals.chain(stones).collect()
    }

    /// The mobs here that could attack players where they arrive, from where they stand, wander or
    /// patrol. Those of a faction aren't looked at, as whom they attack goes by standing.
    pub(crate) fn arrivals_not_ready(&mut self) -> Result<Vec<Found>, String> {
        let joined = self.portals_seen().iter().any(|e| e.joined.is_some());
        if !joined && self.stones_arrived_at().is_empty() {
            return Ok(Vec::new());
        }
        let (ground, dungeon) = self.ground_as_edited()?;
        let lowest = dungeon.map(|d| d.levels[0]);
        let arrivals = self.arriving(&ground);
        let mut out = Vec::new();
        for u in self.units() {
            let Some(radius) = self.notices_from(&u, lowest) else {
                continue;
            };
            let Some(home) = stood(&ground, [u.at.0, u.at.1.unwrap_or(f64::MAX), u.at.2]) else {
                continue;
            };
            // Most mobs are nowhere near.
            let strays = u
                .settings
                .get("wander")
                .and_then(Value::as_f64)
                .unwrap_or(WANDER_FT);
            let strays = u
                .patrol_points()
                .iter()
                .fold(strays, |far, p| far.max(horizontal(home, [p[0], 0.0, p[1]])));
            let near = |at: &[f64; 3]| horizontal(*at, home) <= radius + strays;
            if !arrivals.iter().flat_map(|a| &a.at).any(near) {
                continue;
            }
            let haunts = haunts(&ground, &u, home);
            let attacked = |at: &[f64; 3]| {
                let sees = |from: &&[f64; 3]| {
                    distance(**from, *at) <= radius && ground.sees(**from, *at).unwrap_or(true)
                };
                haunts.iter().find(sees).copied()
            };
            let hit = arrivals.iter().find_map(|a| {
                let found = a.at.iter().find_map(|at| Some((*at, attacked(at)?)));
                found.map(|(at, from)| (&a.by, at, from))
            });
            let Some((by, at, from)) = hit else { continue };
            out.push(Found {
                kind: "unit",
                id: u.id.clone(),
                name: self.unit_name(&u),
                why: "arrival".into(),
                say: format!("it could attack players as they come {by}"),
                fixes: vec!["move it, or where it wanders or patrols, farther off or out of sight".into()],
                at: Some([home[0], home[2]]),
                spots: vec![from, at],
                ..Found::default()
            });
        }
        Ok(out)
    }

    /// How far off mob `u` notices players, who are at least level `lowest` here or else its own
    /// level, if it attacks whoever it notices.
    fn notices_from(&mut self, u: &Unit, lowest: Option<i64>) -> Option<f64> {
        if u.is_npc() {
            return None;
        }
        let record = self.among().named("creatures", u.kind())?.clone();
        let c: Creature = serde_json::from_value(Value::Object(record)).ok()?;
        let own = u
            .settings
            .get("faction")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !own.is_empty() || !c.faction.is_empty() || !matches!(&*c.reaction, "" | "hostile") {
            return None;
        }
        let level = u
            .own_levels()
            .or_else(|| c.levels.map(|Levels(l)| l))
            .unwrap_or([1, 1])[1];
        let over = level - lowest.unwrap_or(level);
        let share = (1.0 + 0.1 * over as f64).clamp(0.25, 2.0);
        Some((creature_aggro(&c) * share).min(AGGRO_MOST_FT))
    }
}
