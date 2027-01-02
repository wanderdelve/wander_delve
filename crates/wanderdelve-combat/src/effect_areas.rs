//! Effect areas on the ground and auras on units: while one lasts it keeps a status on those inside
//! and lands its effects on them (effectAreas.go).

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_protocol::messages::{
    EffectAreaFromServer, EffectAreaGoneFromServer, HitFromServer, ServerMessage,
};
use wanderdelve_rules::combat::{Ability, Effect, all};
use wanderdelve_rules::gomath::compare;

use crate::combat::{Combat, UnitRef, distance, within_cone};
use crate::facts::reach_of;
use crate::state::CombatState;
use crate::time::{Time, seconds, secs};
use crate::unit::StatusKey;
use wanderdelve_nav::cover::{Cover, Form, covers};

/// How often those near hear where an effect area that moves or changes size is, in seconds.
pub const TELL_EVERY: f64 = 0.25;

/// How far from you an effect area `around` `random` can land.
pub const RANDOM_EFFECT_AREA_FT: f64 = 20.0;

/// Where an effect area is (Go's center closure).
#[derive(Debug, Clone)]
pub enum Center {
    /// Where it was put.
    Fixed { at: [f64; 3], continent: String },
    /// With a unit it follows, or where it was put once that's gone.
    Follows {
        id: i64,
        was: [f64; 3],
        continent: String,
    },
    /// On the unit holding its aura.
    Unit { id: i64 },
}

/// An effect area on the ground, or an aura on a unit.
#[derive(Debug, Clone)]
pub struct EffectArea {
    /// 0 for an aura, which nobody draws.
    pub id: i64,
    /// The unit an effect area moves with, if any.
    pub follows: i64,
    pub from: UnitRef,
    /// Copies of the same kind don't stack unless they overlap.
    pub kind: String,
    pub ability: Arc<Ability>,
    pub center: Center,
    pub affects: String,
    pub radius: f64,
    pub line: bool,
    pub width: f64,
    /// Which way a line runs.
    pub dir: [f64; 2],
    /// Its shape, for one on the ground, how far up and down it reaches, and a cone's opening.
    pub form: Form,
    pub height: f64,
    pub cone: f64,
    pub max: i64,
    pub status: String,
    pub every: f64,
    pub effects: Vec<Effect>,
    pub on_enter: Option<Effect>,
    pub overlaps: bool,
    /// It harms those it affects: drawn as a place to keep out of.
    pub harmful: bool,
    /// The colour and look it's drawn in, where it says.
    pub color: String,
    pub look: String,
    /// When it lands, doing nothing till then.
    pub lands: Time,
    /// Mobs it harms keep out of it.
    pub mobs_avoid: bool,
    /// It reaches only those seen from its middle or axis.
    pub sight: bool,
    /// Its size at first and at the end, as shares; its radius and width at full size.
    pub grows: Option<[f64; 2]>,
    pub growth: String,
    pub full: [f64; 2],
    /// Where it goes once it lands, in order, and how fast; or whom it chases.
    pub path: Vec<[f64; 2]>,
    pub speed: f64,
    pub chases: i64,
    /// When it was last moved, and last told of as it moves or changes size.
    pub stepped: Time,
    pub told: Time,
    /// Zero for an aura, which lasts as long as its status.
    pub until: Time,
    pub next: Time,
    /// Who's inside, by id, with which coming into combat they were.
    pub inside: BTreeMap<i64, u64>,
}

/// A place to find units in.
#[derive(Debug, Clone, Default)]
pub struct EffectShape {
    pub center: [f64; 3],
    pub continent: String,
    pub yaw: f64,
    pub affects: String,
    pub radius: f64,
    pub cone: f64,
    pub line: bool,
    pub width: f64,
    pub dir: [f64; 2],
    pub most: i64,
    pub prefers: String,
    /// How far up and down it reaches, if it says.
    pub height: f64,
    /// Leaves this one out.
    pub except: i64,
    /// Whose statuses `holding` asks about.
    pub from: i64,
    /// Whoever made it fights on the mobs' side.
    pub foe: bool,
    /// Only those holding one of these from `from`, wherever they are.
    pub holding: Vec<String>,
    /// Only mobs attacking this unit, if it's not 0.
    pub attacking: i64,
    /// For an effect area on the ground, what it covers: those standing on it are inside, seen
    /// from its middle or not.
    pub cover: Option<Cover>,
    /// With a cover, it reaches only those seen from its middle or axis.
    pub sight: bool,
}

/// A unit an effect area reaches, and how far it is from the effect area's middle.
#[derive(Debug, Clone, Copy)]
pub struct Reach {
    pub v: i64,
    pub gap: f64,
}

/// What an effect area does each `every`.
fn effects_in(e: &Effect) -> Vec<Effect> {
    let mut out = Vec::new();
    if let Some(inner) = &e.effect {
        out.push((**inner).clone());
    }
    out.extend(e.effects.iter().cloned());
    out
}

impl EffectArea {
    /// What it covers with its middle at `center`.
    pub fn cover(&self, center: [f64; 3]) -> Cover {
        Cover {
            form: self.form,
            center,
            radius: self.radius,
            width: self.width,
            dir: self.dir,
            height: self.height,
            cone: self.cone,
        }
    }
}

impl EffectShape {
    /// Whether a unit is on the side an effect area affects. For a player's, mobs are enemies and
    /// players allies; for a mob's, the other way round.
    fn side(&self, foe: bool) -> bool {
        match self.affects.as_str() {
            "enemies" => foe != self.foe,
            "allies" => foe == self.foe,
            _ => false,
        }
    }

    /// Whether a body at `at`, reaching `body` ft from its center, is within the shape, any part
    /// of it, and how far its center is from the middle.
    pub fn reaches(&self, at: [f64; 3], body: f64) -> (f64, bool) {
        let gap = distance(self.center, at);
        if self.height > 0.0 && (at[1] - self.center[1]).abs() > self.height {
            return (gap, false);
        }
        if !self.holding.is_empty() {
            return (gap, true);
        }
        if self.line {
            let (dx, dz) = (at[0] - self.center[0], at[2] - self.center[2]);
            let along = dx * self.dir[0] + dz * self.dir[1];
            let across = dx * self.dir[1] - dz * self.dir[0];
            return (
                gap,
                along >= -body && along <= self.radius + body && across.abs() <= self.width / 2.0 + body,
            );
        }
        if self.radius > 0.0 && gap - body > self.radius {
            return (gap, false);
        }
        (
            gap,
            self.cone == 0.0 || within_cone(self.center, self.yaw, self.cone, at),
        )
    }

    /// Those found in the order the area prefers them, nearest first by default, up to its most.
    pub fn ranked<S: CombatState>(&self, cm: &Combat<S>, mut found: Vec<Reach>) -> Vec<i64> {
        let health = |r: &Reach| {
            cm.units
                .get(&r.v)
                .map_or((0.0, 0.0), |u| (u.health, u.max_health))
        };
        found.sort_by(|x, y| {
            let (x, y) = if self.prefers == "farthest" {
                (y, x)
            } else {
                (x, y)
            };
            match self.prefers.as_str() {
                "lowestHealth" => {
                    let c = compare(health(x).0, health(y).0);
                    if c.is_ne() {
                        return c;
                    }
                }
                "injured" => {
                    let (xh, xm) = health(x);
                    let (yh, ym) = health(y);
                    let c = compare(xh / xm.max(1.0), yh / ym.max(1.0));
                    if c.is_ne() {
                        return c;
                    }
                }
                _ => {}
            }
            compare(x.gap, y.gap).then(x.v.cmp(&y.v))
        });
        if self.most > 0 && found.len() as i64 > self.most {
            found.truncate(self.most as usize);
        }
        found.into_iter().map(|r| r.v).collect()
    }

    /// Whether a unit in an effect area is one it's after.
    fn counts(&self, v: &crate::unit::Unit) -> bool {
        if v.id == self.except && self.except != 0 {
            return false;
        }
        if self.holding.is_empty() {
            return true;
        }
        self.holding
            .iter()
            .any(|id| v.statuses.contains_key(&StatusKey::new(id, self.from)))
    }
}

impl<S: CombatState> Combat<S> {
    /// Does an `effectArea` effect: it stays where it lands and works on its own from then on.
    pub(crate) fn place_effect_area(&mut self, u: i64, cast: u64, e: &Effect, now: Time) {
        let Some(unit) = self.units.get(&u) else {
            return;
        };
        let continent = unit.body.continent.clone();
        let yaw = unit.body.yaw;
        let (mut at, mut ok) = (unit.body.at, true);
        let mut follows = 0;
        let Some(c) = self.casts.get(&cast) else {
            return;
        };
        let (ability, target, spot) = (c.ability.clone(), c.target, c.spot);
        match e.around.as_str() {
            "target" => {
                (at, ok) = self.point_of(cast, u);
                if e.follows_target {
                    follows = target;
                }
            }
            "ground" => (at, ok) = self.point_of(cast, u),
            "random" => {
                let angle = 2.0 * std::f64::consts::PI * (self.roll)();
                let gap = RANDOM_EFFECT_AREA_FT * (self.roll)();
                at[0] += angle.sin() * gap;
                at[2] += angle.cos() * gap;
                if let Some(g) = self.state.ground(&continent)
                    && let Ok(Some(s)) = g.at(at[0], at[2])
                {
                    at[1] = wanderdelve_nav::standing_on(&*g, &s, at[1]);
                }
            }
            _ => {}
        }
        if !ok {
            self.debug_line(u, format!("{}: nowhere for its effect area to go", ability.name));
            return;
        }
        let mut z = self.new_effect_area(
            u,
            ability.clone(),
            &e.affects,
            e.radius,
            e.max,
            &e.status,
            e.every,
            effects_in(e),
            e.on_enter.as_deref().cloned(),
        );
        self.effect_area_count += 1;
        z.id = self.effect_area_count;
        z.overlaps = e.overlaps;
        z.harmful = e.harmful.unwrap_or_else(|| self.harms(u, &z));
        z.line = e.line;
        z.form = match e.form.as_str() {
            "" if e.line => Form::Line,
            name => Form::named(name),
        };
        z.height = e.height;
        z.color = e.area_color.clone();
        z.look = e.area_look.clone();
        z.cone = e.cone;
        z.width = e.width;
        z.dir = turned(line_way(yaw, spot, e, at), e.turn);
        if let Some([along, across]) = e.from {
            at = self.offset_spot(&continent, at, z.dir, along, across);
        }
        z.mobs_avoid = e.mobs_avoid;
        z.sight = e.sight;
        z.full = [e.radius, e.width];
        z.grows = e.grows;
        z.growth = e.growth.clone();
        if let Some([from, _]) = e.grows {
            (z.radius, z.width) = (e.radius * from, e.width * from);
        }
        z.speed = e.speed;
        if e.chases && target != 0 && target != u {
            z.chases = target;
        }
        // The path's points on the ground, turned the way it faces from where it lands.
        z.path = e
            .path
            .iter()
            .map(|[along, across]| {
                [
                    at[0] + z.dir[0] * along - z.dir[1] * across,
                    at[2] + z.dir[1] * along + z.dir[0] * across,
                ]
            })
            .collect();
        z.lands = now.add(seconds(e.warning));
        z.told = now;
        z.until = z.lands.add(seconds(e.lasts));
        z.next = z.lands.add(seconds(e.every));
        z.center = Center::Fixed {
            at,
            continent: continent.clone(),
        };
        z.follows = follows;
        if follows != 0 {
            z.center = Center::Follows {
                id: follows,
                was: at,
                continent: continent.clone(),
            };
        }
        if e.limit > 0 {
            self.limit_effect_areas(u, &z.kind, e.limit - 1);
        }
        self.add_effect_area(z, &continent, now);
        if self.debugs(u) {
            self.debug_line(
                u,
                format!(
                    "{}: an effect area {:.0} ft across for {} s",
                    ability.name,
                    e.radius,
                    wanderdelve_rules::gomath::format_g(e.lasts)
                ),
            );
        }
    }

    /// The spot so many feet along `dir` and across to its right from `at`, on the ground there
    /// where there's ground, at `at`'s height where there isn't.
    fn offset_spot(&self, continent: &str, at: [f64; 3], dir: [f64; 2], along: f64, across: f64) -> [f64; 3] {
        let mut out = at;
        out[0] += dir[0] * along - dir[1] * across;
        out[2] += dir[1] * along + dir[0] * across;
        if let Some(g) = self.state.ground(continent)
            && let Ok(Some(s)) = g.at(out[0], out[2])
        {
            out[1] = wanderdelve_nav::standing_on(&*g, &s, at[1]);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn new_effect_area(
        &self,
        u: i64,
        a: Arc<Ability>,
        affects: &str,
        radius: f64,
        most: i64,
        status: &str,
        every: f64,
        effects: Vec<Effect>,
        on_enter: Option<Effect>,
    ) -> EffectArea {
        EffectArea {
            id: 0,
            follows: 0,
            from: self.uref(u),
            kind: a.id.clone(),
            ability: a,
            center: Center::Unit { id: 0 },
            affects: affects.to_string(),
            radius,
            line: false,
            width: 0.0,
            dir: [0.0; 2],
            form: Form::Circle,
            height: 0.0,
            cone: 0.0,
            max: most,
            status: status.to_string(),
            every,
            effects,
            on_enter,
            overlaps: false,
            harmful: false,
            color: String::new(),
            look: String::new(),
            lands: Time::ZERO,
            mobs_avoid: false,
            sight: false,
            grows: None,
            growth: String::new(),
            full: [radius, 0.0],
            path: Vec::new(),
            speed: 0.0,
            chases: 0,
            stepped: Time::ZERO,
            told: Time::ZERO,
            until: Time::ZERO,
            next: self.now().add(seconds(every)),
            inside: BTreeMap::new(),
        }
    }

    /// Where an effect area is now, and whether it's anywhere.
    fn center_of(&self, c: &Center) -> ([f64; 3], String, bool) {
        match c {
            Center::Fixed { at, continent } => (*at, continent.clone(), true),
            Center::Follows { id, was, continent } => self.unit_at(*id, *was, continent),
            Center::Unit { id } => self.unit_at(*id, [0.0; 3], ""),
        }
    }

    /// Where a unit is on a continent, or where it was last known to be if it's gone.
    fn unit_at(&self, id: i64, was: [f64; 3], continent: &str) -> ([f64; 3], String, bool) {
        match self.unit(id, "") {
            Some(u) => (u.body.at, u.body.continent.clone(), true),
            None => (was, continent.to_string(), false),
        }
    }

    /// Ends a unit's oldest effect areas of a kind, until `keep` are left.
    fn limit_effect_areas(&mut self, u: i64, kind: &str, keep: i64) {
        let from = self.uref(u);
        let mine: Vec<u64> = self
            .ground_areas
            .iter()
            .copied()
            .filter(|k| {
                self.areas
                    .get(k)
                    .is_some_and(|z| z.from == from && z.kind == kind)
            })
            .collect();
        let mut i = 0;
        while (i as i64) < mine.len() as i64 - keep {
            self.end_effect_area(mine[i]);
            i += 1;
        }
    }

    /// Puts an effect area on the ground, and shows it to those on its continent.
    fn add_effect_area(&mut self, z: EffectArea, continent: &str, now: Time) {
        let key = self.serial();
        let m = self.effect_area_message(&z, now);
        self.areas.insert(key, z);
        self.ground_areas.push(key);
        self.state
            .tell_continent(continent, &ServerMessage::EffectArea(m));
    }

    /// The effect areas on the ground of a continent, oldest first, as someone coming onto it
    /// should see them (Layer.greetEffectAreas).
    pub fn effect_areas_on(&self, continent: &str, now: Time) -> Vec<EffectAreaFromServer> {
        self.ground_areas
            .iter()
            .filter_map(|k| self.areas.get(k))
            .filter(|z| {
                let (_, on, ok) = self.center_of(&z.center);
                ok && on == continent
            })
            .map(|z| self.effect_area_message(z, now))
            .collect()
    }

    /// An effect area as those on its continent see it.
    fn effect_area_message(&self, z: &EffectArea, now: Time) -> EffectAreaFromServer {
        let (at, _, _) = self.center_of(&z.center);
        EffectAreaFromServer {
            id: z.id,
            from: z.from.id,
            ability: z.ability.id.clone(),
            affects: z.affects.clone(),
            at,
            radius: z.radius,
            line: z.line,
            width: z.width,
            dir: z.dir,
            lasts: secs(z.until.sub(now)),
            warning: if now.before(z.lands) {
                secs(z.lands.sub(now))
            } else {
                0.0
            },
            follows: z.follows,
            harmful: z.harmful,
            form: form_name(z.form).to_string(),
            height: z.height,
            cone: z.cone,
            color: z.color.clone(),
            look: z.look.clone(),
        }
    }

    /// Whether an effect area of unit `u`'s harms those it affects: it deals damage, or puts on
    /// or keeps a debuff.
    fn harms(&self, u: i64, z: &EffectArea) -> bool {
        let class = self.units.get(&u).and_then(|v| v.class());
        let debuff = |id: &str| {
            !id.is_empty()
                && class
                    .and_then(|c| c.status(id))
                    .is_some_and(|s| s.kind == "debuff")
        };
        fn hurts(e: &Effect, debuff: &dyn Fn(&str) -> bool) -> bool {
            e.r#type == "damage"
                || (e.r#type == "status" && debuff(&e.status))
                || e.effect.as_deref().is_some_and(|x| hurts(x, debuff))
                || e.effects.iter().any(|x| hurts(x, debuff))
        }
        debuff(&z.status)
            || z.effects
                .iter()
                .chain(z.on_enter.as_ref())
                .any(|e| hurts(e, &debuff))
    }

    /// Takes an effect area away, letting go of those inside it, and takes it off the ground.
    pub(crate) fn end_effect_area(&mut self, key: u64) {
        let Some(z) = self.areas.get(&key) else {
            return;
        };
        let inside: Vec<i64> = z.inside.keys().copied().collect();
        for id in inside {
            self.leave_effect_area(key, id);
        }
        self.ground_areas.retain(|k| *k != key);
        let Some(z) = self.areas.remove(&key) else {
            return;
        };
        if z.id != 0 {
            let gone = ServerMessage::EffectAreaGone(EffectAreaGoneFromServer { id: z.id });
            let (_, continent, ok) = self.center_of(&z.center);
            if ok {
                self.state.tell_continent(&continent, &gone);
            } else {
                for o in self.player_ids() {
                    self.state.send(o, &gone);
                }
            }
        }
    }

    fn leave_effect_area(&mut self, key: u64, id: i64) {
        let Some(z) = self.areas.get_mut(&key) else {
            return;
        };
        let Some(serial) = z.inside.remove(&id) else {
            return;
        };
        if z.status.is_empty() {
            return;
        }
        let sk = StatusKey::new(&z.status, z.from.id);
        let on = self.units.get(&id).filter(|u| u.serial == serial);
        if on
            .and_then(|u| u.statuses.get(&sk))
            .is_some_and(|h| h.effect_area == Some(key))
        {
            self.take_off(id, &sk);
        }
    }

    /// Keeps effect areas and auras up to date.
    pub(crate) fn sweep_effect_areas(&mut self, now: Time) {
        for key in self.ground_areas.clone() {
            let Some(z) = self.areas.get(&key) else {
                continue;
            };
            if !self.casts_now(z.from) || !now.before(z.until) {
                self.end_effect_area(key);
                continue;
            }
            if !now.before(z.lands) {
                self.move_effect_area(key, now);
                self.touch_effect_area(key, now);
            }
        }
        let mut auras = Vec::new();
        for v in self.unit_ids() {
            let Some(unit) = self.units.get(&v) else {
                continue;
            };
            for (key, held) in &unit.statuses {
                for (i, e) in held.def.effects.iter().enumerate() {
                    if e.r#type == "aura" {
                        auras.push((v, key.clone(), held.serial, i));
                    }
                }
            }
        }
        for (v, key, serial, i) in auras {
            if self.caster(key.from).is_none() {
                continue;
            }
            let Some(held) = self.units.get(&v).and_then(|u| u.statuses.get(&key)) else {
                continue;
            };
            if held.serial != serial {
                continue;
            }
            let area = match held.effect_areas.get(&i) {
                Some(z) if self.areas.contains_key(z) => *z,
                _ => {
                    let e = &held.def.effects[i];
                    let effects = e.effect.iter().map(|x| (**x).clone()).collect();
                    let ability = Arc::new(Ability {
                        id: held.def.id.clone(),
                        name: held.def.name.clone(),
                        ..Ability::default()
                    });
                    let mut z = self.new_effect_area(
                        key.from, ability, &e.affects, e.radius, e.max, &e.status, e.every, effects, None,
                    );
                    z.center = Center::Unit { id: v };
                    let k = self.serial();
                    self.areas.insert(k, z);
                    if let Some(h) = self.held_mut(v, &key) {
                        h.effect_areas.insert(i, k);
                    }
                    k
                }
            };
            self.touch_effect_area(area, now);
        }
    }

    /// Whether a unit can still cast: a player here, or a mob that casts and isn't dead.
    pub(crate) fn casts_now(&self, u: UnitRef) -> bool {
        if !self.alive(u) {
            return false;
        }
        let Some(v) = self.units.get(&u.id) else {
            return false;
        };
        v.player || (v.mob.is_some() && v.fighter.is_some() && !v.body.dead)
    }

    /// Ends the auras of a status that's coming off.
    pub(crate) fn end_effect_areas(&mut self, held: &crate::unit::Held) {
        for z in held.effect_areas.values() {
            self.end_effect_area(*z);
        }
    }

    /// Moves an effect area along its path or after whom it chases, and grows or shrinks it, as
    /// far as it's due by now, telling those on its continent a few times a second while it does.
    fn move_effect_area(&mut self, key: u64, now: Time) {
        let Some(z) = self.areas.get(&key) else {
            return;
        };
        let moves = z.chases != 0 || !z.path.is_empty();
        if !moves && z.grows.is_none() {
            return;
        }
        let Center::Fixed { at, continent } = z.center.clone() else {
            return;
        };
        let mut to = at;
        let mut path = z.path.clone();
        let mut left = z.speed * secs(now.sub(z.stepped.max(z.lands)));
        let goal = match z.chases {
            0 => None,
            id => self
                .unit(id, "")
                .filter(|v| v.body.continent == continent)
                .map(|v| v.body.at),
        };
        if let Some(g) = goal {
            path = vec![[g[0], g[2]]];
        }
        while left > 0.0 && !path.is_empty() {
            let [x, zz] = path[0];
            let gap = (x - to[0]).hypot(zz - to[2]);
            if gap <= left {
                (to[0], to[2]) = (x, zz);
                left -= gap;
                if goal.is_none() {
                    path.remove(0);
                } else {
                    break;
                }
            } else {
                to[0] += (x - to[0]) / gap * left;
                to[2] += (zz - to[2]) / gap * left;
                left = 0.0;
            }
        }
        if moves
            && let Some(g) = self.state.ground(&continent)
            && let Ok(Some(s)) = g.at(to[0], to[2])
        {
            to[1] = wanderdelve_nav::standing_on(&*g, &s, to[1]);
        }
        let size = z.grows.map(|[from, end]| {
            let long = secs(z.until.sub(z.lands)).max(1e-9);
            let t = (secs(now.sub(z.lands)) / long).clamp(0.0, 1.0);
            from + (end - from) * grown(&z.growth, t)
        });
        let tell = secs(now.sub(z.told)) >= TELL_EVERY;
        let Some(z) = self.areas.get_mut(&key) else {
            return;
        };
        z.center = Center::Fixed {
            at: to,
            continent: continent.clone(),
        };
        if goal.is_none() {
            z.path = path;
        }
        z.stepped = now;
        if let Some(share) = size {
            z.radius = z.full[0] * share;
            z.width = z.full[1] * share;
        }
        if tell {
            z.told = now;
            let m = self.effect_area_message(&self.areas[&key], now);
            self.state
                .tell_continent(&continent, &ServerMessage::EffectArea(m));
        }
    }

    /// Where mob `m`, going from `from` toward `step`, goes instead to keep out of the areas on the
    /// ground it avoids: nowhere new where `step` is in one it's out of, or straight out of one
    /// it's in, as far as `step` would have taken it. None where it goes on as it was.
    pub(crate) fn keeping_out(&self, m: i64, from: [f64; 3], step: [f64; 3]) -> Option<[f64; 3]> {
        let u = self.units.get(&m)?;
        let body = reach_of(Some(u));
        let continent = &u.body.continent;
        let ground = self.state.ground(continent);
        let g = ground.as_deref();
        let now = self.now();
        let mut avoided = self
            .ground_areas
            .iter()
            .filter_map(|k| self.areas.get(k))
            .filter(|z| {
                z.mobs_avoid
                    && z.harmful
                    && !now.before(z.lands)
                    && {
                        let (_, on, ok) = self.center_of(&z.center);
                        ok && on == *continent
                    }
                    && {
                        let foe = self.units.get(&z.from.id).is_some_and(|f| f.foe());
                        self.on_side(
                            &EffectShape {
                                affects: z.affects.clone(),
                                from: z.from.id,
                                foe,
                                ..EffectShape::default()
                            },
                            m,
                        )
                    }
            });
        avoided.find_map(|z| {
            let (center, _, _) = self.center_of(&z.center);
            let cover = z.cover(center);
            if covers(&cover, g, from, body) {
                // Straight out, away from its middle or across its axis.
                let (mut dx, mut dz) = (from[0] - center[0], from[2] - center[2]);
                if matches!(z.form, Form::Line | Form::Tube) {
                    let across = dx * z.dir[1] - dz * z.dir[0];
                    (dx, dz) = (z.dir[1] * across.signum(), -z.dir[0] * across.signum());
                }
                let n = dx.hypot(dz).max(1e-9);
                let far = wanderdelve_nav::horizontal(from, step).max(0.1);
                return Some([from[0] + dx / n * far, step[1], from[2] + dz / n * far]);
            }
            covers(&cover, g, step, body).then_some(from)
        })
    }

    /// Works out who's inside an effect area and does what's due to them.
    fn touch_effect_area(&mut self, key: u64, now: Time) {
        let Some(z) = self.areas.get(&key) else {
            return;
        };
        let (center, continent, ok) = self.center_of(&z.center);
        if !ok {
            self.end_effect_area(key);
            return;
        }
        let foe = self.units.get(&z.from.id).is_some_and(|u| u.foe());
        let cover = (z.id != 0).then(|| z.cover(center));
        let sight = z.sight;
        let found = self.in_effect_area(&EffectShape {
            cover,
            sight,
            center,
            continent,
            from: z.from.id,
            foe,
            affects: z.affects.clone(),
            radius: z.radius,
            line: z.line,
            width: z.width,
            dir: z.dir,
            most: z.max,
            ..EffectShape::default()
        });
        let (ability, on_enter, status) = (z.ability.clone(), z.on_enter.clone(), z.status.clone());
        let from = z.from.id;
        let cast = self.keep_cast(crate::unit::Casting::new(ability.clone(), 0, None));
        let count = found.len() as i64;
        for &on in &found {
            let serial = self.units.get(&on).map_or(0, |u| u.serial);
            let Some(z) = self.areas.get_mut(&key) else {
                return;
            };
            if z.inside.contains_key(&on) {
                continue;
            }
            z.inside.insert(on, serial);
            if let Some(e) = &on_enter {
                self.effect_area_lands(from, cast, e, on, count, now);
            }
            if !status.is_empty() {
                self.keep_status(key, from, &ability, &status, on, now);
            }
        }
        let Some(z) = self.areas.get(&key) else {
            return;
        };
        let gone: Vec<i64> = z
            .inside
            .keys()
            .copied()
            .filter(|id| !found.contains(id))
            .collect();
        for id in gone {
            self.leave_effect_area(key, id);
        }
        let Some(z) = self.areas.get_mut(&key) else {
            return;
        };
        if z.every <= 0.0 || now.before(z.next) {
            return;
        }
        z.next = z.next.add(seconds(z.every));
        let (overlaps, effects) = (z.overlaps, z.effects.clone());
        for &on in &found {
            if !overlaps && self.older_effect_area_has(key, on) {
                continue;
            }
            for e in &effects {
                self.effect_area_lands(from, cast, e, on, count, now);
            }
        }
    }

    /// Whether an older copy of an effect area is already working on a unit.
    fn older_effect_area_has(&self, key: u64, id: i64) -> bool {
        let Some(z) = self.areas.get(&key) else {
            return false;
        };
        for other in &self.ground_areas {
            if *other == key {
                return false;
            }
            if let Some(o) = self.areas.get(other)
                && o.from == z.from
                && o.kind == z.kind
                && o.inside.contains_key(&id)
            {
                return true;
            }
        }
        false
    }

    /// Lands an effect on someone inside an effect area. `self` there means them.
    fn effect_area_lands(&mut self, from: i64, cast: u64, e: &Effect, on: i64, count: i64, now: Time) {
        if all(&e.when, &self.facts(from, on, now)).is_some() {
            return;
        }
        let mut runner = from;
        if self.present(on) && e.r#type == "resource" {
            runner = on;
        }
        self.land(runner, cast, e, on, count, now);
    }

    /// Puts an effect area's status on someone inside, for as long as they stay.
    fn keep_status(&mut self, key: u64, from: i64, ability: &Ability, status: &str, on: i64, now: Time) {
        let sk = StatusKey::new(status, from);
        if self.units.get(&on).is_some_and(|u| u.statuses.contains_key(&sk)) {
            return;
        }
        let mut h = HitFromServer::default();
        if !self.apply_status(from, ability, status, 0.0, on, &mut h, now) {
            return;
        }
        if let Some(held) = self.held_mut(on, &sk) {
            held.effect_area = Some(key);
            held.until = Time::ZERO;
            self.status_changed(on, &sk, now);
        }
    }

    /// Who of a side is in an area, nearest first, up to its most.
    pub(crate) fn in_effect_area(&self, a: &EffectShape) -> Vec<i64> {
        let mut found = Vec::new();
        let ground = a.cover.and_then(|_| self.state.ground(&a.continent));
        for v in self.unit_ids() {
            let Some(u) = self.units.get(&v) else {
                continue;
            };
            if u.body.continent != a.continent || !self.on_side(a, v) || !a.counts(u) {
                continue;
            }
            if self.enemies(a.from, v) && self.out_of_reach(v, self.now()) {
                continue;
            }
            if a.attacking != 0
                && u.mob
                    .as_ref()
                    .is_none_or(|m| m.mind.mode != "fight" || m.mind.target != a.attacking)
            {
                continue;
            }
            let (gap, mut ok) = match &a.cover {
                Some(c) => (
                    distance(a.center, u.body.at),
                    covers(c, ground.as_deref(), u.body.at, reach_of(Some(u))),
                ),
                None => a.reaches(u.body.at, reach_of(Some(u))),
            };
            if ok && a.holding.is_empty() {
                match &a.cover {
                    None => ok = self.sees(&a.continent, a.center, u.body.at),
                    Some(c) if a.sight => ok = self.sees(&a.continent, c.seen_from(u.body.at), u.body.at),
                    Some(_) => {}
                }
            }
            if ok {
                found.push(Reach { v, gap });
            }
        }
        a.ranked(self, found)
    }

    /// Whether a unit is on an effect area's side, with whoever made it known, by whether it and a
    /// unit are enemies, which a faction's standing can change.
    fn on_side(&self, a: &EffectShape, v: i64) -> bool {
        let foe = self.units.get(&v).is_some_and(|u| u.foe());
        if self.unit(a.from, "").is_none() || (a.affects != "enemies" && a.affects != "allies") {
            return a.side(foe);
        }
        if a.affects == "enemies" {
            return self.enemies(a.from, v);
        }
        a.side(foe) && !self.enemies(a.from, v)
    }

    /// Where an ability's aimed: its spot, or where its target lies.
    pub(crate) fn point_of(&self, cast: u64, _u: i64) -> ([f64; 3], bool) {
        let Some(c) = self.casts.get(&cast) else {
            return ([0.0; 3], false);
        };
        if let Some(spot) = c.spot {
            return (spot, true);
        }
        if self.unit(c.target, "").is_some()
            && let Some((_, at)) = self.lies_at(c.target)
        {
            return (at, true);
        }
        ([0.0; 3], false)
    }
}

/// The way a line runs from where it starts.
/// What a form's called in messages.
fn form_name(form: Form) -> &'static str {
    match form {
        Form::Circle => "circle",
        Form::Line => "line",
        Form::Sphere => "sphere",
        Form::Tube => "tube",
        Form::Cone => "cone",
    }
}

pub(crate) fn line_way(yaw: f64, spot: Option<[f64; 3]>, e: &Effect, from: [f64; 3]) -> [f64; 2] {
    if e.along == "ground"
        && let Some(spot) = spot
    {
        let (dx, dz) = (spot[0] - from[0], spot[2] - from[2]);
        let gap = wanderdelve_nav::horizontal(from, spot);
        if gap > 0.0 {
            return [dx / gap, dz / gap];
        }
    }
    [yaw.sin(), yaw.cos()]
}

/// `dir` turned `degrees` to its right, the way an area's `from` counts across.
fn turned(dir: [f64; 2], degrees: f64) -> [f64; 2] {
    if degrees == 0.0 {
        return dir;
    }
    let (s, c) = degrees.to_radians().sin_cos();
    let right = [-dir[1], dir[0]];
    [dir[0] * c + right[0] * s, dir[1] * c + right[1] * s]
}

/// How far an area growing by `growth` has gone from its first size to its second, 0 to 1, a
/// share `t` of the way through its life.
fn grown(growth: &str, t: f64) -> f64 {
    match growth {
        "easeIn" => t * t,
        "easeOut" => 1.0 - (1.0 - t) * (1.0 - t),
        "pulse" => (t * std::f64::consts::PI).sin(),
        _ => t,
    }
}
