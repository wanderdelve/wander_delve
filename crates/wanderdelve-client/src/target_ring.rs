//! The ring on the ground round your target's feet, red for a foe and gold for someone on your
//! side. It's drawn in the world, so whoever's in front of it hides it.

use std::sync::Arc;

use glam::Vec3;
use wanderdelve_ground::STEP_FT;
use wanderdelve_render::shapes::{Shape, area, disc};

use crate::scene::Scene;
use crate::walker::{WalkGround, ground_under};

const RING_FT: f32 = 3.0;
/// How far out its inner edge is, as a share of it.
const RING_INNER: f32 = 0.85;
const OPACITY: f32 = 0.8;
const HOSTILE: [f32; 3] = [1.0, 0.314, 0.251];
const FRIENDLY: [f32; 3] = [1.0, 0.847, 0.302];
/// How far over or under their feet the ring follows the ground, in feet. Further, as past a
/// ledge or under a swimmer, it lies level with their feet.
const FOLLOWS_FT: f64 = 5.0;

/// The ring round your target, laid over `ground`: none with no target in sight.
pub fn target_ring(scene: &Scene, ground: &dyn WalkGround) -> Option<Shape> {
    let target = scene.near.get(&scene.you.as_ref()?.target)?;
    let friendly = !target.npc || target.reaction == "friendly";
    let feet = scene.shown_at(target);
    let height = |x: f32, z: f32| {
        let s = ground.sample(f64::from(x), f64::from(z))?;
        ground_under(&s, feet[1] + STEP_FT)
            .filter(|h| (h - feet[1]).abs() <= FOLLOWS_FT)
            .map(|h| h as f32)
    };
    let center = Vec3::new(feet[0] as f32, feet[1] as f32, feet[2] as f32);
    let round = std::f32::consts::TAU;
    let mesh = disc(RING_FT, RING_INNER, 0.0, round, center, 0.0, &height);
    let color = if friendly { FRIENDLY } else { HOSTILE };
    Some(area(Arc::new(mesh), center, 0.0, color, OPACITY))
}
