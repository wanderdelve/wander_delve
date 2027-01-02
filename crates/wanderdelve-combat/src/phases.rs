//! Boss phases: how a fighting mob whose creature lists phases changes how it fights partway
//! through. Its own fields are the phase it starts in. Each listed phase starts, in order, when one
//! of its triggers fires, once the one it's in has lasted its least, so a blow past two health
//! shares still plays each in turn. Entering one can use an ability. An intermission breaks into
//! the phase it's in and goes back to it when it ends, and can come again. It all starts over
//! when the fight does, since a mob's mind does.

use wanderdelve_protocol::messages::{BossFightFromServer, ServerMessage};
use wanderdelve_world::{Creature, Phase, Tactics, Triggers};

use crate::combat::Combat;
use crate::state::CombatState;
use crate::time::{Time, seconds, secs};

/// Where a mob is in its phases.
#[derive(Debug, Clone, Default)]
pub struct Phasing {
    /// When its fight began.
    pub fight_since: Time,
    /// The phase it's in: 0 its own fields, n its creature's phases[n - 1].
    pub phase: usize,
    pub phase_since: Time,
    /// The intermission it's in, by its place in its creature's list, and when it began.
    pub interlude: Option<usize>,
    pub interlude_since: Time,
    /// When each intermission last ended, by its place, None for one that hasn't come.
    pub interludes_ended: Vec<Option<Time>>,
    /// Whether it's had an add alive since what it's in began.
    pub had_adds: bool,
    /// Where what it's in has it fight from, if anywhere, and whether it's out of reach there.
    pub spot: Option<[f64; 3]>,
    pub away: bool,
    /// Till when nothing can target or hurt it, as a phase starts.
    pub untouchable_to: Time,
}

/// What a phase's triggers ask about, as they are now.
struct Now {
    health: f64,
    fight: f64,
    phase: f64,
    adds_dead: bool,
}

/// Whether one of `t`'s triggers fires.
fn fires(t: &Triggers, n: &Now) -> bool {
    t.health_below.is_some_and(|h| n.health < h)
        || t.fight_seconds.is_some_and(|s| n.fight >= s)
        || t.phase_seconds.is_some_and(|s| n.phase >= s)
        || (t.adds_dead && n.adds_dead)
}

impl Phasing {
    /// Its phases as they start, with its fight beginning at `now`.
    pub fn begun(now: Time) -> Phasing {
        Phasing {
            fight_since: now,
            phase_since: now,
            ..Phasing::default()
        }
    }

    /// The phase or intermission it's in, or None in its own fields.
    pub fn current<'a>(&self, c: &'a Creature) -> Option<&'a Phase> {
        match self.interlude {
            Some(i) => c.intermissions.get(i),
            None => self.phase.checked_sub(1).and_then(|p| c.phases.get(p)),
        }
    }

    /// How it picks its abilities now: what the intermission it's in says, or else the latest
    /// phase up to the one it's in that says, or else its creature's own.
    pub fn tactics<'a>(&self, c: &'a Creature) -> &'a Tactics {
        if let Some(t) = self
            .interlude
            .and_then(|i| c.intermissions.get(i))
            .and_then(|p| p.tactics.as_ref())
        {
            return t;
        }
        c.phases[..self.phase.min(c.phases.len())]
            .iter()
            .rev()
            .find_map(|p| p.tactics.as_ref())
            .unwrap_or(&c.tactics)
    }
}

impl<S: CombatState> Combat<S> {
    /// Moves a fighting mob on through its phases: ends the intermission it's in when that's over,
    /// or starts its next phase or an intermission when its time has come.
    pub(crate) fn step_phases(&mut self, m: i64, t: i64, now: Time) {
        let Some(c) = self.mob_of(m).and_then(|d| d.creature.clone()) else {
            return;
        };
        if c.phases.is_empty() && c.intermissions.is_empty() {
            return;
        }
        let adds = self.live_adds(m);
        let Some(u) = self.units.get_mut(&m) else {
            return;
        };
        let health = 100.0 * u.health / u.max_health.max(1.0);
        let Some(d) = u.mob.as_mut() else {
            return;
        };
        let p = &mut d.mind.phasing;
        p.interludes_ended.resize(c.intermissions.len(), None);
        p.had_adds |= adds > 0;
        let mut n = Now {
            health,
            fight: secs(now.sub(p.fight_since)),
            phase: secs(now.sub(p.phase_since)),
            adds_dead: p.had_adds && adds == 0,
        };
        if let Some(i) = p.interlude {
            let it = &c.intermissions[i];
            n.phase = secs(now.sub(p.interlude_since));
            if n.phase >= it.least() && fires(&it.ends, &n) {
                p.interlude = None;
                p.interludes_ended[i] = Some(now);
                p.had_adds = false;
                let back = p.phase.checked_sub(1).and_then(|k| c.phases.get(k)).cloned();
                self.debug_line(m, format!("phases: back from intermission {}", i + 1));
                self.take_spot(m, back.as_ref());
                if !it.leave.is_empty() {
                    self.stop_cast(m);
                    if !self.try_ability(m, t, &it.leave, now) {
                        self.debug_line(m, format!("phases: couldn't use {} to end", it.leave));
                    }
                }
            }
            return;
        }
        let least = p.phase.checked_sub(1).map_or(0.0, |k| c.phases[k].least());
        if n.phase < least {
            return;
        }
        if let Some(next) = c.phases.get(p.phase)
            && fires(&next.starts, &n)
        {
            p.phase += 1;
            p.phase_since = now;
            p.had_adds = false;
            p.interlude = None;
            let k = p.phase;
            self.debug_line(m, format!("phases: phase {k}"));
            self.enter_phase(m, t, next, now);
            self.tell_boss(m, "");
            return;
        }
        for (i, it) in c.intermissions.iter().enumerate() {
            let due = match p.interludes_ended[i] {
                Some(ended) => it.every > 0.0 && !now.before(ended.add(seconds(it.every))),
                None => fires(&it.starts, &n),
            };
            if due {
                p.interlude = Some(i);
                p.interlude_since = now;
                p.had_adds = false;
                self.debug_line(m, format!("phases: intermission {}", i + 1));
                self.enter_phase(m, t, it, now);
                return;
            }
        }
    }

    /// Starts a phase or intermission for a mob fighting `t`: its rotation starts over, and it
    /// uses the ability it enters with, leaving what it was casting.
    fn enter_phase(&mut self, m: i64, t: i64, p: &Phase, now: Time) {
        if let Some((key, _)) = self.placed_id(m)
            && let Some(group) = self.placed_group(m)
            && !p.name.is_empty()
        {
            self.switch_fact(&key, crate::switches::Fact::Phase(group, p.name.clone()));
        }
        if let Some(d) = self.mob_mut(m) {
            d.mind.turn = 0;
            if p.untouchable > 0.0 {
                d.mind.phasing.untouchable_to = now.add(seconds(p.untouchable));
            }
        }
        self.take_spot(m, Some(p));
        if p.enter.is_empty() {
            return;
        }
        self.stop_cast(m);
        if !self.try_ability(m, t, &p.enter, now) {
            self.debug_line(m, format!("phases: couldn't use {} to start", p.enter));
        }
    }

    /// Has a mob fight from the spot of its placement that phase `p` names, out of reach there if
    /// it says, or from wherever it likes with none.
    fn take_spot(&mut self, m: i64, p: Option<&Phase>) {
        let Some(d) = self.mob_mut(m) else {
            return;
        };
        let named = p.map_or("", |p| p.spot.as_str());
        let mut spot = d.placing.spots.get(named).copied();
        if spot.is_none() && wanderdelve_world::is_spot_family(named) {
            // The member farthest from whoever it fights, or with none, it stays where it is.
            let family = wanderdelve_world::spot_family(&d.placing.spots, named);
            let foe = d.mind.target;
            let from = self
                .units
                .get(&foe)
                .or_else(|| self.units.get(&m))
                .map(|t| t.body.at);
            let away = |at: &[f64; 3]| from.map_or(0.0, |f| (at[0] - f[0]).hypot(at[2] - f[2]));
            spot = family.into_iter().max_by(|a, b| away(a).total_cmp(&away(b)));
        } else if spot.is_none() && !named.is_empty() {
            let line = format!("phases: its placement has no spot {named}");
            self.debug_line(m, line);
            return;
        }
        let d = self.mob_mut(m).expect("a mob");
        d.mind.phasing.spot = spot;
        d.mind.phasing.away = spot.is_some() && p.is_some_and(|p| p.away);
        d.mind.path = None;
    }

    /// Whether nothing can target or hurt a mob now: it's away at its phase's spot, or a phase has
    /// just made it untouchable.
    pub(crate) fn out_of_reach(&self, v: i64, now: Time) -> bool {
        self.mob_of(v).is_some_and(|d| {
            let p = &d.mind.phasing;
            (p.away && d.mind.mode == "fight") || now.before(p.untouchable_to)
        })
    }

    /// Has a fighting mob with a spot to fight from go straight there, over anything, and fight
    /// from it: it uses its abilities and swings at its target in reach, but never leaves it.
    /// False if it has no spot.
    pub(crate) fn fight_from_spot(&mut self, m: i64, t: i64, speed: f64, dt: f64, now: Time) -> bool {
        let Some(spot) = self.mob_of(m).and_then(|d| d.mind.phasing.spot) else {
            return false;
        };
        let at = self.units[&m].body.at;
        let gap = crate::combat::distance(at, spot);
        if gap > 0.5 {
            let share = (speed * dt / gap).min(1.0);
            let to = [0, 1, 2].map(|i| at[i] + (spot[i] - at[i]) * share);
            let yaw = (spot[0] - at[0]).atan2(spot[2] - at[2]);
            let mv = wanderdelve_protocol::messages::Move {
                forward: 1,
                gait: "run".to_string(),
                ..Default::default()
            };
            self.say(m, to, yaw, mv, now);
            return true;
        }
        let t_at = self.units[&t].body.at;
        let face = (t_at[0] - at[0]).atan2(t_at[2] - at[2]);
        self.say(m, at, face, crate::minds::still(), now);
        if self.casting(m, now) || self.use_tactics(m, t, now) {
            return true;
        }
        let reach = self.reach_to(m, t);
        let swing_at = self.mob_of(m).map_or(Time::ZERO, |d| d.mind.swing_at);
        if crate::combat::distance(at, t_at) <= reach
            && !now.before(swing_at)
            && wanderdelve_rules::combat::can_swing(&self.controls_on(m))
        {
            let speed = self
                .mob_of(m)
                .and_then(|d| d.creature.as_ref())
                .map_or(0.0, |c| c.attack.speed);
            let every = self.mob_swing_every(m, speed, now);
            if let Some(d) = self.mob_mut(m) {
                d.mind.swing_at = now.add(seconds(every));
            }
            let n = self.swing_damage(m);
            self.mob_swing(m, t, n, now);
        }
        true
    }

    /// How many adds a mob brought are alive.
    pub(crate) fn live_adds(&self, s: i64) -> usize {
        let summoner = self.uref(s);
        self.mob_ids()
            .into_iter()
            .filter(|m| {
                self.units.get(m).is_some_and(|u| {
                    !u.body.dead
                        && u.mob
                            .as_ref()
                            .and_then(|d| d.add)
                            .is_some_and(|a| a.summoner == summoner)
                })
            })
            .count()
    }

    /// Whether a fighting mob picks ability `id` at random now: one its phase's tactics list, or
    /// with none listed, any of its own but those only its phases use.
    pub(crate) fn in_phase_pool(&self, m: i64, id: &str) -> bool {
        let Some(c) = self.mob_of(m).and_then(|d| d.creature.as_ref()) else {
            return true;
        };
        let t = self
            .mob_of(m)
            .map(|d| d.mind.phasing.tactics(c))
            .unwrap_or(&c.tactics);
        if !t.abilities.is_empty() {
            return t.abilities.iter().any(|a| a == id);
        }
        !c.off.iter().any(|o| o == id)
            && !c.cast_only.iter().any(|o| o == id)
            && (c.abilities.iter().any(|p| p.id == id) || !c.phase_abilities().iter().any(|a| a == id))
    }
}

impl<S: CombatState> Combat<S> {
    /// Tells those near mob `m`, if its creature names a boss track, how its fight stands: the
    /// phase it's in, 0 its first, and `end`, won or wiped as it ends, or empty while it goes on.
    pub(crate) fn tell_boss(&mut self, m: i64, end: &str) {
        let Some(d) = self.mob_of(m) else { return };
        let Some(track) = d.creature.as_ref().and_then(|c| c.track()).map(str::to_string) else {
            return;
        };
        let message = ServerMessage::BossFight(BossFightFromServer {
            id: m,
            track,
            phase: d.mind.phasing.phase as i64,
            end: end.into(),
        });
        self.tell_of(m, &message);
    }
}
