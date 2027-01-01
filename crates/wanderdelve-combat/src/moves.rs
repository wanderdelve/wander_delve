//! `move` effects: charges, leaps, knockbacks and the rest (moves.go's forceMove). The server puts
//! the character where it ends straight away, and the clients play the trip.

use tracing::warn;
use wanderdelve_protocol::messages::{ForcedFromServer, ServerMessage};
use wanderdelve_rules::combat::Effect;

use crate::combat::{Combat, distance};
use crate::state::CombatState;
use crate::time::{Time, seconds};
use crate::unit::Unit;

/// How far short of a unit a move stops.
pub const MOVE_STOP_FT: f64 = 5.0;
/// How far behind a unit `behind` puts you.
pub const BEHIND_FT: f64 = 3.0;
/// The fewest seconds a move through the air takes.
pub const LEAST_ARC: f64 = 0.4;

/// How each kind of `move` goes when the effect doesn't say.
#[derive(Debug, Clone, Copy, Default)]
pub struct MoveKind {
    pub distance: f64,
    pub speed: f64,
    pub height: f64,
    /// It goes over what's in the way.
    pub flies: bool,
}

/// The kind of move a name is, if there's one.
pub fn move_kind(kind: &str) -> Option<MoveKind> {
    let k = |distance, speed, height, flies| MoveKind {
        distance,
        speed,
        height,
        flies,
    };
    Some(match kind {
        "charge" => k(0.0, 60.0, 0.0, false),
        "leap" => k(0.0, 40.0, 10.0, true),
        "knockback" => k(15.0, 30.0, 5.0, false),
        "pull" => k(0.0, 40.0, 0.0, false),
        "blink" => k(20.0, 0.0, 0.0, false),
        "dash" => k(20.0, 40.0, 0.0, false),
        "leapBack" => k(15.0, 30.0, 8.0, true),
        "knockup" => k(0.0, 0.0, 10.0, true),
        "behind" => k(0.0, 0.0, 0.0, true),
        // A glide: forward slowly through the air, over a drop to the ground beneath.
        "glide" => k(45.0, 15.0, 3.0, true),
        _ => return None,
    })
}

impl<S: CombatState> Combat<S> {
    /// Does a `move` effect. Training dummies and other mobs stay put.
    pub(crate) fn force_move(&mut self, u: i64, cast: u64, e: &Effect, on: i64, now: Time) {
        let Some(c) = self.casts.get(&cast) else {
            return;
        };
        let a = c.ability.clone();
        if !self.present(on) {
            let name = self.name_of(on);
            self.debug_line(u, format!("{}: {name} stays put", a.name));
            return;
        }
        let Some(kind) = move_kind(&e.kind) else {
            warn!(
                "character {u}: ability {} has a move of a kind there isn't: {:?}",
                a.id, e.kind
            );
            return;
        };
        if (e.kind == "knockback" || e.kind == "pull") && on != u && self.immune_to(on, &e.kind, now) {
            let name = self.name_of(on);
            self.debug_line(u, format!("{}: {name} is immune", a.name));
            return;
        }
        let Some((end, yaw)) = self.move_to(u, cast, e, on, kind, now) else {
            let name = self.name_of(on);
            self.debug_line(u, format!("{}: nowhere for {name} to go", a.name));
            return;
        };
        let o = &self.units[&on];
        let from = o.body.at;
        let continent = o.body.continent.clone();
        let height = if e.height > 0.0 { e.height } else { kind.height };
        let speed = if e.speed > 0.0 { e.speed } else { kind.speed };
        let mut lasts = 0.0;
        if speed > 0.0 {
            lasts = wanderdelve_nav::horizontal(from, end) / speed;
        }
        if height > 0.0 {
            lasts = f64::max(lasts, LEAST_ARC);
        }
        if let Some(theirs) = o.fighter.as_ref().and_then(|f| f.cast)
            && theirs != cast
        {
            self.stop_cast(on);
        }
        if let Some(o) = self.units.get_mut(&on) {
            o.body.yaw = yaw;
        }
        self.break_statuses(on, "move", None);
        self.state.teleported(on, now.add(seconds(lasts)));
        let said = ServerMessage::Forced(ForcedFromServer {
            id: on,
            kind: e.kind.clone(),
            from,
            at: end,
            yaw,
            seconds: lasts,
            height,
        });
        if let Some(o) = self.units.get_mut(&on) {
            o.body.at = end;
            o.body.mv = wanderdelve_protocol::messages::Move {
                gait: "run".to_string(),
                ..Default::default()
            };
            o.relocations += 1;
            o.last_moved = distance(from, end);
        }
        self.state.relocate(on, &continent, end, &said, &said);
        if e.to == "mark"
            && let Some(o) = self.units.get_mut(&on)
        {
            o.marked = None; // a mark takes you back once
        }
        let name = self.name_of(on);
        self.debug_line(
            u,
            format!(
                "{}: {name} moves {:.0} ft in {:.1} s",
                a.name,
                distance(from, end),
                lasts
            ),
        );
    }

    /// Notes where a unit stands, for a move back there within the effect's duration.
    pub(crate) fn mark_spot(&mut self, e: &Effect, on: i64, now: Time) {
        if let Some(o) = self.units.get_mut(&on) {
            let lasts = if e.duration > 0.0 { e.duration } else { 10.0 };
            o.marked = Some((now.add(seconds(lasts)), o.body.at, o.body.continent.clone()));
        }
    }

    /// Where a move puts a character, the ground having its say, and which way it faces after.
    fn move_to(
        &self,
        u: i64,
        cast: u64,
        e: &Effect,
        on: i64,
        kind: MoveKind,
        now: Time,
    ) -> Option<([f64; 3], f64)> {
        let (to, yaw) = self.move_end(u, cast, e, on, kind, now)?;
        let from = self.units.get(&on)?.body.at;
        let end = match self.ground_seen_by(on) {
            Some(g) => wanderdelve_nav::stopping_at(&g, from, to, kind.flies || e.flying),
            None => to,
        };
        Some((end, yaw))
    }

    /// Where the caster's own move in a cast puts them, for what lands `around` its landing. An
    /// ability's effects all find who they reach before any of them land, so around `self` is
    /// where it left from.
    pub(crate) fn landing(&self, u: i64, cast: u64) -> Option<[f64; 3]> {
        let c = self.casts.get(&cast)?;
        let e = c
            .ability
            .effects
            .iter()
            .find(|e| e.r#type == "move" && e.affects == "self")?;
        let kind = move_kind(&e.kind)?;
        self.move_to(u, cast, e, u, kind, self.now()).map(|(at, _)| at)
    }

    /// Where a move means to put a character, before the ground has its say, and which way it
    /// faces after.
    fn move_end(
        &self,
        u: i64,
        cast: u64,
        e: &Effect,
        on: i64,
        kind: MoveKind,
        now: Time,
    ) -> Option<([f64; 3], f64)> {
        let c = self.casts.get(&cast)?;
        let o: &Unit = self.units.get(&on)?;
        let me: &Unit = self.units.get(&u)?;
        let (from, yaw) = (o.body.at, o.body.yaw);
        let reach = if e.distance > 0.0 {
            e.distance
        } else {
            kind.distance
        };
        let ahead = |sign: f64| {
            Some((
                [
                    from[0] + sign * yaw.sin() * reach,
                    from[1],
                    from[2] + sign * yaw.cos() * reach,
                ],
                yaw,
            ))
        };
        // Toward a point, stopping short of it if it's a unit, and facing it.
        let toward = |at: [f64; 3], stop: f64| {
            let gap = wanderdelve_nav::horizontal(from, at);
            if gap == 0.0 {
                return Some((from, yaw));
            }
            let share = (gap - stop).max(0.0) / gap;
            let end = [
                from[0] + (at[0] - from[0]) * share,
                at[1],
                from[2] + (at[2] - from[2]) * share,
            ];
            Some((end, (at[0] - from[0]).atan2(at[2] - from[2])))
        };
        let mut place = e.to.clone();
        if place.is_empty() {
            match e.kind.as_str() {
                "pull" => place = "self".into(),
                "charge" | "leap" | "behind" => {
                    place = "target".into();
                    if c.spot.is_some() && c.ability.target == "ground" {
                        place = "ground".into();
                    }
                }
                _ => {}
            }
        }
        match place.as_str() {
            "ground" => return toward(c.spot?, 0.0),
            "mark" => {
                let (until, at, continent) = o.marked.as_ref()?;
                if now.after(*until) || *continent != o.body.continent {
                    return None;
                }
                return toward(*at, 0.0);
            }
            "self" => {
                if on == u {
                    return None;
                }
                return toward(me.body.at, MOVE_STOP_FT);
            }
            "target" => {
                let t = self.unit(c.target, &o.body.continent)?;
                let (at, target_yaw) = (t.body.at, t.body.yaw);
                if e.kind == "behind" {
                    let end = [
                        at[0] - target_yaw.sin() * BEHIND_FT,
                        at[1],
                        at[2] - target_yaw.cos() * BEHIND_FT,
                    ];
                    return Some((end, target_yaw));
                }
                return toward(at, MOVE_STOP_FT);
            }
            _ => {}
        }
        match e.kind.as_str() {
            "dash" | "blink" | "glide" => ahead(1.0),
            "leapBack" => ahead(-1.0),
            "knockup" => Some((from, yaw)),
            "knockback" => {
                let away = me.body.at;
                let gap = wanderdelve_nav::horizontal(away, from);
                if on == u || gap == 0.0 {
                    return ahead(-1.0);
                }
                Some((
                    [
                        from[0] + (from[0] - away[0]) / gap * reach,
                        from[1],
                        from[2] + (from[2] - away[2]) / gap * reach,
                    ],
                    yaw,
                ))
            }
            _ => None,
        }
    }
}
