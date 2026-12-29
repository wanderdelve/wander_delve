//! Breath and fatigue (water.go). A player whose head is under water uses up breath, and one
//! swimming in the open sea, out of reach of land, tires. Each runs out in a minute and fills
//! again ten times as fast; run out, it takes a tenth of its most health every 2 s, which absorbs
//! don't stop, till it's out of the water or dies. A status with a `waterBreathing` effect keeps
//! its breath. Mobs never drown or tire. A player in a cave's lava burns for a twentieth of its
//! most health each second. How mobs keep in or out of water as they find their way
//! comes with mobs.

use wanderdelve_protocol::messages::{BreathFromServer, ServerMessage};

use crate::combat::{Combat, hit};
use crate::state::CombatState;
use crate::time::{Duration, SECOND, Time};
use crate::unit::AirBar;

/// Seconds of breath.
pub const BREATH_S: f64 = 60.0;
/// Seconds a swimmer lasts in the open sea.
pub const FATIGUE_S: f64 = 60.0;
/// How many times as fast each fills as it runs out.
pub const AIR_REFILL: f64 = 10.0;
pub const AIR_HURT_EVERY: Duration = 2 * SECOND;
/// Of its most health, each time.
pub const AIR_HURT_SHARE: f64 = 0.1;
/// How high the head is over the feet.
pub const HEAD_FT: f64 = 5.5;
/// How far from land the open sea starts.
pub const OPEN_SEA_FT: f64 = 450.0;
/// Rings of places it looks for land in, out to OPEN_SEA_FT.
pub const OPEN_SEA_RINGS: i64 = 5;
/// Places on each ring.
pub const OPEN_SEA_WAYS: i64 = 16;
pub const OPEN_SEA_EVERY: Duration = SECOND;
/// Of its most health, each time lava burns it, and how often.
pub const LAVA_HURT_SHARE: f64 = 0.05;
pub const LAVA_EVERY: Duration = SECOND;
/// How far under the ground a character can be and still be on it, rather than in a cave under
/// it (movement.go's underFt).
pub const UNDER_FT: f64 = 2.0;

impl<S: CombatState> Combat<S> {
    /// Runs a player's breath and fatigue on by dt seconds.
    pub(crate) fn breathe(&mut self, u: i64, dt: f64, now: Time) {
        let (under, sea) = self.in_water(u);
        let more = self.stats_of(u, None, now).other("breath").max(0.0);
        let Some(a) = self
            .units
            .get_mut(&u)
            .and_then(|v| v.fighter.as_mut())
            .map(|f| &mut f.air)
        else {
            return;
        };
        // Its statuses can give it more breath (the `breath` stat, in seconds), looked at only
        // while it's under or still filling, as that costs more.
        if !a.started || under || a.breath.left < a.breath_most {
            a.breath_most = BREATH_S + more;
        }
        if !a.started {
            a.started = true;
            a.breath.left = a.breath_most;
            a.fatigue.left = FATIGUE_S;
        }
        let look = sea && !now.before(a.open_at);
        if !sea {
            a.open = false;
        }
        if look {
            let near = self.land_near(u);
            let a = &mut self
                .units
                .get_mut(&u)
                .expect("a unit")
                .fighter
                .as_mut()
                .expect("a fighter")
                .air;
            a.open_at = now.add(OPEN_SEA_EVERY);
            a.open = !near;
        }
        let breathes = self.breathes_water(u, now);
        let a = &self.units[&u].fighter.as_ref().expect("a fighter").air;
        let (most, open) = (a.breath_most, a.open);
        self.air_step(u, false, "breath", most, under && !breathes, dt, now);
        self.air_step(u, true, "fatigue", FATIGUE_S, open, dt, now);
        self.burn(u, now);
    }

    /// Burns a player in a cave's lava: a twentieth of its most health as it touches it, and
    /// each second it stays.
    fn burn(&mut self, u: i64, now: Time) {
        let lava = self.in_lava(u);
        let Some(a) = self
            .units
            .get_mut(&u)
            .and_then(|v| v.fighter.as_mut())
            .map(|f| &mut f.air)
        else {
            return;
        };
        if !lava {
            a.burn_at = Time::ZERO;
            return;
        }
        if now.before(a.burn_at) {
            return;
        }
        a.burn_at = now.add(LAVA_EVERY);
        let mut h = hit(u, u, "damage");
        h.environment = "lava".to_string();
        let most_health = self.units[&u].max_health;
        self.harm(None, u, most_health * LAVA_HURT_SHARE, &mut h, None, now);
        self.show_hit(u, u, h);
    }

    /// Whether a unit's feet are in a cave's lava.
    pub(crate) fn in_lava(&self, u: i64) -> bool {
        let Some(unit) = self.units.get(&u) else {
            return false;
        };
        let Some(g) = self.state.ground(&unit.body.continent) else {
            return false;
        };
        let at = unit.body.at;
        matches!(g.at(at[0], at[2]), Ok(Some(s)) if s.lava_for(at[1]).is_some())
    }

    fn bar(&mut self, u: i64, fatigue: bool) -> Option<&mut AirBar> {
        let a = &mut self.units.get_mut(&u)?.fighter.as_mut()?.air;
        Some(if fatigue { &mut a.fatigue } else { &mut a.breath })
    }

    /// Runs one bar on: down while `using`, and back up otherwise. Out, it hurts.
    #[allow(clippy::too_many_arguments)]
    fn air_step(&mut self, u: i64, fatigue: bool, kind: &str, most: f64, using: bool, dt: f64, now: Time) {
        let Some(b) = self.bar(u, fatigue) else {
            return;
        };
        let mut rate = 0.0;
        if using {
            rate = -1.0;
        } else if b.left < most {
            rate = AIR_REFILL;
        }
        b.left = (b.left + rate * dt).max(0.0).min(most);
        if !using && b.left >= most {
            rate = 0.0;
        }
        let left = b.left;
        if rate != b.told {
            b.told = rate;
            self.send(
                u,
                &ServerMessage::Breath(BreathFromServer {
                    kind: kind.to_string(),
                    left: (left * 10.0).round() / 10.0,
                    most,
                    rate,
                }),
            );
        }
        let Some(b) = self.bar(u, fatigue) else {
            return;
        };
        if !using || b.left > 0.0 {
            b.hurt_at = Time::ZERO;
            return;
        }
        if now.before(b.hurt_at) {
            return;
        }
        b.hurt_at = now.add(AIR_HURT_EVERY);
        let mut h = hit(u, u, "damage");
        h.environment = if fatigue { "fatigue" } else { "drowning" }.to_string();
        let most_health = self.units[&u].max_health;
        self.harm(None, u, most_health * AIR_HURT_SHARE, &mut h, None, now);
        self.show_hit(u, u, h);
    }

    /// Fills a player's breath and fatigue, as it dies, telling it they're full.
    pub(crate) fn unbreathe(&mut self, u: i64) {
        let Some(a) = self
            .units
            .get_mut(&u)
            .and_then(|v| v.fighter.as_mut())
            .map(|f| &mut f.air)
        else {
            return;
        };
        if !a.started {
            return;
        }
        let mut tell = Vec::new();
        let breath_most = a.breath_most.max(BREATH_S);
        for (bar, kind, most) in [
            (&mut a.breath, "breath", breath_most),
            (&mut a.fatigue, "fatigue", FATIGUE_S),
        ] {
            bar.left = most;
            bar.hurt_at = Time::ZERO;
            if bar.told != 0.0 {
                bar.told = 0.0;
                tell.push((kind, most));
            }
        }
        a.open = false;
        for (kind, most) in tell {
            self.send(
                u,
                &ServerMessage::Breath(BreathFromServer {
                    kind: kind.to_string(),
                    left: most,
                    most,
                    rate: 0.0,
                }),
            );
        }
    }

    /// Whether a unit's head is under water, and whether it's in the sea, at the surface or under
    /// it.
    pub(crate) fn in_water(&self, u: i64) -> (bool, bool) {
        let Some(unit) = self.units.get(&u) else {
            return (false, false);
        };
        let Some(g) = self.state.ground(&unit.body.continent) else {
            return (false, false);
        };
        let at = unit.body.at;
        let s = match g.at(at[0], at[2]) {
            Ok(Some(s)) => s,
            _ => return (false, false),
        };
        // In a cave's pool, its head under the level. Lava's never over a head.
        if let Some(w) = s.pool_for(at[1]) {
            return (w.level > at[1] + HEAD_FT, false);
        }
        if at[1] < s.ground - UNDER_FT {
            return (false, false); // off the land, or in a cave under it
        }
        let water = s.water_for(at[1]);
        if water.is_nan() || water <= at[1] {
            return (false, false);
        }
        (water > at[1] + HEAD_FT, s.water_type == "sea")
    }

    /// Whether there's land within OPEN_SEA_FT of a unit: ground over the water, or water that
    /// isn't the sea's.
    fn land_near(&self, u: i64) -> bool {
        let Some(unit) = self.units.get(&u) else {
            return false;
        };
        let Some(g) = self.state.ground(&unit.body.continent) else {
            return false;
        };
        let at = unit.body.at;
        for ring in 1..=OPEN_SEA_RINGS {
            let r = OPEN_SEA_FT * ring as f64 / OPEN_SEA_RINGS as f64;
            for way in 0..OPEN_SEA_WAYS {
                let angle = 2.0 * std::f64::consts::PI * way as f64 / OPEN_SEA_WAYS as f64;
                let s = match g.at(at[0] + r * angle.sin(), at[2] + r * angle.cos()) {
                    Ok(Some(s)) => s,
                    _ => continue, // off the land is the sea
                };
                if s.water.is_nan() || s.ground >= s.water || s.water_type != "sea" {
                    return true;
                }
            }
        }
        false
    }

    /// Whether what a unit holds lets it breathe under water.
    fn breathes_water(&self, u: i64, now: Time) -> bool {
        let Some(unit) = self.units.get(&u) else {
            return false;
        };
        unit.statuses.values().any(|held| {
            held.def
                .effects
                .iter()
                .any(|e| e.r#type == "waterBreathing" && self.holds(u, e, None, now))
        })
    }
}
