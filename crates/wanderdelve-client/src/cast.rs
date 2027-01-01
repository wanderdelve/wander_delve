//! You and everyone near you as the renderer draws them (wanderdelve-render's characters/cast.rs):
//! each one where they're drawn, facing as drawn, playing the clip for how they move. Their
//! footsteps go by the same bodies.

use wanderdelve_protocol::messages::{Character, Move};
use wanderdelve_render::Camera;
use wanderdelve_render::characters::cast::{Stance, Unit, Way};

use crate::footsteps::Body;
use crate::scene::Scene;
use crate::stage::Stage;
use crate::walker::{Gait, WalkGround, Walker};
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
        ..Stance::default()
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
        ..Stance::default()
    }
}

/// The look someone's drawn in: the form their statuses give them, such as a newt's, or their own.
pub(crate) fn shown_look(c: &Character) -> &serde_json::Value {
    if c.form.is_null() { &c.look } else { &c.form }
}

/// Whether the server says someone you can see is stealthed.
fn stealthed(c: &Character) -> bool {
    c.stealth == "seen"
}

/// You and everyone near you, as drawn now, doing what `stage` has them doing.
pub fn units<'a>(scene: &'a Scene, walking: &Walking, stage: &Stage) -> Vec<Unit<'a>> {
    let w = &walking.walker;
    let you = scene.you.as_ref().map(|you| Unit {
        id: you.id,
        look: shown_look(you),
        npc: false,
        variants: you.variants,
        at: w.at,
        yaw: w.yaw,
        stance: Stance {
            using: you.using,
            sneaking: stealthed(you),
            ..your_stance(w)
        },
        act: stage.act(you.id, scene.now()),
        // Seeing from your eyes, you don't see your own body.
        hidden: walking.rig.first_person(),
        stealthed: stealthed(you),
        size: you.size,
    });
    let others = walking.others.drawn.iter().filter_map(|(id, d)| {
        let c = scene.near.get(id)?;
        Some(Unit {
            id: *id,
            look: shown_look(c),
            npc: c.npc,
            variants: c.variants,
            at: d.shown,
            yaw: d.shown_yaw,
            stance: Stance {
                using: c.using,
                sneaking: stealthed(c),
                ..their_stance(&d.mv, d.vy != 0.0 || d.trip.is_some(), c.dead)
            },
            act: stage.act(*id, scene.now()),
            hidden: false,
            stealthed: stealthed(c),
            size: c.size,
        })
    });
    you.into_iter().chain(others).collect()
}

/// How far past the screen's sides someone still counts as in view, in degrees, so those about
/// to come into it are built first too.
const VIEW_MARGIN_DEG: f32 = 15.0;

/// `units` in the order their bodies are needed: yours first, then those in `camera`'s view,
/// then the rest, each nearest first.
pub fn by_need(units: &mut [Unit<'_>], yours: Option<i64>, camera: &Camera) {
    let half = ((camera.fov.to_radians() / 2.0).tan() * camera.aspect).atan() + VIEW_MARGIN_DEG.to_radians();
    let ahead = camera.forward();
    let ahead = glam::Vec2::new(ahead.x, ahead.z).normalize_or_zero();
    let eye = glam::Vec2::new(camera.at.x, camera.at.z);
    let need = |unit: &Unit<'_>| {
        let to = glam::Vec2::new(unit.at[0] as f32, unit.at[2] as f32) - eye;
        let seen = to.normalize_or_zero().dot(ahead) >= half.min(std::f32::consts::PI).cos();
        (Some(unit.id) != yours, !seen, to.length())
    };
    units.sort_by(|a, b| need(a).partial_cmp(&need(b)).unwrap_or(std::cmp::Ordering::Equal));
}

/// You and everyone near you, as drawn now, for their footsteps, with the water over their feet.
pub fn bodies(scene: &Scene, walking: &Walking) -> Vec<Body> {
    let w = &walking.walker;
    let water = |[x, y, z]: [f64; 3]| walking.ground.sample(x, z).map_or(f64::NAN, |s| s.water_for(y));
    let you = scene.you.as_ref().map(|you| Body {
        id: you.id,
        at: w.at,
        grounded: w.air_time == 0.0 && !w.motion.swimming && w.trip.is_none() && !w.dead,
        mine: true,
        water: water(w.at),
    });
    let others = walking.others.drawn.iter().map(|(id, d)| Body {
        id: *id,
        at: d.shown,
        grounded: d.vy == 0.0 && !d.mv.swim && d.trip.is_none(),
        mine: false,
        water: water(d.shown),
    });
    you.into_iter().chain(others).collect()
}
