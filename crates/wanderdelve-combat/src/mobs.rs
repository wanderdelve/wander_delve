//! What combat does with mobs: sides, dying, training dummies' tallies and sparring, and the hooks
//! where mobs' minds and threat come in (mobs.go, dummies.go, summons.go, threat.go,
//! mobMinds.go's mobSwing).
//!
//! A placed mob that dies lies where it fell until it's due back, then comes back as it was placed
//! (mobs.go's dies and comeBack). A summon that dies goes (summons.rs).

use wanderdelve_protocol::messages::{DiedFromServer, Move, ServerMessage, SwungFromServer};
use wanderdelve_rules::combat::{HitContext, SWING_SECONDS, blocks, can_swing, mob_up};

use crate::combat::{Combat, DUMMY_FORGETS, Run, SPAR_SHARE, STRIKE_DELAY, distance, facing, hit};
use crate::facts::melee_reach;
use crate::placed::ZoneGroup;
use crate::state::{CombatState, Seen};
use crate::time::{Time, seconds};
use crate::triggers::Event;

/// How long a dead mob stays dead when its placing doesn't say.
pub const RESPAWN_SECONDS: f64 = 300.0;

impl<S: CombatState> Combat<S> {
    /// Whether two units fight each other: mobs and the players' side, unless one's a mob of a
    /// faction whose standing with the player on the other side says otherwise.
    pub(crate) fn enemies(&self, a: i64, b: i64) -> bool {
        let (Some(ua), Some(ub)) = (self.units.get(&a), self.units.get(&b)) else {
            return false;
        };
        // A placed mob of a faction, and a player or a player's summon, which stands as its
        // summoner does.
        for (m, other) in [(ua, ub), (ub, ua)] {
            let player = if other.player {
                Some(other.id)
            } else {
                crate::summons::summon_of(other)
                    .map(|s| s.owner)
                    .filter(|o| self.present(*o))
            };
            if let Some(mp) = &m.mob
                && !mp.faction.is_empty()
                && mp.summon.is_none()
                && let Some(player) = player
                && let Some((enemy, _)) = self.faction_stance(m.id, player)
            {
                return enemy;
            }
        }
        ua.foe() != ub.foe()
    }

    /// Whether a mob has a unit on its table: a fighting mob's threat, or a training dummy's
    /// hitBy while it lasts.
    pub(crate) fn mob_holds(&self, m: i64, id: i64, now: Time) -> bool {
        let Some(unit) = self.units.get(&m) else {
            return false;
        };
        let Some(d) = &unit.mob else {
            return false;
        };
        if d.training {
            return d.hit_by.get(&id).is_some_and(|at| now.sub(*at) < DUMMY_FORGETS);
        }
        d.mind.threat.contains_key(&id) && d.mind.mode == "fight" && !unit.body.dead
    }

    /// Whether a mob is in combat: a placed mob while it fights, and a training dummy while
    /// anyone's on its table.
    pub(crate) fn mob_fighting(&self, m: i64, now: Time) -> bool {
        let Some(d) = self.units.get(&m).and_then(|u| u.mob.as_ref()) else {
            return false;
        };
        if !d.training {
            return d.mind.mode == "fight";
        }
        d.hit_by.keys().any(|id| self.mob_holds(m, *id, now))
    }

    /// Whether a unit is in combat: while any mob has it on its table, and a mob while it fights.
    /// It leaves the moment the last mob that had it lets it go.
    pub fn in_combat(&self, u: i64, now: Time) -> bool {
        let Some(unit) = self.units.get(&u) else {
            return false;
        };
        if unit.mob.is_some() && self.mob_fighting(u, now) {
            return true;
        }
        let Some(f) = &unit.fighter else {
            return false;
        };
        f.foes.iter().any(|m| self.mob_holds(*m, u, now))
    }

    /// Notes that a mob has a unit on its table, for in_combat to check.
    pub(crate) fn faces(&mut self, u: i64, m: i64) {
        if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
            f.foes.insert(m);
        }
    }

    /// Notes that a unit attacked someone, which keeps it in combat.
    pub(crate) fn attacked(&mut self, u: i64, now: Time) {
        let fighting = self.in_combat(u, now);
        let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) else {
            return;
        };
        if !fighting {
            f.since.insert("combatStart".to_string(), now);
        }
        f.since.insert("attack".to_string(), now);
    }

    /// Puts whoever hit a training dummy, tried to or spars with it, on its table, until
    /// DUMMY_FORGETS after they last did.
    pub(crate) fn hit_dummy(&mut self, d: i64, from: Option<i64>, now: Time) {
        let Some(from) = from.map(|f| self.for_mobs(f)) else {
            return;
        };
        if from == d {
            return;
        }
        if let Some(m) = self.units.get_mut(&d).and_then(|u| u.mob.as_mut()) {
            m.hit_by.insert(from, now);
        }
        self.faces(from, d);
    }

    /// Has the nearest training dummy in reach swing back at a player who asked for that. It's how
    /// you try out what happens when you're hit, while nothing else in the world attacks. It can't
    /// kill you.
    pub(crate) fn spar(&mut self, u: i64, now: Time) {
        let Some(unit) = self.units.get(&u) else {
            return;
        };
        let Some(f) = &unit.fighter else {
            return;
        };
        if !f.sparring || now.before(f.spar_at) {
            return;
        }
        let mut d: Option<i64> = None;
        for id in self.mob_ids() {
            let Some(each) = self.units.get(&id) else {
                continue;
            };
            if !each.mob.as_ref().is_some_and(|m| m.training) || each.body.continent != unit.body.continent {
                continue;
            }
            let gap = distance(unit.body.at, each.body.at);
            if gap <= melee_reach(Some(each), Some(unit))
                && d.is_none_or(|d| gap < distance(unit.body.at, self.units[&d].body.at))
            {
                d = Some(id);
            }
        }
        let Some(d) = d else {
            return;
        };
        if !can_swing(&self.controls_on(d)) {
            return;
        }
        let most = unit.max_health;
        if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
            f.spar_at = now.add(seconds(SWING_SECONDS));
        }
        self.hit_dummy(d, Some(u), now); // sparring, you fight each other
        self.mob_swing(d, u, most * SPAR_SHARE, now);
    }

    /// Swings a mob at a unit, `base` before its stats, landing a moment later as a player's does.
    pub(crate) fn mob_swing(&mut self, m: i64, on: i64, base: f64, now: Time) {
        self.unstealth(m, "action", now);
        self.tell_of(on, &ServerMessage::Swung(SwungFromServer { id: m, target: on }));
        let (m, on) = (self.uref(m), self.uref(on));
        self.after(now.add(STRIKE_DELAY), None, Run::MobSwing { m, on, base });
    }

    /// A mob's swing landing on a unit, if neither's died or gone since.
    pub(crate) fn mob_swing_lands(&mut self, m: i64, on: i64, base: f64, now: Time) {
        let ctx = HitContext {
            schools: vec!["physical".to_string()],
            kinds: ["auto", "melee", "direct", "main", "single"]
                .iter()
                .map(|k| k.to_string())
                .collect(),
            other: m,
            ..HitContext::default()
        };
        let mut h = hit(m, on, "damage");
        let theirs = self.stats_of(on, Some(&ctx), now);
        let mine = self.stats_of(
            m,
            Some(&HitContext {
                other: on,
                ..ctx.clone()
            }),
            now,
        );
        let (Some(target), Some(mob)) = (self.units.get(&on), self.units.get(&m)) else {
            return;
        };
        let front = facing(target.body.at, target.body.yaw, mob.body.at);
        let level = crate::stealth::level_of(target);
        let (mob_level, training) = (mob.base.level, mob.mob.as_ref().is_some_and(|d| d.training));
        // Its base damageDone scales its abilities by level, as its swing already is: only what
        // its statuses do to that counts here.
        let own = mob.base.damage_done;
        let done = if own > 0.0 { mine.damage_done / own } else { 1.0 };
        if !self.avoided(on, m, &theirs, true, front, &ctx, &mut h, now) {
            let (hits, _) = mob_up(mob_level - level);
            let mut n = theirs.taken(base * done, &ctx, level) * hits;
            let blocked = blocks(&theirs, true, front, &mut *self.roll);
            if blocked {
                n *= 1.0 - theirs.block_share();
                h.blocked = true;
            }
            n = self.soak(on, n, &ctx.schools, &mut h, now);
            if training {
                n = n.min(self.units.get(&on).map_or(0.0, |v| v.health) - 1.0);
            }
            let n = n.max(0.0);
            self.harm(Some(m), on, n, &mut h, None, now);
            if blocked {
                self.fire(Event::new("block", on, m).ctx(&ctx).amount(n), now);
            }
            self.show_hit(on, on, h);
            // As a character's swing does: what the mob holds and who it hit hear of it.
            self.damaged(m, on, n, false, &ctx, now);
            return;
        }
        self.show_hit(on, on, h);
    }

    /// Stops every channel another unit keeps on `m`, which has died: a boss channelling on the
    /// object it brought loses what it drew from it as soon as the object breaks.
    pub(crate) fn stop_channels_on(&mut self, m: i64) {
        let on: Vec<i64> = self
            .units
            .iter()
            .filter(|(u, _)| **u != m)
            .filter_map(|(u, v)| Some((*u, v.fighter.as_ref()?.cast?)))
            .filter(|(_, key)| self.casts.get(key).is_some_and(|c| c.channel && c.target == m))
            .map(|(u, _)| u)
            .collect();
        for u in on {
            self.stop_cast(u);
        }
    }

    /// A mob dying: it lets go of what it holds, those fighting it stop, and it lies where it fell
    /// until it's due back. An add's body goes then instead, or after a moment if it's worth
    /// nothing. One whose creature yields gives up there instead, and kneels beaten:
    /// it counts as a kill all the same, but strikes no last blow. A summon lies dead a moment,
    /// then goes (summons.rs).
    pub(crate) fn dies(&mut self, m: i64, now: Time) {
        let Some(unit) = self.units.get(&m) else {
            return;
        };
        if crate::summons::summon_of(unit).is_some() {
            self.summon_dies(m, now);
            return;
        }
        let yielded = unit
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref())
            .is_some_and(|c| c.yields);
        if unit.fighter.is_some() {
            self.stop_cast(m);
            if !yielded {
                self.last_act(m, now);
            }
        }
        if let Some(u) = self.units.get_mut(&m) {
            u.body.dead = true;
            if let Some(d) = u.mob.as_mut() {
                d.yielded = yielded;
            }
        }
        for key in self.status_keys(m) {
            self.remove_status(m, &key);
        }
        self.stop_channels_on(m);
        self.objects_go(m, now);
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
        let Some(unit) = self.units.get(&m) else {
            return;
        };
        let d = unit.mob.as_ref().expect("a mob");
        let mut by: Vec<i64> = Vec::new();
        for id in d.mind.threat.keys() {
            let id = self.kill_credit_of(*id);
            if !by.contains(&id) {
                by.push(id);
            }
        }
        by.sort();
        if d.npc_damage > unit.max_health / 2.0 || d.skip_rewards {
            by.clear(); // NPCs did most of the work, or it's an add worth nothing: no one gets the kill
        }
        self.killed(m, &by, now);
        self.fight_changes(m, false, false);
        self.tell_boss(m, "won");
        if let Some((key, id)) = self.placed_id(m) {
            self.switch_fact(&key, crate::switches::Fact::Died(id));
        }
        let still = Move {
            gait: "run".to_string(),
            ..Move::default()
        };
        let Some(unit) = self.units.get_mut(&m) else {
            return;
        };
        if let Some(d) = unit.mob.as_mut() {
            d.mind = crate::unit::Mind::default();
        }
        let back_at = match self.mob_of(m).filter(|d| d.add.is_some()) {
            Some(d) if d.skip_rewards => now.add(crate::summons::SUMMON_BODY_LIES),
            _ => self.back_at_after_death(m, now),
        };
        let Some(unit) = self.units.get_mut(&m) else {
            return;
        };
        if let Some(d) = unit.mob.as_mut() {
            d.back_at = back_at;
        }
        if unit.body.mv != still {
            unit.body.mv = still.clone();
            let (at, yaw) = (unit.body.at, unit.body.yaw);
            self.place_mob(m, at, at, yaw, &still, true); // it falls where it is, so no one sees it keep going
        }
        self.tell_of(m, &ServerMessage::Died(DiedFromServer { id: m, yielded }));
    }

    /// Who gets a unit's part in a kill: the unit itself, or for a summon, its summoner.
    pub(crate) fn kill_credit_of(&self, id: i64) -> i64 {
        self.summoned(id).map_or(id, |s| s.owner)
    }

    /// Puts a dead mob back where it was placed, at full health and at a new level from its levels,
    /// and tells the state, which shows it to those near. A patroller comes back where its patrol's
    /// got to (Layer.comeBack).
    pub fn come_back(&mut self, m: i64) {
        if self
            .units
            .get(&m)
            .and_then(|u| u.mob.as_ref())
            .is_none_or(|d| d.creature.is_none())
        {
            return;
        }
        self.loot_gone(&crate::loot::Holder::Body(m));
        let Some(u) = self.units.get(&m) else {
            return;
        };
        let Some(d) = &u.mob else {
            return;
        };
        let Some(c) = d.creature.clone() else {
            return;
        };
        let (fell_on, fell) = (u.body.continent.clone(), u.body.at);
        let (serial, placing, patrol) = (u.serial, d.placing.clone(), d.patrol.clone());
        // What it was built for: the zone's group gives the same again through group_of.
        let zone = ZoneGroup {
            group_size: d.built,
            scales_to_group: d.scales,
        };
        let mut fresh = self.placed(m, &placing, c, Some(zone));
        fresh.serial = serial; // it's the same mob, so what's on its way to it still lands
        let patrols = fresh.mob.as_ref().is_some_and(|d| d.patrols());
        if let Some(d) = fresh.mob.as_mut()
            && patrols
        {
            d.patrol = patrol; // its clock still stands where it was led away, if it died fighting
        }
        self.units.insert(m, fresh);
        let now = self.now();
        if let Some(mut held) = self.stealth_at_peace(m, now) {
            held.serial = self.serial();
            let key = crate::unit::StatusKey::new(&held.def.id, m);
            if let Some(u) = self.units.get_mut(&m) {
                u.statuses.insert(key, held);
            }
        }
        if patrols {
            let (at, yaw, _) = self.patrol_spot(m, now);
            if let Some(u) = self.units.get_mut(&m) {
                u.body.at = at;
                u.body.yaw = yaw;
            }
        }
        let u = &self.units[&m];
        let seen = Seen {
            id: m,
            player: false,
            continent: &u.body.continent,
            at: u.body.at,
        };
        self.state.came_back(&seen, &fell_on, fell);
        self.refill_on_return(m, now);
    }

    /// A player whose health ran out: it lies dead at the end of the tick, mobs forget it, and
    /// what mobs put on it comes off. Its summons go, those that stay to come back when it lives.
    pub(crate) fn player_dies(&mut self, u: i64, now: Time) {
        if self.falling.contains(&u) {
            return;
        }
        self.falling.push(u);
        self.drop_threat(u, now);
        self.put_away(u, now); // those that stay come back when it lives again
        for key in self.status_keys(u) {
            let from = self.unit(key.from, "");
            if key.from < 0 && from.is_none_or(|f| f.foe()) {
                self.take_off(u, &key);
            }
        }
    }

    /// Lays down those who died this tick.
    pub(crate) fn fall(&mut self, now: Time) {
        for u in std::mem::take(&mut self.falling) {
            if self.present(u) {
                self.fall_dead(u, now);
            }
        }
    }

    /// Whether a mob can fight a unit: one on the players' side there to fight, for a mob; or for
    /// an NPC, a mob alive that isn't a training dummy (summons.go's fightable).
    pub(crate) fn fightable(&self, m: i64, u: i64) -> bool {
        if !self.enemies(m, u) {
            return false;
        }
        let Some(v) = self.units.get(&u) else {
            return false;
        };
        if v.foe() {
            return v.mob.as_ref().is_some_and(|d| !d.training) && !v.body.dead;
        }
        self.sides(u)
    }
}
