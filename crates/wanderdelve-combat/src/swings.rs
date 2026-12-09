//! Auto-attacks: starting, stopping and swinging (swings.go).

use wanderdelve_protocol::messages::{AttackingFromServer, ServerMessage, SwungFromServer};
use wanderdelve_rules::combat::{Amount, DUAL_MISS, HitContext, OFF_HAND_SHARE, can_swing};

use crate::combat::{CANT_SEE, Combat, Run, STRIKE_DELAY, distance, facing};
use crate::facts::melee_reach;
use crate::state::CombatState;
use crate::time::{Duration, Time, seconds};

impl<S: CombatState> Combat<S> {
    /// Starts or stops a player's auto-attack, as it asks: target 0 stops it.
    pub fn attack(&mut self, u: i64, target: i64) {
        if !self.present(u) || self.units.get(&u).is_none_or(|u| u.class().is_none()) {
            return;
        }
        if target == 0 {
            self.stop_attacking(u);
            return;
        }
        let continent = self.units[&u].body.continent.clone();
        if self.mob(target, &continent).is_none() || !self.enemies(u, target) {
            self.refuse(u, "", "you need an enemy targeted");
            return;
        }
        if self.untargetable(target, self.now()) {
            self.refuse(u, "", "you can't target that");
            return;
        }
        self.start_attacking(u, target);
    }

    /// Starts a player auto-attacking a mob that hurt it, if it wasn't attacking anything.
    pub(crate) fn fight_back(&mut self, u: i64, from: i64, now: Time) {
        let Some(f) = self.units.get(&u).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        if f.attacking == 0
            && !f.holds_fire
            && f.class.is_some()
            && self.units.get(&from).is_some_and(|v| !v.body.dead)
            && self.enemies(u, from)
            && !self.untargetable(from, now)
        {
            self.start_attacking(u, from);
        }
    }

    pub(crate) fn start_attacking(&mut self, u: i64, target: i64) {
        let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut()) else {
            return;
        };
        if f.attacking != target {
            f.attacking = target;
            f.swing_why.clear();
            self.send(u, &ServerMessage::Attacking(AttackingFromServer { target }));
        }
    }

    pub(crate) fn stop_attacking(&mut self, u: i64) {
        let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut()) else {
            return;
        };
        if f.attacking != 0 {
            f.attacking = 0;
            f.swing_why.clear();
            self.send(u, &ServerMessage::Attacking(AttackingFromServer { target: 0 }));
        }
    }

    /// Starts an auto-attack swing with each hand that's due, if the target's in reach. A swing
    /// waits for a cast to end, and for the target to come into reach and in front of you. Each
    /// hand has its own timer, and while you hold a weapon in each, swings miss more.
    pub(crate) fn swing(&mut self, u: i64, now: Time) {
        let Some(unit) = self.units.get(&u) else {
            return;
        };
        let Some(f) = unit.fighter.as_ref() else {
            return;
        };
        if f.attacking == 0 || f.cast.is_some() || !can_swing(&self.controls_on(u)) {
            return;
        }
        let main_due = !now.before(f.swing_at);
        let off_due = unit.base.dual_wields() && !now.before(f.off_swing_at);
        if !main_due && !off_due {
            return;
        }
        let attacking = f.attacking;
        let continent = unit.body.continent.clone();
        let (at, yaw) = (unit.body.at, unit.body.yaw);
        if self.mob(attacking, &continent).is_none() || self.untargetable(attacking, now) {
            self.stop_attacking(u);
            return;
        }
        let there = self.units[&attacking].body.at;
        let why = if distance(at, there) > melee_reach(self.units.get(&u), self.units.get(&attacking)) {
            "out of range"
        } else if !facing(at, yaw, there) {
            "you're not facing it"
        } else if !self.sees(&continent, at, there) {
            CANT_SEE
        } else {
            ""
        };
        let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut()) else {
            return;
        };
        if !why.is_empty() {
            let say = why != f.swing_why;
            f.swing_why = why.to_string();
            if say {
                self.refuse(u, "", why);
            }
            return;
        }
        f.swing_why.clear();
        let sheet = self.stats_of(u, None, now);
        let every =
            |speed: f64| -> Duration { seconds(sheet.hasted(speed) * 100.0 / sheet.attack_speed.max(1.0)) };
        if main_due {
            let next = now.add(every(sheet.hand().speed));
            if let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut()) {
                f.swing_at = next;
            }
            self.swing_at(u, attacking, false, sheet.dual_wields(), now);
        }
        if off_due {
            let next = now.add(every(sheet.offhand.speed));
            if let Some(f) = self.units.get_mut(&u).and_then(|u| u.fighter.as_mut()) {
                f.off_swing_at = next;
            }
            self.swing_at(u, attacking, true, true, now);
        }
    }

    /// Swings one hand's weapon at a target, landing a moment later.
    fn swing_at(&mut self, u: i64, target: i64, off_hand: bool, dual: bool, now: Time) {
        // Those watching hear of the swing first, so they can draw it with the statuses it ends.
        self.tell_of(u, &ServerMessage::Swung(SwungFromServer { id: u, target }));
        self.break_statuses(u, "action", Some(&|s| s.kept_by.is_some()));
        self.unstealth(u, "action", now);
        let mut amount = Amount {
            weapon: 1.0,
            ..Amount::default()
        };
        if off_hand {
            amount = Amount {
                off_hand: OFF_HAND_SHARE,
                ..Amount::default()
            };
        }
        let amount = amount.levelled(self.auto_attack_scale(u));
        let mut ctx = HitContext {
            schools: vec!["physical".to_string()],
            kinds: ["auto", "melee", "direct", "main", "single"]
                .iter()
                .map(|k| k.to_string())
                .collect(),
            ..HitContext::default()
        };
        if dual {
            ctx.extra_miss = DUAL_MISS;
        }
        let r = self.uref(u);
        self.after(
            now.add(STRIKE_DELAY),
            None,
            Run::Swing {
                u: r,
                target,
                amount,
                ctx,
            },
        );
    }
}
