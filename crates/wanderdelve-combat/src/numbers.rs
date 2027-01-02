//! What an ability comes to for a unit now, for its tooltip (game/abilityNumbers.go).

use wanderdelve_protocol::messages::AbilityNumber;
use wanderdelve_rules::combat::{Ability, Amount, HitContext, Status, roll, with_crit_rules};

use crate::amounts::{amount_of, grows};
use crate::casting::{count_spent_for_numbers, spend_for_numbers};
use crate::combat::Combat;
use crate::hits::schools_of;
use crate::state::CombatState;
use crate::time::Time;
use crate::unit::Casting;

const ALMOST_ONE: f64 = 1.0 - 1e-9;

fn first_school(schools: &[String]) -> String {
    schools.first().cloned().unwrap_or_default()
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl<S: CombatState> Combat<S> {
    /// What each of an ability's effects comes to for a unit now, by the rules a use goes by: the
    /// ability as its talents and statuses change it, its level curves, the unit's stats, and
    /// what it'd spend. What depends on whoever it lands on isn't counted, nor are crits but
    /// those it always makes. Effects that do no damage, healing or absorbing and put on no
    /// status give nothing. None for an ability the unit doesn't have.
    pub fn numbers_of(&mut self, u: i64, id: &str, now: Time) -> Vec<AbilityNumber> {
        let mut out = Vec::new();
        let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) else {
            return out;
        };
        let Some(class) = f.class.clone() else { return out };
        let Some(a) = class.ability(id).filter(|a| class.knows(a, f.level, &f.build)) else {
            return out;
        };
        let forced = self.in_force(u, a, now);
        let a = self.resolved(u, &forced, now);
        let mut c = Casting::new(a.clone(), u, None);
        if let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) {
            for cost in &a.cost {
                let (least, spent) = spend_for_numbers(f, &a, cost);
                if spent > 0.0 {
                    count_spent_for_numbers(least, &mut c, cost, spent);
                }
            }
        }
        c.spent = self.counted_spent(u, &c);
        let scales = [false, true].map(|h| self.level_scale(u, Some(&a), h));
        for e in &a.effects {
            match e.r#type.as_str() {
                "damage" | "heal" => {
                    let mut amount = amount_of(&c, e, 1);
                    if grows(&e.r#type) {
                        amount =
                            amount.levelled(scales[wanderdelve_rules::combat::heals(&e.r#type, "") as usize]);
                    }
                    let mut ctx = HitContext {
                        schools: schools_of(&e.school, &e.schools, Some(&a)),
                        ability: Some(&a),
                        ..HitContext::default()
                    };
                    self.crit_rules(u, e, u, &mut ctx, now);
                    let on_self = e.affects == "self" || a.target == "self";
                    if let Some(n) = self.rolled_range(u, &e.r#type, &amount, &ctx, on_self, now) {
                        out.push(AbilityNumber {
                            kind: e.r#type.clone(),
                            min: n[0],
                            max: n[1],
                            school: first_school(&ctx.schools),
                            param: e.param.clone(),
                            ..AbilityNumber::default()
                        });
                    }
                }
                "status" => {
                    let Some(s) = class.status(&e.status) else {
                        continue;
                    };
                    let duration = if e.duration == 0.0 { s.duration } else { e.duration };
                    out.push(AbilityNumber {
                        kind: "status".into(),
                        status: s.id.clone(),
                        name: s.name.clone(),
                        duration,
                        param: e.param.clone(),
                        ..AbilityNumber::default()
                    });
                    out.extend(self.status_numbers(u, &a, s, duration, scales, c.spent, now));
                }
                _ => {}
            }
        }
        out
    }

    /// What a status an ability puts on does each tick, and what it absorbs, for a unit now,
    /// lasting `duration` seconds.
    #[allow(clippy::too_many_arguments)]
    fn status_numbers(
        &self,
        u: i64,
        a: &Ability,
        s: &Status,
        duration: f64,
        scales: [f64; 2],
        spent: f64,
        now: Time,
    ) -> Vec<AbilityNumber> {
        let mut out = Vec::new();
        let stats = self.stats_of(u, None, now);
        let max_health = self.units.get(&u).map_or(0.0, |v| v.max_health);
        for e in &s.effects {
            let periodic =
                e.r#type == "periodic" && (e.does == "damage" || e.does == "heal") && s.period(e) > 0.0;
            if periodic {
                let ctx = HitContext {
                    schools: schools_of(&e.school, &e.schools, None),
                    category: e.category.clone(),
                    status: s.id.clone(),
                    kinds: vec!["periodic".into()],
                    no_crit: s.no_crit,
                    ..HitContext::default()
                };
                let amount = e
                    .amount
                    .levelled(scales[wanderdelve_rules::combat::heals(&e.r#type, &e.does) as usize])
                    .spending(spent);
                let on_self = e.affects.is_empty() && a.target == "self";
                let Some(n) = self.rolled_range(u, &e.does, &amount, &ctx, on_self, now) else {
                    continue;
                };
                let every = stats.hasted(s.period(e));
                let ticks = if duration > 0.0 {
                    (duration / every + 1e-9).floor() as i64
                } else {
                    0
                };
                out.push(AbilityNumber {
                    kind: "periodic".into(),
                    does: e.does.clone(),
                    min: n[0],
                    max: n[1],
                    every: round2(every),
                    ticks,
                    status: s.id.clone(),
                    school: first_school(&ctx.schools),
                    param: e.param.clone(),
                    ..AbilityNumber::default()
                });
            } else if e.r#type == "absorb" {
                let mut amount = e.amount.levelled(scales[1]);
                if amount.max_health != 0.0 {
                    amount = amount.on(max_health);
                }
                let (lo, _) = roll(&amount, &stats, false, &mut || 0.0);
                let (hi, _) = roll(&amount, &stats, false, &mut || ALMOST_ONE);
                if hi > 0.0 {
                    out.push(AbilityNumber {
                        kind: "absorb".into(),
                        min: lo.round(),
                        max: hi.round(),
                        status: s.id.clone(),
                        param: e.param.clone(),
                        ..AbilityNumber::default()
                    });
                }
            }
        }
        out
    }

    /// The least and most a damage or heal amount comes to from a unit with its stats now,
    /// before the target's, rounded, or None when it comes to nothing. A share of the target's
    /// health counts only on oneself.
    fn rolled_range(
        &self,
        u: i64,
        kind: &str,
        amount: &Amount,
        ctx: &HitContext,
        on_self: bool,
        now: Time,
    ) -> Option<[f64; 2]> {
        let mut amount = amount.clone();
        if on_self {
            let most = self.units.get(&u).map_or(0.0, |v| v.max_health);
            amount = amount.on(most / self.mob_level_scale(u, kind == "heal"));
        }
        (amount.max_health, amount.share_of, amount.by_missing_health) = (0.0, None, None);
        amount.by_distance_moved = None;
        let mut stats = self.stats_of(u, Some(ctx), now);
        let mut times = 1.0 + stats.versatility() / 100.0;
        if kind == "heal" {
            stats.crit_damage = stats.crit_healing;
            times *= stats.healing_done;
        } else {
            times *= stats.damage_done;
        }
        let (amount, stats) = with_crit_rules(&amount, &stats, ctx);
        let (lo, _) = roll(&amount, &stats, ctx.always_crit, &mut || 0.0);
        let (hi, _) = roll(&amount, &stats, ctx.always_crit, &mut || ALMOST_ONE);
        let (lo, hi) = ((lo * times).round(), (hi * times).round());
        (hi > 0.0).then_some([lo, hi])
    }
}
