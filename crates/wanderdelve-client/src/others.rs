//! Where to draw everyone near you between the server's word on them. Each carries on moving as it
//! last said it was, falls to the ground after a jump, and is drawn easing toward where it should
//! be, so a correction isn't a snap; further off than `SNAP_FT` it jumps there. A port of the old
//! client's `play/others.js` movement.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{Character, Move, ServerMessage};

use crate::walker::{
    BACK_FT, GRAVITY, JUMP_FT, RUN_FT, SWIM_FT, TURN_RATE, Trip, WALK_FT, WalkGround, Walker,
};

/// How fast a drawn character closes the gap to where it should be, a second.
const CATCH_UP: f64 = 8.0;
/// Further off than this across the ground, it jumps there.
const SNAP_FT: f64 = 40.0;
/// How many times faster a moving character turns to a new facing than one standing.
const MOVING_TURN: f64 = 4.0;

/// How fast a `move` goes, feet a second.
pub fn speed_of(mv: &Move) -> f64 {
    let usual = if mv.forward == 0 && mv.strafe == 0 {
        0.0
    } else if mv.swim {
        SWIM_FT
    } else if mv.gait == "walk" {
        WALK_FT
    } else if mv.forward < 0 {
        BACK_FT
    } else {
        RUN_FT
    };
    // Slowed or hastened, the server says how much.
    if mv.pace > 0.0 { usual * mv.pace } else { usual }
}

/// Where a character moving as `mv`, facing `yaw`, goes in `dt`: (dx, dz).
pub fn step_of(mv: &Move, yaw: f64, dt: f64) -> (f64, f64) {
    let speed = speed_of(mv);
    if speed == 0.0 {
        return (0.0, 0.0);
    }
    let (fx, fz) = (yaw.sin(), yaw.cos());
    let (f, s) = (mv.forward as f64, mv.strafe as f64);
    let (mx, mz) = (fx * f + fz * s, fz * f - fx * s);
    let length = mx.hypot(mz);
    (mx / length * speed * dt, mz / length * speed * dt)
}

/// A drawn facing `shown` turned on toward `yaw` over `dt`, the short way round: as fast as the
/// keys turn you standing, and faster on the move, so one setting off a new way doesn't run
/// backwards.
pub fn ease_yaw(shown: f64, yaw: f64, dt: f64, mv: &Move) -> f64 {
    let gap = (yaw - shown).sin().atan2((yaw - shown).cos());
    let rate = if speed_of(mv) > 0.0 { MOVING_TURN } else { 1.0 } * TURN_RATE;
    shown + gap.signum() * gap.abs().min(rate * dt)
}

/// Someone near you, as drawn.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// Where it should be by now, and which way it faces.
    pub at: [f64; 3],
    pub yaw: f64,
    /// Where it's drawn, and facing.
    pub shown: [f64; 3],
    pub shown_yaw: f64,
    pub mv: Move,
    pub vy: f64,
    /// A trip an effect's carrying it on.
    pub trip: Option<Trip>,
}

impl Drawn {
    fn of(c: &Character) -> Drawn {
        Drawn {
            at: c.at,
            yaw: c.yaw,
            shown: c.at,
            shown_yaw: c.yaw,
            mv: c.r#move.clone(),
            vy: 0.0,
            trip: None,
        }
    }
}

/// Everyone near you, as drawn, by id.
#[derive(Debug, Clone, Default)]
pub struct Others {
    pub drawn: BTreeMap<i64, Drawn>,
}

impl Others {
    /// Takes in what the server said, about anyone but `you`.
    pub fn hear(&mut self, message: &ServerMessage, you: Option<i64>) {
        match message {
            ServerMessage::Snapshot(m) => {
                self.drawn = m
                    .characters
                    .iter()
                    .filter(|c| Some(c.id) != you)
                    .map(|c| (c.id, Drawn::of(c)))
                    .collect();
            }
            ServerMessage::Appear(m) if Some(m.character.id) != you => {
                self.drawn.insert(m.character.id, Drawn::of(&m.character));
            }
            ServerMessage::Moved(m) => {
                if let Some(d) = self.drawn.get_mut(&m.id) {
                    d.trip = None;
                    d.at = m.at;
                    d.yaw = m.yaw;
                    d.mv = m.r#move.clone();
                    if m.r#move.jump {
                        d.vy = JUMP_FT;
                    }
                    // Across the ground only: a height that's off is put right each frame.
                    if (d.shown[0] - d.at[0]).hypot(d.shown[2] - d.at[2]) > SNAP_FT {
                        d.shown = d.at;
                    }
                }
            }
            ServerMessage::Forced(m) => {
                if let Some(d) = self.drawn.get_mut(&m.id) {
                    d.trip = Some(Trip {
                        from: m.from,
                        to: m.at,
                        seconds: m.seconds,
                        height: m.height,
                        t: 0.0,
                    });
                    d.at = m.at;
                    d.yaw = m.yaw;
                    d.mv = Move::default();
                }
            }
            ServerMessage::Vanish(m) => {
                self.drawn.remove(&m.id);
            }
            _ => {}
        }
    }

    /// Moves everyone on `dt`, over `ground`, with `walker` to ask where feet stand.
    pub fn frame(&mut self, dt: f64, ground: &dyn WalkGround, walker: &Walker) {
        for d in self.drawn.values_mut() {
            if let Some(trip) = &mut d.trip {
                trip.t += dt;
                let (at, done) = trip.at();
                d.shown = at;
                d.shown_yaw = ease_yaw(d.shown_yaw, d.yaw, dt, &d.mv);
                if done {
                    d.trip = None;
                }
                continue;
            }
            // Turning as it says, the drawn facing turns with it.
            let turn = d.mv.turn as f64 * TURN_RATE * dt;
            d.yaw += turn;
            d.shown_yaw += turn;
            let (dx, dz) = step_of(&d.mv, d.yaw, dt);
            d.at[0] += dx;
            d.at[2] += dz;
            // Up in the air after a jump, then down to what's under it near the height it said,
            // or the top of what's there when that's off.
            let (x, z) = (d.at[0], d.at[2]);
            let ground_y = walker
                .stand(ground, x, z, d.at[1] + 2.0)
                .or_else(|| walker.stand(ground, x, z, f64::INFINITY))
                .map(|s| s.height);
            // Swimming, it's at the depth it said, which no one can work out from the ground.
            match ground_y {
                Some(g) if !d.mv.swim => {
                    let drop = d.at[1] - g;
                    if d.vy == 0.0 && drop > 0.0 && drop <= dx.hypot(dz) * wanderdelve_ground::max_climb() {
                        d.at[1] = g;
                    }
                    d.vy -= GRAVITY * dt;
                    d.at[1] += d.vy * dt;
                    if d.at[1] <= g {
                        d.at[1] = g;
                        d.vy = 0.0;
                    }
                }
                _ => d.vy = 0.0,
            }
            let k = (CATCH_UP * dt).min(1.0);
            for i in 0..3 {
                d.shown[i] += (d.at[i] - d.shown[i]) * k;
            }
            d.shown_yaw = ease_yaw(d.shown_yaw, d.yaw, dt, &d.mv);
        }
    }
}
