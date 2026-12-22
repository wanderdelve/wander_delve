//! The third-person camera over your character: it looks from behind and a little above, as the old
//! client's walker places it (`play/walker.js`). Left-drag swings it round you, right-drag turns
//! you with it, and the wheel zooms. Swung round, it drifts back behind you as soon as you move.
//! What's between your head and it stops it short, the ground and what the ground says is in the
//! way, so it stays on your side of a hill and out of walls: it comes in at once, and goes back out
//! only after a moment clear, easing out. It's kept as far from walls as the corners of what it
//! draws nearest, as though it were a ball that size: from your head it's moved off any wall
//! nearer than that, and a line that far to each side of the way to it, and above and below, has
//! to be clear as well.

use glam::Vec3;
use wanderdelve_ground::STEP_FT;
use wanderdelve_render::Camera;

use crate::walker::{WalkGround, Walker, ground_under};

/// How far it stands from your head, and how it looks down at you, at the start and at most.
pub const DISTANCE_FT: f64 = 22.0;
pub const MIN_FT: f64 = 4.0;
pub const MAX_FT: f64 = 90.0;
/// Radians, up positive: looking down at you from above.
pub const PITCH: f64 = 0.35;
pub const MIN_PITCH: f64 = -1.3;
pub const MAX_PITCH: f64 = 1.3;
/// Radians a pixel dragged.
const DRAG: f64 = 0.006;
/// Once you move with it let go, a swung camera drifts back behind you, taking about this long.
const SMOOTH_S: f64 = 0.35;
/// It stops at least this far short of what it meets, holds in for this long clear before going
/// back out, and eases out over about this long.
const PAD_FT: f64 = 1.0;
/// What it keeps clear of walls beyond the corners of what it draws nearest.
const MARGIN_FT: f64 = 0.15;
const HOLD_S: f64 = 0.3;
/// Within this of where it's zoomed to, it's there, not pushed in.
const REACHED_FT: f64 = 0.05;
const EASE_S: f64 = 0.25;
/// Pushed in nearer your eyes than this, the camera sees from them, and your body isn't drawn.
pub const FIRST_PERSON_FT: f64 = 2.0;
/// How far over the ground it keeps.
const LIFT_FT: f64 = 1.5;
/// How far the pitch has to be from where it rests before swimming forward goes up or down.
const SWIM_LEVEL: f64 = 0.15;
/// The eyes' height over the feet for a body `height` ft tall.
const EYE_SHARE: f64 = 5.5 / 6.0;

/// The field of view, top to bottom, degrees.
pub const FOV: f32 = 60.0;

/// Where your eyes are over your feet, for a body `height` ft tall: a small one sees from low down.
pub fn eye_of(height: f64) -> f64 {
    (height * EYE_SHARE).max(2.5)
}

/// The camera's swing back behind you, a step of `dt`: `off` how far it's swung round, `speed` how
/// fast it's swinging, as a critically damped spring toward 0, which starts and stops gently and
/// never overshoots. Gives (off, speed).
pub fn follow_step(off: f64, speed: f64, dt: f64) -> (f64, f64) {
    let omega = 2.0 / SMOOTH_S;
    let x = omega * dt;
    let decay = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let temp = (speed + omega * off) * dt;
    ((off + temp) * decay, (speed - omega * temp) * decay)
}

/// How far from the head the camera stands after a step of `dt`: `reach` how far it stood,
/// `clear` how far it can go now, and `clear_for` how long it's been able to go farther.
pub fn reach_step(reach: f64, clear: f64, clear_for: f64, dt: f64) -> f64 {
    if clear <= reach {
        return clear;
    }
    if clear_for < HOLD_S {
        return reach;
    }
    let out = reach + (clear - reach) * (1.0 - (-dt / EASE_S).exp());
    if clear - out < REACHED_FT { clear } else { out }
}

/// The pitch to swim forward at, radians, down positive, for the camera's `pitch`: none within a
/// little of where it rests, and past that, its tilt beyond it, up to straight up or down.
pub fn swim_pitch(pitch: f64) -> f64 {
    let off = pitch - PITCH;
    if off.abs() <= SWIM_LEVEL {
        return 0.0;
    }
    let half = std::f64::consts::FRAC_PI_2;
    ((off - off.signum() * SWIM_LEVEL) * half / (MAX_PITCH - PITCH - SWIM_LEVEL)).clamp(-half, half)
}

/// How near and far the camera goes, and how steeply it looks up and down, radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub near: f64,
    pub far: f64,
    pub up: f64,
    pub down: f64,
    /// Zoomed in past the nearest, it sees from your eyes.
    pub eyes: bool,
}

impl Limits {
    /// In play.
    pub const PLAYING: Limits = Limits {
        near: MIN_FT,
        far: MAX_FT,
        up: MIN_PITCH,
        down: MAX_PITCH,
        eyes: false,
    };
    /// Building a Land, where you look over far more of it, and straight down.
    pub const BUILDING: Limits = Limits {
        near: MIN_FT,
        far: 1000.0,
        up: -1.55,
        down: 1.55,
        eyes: true,
    };
}

/// Which mouse button drags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    /// Swings the camera round you.
    Swing,
    /// Turns you, the camera with you.
    Turn,
}

/// The camera over your character.
#[derive(Debug, Clone)]
pub struct Rig {
    /// How far it's swung round from behind you, radians.
    pub swung: f64,
    pub pitch: f64,
    pub distance: f64,
    /// Looking behind you while it's held.
    pub look_back: bool,
    /// Which button's dragging, if one is.
    pub dragging: Option<Drag>,
    pub limits: Limits,
    swing_speed: f64,
    reach: Option<f64>,
    clear_for: f64,
}

impl Default for Rig {
    fn default() -> Rig {
        Rig {
            swung: 0.0,
            pitch: PITCH,
            distance: DISTANCE_FT,
            look_back: false,
            dragging: None,
            limits: Limits::PLAYING,
            swing_speed: 0.0,
            reach: None,
            clear_for: 0.0,
        }
    }
}

/// `a` plus `b` times `k`.
fn ahead(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn length(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = length(a, [0.0; 3]).max(1e-9);
    a.map(|v| v / n)
}

/// How far the camera keeps from walls, for a view `aspect` wide over high: as far as the corners
/// of what it draws nearest, and a little more.
pub fn ball_ft(aspect: f32) -> f64 {
    let t = (f64::from(FOV) / 2.0).to_radians().tan();
    let near = f64::from(wanderdelve_render::camera::NEAR_FT);
    near * (1.0 + t * t * (1.0 + f64::from(aspect).powi(2))).sqrt() + MARGIN_FT
}

impl Rig {
    /// One that keeps to `limits`.
    pub fn within(limits: Limits) -> Rig {
        Rig {
            limits,
            ..Rig::default()
        }
    }

    /// A drag of (dx, dy) pixels with `drag`: swinging it round you, or turning you with it. Either
    /// way, up and down tips it.
    pub fn drag(&mut self, dx: f64, dy: f64, drag: Drag, walker: &mut Walker) {
        match drag {
            Drag::Turn => {
                walker.yaw -= dx * DRAG;
                self.swung = 0.0;
            }
            Drag::Swing => self.swung -= dx * DRAG,
        }
        self.pitch = (self.pitch + dy * DRAG).clamp(self.limits.up, self.limits.down);
    }

    /// Zooms in or out by a wheel's turn, `delta` its points, positive out.
    pub fn zoom(&mut self, delta: f64) {
        let before = self.distance;
        let Limits { near, far, eyes, .. } = self.limits;
        self.distance = match before {
            b if eyes && b <= near && delta < 0.0 => 0.0,
            b => (b.max(near) * (delta * 0.001).exp()).clamp(near, far),
        };
        // In the open, it goes where the wheel says at once. Only a camera that what's behind you
        // has pushed in waits a moment clear before going back out.
        if self.reach.is_some_and(|reach| reach >= before - REACHED_FT) {
            self.reach = None;
        }
    }

    /// Two fingers pinched from `from` points apart to `to`: it comes in as far as they spread,
    /// and goes out as they close.
    pub fn pinch(&mut self, from: f64, to: f64) {
        if from > 0.0 && to > 0.0 {
            // A wheel's points zoom it by e to their thousandth.
            self.zoom((from / to).ln() * 1000.0);
        }
    }

    /// Starts `reach` feet from your head, rather than where it's zoomed to.
    pub fn start_at(&mut self, reach: f64) {
        self.reach = Some(reach);
        self.clear_for = 0.0;
    }

    /// The pitch to swim forward at, while you steer with the camera.
    pub fn swim_pitch(&self) -> f64 {
        if self.dragging == Some(Drag::Turn) {
            swim_pitch(self.pitch)
        } else {
            0.0
        }
    }

    /// Swings a camera swung round back behind you, a step of `dt`: as soon as you're `moving`
    /// with it let go, and easing to a stop otherwise.
    pub fn follow(&mut self, dt: f64, moving: bool) {
        let held = self.dragging == Some(Drag::Swing);
        if held {
            self.swing_speed = 0.0;
            return;
        }
        let off = self.swung.sin().atan2(self.swung.cos());
        if moving {
            (self.swung, self.swing_speed) = follow_step(off, self.swing_speed, dt);
        } else if self.swing_speed != 0.0 {
            // Let go of mid-swing, it slows to a stop rather than halting.
            self.swing_speed *= (-dt * 8.0).exp();
            self.swung = off + self.swing_speed * dt;
            if self.swing_speed.abs() < 1e-3 {
                self.swing_speed = 0.0;
            }
        }
    }

    /// Whether something behind you has pushed the camera in so near that it sees from your eyes.
    pub fn first_person(&self) -> bool {
        self.reach.is_some_and(|reach| reach < FIRST_PERSON_FT)
    }

    /// The way from your head to the camera.
    fn away(&self, yaw: f64) -> [f64; 3] {
        [
            -yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -yaw.cos() * self.pitch.cos(),
        ]
    }

    /// The camera as far off as it's zoomed to, whatever's in the way.
    pub fn place_freely(&mut self, walker: &Walker, eye_ft: f64, aspect: f32) -> Camera {
        let yaw = walker.yaw + self.swung;
        let head = [walker.at[0], walker.at[1] + eye_ft, walker.at[2]];
        self.start_at(self.distance);
        let at = ahead(head, self.away(yaw), self.distance);
        Camera {
            at: Vec3::from_array(at.map(|v| v as f32)),
            heading: yaw.to_degrees() as f32,
            tilt: (-self.pitch).to_degrees() as f32,
            fov: FOV,
            aspect,
        }
    }

    /// The camera `dt` on, over `walker` with eyes `eye_ft` over its feet, kept clear of `ground`,
    /// for a view `aspect` wide over high.
    pub fn place(
        &mut self,
        dt: f64,
        walker: &Walker,
        eye_ft: f64,
        ground: &dyn WalkGround,
        aspect: f32,
    ) -> Camera {
        let yaw = walker.yaw + self.swung + if self.look_back { std::f64::consts::PI } else { 0.0 };
        let head = [walker.at[0], walker.at[1] + eye_ft, walker.at[2]];
        let away = self.away(yaw);
        let ball = ball_ft(aspect);
        let pivot = pivot(head, away, ball, ground);
        let clear = ground_clear(
            pivot,
            away,
            swept_clear(pivot, away, self.distance, ball, ground),
            ground,
        );
        let reach = self.reach.unwrap_or(clear);
        self.clear_for = if clear > reach { self.clear_for + dt } else { 0.0 };
        let reach = reach_step(reach, clear, self.clear_for, dt);
        self.reach = Some(reach);
        let mut at = if self.first_person() {
            head
        } else {
            ahead(pivot, away, reach)
        };
        // Kept over the ground.
        if let Some(under) = ground
            .sample(at[0], at[2])
            .and_then(|s| ground_under(&s, at[1] + STEP_FT))
        {
            at[1] = at[1].max(under + LIFT_FT);
        }
        // It looks the way the pitch says even when the ground's pushed it up, so from low down you
        // look up past yourself at the sky.
        Camera {
            at: Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32),
            heading: yaw.to_degrees() as f32,
            tilt: (-self.pitch).to_degrees() as f32,
            fov: FOV,
            aspect,
        }
    }
}

/// How far from `from` along `way` a camera can go, up to `most`, before what the ground says is
/// in the way stops it.
fn open_ft(from: [f64; 3], way: [f64; 3], most: f64, ground: &dyn WalkGround) -> f64 {
    if ground.passes(from, ahead(from, way, most)) {
        return most;
    }
    // Halves the way in to where it's first stopped, to a few inches.
    let (mut open, mut shut) = (0.0, most);
    while shut - open > 0.1 {
        let middle = (open + shut) / 2.0;
        if ground.passes(from, ahead(from, way, middle)) {
            open = middle;
        } else {
            shut = middle;
        }
    }
    open
}

/// The ways square to `away`: to one side and the other, and up and down from it.
fn across(away: [f64; 3]) -> [[f64; 3]; 4] {
    let side = unit(cross(away, [0.0, 1.0, 0.0]));
    let up = unit(cross(side, away));
    [side, side.map(|v| -v), up, up.map(|v| -v)]
}

/// Where the camera's line starts: `head`, moved off any wall nearer it than `ball` across the way
/// to the camera, `away`.
fn pivot(head: [f64; 3], away: [f64; 3], ball: f64, ground: &dyn WalkGround) -> [f64; 3] {
    let mut pivot = head;
    for way in across(away) {
        let open = open_ft(head, way, ball, ground);
        if open < ball {
            pivot = ahead(pivot, way, open - ball);
        }
    }
    pivot
}

/// How far from `pivot` along `away` the camera can go, up to `distance`, a ball `ball` across:
/// its line and those `ball` to each side, above and below are all clear, and it stops `ball`
/// short of the first that meets something, or `PAD_FT` if that's more.
fn swept_clear(pivot: [f64; 3], away: [f64; 3], distance: f64, ball: f64, ground: &dyn WalkGround) -> f64 {
    let lines = std::iter::once([0.0; 3]).chain(across(away).map(|w| w.map(|v| v * ball)));
    let open = lines
        .map(|o| open_ft(ahead(pivot, o, 1.0), away, distance, ground))
        .fold(distance, f64::min);
    if open >= distance {
        return distance;
    }
    (open - ball.max(PAD_FT)).max(open.min(1.0))
}

/// How far from `head` along `away` the camera can go, up to `distance`, with the ground not in
/// the way. Lifted over the ground where it ends up, the line from the head to there is looked
/// along every couple of feet: where a rise comes up to it, the camera comes in short of that, and
/// that's tried again, so a hill or ridge behind you can't come between you and it.
pub fn ground_clear(head: [f64; 3], away: [f64; 3], distance: f64, ground: &dyn WalkGround) -> f64 {
    let ground_at = |x: f64, z: f64, under: f64| ground.sample(x, z).and_then(|s| ground_under(&s, under));
    let mut reach = distance;
    for _ in 0..4 {
        let mut at = ahead(head, away, reach);
        if let Some(under) = ground_at(at[0], at[2], at[1] + STEP_FT) {
            at[1] = at[1].max(under + LIFT_FT);
        }
        let steps = (length(at, head) / 2.0).ceil() as usize;
        let met = (1..steps).map(|i| i as f64 / steps as f64).find(|&u| {
            let on = [
                head[0] + (at[0] - head[0]) * u,
                head[1] + (at[1] - head[1]) * u,
                head[2] + (at[2] - head[2]) * u,
            ];
            ground_at(on[0], on[2], on[1] + STEP_FT).is_some_and(|g| g > on[1] - 0.5)
        });
        let Some(met) = met else {
            return reach;
        };
        reach = (reach * met - PAD_FT).max(reach.min(1.0));
    }
    reach
}
