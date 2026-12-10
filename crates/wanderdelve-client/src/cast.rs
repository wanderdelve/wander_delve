//! You and everyone near you as the renderer draws them (wanderdelve-render's characters/cast.rs):
//! each one where they're drawn, facing as drawn, playing the clip for how they move.

use wanderdelve_protocol::messages::Move;
use wanderdelve_render::characters::cast::{Stance, Unit, Way};

use crate::scene::Scene;
use crate::walker::{Gait, Walker};
use crate::walking::Walking;

/// Which way someone moving `forward` and `strafe` goes against the way they face.
fn way(forward: i64, strafe: i64) -> Way {
    if forward < 0 {
        Way::Back
    } else if forward > 0 || strafe == 0 {
        Way::Ahead
    } else if strafe > 0 {
        Way::Left
    } else {
        Way::Right
    }
}

/// How you're moving, as your walker has it.
pub fn your_stance(w: &Walker) -> Stance {
    let m = &w.motion;
    Stance {
        speed: m.speed,
        way: way(m.forward, m.strafe),
        walking: w.gait == Gait::Walk,
        swimming: m.swimming,
        airborne: w.air_time > 0.0 && !m.swimming,
        sitting: w.sitting,
        turning: m.turn,
        dead: w.dead,
    }
}

/// How someone else is moving, as they last said, in the air or not, and dead or not.
pub fn their_stance(mv: &Move, airborne: bool, dead: bool) -> Stance {
    Stance {
        speed: crate::others::speed_of(mv),
        way: way(mv.forward, mv.strafe),
        walking: mv.gait == "walk",
        swimming: mv.swim,
        airborne: airborne && !mv.swim,
        sitting: mv.sit,
        turning: mv.turn,
        dead,
    }
}

/// You and everyone near you, as drawn now.
pub fn units<'a>(scene: &'a Scene, walking: &Walking) -> Vec<Unit<'a>> {
    let w = &walking.walker;
    let you = scene.you.as_ref().map(|you| Unit {
        id: you.id,
        look: &you.look,
        npc: false,
        variants: you.variants,
        at: w.at,
        yaw: w.yaw,
        stance: your_stance(w),
    });
    let others = walking.others.drawn.iter().filter_map(|(id, d)| {
        let c = scene.near.get(id)?;
        Some(Unit {
            id: *id,
            look: &c.look,
            npc: c.npc,
            variants: c.variants,
            at: d.shown,
            yaw: d.shown_yaw,
            stance: their_stance(&d.mv, d.vy != 0.0 || d.trip.is_some(), c.dead),
        })
    });
    you.into_iter().chain(others).collect()
}
