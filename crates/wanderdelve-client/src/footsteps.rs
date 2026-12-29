//! Footsteps: one quiet recorded step each time someone near you puts a foot down, and a louder,
//! lower one as they land from a jump or fall. Bodies aren't drawn walking yet, so the footfalls
//! come from how far they've gone, at a walker's cadence for their speed. A foot come down in water
//! knows how deep, for its splash. Every dry ground sounds the same for now.

use std::collections::HashMap;

use crate::sounds::Sound;

/// Slower than this is a lean or a shuffle, with no steps in it.
pub const MOVING_FT_S: f64 = 3.5;
/// Further than this in one frame isn't walking.
pub const TELEPORT_FT: f64 = 10.0;
/// In the air this long, coming down makes a step.
pub const LANDED_AFTER_S: f64 = 0.25;
/// The footstep recording is loud, and steps should sit well under everything.
pub const VOLUME: f64 = 0.0014;
/// Others' are this much of yours.
pub const THEIRS: f64 = 0.7;
/// Coming down is this much louder, and a little lower.
pub const LANDING: f64 = 1.4;
/// Water deeper than this over the feet splashes.
pub const WET_FT: f64 = 0.2;
/// Faster than this is running: halfway from a walk to a run.
pub const RUNNING_FT_S: f64 = 14.0;
/// A runner's splash is this much louder than a walker's.
pub const RUNNING_SPLASH: f64 = 1.35;

/// Steps a second at `speed` feet a second: a stroll's about two, a sprint about three and a
/// third, as people walk and run.
pub fn cadence(speed: f64) -> f64 {
    (1.6 + 0.08 * speed).min(3.5)
}

/// Someone to listen to this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub id: i64,
    /// Where they're drawn, in feet.
    pub at: [f64; 3],
    /// On their feet on the ground: not in the air, swimming or carried.
    pub grounded: bool,
    pub mine: bool,
    /// The water's surface over their feet, or NaN where there's none.
    pub water: f64,
}

impl Body {
    /// How deep the water over their feet is, or 0 where it's too shallow to splash.
    pub fn wet(&self) -> f64 {
        let deep = self.water - self.at[1];
        if deep > WET_FT { deep } else { 0.0 }
    }
}

/// A foot come down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub at: [f64; 3],
    pub mine: bool,
    pub landing: bool,
    /// How deep the water over the foot is, or 0 on dry ground.
    pub wet: f64,
    /// Feet a second they were going.
    pub speed: f64,
}

impl Step {
    /// Whether it's a runner's: harder, with more splash.
    pub fn running(&self) -> bool {
        self.speed > RUNNING_FT_S
    }

    /// Where the water's surface is over it, for its splash, if it's in water.
    pub fn surface(&self) -> Option<[f64; 3]> {
        let [x, y, z] = self.at;
        (self.wet > 0.0).then_some([x, y + self.wet, z])
    }
}

impl Step {
    /// How it sounds, a step of sound `footstep`, or in water a splash of it, harder running.
    pub fn sound(&self, footstep: &str) -> Sound {
        let splash = if self.wet > 0.0 && self.running() {
            RUNNING_SPLASH
        } else {
            1.0
        };
        Sound {
            volume: VOLUME
                * if self.mine { 1.0 } else { THEIRS }
                * if self.landing { LANDING } else { 1.0 }
                * splash,
            pitch: if self.landing { 0.9 } else { 1.0 },
            pitch_variation: 0.04,
            ..Sound::named(footstep)
        }
    }
}

/// What's kept of how someone's been moving.
#[derive(Debug, Clone, Copy)]
struct Kept {
    x: f64,
    z: f64,
    /// How long they've been off their feet.
    aloft: f64,
    /// How far through a step they are, 0 to 1.
    phase: f64,
}

/// Where a step starts as someone sets off: half a step in, so the first foot comes down soon.
const SETTING_OFF: f64 = 0.5;

/// Everyone's steps.
#[derive(Debug, Default)]
pub struct Footsteps {
    kept: HashMap<i64, Kept>,
}

impl Footsteps {
    /// The feet come down in the `dt` seconds since the last frame, for `bodies`. Anyone not in
    /// them is forgotten.
    pub fn frame(&mut self, dt: f64, bodies: &[Body]) -> Vec<Step> {
        if dt <= 0.0 {
            return Vec::new();
        }
        self.kept.retain(|id, _| bodies.iter().any(|b| b.id == *id));
        let mut steps = Vec::new();
        for body in bodies {
            let [x, _, z] = body.at;
            let Some(kept) = self.kept.get_mut(&body.id) else {
                self.kept.insert(
                    body.id,
                    Kept {
                        x,
                        z,
                        aloft: 0.0,
                        phase: SETTING_OFF,
                    },
                );
                continue;
            };
            let moved = (x - kept.x).hypot(z - kept.z);
            (kept.x, kept.z) = (x, z);
            if !body.grounded {
                kept.aloft += dt;
                continue;
            }
            let speed = moved / dt;
            let step = |landing| Step {
                at: body.at,
                mine: body.mine,
                landing,
                wet: body.wet(),
                speed,
            };
            if kept.aloft > LANDED_AFTER_S {
                kept.aloft = 0.0;
                kept.phase = 0.0;
                steps.push(step(true));
                continue;
            }
            kept.aloft = 0.0;
            if moved > TELEPORT_FT {
                continue;
            }
            if speed < MOVING_FT_S {
                kept.phase = SETTING_OFF;
                continue;
            }
            kept.phase += dt * cadence(speed);
            if kept.phase >= 1.0 {
                kept.phase = kept.phase.fract();
                steps.push(step(false));
            }
        }
        steps
    }
}
