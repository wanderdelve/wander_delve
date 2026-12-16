//! Patrols: a placed mob with one walks it at peace, from point to point in straight lines,
//! standing a pause at each. Where it is on its patrol comes from the clock, so it goes on while
//! no one's near to see it. A fight or a talk stops its clock: after one it goes back to where it
//! was, and on from there, so it never runs to catch up. It keeps how far behind that leaves it,
//! its offset, until no one has seen it for OFFSET_FORGOTTEN and no one is near where it would be
//! without it, so patrols made to walk in step come back into step (patrol.go).
//!
//! It keeps to the floor it's placed on, in a cave, on a bridge or in a building: its whole route's
//! floors are found as it's placed, each from the one before, so wherever its clock has it, it's on
//! the right one.

use wanderdelve_ground::Sample;
use wanderdelve_nav::{NavGround, horizontal};
use wanderdelve_protocol::messages::Move;

use crate::combat::Combat;
use crate::minds::{nearby, still};
use crate::placed::PLACE_SLACK_FT;
use crate::state::CombatState;

use crate::time::{Duration, SECOND, Time, seconds, secs};
use crate::water::UNDER_FT;

/// How often a patroller no one sees is moved on.
pub const PATROL_OFFSCREEN: Duration = SECOND;
/// Seconds a leg takes at least, so a patrol always moves on.
pub const PATROL_LEG_LEAST: f64 = 0.1;
/// Laps behind, after which a patrol starts over from now.
pub const PATROL_BEHIND: f64 = 10.0;
pub const OFFSET_FORGOTTEN: Duration = 30 * SECOND;
/// How fast a mob walks, ft a second (movement.go's walkFt).
pub const WALK_FT: f64 = 7.5;

/// How far apart along a patrol's route its floors are found.
const ROUTE_STEP_FT: f64 = 2.0;
/// The most a floor under the ground rises or falls in that. More is another level, as where the
/// route cuts through a cave's wall and only the land over it is there.
const SAME_LEVEL_FT: f64 = 6.0;

/// Where a patrol goes next from feet at this height, and whether that's under the ground: the
/// highest floor not far over them, or the next one up where that's nearer, as up a steep bank.
/// None where it's `under` the ground and there's no floor on its level, so it goes straight on.
pub(crate) fn floor_by(s: &Sample, feet: f64, under: bool) -> Option<(f64, bool)> {
    let tops = s.footholds.iter().chain(&s.floors).copied();
    let heights: Vec<f64> = tops.chain((!s.open).then_some(s.ground)).collect();
    let (near, over): (Vec<f64>, Vec<f64>) = heights.iter().partition(|&&h| h <= feet + PLACE_SLACK_FT);
    let below = near.into_iter().reduce(f64::max);
    let above = over.into_iter().reduce(f64::min);
    let floor = match (below, above) {
        (Some(b), Some(a)) if feet - b > a - feet => a,
        (Some(b), _) => b,
        (None, a) => a?,
    };
    if under && (floor - feet).abs() > SAME_LEVEL_FT {
        return None;
    }
    Some((floor, s.floors.contains(&floor) || floor < s.ground - UNDER_FT))
}

/// The floor nearest a height found between two of a route's, or that height where none's near.
fn nearest_floor(s: &Sample, height: f64) -> f64 {
    let tops = s.footholds.iter().chain(&s.floors).copied();
    tops.chain((!s.open).then_some(s.ground))
        .filter(|h| (h - height).abs() <= SAME_LEVEL_FT)
        .min_by(|a, b| (a - height).abs().total_cmp(&(b - height).abs()))
        .unwrap_or(height)
}

/// A mob's patrol and where it's up to: the leg it's on and when it set off on it.
#[derive(Debug, Clone, Default)]
pub struct Patrolling {
    /// On the floors it goes by.
    pub points: Vec<[f64; 3]>,
    /// The floors on the way from each point to the next, evenly spaced, both ends among them.
    pub routes: Vec<Vec<f64>>,
    pub r#loop: bool,
    /// Seconds it stands at each point, from min to max.
    pub pause: [f64; 2],
    /// Picks its pauses, from how it was placed.
    pub seed: u32,

    pub started: bool,
    /// Which of order() it's on.
    pub leg: usize,
    pub lap: i64,
    /// When it set off on this leg.
    pub from: Time,
    /// Seconds it stands at this leg's end.
    pub stand: f64,
    /// When it was last moved on while no one saw it.
    pub moved_at: Time,

    /// How far its clock is behind, from fights and talks.
    pub offset: Duration,
    /// When its clock stopped, while it's stopped.
    pub paused_at: Time,
    /// Since when no one has seen it, while it has an offset.
    pub unseen: Time,
}

impl Patrolling {
    /// Finds the floors along the route over `g`, starting from where the mob stands, `from`.
    pub fn find_floors(&mut self, g: &dyn NavGround, from: [f64; 3]) {
        let Some(&first) = self.points.first() else {
            return;
        };
        let mut under = matches!(g.at(from[0], from[2]), Ok(Some(s)) if from[1] < s.ground - UNDER_FT);
        let mut walk = |a: [f64; 3], b: [f64; 3]| -> Vec<f64> {
            let steps = (horizontal(a, b) / ROUTE_STEP_FT).ceil().max(1.0) as usize;
            let mut feet = a[1];
            let mut floors = vec![feet];
            for i in 1..=steps {
                let share = i as f64 / steps as f64;
                let (x, z) = (a[0] + (b[0] - a[0]) * share, a[2] + (b[2] - a[2]) * share);
                if let Ok(Some(s)) = g.at(x, z)
                    && let Some(next) = floor_by(&s, feet, under)
                {
                    (feet, under) = next;
                }
                floors.push(feet);
            }
            floors
        };
        self.points[0][1] = *walk(from, first).last().expect("both ends");
        let n = self.points.len();
        self.routes = Vec::new();
        for i in 1..n {
            let route = walk(self.points[i - 1], self.points[i]);
            self.points[i][1] = *route.last().expect("both ends");
            self.routes.push(route);
        }
        if self.r#loop && n > 1 {
            self.routes.push(walk(self.points[n - 1], self.points[0]));
        }
    }

    /// The floor's height `share` of the way from point `a` to point `b`, next to it in order.
    fn floor_between(&self, a: usize, b: usize, share: f64) -> f64 {
        let on = (a + 1) % self.points.len() == b;
        let (route, share) = match self.routes.get(a).filter(|_| on) {
            Some(route) => (Some(route), share),
            None => (self.routes.get(b), 1.0 - share), // going back the way it came
        };
        let Some(route) = route else {
            let (a, b) = (self.points[a][1], self.points[b][1]);
            return a + (b - a) * share;
        };
        let along = share * (route.len() - 1) as f64;
        let i = (along as usize).min(route.len() - 2);
        route[i] + (route[i + 1] - route[i]) * (along - i as f64)
    }

    /// The time a patrol's at: behind by its offset, and standing still while it's paused.
    pub fn clock(&self, now: Time) -> Time {
        let now = if self.paused_at.is_zero() {
            now
        } else {
            self.paused_at
        };
        now.add(-self.offset)
    }

    /// Stops a patrol's clock, if it's going.
    pub fn stop(&mut self, now: Time) {
        if self.paused_at.is_zero() {
            self.paused_at = now;
        }
    }

    /// Starts a patrol's clock again, as far behind as it stood still.
    pub fn go_on(&mut self, now: Time) {
        if !self.paused_at.is_zero() {
            self.offset += now.sub(self.paused_at);
            self.paused_at = Time::ZERO;
        }
    }

    /// The points a patrol goes to, in turn, before it starts the next lap: round them with loop,
    /// or out to the last and back without.
    pub fn order(&self) -> Vec<usize> {
        let n = self.points.len();
        let mut out: Vec<usize> = (0..n).collect();
        if !self.r#loop && n >= 2 {
            out.extend((1..n - 1).rev());
        }
        out
    }

    /// How long a patrol stands at the end of a leg on a lap: somewhere in its pause, the same
    /// each time it's asked.
    pub fn pause_for(&self, lap: i64, leg: usize) -> f64 {
        if self.pause[1] <= self.pause[0] {
            return self.pause[0].max(0.0);
        }
        let mut b = [0u8; 12];
        for (i, v) in [self.seed, lap as u32, leg as u32].into_iter().enumerate() {
            b[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        self.pause[0] + (self.pause[1] - self.pause[0]) * fnv32a(&b) as f64 / u32::MAX as f64
    }

    /// The longest a lap can take.
    pub fn lap_most(&self) -> f64 {
        let order = self.order();
        let mut total = 0.0;
        for (i, &at) in order.iter().enumerate() {
            let next = order[(i + 1) % order.len()];
            total += (horizontal(self.points[at], self.points[next]) / WALK_FT + self.pause[1])
                .max(PATROL_LEG_LEAST);
        }
        total
    }

    /// Where a patrol has a mob at a time: the place on the line it's walking, about on its floor
    /// there, which way it faces, and whether it's walking or standing.
    pub fn at(&mut self, now: Time) -> ([f64; 3], f64, bool) {
        let order = self.order();
        if self.points.len() == 1 {
            return (self.points[0], 0.0, false);
        }
        if !self.started || secs(now.sub(self.from)) > PATROL_BEHIND * self.lap_most() {
            (self.started, self.leg, self.lap, self.from) = (true, 0, 0, now);
            self.stand = self.pause_for(0, 0);
        }
        loop {
            let (from, to) = (order[self.leg], order[(self.leg + 1) % order.len()]);
            let (a, b) = (self.points[from], self.points[to]);
            let walk = horizontal(a, b) / WALK_FT;
            let took = secs(now.sub(self.from));
            let yaw = (b[0] - a[0]).atan2(b[2] - a[2]);
            if took < walk {
                let share = took / walk;
                return (
                    [
                        a[0] + (b[0] - a[0]) * share,
                        self.floor_between(from, to, share),
                        a[2] + (b[2] - a[2]) * share,
                    ],
                    yaw,
                    true,
                );
            }
            if took < (walk + self.stand).max(PATROL_LEG_LEAST) {
                return (b, yaw, false);
            }
            self.from = self.from.add(seconds((walk + self.stand).max(PATROL_LEG_LEAST)));
            self.leg += 1;
            if self.leg == order.len() {
                (self.leg, self.lap) = (0, self.lap + 1);
            }
            self.stand = self.pause_for(self.lap, self.leg);
        }
    }
}

/// FNV-1a, 32 bits, as Go's hash/fnv New32a.
fn fnv32a(b: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &c in b {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

/// Picks a patrol's pauses from the id it was placed with.
pub fn seed_of(id: &str) -> u32 {
    fnv32a(id.as_bytes())
}

impl<S: CombatState> Combat<S> {
    /// Puts a mob at peace where its patrol has it now, on its floor there. One no one sees is
    /// only moved on now and then.
    pub(crate) fn walk_patrol(&mut self, m: i64, seen: bool, now: Time) {
        let Some(d) = self.mob_mut(m) else {
            return;
        };
        if !seen && now.sub(d.patrol.moved_at) < PATROL_OFFSCREEN {
            return;
        }
        d.patrol.moved_at = now;
        let (spot, yaw, walking) = self.patrol_spot(m, now);
        let mv = if walking {
            Move {
                forward: 1,
                gait: "walk".to_string(),
                ..Move::default()
            }
        } else {
            still()
        };
        self.say(m, spot, yaw, mv, now);
    }

    /// Where a mob's patrol has it now, on its floor there.
    pub(crate) fn patrol_spot(&mut self, m: i64, now: Time) -> ([f64; 3], f64, bool) {
        let Some(u) = self.units.get_mut(&m) else {
            return ([0.0; 3], 0.0, false);
        };
        let continent = u.body.continent.clone();
        let Some(d) = u.mob.as_mut() else {
            return ([0.0; 3], 0.0, false);
        };
        let clock = d.patrol.clock(now);
        let (mut spot, yaw, walking) = d.patrol.at(clock);
        if let Some(g) = self.state.ground(&continent)
            && let Ok(Some(s)) = g.at(spot[0], spot[2])
        {
            spot[1] = nearest_floor(&s, spot[1]);
        }
        (spot, yaw, walking)
    }

    /// Runs a patroller's clock only while it walks its patrol: at peace, with no one talking to
    /// it and its talk not lingering. Whatever stops it, a fight, going home, dying or a talk, it
    /// goes on from where it stopped, its offset grown by the wait. One no one sees forgets its
    /// offset in time. think calls it each time, with whether anyone sees the mob.
    pub(crate) fn keep_patrol_clock(&mut self, m: i64, seen: bool, now: Time) {
        let Some(d) = self.mob_mut(m) else {
            return;
        };
        if !d.patrols() {
            return;
        }
        if !d.mind.mode.is_empty() || !d.talkers.is_empty() || now.before(d.resume_at) {
            d.patrol.stop(now);
            d.patrol.unseen = Time::ZERO;
            return;
        }
        d.patrol.go_on(now);
        if seen {
            d.patrol.unseen = Time::ZERO;
        } else {
            self.forget_offset(m, now);
        }
    }

    /// Puts a patrol no one sees back on the clock, once no one has seen it for OFFSET_FORGOTTEN
    /// and no one is near where the clock would have it.
    pub(crate) fn forget_offset(&mut self, m: i64, now: Time) {
        let Some(u) = self.units.get_mut(&m) else {
            return;
        };
        let continent = u.body.continent.clone();
        let Some(d) = u.mob.as_mut() else {
            return;
        };
        let p = &mut d.patrol;
        if p.offset == 0 || !p.paused_at.is_zero() {
            return;
        }
        if p.unseen.is_zero() {
            p.unseen = now;
            return;
        }
        if now.sub(p.unseen) < OFFSET_FORGOTTEN {
            return;
        }
        let mut plain = p.clone(); // where it would be, worked out on a copy, since `at` only goes forward
        plain.offset = 0;
        let (spot, _, _) = plain.at(now);
        for id in self.player_ids() {
            if self
                .units
                .get(&id)
                .is_some_and(|v| v.body.continent == continent && nearby(v.body.at, spot))
            {
                return;
            }
        }
        if let Some(d) = self.mob_mut(m) {
            (d.patrol.offset, d.patrol.unseen) = (0, Time::ZERO);
        }
    }
}
