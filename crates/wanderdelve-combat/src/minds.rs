//! What placed mobs do on their own: wander near home, notice players, chase and fight them, and
//! go home when led too far. Numbers here are placeholders until mobs' numbers are worked out
//! (mobMinds.go).

use std::f64::consts::PI;

use wanderdelve_ground::TILE_FT;
use wanderdelve_nav::{
    NavGround, PATH_FAR_FT, RUN_FT, SWIM_FT, find_path, goes_straight, horizontal, same_level, stopping_at,
    swim_at, swims_at,
};
use wanderdelve_protocol::messages::Move;
use wanderdelve_rules::combat::{can_swing, holds_still};
use wanderdelve_world::{Creature, PACK_FT};

use crate::combat::{Combat, distance};
use crate::facts::melee_reach;
use crate::patrol::WALK_FT;
use crate::placed::{MOB_SWING, creature_health, creature_swing, reaction_of};
use crate::state::CombatState;
use crate::stealth::{SHADE_SEEN, stealthed};
use crate::time::{Duration, MILLISECOND, Time, seconds, secs};
use crate::unit::{Mind, MobPart, Unit};

/// How near a hostile mob notices you, when its creature doesn't say.
pub const AGGRO_FT: f64 = 60.0;
/// The furthest any mob notices anyone, whatever its creature says or its level.
pub const AGGRO_MOST_FT: f64 = 200.0;
/// How near a mob the members of the party that pulls it have to be to count toward the group it
/// grows for.
pub const GROUP_FT: f64 = 150.0;

impl<S: CombatState> Combat<S> {
    /// Has a mob at peace fight a unit, as it noticed or was hit by it, which goes on its threat
    /// table.
    pub(crate) fn engage(&mut self, m: i64, t: i64, now: Time) {
        let t = self.for_mobs(t);
        if !self.placed_alive(m) || !self.mode_of(m).is_empty() || !self.fightable(m, t) {
            return;
        }
        let Some(u) = self.units.get_mut(&m) else {
            return;
        };
        let at = u.body.at;
        if let Some(f) = u.fighter.as_mut() {
            f.since.insert("combatStart".to_string(), now); // its fight begins as it's pulled
        }
        let Some(d) = u.mob.as_mut() else {
            return;
        };
        d.mind = Mind {
            mode: "fight".to_string(),
            target: t,
            swing_at: now,
            threat: [(t, 0.0)].into(),
            phasing: crate::phases::Phasing::begun(now),
            ..Mind::default()
        };
        if d.patrols() {
            d.home = at; // it's led away from here, and comes back to go on from here
        }
        self.faces(t, m);
        self.size_for_group(m, t);
        self.fight_changes(m, true, false);
        self.tell_boss(m, "");
        self.rally(m, t, now);
    }

    /// Grows a mob that scales to the group that pulls it: the party of `t`, or of its summoner,
    /// counting those alive within GROUP_FT, but never under what it was built for.
    pub(crate) fn size_for_group(&mut self, m: i64, t: i64) {
        let t = self.summoned(t).map_or(t, |s| s.owner);
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let Some(d) = u.mob.as_ref() else {
            return;
        };
        if !d.scales {
            return;
        }
        let (continent, at, built) = (u.body.continent.clone(), u.body.at, d.built);
        let n = self
            .state
            .party_of(t)
            .into_iter()
            .filter(|&v| {
                self.units
                    .get(&v)
                    .is_some_and(|v| v.body.continent == continent && distance(v.body.at, at) <= GROUP_FT)
                    && !self.dead(v)
            })
            .count() as i64;
        self.resize_for(m, built.max(n));
    }

    /// Sizes a mob for a group of `size`, keeping the share of its health it has.
    pub(crate) fn resize_for(&mut self, m: i64, size: i64) {
        let Some(u) = self.units.get_mut(&m) else {
            return;
        };
        let level = u.base.level;
        let (health, max_health) = (u.health, u.max_health);
        let Some(d) = u.mob.as_mut() else {
            return;
        };
        let Some(c) = d.creature.clone() else {
            return;
        };
        if size == d.group {
            return;
        }
        let most = creature_health(&c, level, size);
        let share = health / max_health.max(1.0);
        d.group = size;
        u.base.max_health = most;
        self.resize_health(m, (share * most).round(), most);
    }

    /// Brings into a mob's fight the mobs that aggro with it: the rest of its pack within PACK_FT
    /// of it, and, for a social creature, others of its kind at peace within its aggro radius. Each
    /// that comes in rallies its own in turn.
    pub(crate) fn rally(&mut self, m: i64, t: i64, now: Time) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let Some(d) = u.mob.as_ref() else {
            return;
        };
        let Some(c) = d.creature.clone() else {
            return;
        };
        let pack = d.placing.pack.clone();
        if pack.is_empty() && !c.social {
            return;
        }
        let radius = creature_aggro(&c);
        let (continent, at) = (u.body.continent.clone(), u.body.at);
        for o in self.mob_ids() {
            let Some(ou) = self.units.get(&o) else {
                continue;
            };
            let Some(od) = ou.mob.as_ref() else {
                continue;
            };
            let Some(oc) = od.creature.as_ref() else {
                continue;
            };
            if o == m || ou.body.dead || !od.mind.mode.is_empty() || ou.body.continent != continent {
                continue;
            }
            let gap = wanderdelve_nav::horizontal(ou.body.at, at);
            let packed = !pack.is_empty() && od.placing.pack == pack && gap <= PACK_FT;
            let kin = c.social && oc.id == c.id && gap <= radius;
            if packed || kin {
                self.engage(o, t, now);
            }
        }
    }

    /// Sends a mob home: it can't be hurt or targeted on its way, and heals when it gets there.
    /// An add with no one left to fight takes on its summoner's foes instead, and otherwise goes
    /// as it next thinks. A mob that gives up has its adds give up too.
    pub(crate) fn give_up(&mut self, m: i64, now: Time) {
        if self.is_add(m) && self.rejoin(m, now) {
            return;
        }
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let fights = u.fighter.is_some();
        let told = u.mob.as_ref().map_or(0, |d| d.mind.told);
        if fights {
            self.stop_cast(m);
        }
        if told != 0 {
            self.tell_aggro(m, 0);
        }
        if self.mode_of(m) == "fight" {
            self.tell_boss(m, "wiped");
        }
        let Some(d) = self.units.get_mut(&m).and_then(|u| u.mob.as_mut()) else {
            return;
        };
        d.mind = Mind {
            mode: "home".to_string(),
            ..Mind::default()
        };
        d.npc_damage = 0.0; // it heals as it gets home
        let (scales, built) = (d.scales, d.built);
        self.fight_changes(m, false, true);
        if scales {
            self.resize_for(m, built);
        }
        for key in self.status_keys(m) {
            self.remove_status(m, &key);
        }
        // It comes back to be fought afresh, its abilities ready again.
        if let Some(f) = self.units.get_mut(&m).and_then(|u| u.fighter.as_mut()) {
            f.cooldowns.clear();
            f.gcd_until = Time::default();
        }
        for u in self.player_ids() {
            if self
                .units
                .get(&u)
                .and_then(|v| v.fighter.as_ref())
                .is_some_and(|f| f.attacking == m)
            {
                self.stop_attacking(u);
            }
        }
        self.adds_give_up(m, now);
    }
}

/// Its creature's aggro radius, AGGRO_FT where it doesn't say, and no more than AGGRO_MOST_FT.
pub fn creature_aggro(c: &wanderdelve_world::Creature) -> f64 {
    if c.aggro_radius <= 0.0 {
        return AGGRO_FT;
    }
    c.aggro_radius.min(AGGRO_MOST_FT)
}

/// How far from home a mob follows before it gives up.
pub const LEASH_FT: f64 = 150.0;

impl<S: CombatState> Combat<S> {
    /// Whether a fighting mob standing at `at` is still where it may fight: inside its placement's
    /// leash, or with none, within LEASH_FT of home, or anywhere for one that chases anywhere.
    /// Where its target is doesn't count.
    pub(crate) fn leashed(&self, m: i64, at: [f64; 3], home: [f64; 3]) -> bool {
        let Some(d) = self.mob_of(m) else {
            return distance(at, home) <= LEASH_FT;
        };
        match &d.placing.leash {
            Some(leash) => leash.holds(at),
            None => d.placing.chases_anywhere || distance(at, home) <= LEASH_FT,
        }
    }
}
/// How far where it's going moves before it looks for a way again, and how often at most.
pub const REPATH_FT: f64 = 8.0;
pub const REPATH_EVERY: Duration = 500 * MILLISECOND;
/// A mob gives up a chase when the detour on its way to its target, how much longer it is than
/// straight there, grows faster than this many times running speed, and by more than
/// DETOUR_SLACK_FT: the target's jumped a gap the mob has to go round. A target that blinks or runs
/// away makes the way longer, but not the detour.
pub const DETOUR_SPEEDUP: f64 = 4.0;
pub const DETOUR_SLACK_FT: f64 = 8.0;
/// How many wandering or patrolling mobs can look for a way somewhere in one tick. The rest wait,
/// or keep to the way they had. A mob fighting or going home always looks, so those idling about
/// can never keep it standing still.
pub const PATH_SEARCHES_PER_TICK: i64 = 1;
/// How far from home a mob wanders, when its placing doesn't say.
pub const WANDER_FT: f64 = 30.0;
/// Seconds between wanders, at least.
pub const WANDER_EVERY: f64 = 8.0;
/// How much faster a mob runs home than it chases.
pub const HOME_SPEEDUP: f64 = 1.5;
pub const SAY_MOVES_EVERY: Duration = 500 * MILLISECOND;
/// How far apart players and what they see can be, ft (game.go's seeFt), in whole tiles.
pub const SEE_FT: f64 = 512.0;

/// Whether two places are within SEE_FT's tiles of each other, each way (game.go's nearby).
pub fn nearby(a: [f64; 3], b: [f64; 3]) -> bool {
    let near = (SEE_FT / TILE_FT) as i64;
    let tile = |p: [f64; 3]| ((p[0] / TILE_FT).floor() as i64, (p[2] / TILE_FT).floor() as i64);
    let (ta, tb) = (tile(a), tile(b));
    (ta.0 - tb.0).abs() <= near && (ta.1 - tb.1).abs() <= near
}

/// How fast a mob runs, against a player.
pub(crate) fn speed_of(c: &Creature) -> f64 {
    if c.speed > 0.0 { c.speed } else { 1.0 }
}

/// A move's `pace` for going `speed` feet a second at `gait`, swimming or not: its share of the
/// usual speed others see that move go at, or 0 when it's about the usual.
pub(crate) fn pace_shown(speed: f64, gait: &str, swimming: bool) -> f64 {
    let usual = if swimming {
        SWIM_FT
    } else if gait == "walk" {
        WALK_FT
    } else {
        RUN_FT
    };
    let pace = speed / usual;
    if (pace - 1.0).abs() < 0.01 { 0.0 } else { pace }
}

/// The places a walker goes through from `from` to within `short` of `to`, as find_path finds
/// them, or straight there where the ground isn't known.
fn path_on(
    g: Option<&dyn NavGround>,
    from: [f64; 3],
    to: [f64; 3],
    short: f64,
    far: f64,
) -> Option<Vec<[f64; 3]>> {
    match g {
        None => Some(vec![to]),
        Some(g) => find_path(g, from, to, short, far),
    }
}

fn swims(g: Option<&dyn NavGround>, at: [f64; 3]) -> bool {
    g.is_some_and(|g| swims_at(g, at))
}

fn level_with(g: Option<&dyn NavGround>, feet: f64, b: [f64; 3]) -> bool {
    g.is_none_or(|g| same_level(g, feet, b))
}

/// The deepest drop a wandering mob walks off, ft: a mob's step.
const WANDER_DROP_FT: f64 = 4.0;

fn straight(g: Option<&dyn NavGround>, a: [f64; 3], b: [f64; 3]) -> bool {
    g.is_none_or(|g| goes_straight(g, a, b))
}

fn stop_at(g: Option<&dyn NavGround>, a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    match g {
        None => b,
        Some(g) => stopping_at(g, a, b, false),
    }
}

impl<S: CombatState> Combat<S> {
    /// Moves a placed mob on by dt seconds.
    pub(crate) fn think(&mut self, m: i64, dt: f64, now: Time) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let Some(d) = u.mob.as_ref() else {
            return;
        };
        if d.training || d.creature.is_none() || u.body.dead {
            return;
        }
        let mode = d.mind.mode.clone();
        if mode == "home" && d.add.is_some() {
            self.add_goes(m, now); // an add has no home to go to
            return;
        }
        let talked = mode.is_empty() && self.talked_to(m, now);
        let seen = !mode.is_empty() || talked || self.watched(m);
        self.keep_patrol_clock(m, seen, now);
        if talked {
            return;
        }
        let patrols = self.mob_of(m).is_some_and(|d| d.patrols());
        if !seen {
            if patrols {
                self.walk_patrol(m, false, now); // a patrol goes on unseen
            }
            return; // at peace with no one near, anything else waits
        }
        let (at, home, c) = {
            let u = &self.units[&m];
            let d = u.mob.as_ref().expect("a mob");
            (u.body.at, d.home, d.creature.clone().expect("a creature"))
        };
        match mode.as_str() {
            "home" => {
                if self.walk(m, home, RUN_FT * speed_of(&c) * HOME_SPEEDUP, 0.0, "run", dt, now) {
                    let most = self.units[&m].max_health;
                    self.resize_health(m, most, most);
                    if let Some(d) = self.mob_mut(m) {
                        d.mind = Mind {
                            wander_at: now.add(seconds(WANDER_EVERY)),
                            ..Mind::default()
                        };
                    }
                }
            }
            "fight" => {
                let t = self.target(m, now);
                let Some(t) = t.filter(|_| self.leashed(m, at, home)) else {
                    self.give_up(m, now);
                    return;
                };
                if self.mob_of(m).is_some_and(|d| d.mind.told != t) {
                    if let Some(d) = self.mob_mut(m) {
                        d.mind.told = t;
                    }
                    self.tell_aggro(m, t);
                }
                if self.units[&m].fighter.is_some() {
                    self.step_phases(m, t, now);
                }
                if c.object {
                    // A thing the fight brought uses what it can from where it stands, and no more.
                    if self.units[&m].fighter.is_some() && !self.casting(m, now) {
                        self.use_tactics(m, t, now);
                    }
                    if let Some(d) = self.mob_mut(m) {
                        d.mind.approach = 0;
                    }
                    return;
                }
                if self.fight_from_spot(m, t, RUN_FT * speed_of(&c), dt, now) {
                    return;
                }
                let t_at = self.units[&t].body.at;
                if self.units[&m].fighter.is_some() {
                    let face = (t_at[0] - at[0]).atan2(t_at[2] - at[2]);
                    if self.casting(m, now) {
                        self.say(m, at, face, still(), now); // it stands still to cast
                        return;
                    }
                    if self.use_tactics(m, t, now) {
                        return;
                    }
                    if let Some((a, short)) = self.approaching(m) {
                        let a_at = self.units[&a].body.at;
                        self.walk(m, a_at, RUN_FT * speed_of(&c), short, "run", dt, now);
                        return;
                    }
                }
                let reach = self.reach_to(m, t);
                // One that shoots from range comes round what's between them till it sees them.
                let melee = melee_reach(self.units.get(&m), self.units.get(&t));
                let hidden = reach > melee && !self.sees_to(m, t_at);
                if distance(at, t_at) > reach || hidden {
                    let from = at;
                    let stop = if hidden { melee * 0.8 } else { reach * 0.8 };
                    self.walk(m, t_at, RUN_FT * speed_of(&c), stop, "run", dt, now);
                    if self.mode_of(m) == "fight" && self.detoured(m, t, from, now) {
                        self.give_up(m, now);
                    }
                    return;
                }
                let yaw = (t_at[0] - at[0]).atan2(t_at[2] - at[2]);
                self.say(m, at, yaw, still(), now);
                let swing_at = self.mob_of(m).map_or(Time::ZERO, |d| d.mind.swing_at);
                if !now.before(swing_at) && can_swing(&self.controls_on(m)) {
                    let every = self.mob_swing_every(m, c.attack.speed, now);
                    if let Some(d) = self.mob_mut(m) {
                        d.mind.swing_at = now.add(seconds(every));
                    }
                    let n = self.swing_damage(m);
                    self.mob_swing(m, t, n, now);
                }
            }
            _ => {
                if let Some(t) = self.noticed(m) {
                    self.engage(m, t, now);
                    return;
                }
                if patrols {
                    self.walk_patrol(m, true, now);
                    return;
                }
                if !c.object {
                    self.wander(m, dt, now);
                }
            }
        }
    }

    /// A placed mob's part, if the unit's a mob.
    pub(crate) fn mob_of(&self, m: i64) -> Option<&MobPart> {
        self.units.get(&m).and_then(|u| u.mob.as_ref())
    }

    pub(crate) fn mob_mut(&mut self, m: i64) -> Option<&mut MobPart> {
        self.units.get_mut(&m).and_then(|u| u.mob.as_mut())
    }

    /// The nearest player a hostile mob can see within its aggro radius, or for an aggressive NPC
    /// the nearest mob it would fight, or None. Other NPCs notice none.
    pub(crate) fn noticed(&self, m: i64) -> Option<i64> {
        let d = self.mob_of(m)?;
        let c = d.creature.as_ref()?;
        if d.npc() {
            let mut found = None;
            if c.aggressive {
                found = self.noticed_mob(m);
            }
            if found.is_none() && !d.faction.is_empty() {
                found = self.noticed_player(m); // those Hostile with its faction
            }
            return found;
        }
        if c.reaction == "neutral" && d.faction.is_empty() {
            return None;
        }
        self.noticed_player(m)
    }

    /// How a mob of a faction stands to a unit: whether they're enemies and whether it attacks on
    /// sight, or None where no faction has a say.
    fn stance_of(&self, m: i64, u: i64) -> Option<(bool, bool)> {
        let d = self.mob_of(m)?;
        if d.faction.is_empty() {
            return None;
        }
        self.faction_stance(m, u)
    }

    /// The nearest player a mob can see within its aggro radius that it attacks on sight, or None:
    /// any, for a hostile mob, or by their standing, for one of a faction.
    pub(crate) fn noticed_player(&self, m: i64) -> Option<i64> {
        let mu = self.units.get(&m)?;
        let d = mu.mob.as_ref()?;
        let c = d.creature.as_ref()?;
        let now = self.now();
        let mut found: Option<(i64, f64)> = None;
        for u in self.player_ids() {
            let stance = self.stance_of(m, u);
            if matches!(stance, Some((_, false)))
                || (stance.is_none() && (d.npc() || c.reaction == "neutral"))
            {
                continue;
            }
            let Some(v) = self.units.get(&u) else {
                continue;
            };
            let (gap, radius) = (distance(mu.body.at, v.body.at), aggro_radius(mu, v));
            if v.body.continent != mu.body.continent
                || gap > radius
                || v.health <= 0.0
                || self.untargetable(u, now)
            {
                continue;
            }
            // Only one near enough to be noticed at all has its statuses looked at, as that costs more.
            if gap > radius * (1.0 - self.share_of(u, "noticed").clamp(0.0, 0.9)) {
                continue;
            }
            if stealthed(v) && self.shade(m, u, false, now) != SHADE_SEEN {
                continue;
            }
            if found.is_none_or(|(_, g)| gap < g) && self.sees(&mu.body.continent, mu.body.at, v.body.at) {
                found = Some((u, gap));
            }
        }
        found.map(|(u, _)| u)
    }

    /// A unit's share of a stat its statuses give, 0 when they give none (quests.go's shareOf).
    pub(crate) fn share_of(&self, u: i64, stat: &str) -> f64 {
        let now = self.now();
        self.stats_of(u, None, now)
            .others
            .get(stat)
            .copied()
            .unwrap_or(0.0)
    }

    /// The nearest mob an aggressive NPC can see within its aggro radius that's hostile, or
    /// fighting someone, or None. It leaves alone mobs going home, summons, and training dummies.
    pub(crate) fn noticed_mob(&self, m: i64) -> Option<i64> {
        let mu = self.units.get(&m)?;
        let radius = creature_aggro(mu.mob.as_ref()?.creature.as_ref()?);
        let now = self.now();
        let mut found: Option<(i64, f64)> = None;
        for o in self.mob_ids() {
            let Some(ou) = self.units.get(&o) else {
                continue;
            };
            let Some(od) = ou.mob.as_ref() else {
                continue;
            };
            let Some(oc) = od.creature.as_ref() else {
                continue;
            };
            if o == m
                || !ou.foe()
                || od.training
                || od.summon.is_some()
                || ou.body.dead
                || ou.body.continent != mu.body.continent
            {
                continue;
            }
            if od.mind.mode == "home" || (reaction_of(oc) != "hostile" && od.mind.mode != "fight") {
                continue;
            }
            let gap = distance(mu.body.at, ou.body.at);
            if gap > radius
                || self.untargetable(o, now)
                || (stealthed(ou) && self.shade(m, o, false, now) != SHADE_SEEN)
            {
                continue;
            }
            if found.is_none_or(|(_, g)| gap < g) && self.sees(&mu.body.continent, mu.body.at, ou.body.at) {
                found = Some((o, gap));
            }
        }
        found.map(|(o, _)| o)
    }

    /// Whether a player is near enough a mob to see it.
    pub(crate) fn watched(&self, m: i64) -> bool {
        let Some(mu) = self.units.get(&m) else {
            return false;
        };
        self.player_ids().into_iter().any(|u| {
            self.units
                .get(&u)
                .is_some_and(|v| v.body.continent == mu.body.continent && nearby(v.body.at, mu.body.at))
        })
    }

    /// Has a mob at peace stroll somewhere near home now and then. An NPC strolls only when its
    /// placing gives it a `wander`.
    pub(crate) fn wander(&mut self, m: i64, dt: f64, now: Time) {
        let Some(d) = self.mob_of(m) else {
            return;
        };
        if let Some(goal) = d.mind.goal {
            if self.stroll(m, goal, dt, now) {
                let every = WANDER_EVERY * (1.0 + (self.roll)());
                if let Some(d) = self.mob_mut(m) {
                    d.mind.goal = None;
                    d.mind.wander_at = now.add(seconds(every));
                }
            }
            return;
        }
        let (at, yaw) = (self.units[&m].body.at, self.units[&m].body.yaw);
        self.say(m, at, yaw, still(), now);
        let Some(d) = self.mob_of(m) else {
            return;
        };
        // An NPC stands where it's placed unless its placing says how far it strays.
        let far = d.placing.wander.unwrap_or(if d.npc() { 0.0 } else { WANDER_FT });
        if far <= 0.0 || now.before(d.mind.wander_at) {
            return;
        }
        let (home, aquatic) = (d.home, d.creature.as_ref().is_some_and(|c| c.water == "aquatic"));
        let angle = 2.0 * PI * (self.roll)();
        let gap = far * (self.roll)().sqrt();
        let mut goal = [home[0] + angle.sin() * gap, home[1], home[2] + angle.cos() * gap];
        // One that lives in water wanders up and down in it too.
        if let Some(g) = self.ground_for(m)
            && aquatic
            && let Ok(Some(s)) = g.at(goal[0], goal[2])
            && let Some(top) = swim_at(&s, s.ground, f64::INFINITY)
        {
            goal[1] = s.ground + (top - s.ground) * (self.roll)();
        }
        if let Some(d) = self.mob_mut(m) {
            d.mind.goal = Some(goal);
        }
    }

    /// Takes a wandering mob straight toward a place at a walk, and says whether it's done: there,
    /// or stopped by something in the way, a drop or the edge of the land, as it would be there.
    /// It finds no way round.
    pub(crate) fn stroll(&mut self, m: i64, to: [f64; 3], dt: f64, now: Time) -> bool {
        let Some(u) = self.units.get(&m) else {
            return false;
        };
        let (from, yaw_was) = (u.body.at, u.body.yaw);
        let Some(speed) = self.pace(m, WALK_FT, now) else {
            self.say(m, from, yaw_was, still(), now);
            return false;
        };
        let ground = self.ground_for(m);
        let g = ground.as_deref();
        let swimming = swims(g, from);
        let gap = horizontal(from, to);
        if gap <= 0.01 && (!swimming || distance(from, to) <= 1.01) {
            self.say(m, from, yaw_was, still(), now);
            return true;
        }
        // While the ground on the way is still being made, it waits rather than hold up the game.
        if g.is_some_and(|g| !g.ready(from, to)) {
            self.say(m, from, yaw_was, still(), now);
            return false;
        }
        let share = (speed * dt).min(gap) / gap.max(1e-9);
        let mut step = [
            from[0] + (to[0] - from[0]) * share,
            from[1],
            from[2] + (to[2] - from[2]) * share,
        ];
        if swimming {
            step[1] += (to[1] - from[1]).max(-speed * dt).min(speed * dt);
        }
        let end = stop_at(g, from, step);
        let blocked =
            horizontal(from, end) < 0.9 * horizontal(from, step) || end[1] < from[1] - WANDER_DROP_FT;
        if blocked {
            self.say(m, from, yaw_was, still(), now);
            return true;
        }
        let yaw = if gap < 0.01 {
            yaw_was
        } else {
            (to[0] - from[0]).atan2(to[2] - from[2])
        };
        let walking = Move {
            forward: 1,
            gait: "walk".to_string(),
            pace: pace_shown(speed, "walk", swimming),
            ..Move::default()
        };
        self.say(m, end, yaw, walking, now);
        false
    }

    /// How fast a mob goes at `speed`, as it's slowed, or None while it's held still.
    fn pace(&self, m: i64, mut speed: f64, now: Time) -> Option<f64> {
        let u = self.units.get(&m)?;
        if !u.statuses.is_empty() {
            if holds_still(&self.controls_on(m)) {
                return None;
            }
            let ms = self.stats_of(m, None, now).movement_speed;
            if ms >= 0.0 && ms != 100.0 {
                speed *= ms / 100.0;
            }
        }
        Some(speed)
    }

    /// Takes a mob toward a place at a speed, stopping `short` of it, and says whether it's there.
    /// It goes round what it can't climb or walk through, by a path it finds again as the place
    /// moves. With no way there, one on its way home is put there, one fighting gives up, and one
    /// wandering stops.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn walk(
        &mut self,
        m: i64,
        to: [f64; 3],
        mut speed: f64,
        short: f64,
        gait: &str,
        dt: f64,
        now: Time,
    ) -> bool {
        let Some(u) = self.units.get(&m) else {
            return false;
        };
        let (from, yaw_was) = (u.body.at, u.body.yaw);
        // Rooted, stunned or otherwise held, it stands where it is; slowed, it goes slower.
        let Some(paced) = self.pace(m, speed, now) else {
            self.say(m, from, yaw_was, still(), now);
            return false;
        };
        speed = paced;
        let ground = self.ground_for(m);
        let g = ground.as_deref();
        // Swimming, it goes up and down too, more slowly than it runs unless it's at home in water.
        let swimming = swims(g, from);
        let water = self
            .mob_of(m)
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.water.clone());
        if swimming && water.is_none_or(|w| w != "amphibious" && w != "aquatic") {
            speed *= SWIM_FT / RUN_FT;
        }
        if horizontal(from, to) <= short + 0.01
            && (!swimming || distance(from, to) <= short.max(1.0) + 0.01)
            && (swimming || level_with(g, from[1], to))
        {
            self.say(m, from, yaw_was, still(), now);
            return true;
        }
        let mut planned = false;
        let Some(d) = self.mob_of(m) else {
            return false;
        };
        let (path_to, path_at, has_path) = (d.mind.path_to, d.mind.path_at, d.mind.path.is_some());
        let wants_path =
            !has_path || (horizontal(path_to, to) > REPATH_FT && now.sub(path_at) >= REPATH_EVERY);
        // While the ground on the way is still being made, it keeps to the way it has, or waits,
        // rather than hold up the game.
        let ready = !wants_path || g.is_none_or(|g| g.ready(from, to));
        if !ready && !has_path {
            self.say(m, from, yaw_was, still(), now);
            return false;
        }
        let urgent = matches!(self.mode_of(m), "fight" | "home");
        if wants_path && ready && (urgent || self.searches < PATH_SEARCHES_PER_TICK) {
            if !urgent {
                self.searches += 1;
            }
            let path = path_on(g, from, to, short, PATH_FAR_FT);
            planned = true;
            let none = path.is_none();
            if let Some(d) = self.mob_mut(m) {
                (d.mind.path, d.mind.path_to, d.mind.path_at) = (path, to, now);
            }
            if none {
                return self.stuck(m, to, now);
            }
        }
        let Some(mut path) = self.mob_of(m).and_then(|d| d.mind.path.clone()) else {
            self.say(m, from, yaw_was, still(), now); // it waits its turn to look for a way
            return false;
        };
        // The last place is where it's going, as that is now; the ones before it are on the way.
        let mut next = path[0];
        let mut stop = 0.0;
        while path.len() > 1 && horizontal(from, next) < 0.5 && straight(g, from, path[1]) {
            path.remove(0);
            next = path[0];
        }
        let one = path.len() == 1;
        if let Some(d) = self.mob_mut(m) {
            d.mind.path = Some(path);
        }
        if one {
            (next, stop) = (to, short);
        }
        let gap = horizontal(from, next);
        let share = (speed * dt).min((gap - stop).max(0.0)) / gap.max(1e-9);
        let mut step = [
            from[0] + (next[0] - from[0]) * share,
            from[1],
            from[2] + (next[2] - from[2]) * share,
        ];
        if swimming {
            step[1] += (next[1] - from[1]).max(-speed * dt).min(speed * dt);
        } else {
            step[1] = next[1]; // the height it's going to, which says whether it strides a dip or goes down in (midStride)
        }
        // Kept out of an area it avoids, it waits at its edge, not stuck, for the way to clear.
        if let Some(out) = self.keeping_out(m, from, step) {
            if out == from {
                self.say(m, from, yaw_was, still(), now);
                return false;
            }
            step = out;
        }
        let end = stop_at(g, from, step);
        let mut yaw = (next[0] - from[0]).atan2(next[2] - from[2]);
        if gap < 0.01 {
            yaw = yaw_was; // straight up or down, it keeps facing the way it was
        }
        if distance(from, end) < 1e-6 && speed * dt > 0.0 {
            if let Some(d) = self.mob_mut(m) {
                d.mind.path = None; // it finds a way again next time
            }
            if planned {
                return self.stuck(m, to, now);
            }
            return false;
        }
        self.say(
            m,
            end,
            yaw,
            Move {
                forward: 1,
                gait: gait.to_string(),
                pace: pace_shown(speed, gait, swimming),
                ..Move::default()
            },
            now,
        );
        false
    }

    /// Whether a mob that's just found a way from `from` to its target finds its detour grown
    /// faster than running could make it since the last time: the target's jumped across a gap the
    /// mob has to go round, so it gives up rather than run round and round. A target put somewhere
    /// else since, by a blink, a knockback or a teleport, starts the count again.
    pub(crate) fn detoured(&mut self, m: i64, t: i64, from: [f64; 3], now: Time) -> bool {
        let Some(tu) = self.units.get(&t) else {
            return false;
        };
        let (t_at, relocations) = (tu.body.at, tu.relocations);
        let Some(d) = self.mob_mut(m) else {
            return false;
        };
        let Some(path) = &d.mind.path else {
            return false;
        };
        if d.mind.path_at != now {
            return false;
        }
        let (mut length, mut at) = (0.0, from);
        for &p in path {
            (length, at) = (length + horizontal(at, p), p);
        }
        let detour = length - horizontal(from, t_at);
        let (was, was_at, was_of, was_re) =
            (d.mind.chase_ft, d.mind.chase_at, d.mind.chase_of, d.mind.chase_re);
        (d.mind.chase_of, d.mind.chase_ft, d.mind.chase_at, d.mind.chase_re) = (t, detour, now, relocations);
        if was_of != t || was_re != relocations {
            return false;
        }
        detour - was > DETOUR_SPEEDUP * RUN_FT * secs(now.sub(was_at)) + DETOUR_SLACK_FT
    }

    /// A mob with no way to where it's walking: one going home is put there, one fighting gives
    /// up, and one wandering stops. A summon waits where it is, and is put beside its summoner if
    /// left far behind.
    pub(crate) fn stuck(&mut self, m: i64, to: [f64; 3], now: Time) -> bool {
        let Some(u) = self.units.get(&m) else {
            return false;
        };
        let at = u.body.at;
        let Some(d) = u.mob.as_ref() else {
            return false;
        };
        let yaw = (to[0] - at[0]).atan2(to[2] - at[2]);
        if d.summon.is_some() {
            if let Some(d) = self.mob_mut(m) {
                d.mind.path = None;
            }
            self.say(m, at, yaw, still(), now);
            return false;
        }
        match d.mind.mode.as_str() {
            "home" => {
                let home = d.home;
                self.say(m, home, yaw, still(), now);
                return true;
            }
            "fight" => self.give_up(m, now),
            _ => {
                if let Some(d) = self.mob_mut(m) {
                    (d.mind.goal, d.mind.path) = (None, None);
                }
            }
        }
        false
    }

    /// Puts a mob somewhere, and tells those near when how it's moving changes, or now and then.
    /// It swims where the water's deep.
    pub(crate) fn say(&mut self, m: i64, at: [f64; 3], yaw: f64, mut mv: Move, now: Time) {
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let (was_at, was_yaw, was_mv) = (u.body.at, u.body.yaw, u.body.mv.clone());
        if at == was_at {
            mv.swim = was_mv.swim;
        } else {
            let g = self.state.ground(&u.body.continent);
            mv.swim = swims(g.as_deref(), at);
        }
        let said_at = u.mob.as_ref().map_or(Time::ZERO, |d| d.mind.said_at);
        let changed = mv != was_mv || (mv.forward == 0 && (yaw - was_yaw).abs() > 0.05);
        let tell = changed || (mv.forward != 0 && now.sub(said_at) >= SAY_MOVES_EVERY);
        if at == was_at && yaw == was_yaw && !tell {
            return;
        }
        if let Some(u) = self.units.get_mut(&m) {
            (u.body.at, u.body.yaw, u.body.mv) = (at, yaw, mv.clone());
        }
        self.place_mob(m, was_at, at, yaw, &mv, tell);
        if tell && let Some(d) = self.mob_mut(m) {
            d.mind.said_at = now;
        }
    }

    /// How many seconds a mob's swings come apart, from its creature's attack speed (MOB_SWING
    /// when 0), hasted and slowed as a player's are by its haste and attackSpeed.
    pub(crate) fn mob_swing_every(&self, m: i64, speed: f64, now: Time) -> f64 {
        let sheet = self.stats_of(m, None, now);
        let speed = if speed == 0.0 { MOB_SWING } else { speed };
        sheet.hasted(speed) * 100.0 / sheet.attack_speed.max(1.0)
    }

    /// What a mob's swing does before the target's stats.
    pub(crate) fn swing_damage(&self, m: i64) -> f64 {
        let Some(u) = self.units.get(&m) else {
            return 0.0;
        };
        match u
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref().map(|c| (c, d.group)))
        {
            Some((c, group)) => creature_swing(c, u.base.level, group.max(1)),
            None => 0.0,
        }
    }

    /// Whether a mob is casting or channelling.
    pub(crate) fn casting(&self, m: i64, now: Time) -> bool {
        let Some(key) = self
            .units
            .get(&m)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| f.cast)
        else {
            return false;
        };
        self.casts
            .get(&key)
            .is_some_and(|c| !c.released || (c.channel && now.before(c.ends)))
    }

    /// Stands an NPC still while it's talking, and for a little after, facing whoever it last
    /// turned to. It says whether it's standing; once it isn't, it turns back the way it faced
    /// before the talks and goes on with what it was doing (talk.go's talkedTo).
    pub(crate) fn talked_to(&mut self, m: i64, now: Time) -> bool {
        let Some(u) = self.units.get(&m) else {
            return false;
        };
        let (at, yaw) = (u.body.at, u.body.yaw);
        let Some(d) = u.mob.as_ref() else {
            return false;
        };
        if !d.talkers.is_empty() || now.before(d.resume_at) {
            self.say(m, at, yaw, still(), now);
            return true;
        }
        let faced = d.faced;
        if let Some(d) = self.mob_mut(m) {
            (d.resume_at, d.faced) = (Time::ZERO, None);
        }
        if let Some(faced) = faced {
            self.say(m, at, faced, still(), now);
        }
        false
    }
}

/// Standing, as a mob stands: running, but not going anywhere.
pub(crate) fn still() -> Move {
    Move {
        gait: "run".to_string(),
        ..Move::default()
    }
}

/// How near a hostile mob notices a player, before what the player's statuses take off it (the
/// `noticed` stat, as small origins' passives give): its creature's radius, a tenth longer for each
/// level it has over the player and a tenth shorter for each the player has over it, from a quarter
/// of it to twice it, and never past AGGRO_MOST_FT.
pub fn aggro_radius(m: &Unit, u: &Unit) -> f64 {
    let radius = m
        .mob
        .as_ref()
        .and_then(|d| d.creature.as_deref())
        .map_or(AGGRO_FT, creature_aggro);
    let level = u.fighter.as_ref().map_or(1, |f| f.level);
    (radius * (1.0 + 0.1 * (m.base.level - level) as f64).clamp(0.25, 2.0)).min(AGGRO_MOST_FT)
}
