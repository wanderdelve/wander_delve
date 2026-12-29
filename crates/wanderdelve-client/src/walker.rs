//! Your character's movement, worked out each frame on the client as you press keys, so moving
//! answers at once; the server checks each report against the same ground (`wanderdelve-server`'s
//! `motion.rs`) and puts you back where it disagrees. A port of the old client's `play/walker.js`,
//! without its drawing.
//!
//! Forward and back run, turning keys turn, strafing steps sideways, jump jumps, and the toggles
//! walk or run, autorun and sit. Up a face of the ground steeper than you can climb, a step slips
//! along it instead; on one, you slide down it and can't jump from it. You wade, then swim where
//! the water's deep: jump swims up, sit swims down, and forward follows the camera's pitch while
//! you steer with it. You stand on slabs gentle enough to climb, step up onto them, and can't walk
//! into what the ground says is in the way. Positions are continent feet.

use std::sync::Arc;

use wanderdelve_ground::{Ground, STEP_FT, Sample, max_climb};
use wanderdelve_nav::{NavGround, SeenBy};

/// Speeds in feet a second, as the server holds reports to them (`motion.rs`).
pub const RUN_FT: f64 = 21.0;
pub const WALK_FT: f64 = 7.5;
/// Backing up at a run.
pub const BACK_FT: f64 = 13.5;
pub const SWIM_FT: f64 = 14.2;
/// How fast it wades through lava, ft/s.
pub const LAVA_FT: f64 = 10.5;
/// Upward speed at takeoff: a jump rises about 5 ft.
pub const JUMP_FT: f64 = 22.0;
pub const GRAVITY: f64 = 48.0;
/// Radians a second, turning.
pub const TURN_RATE: f64 = 2.6;
/// A second, down ground too steep to walk on.
pub const SLIDE_FT: f64 = 30.0;
/// How much a step along a face too steep to walk up may rise and still count as level, rise over
/// run: a step along a slope is never quite level.
const LEVEL_RISE: f64 = 0.02;
/// How quickly, a second, it eases into swimming up or down.
const SWIM_EASE: f64 = 8.0;
/// Off the ground longer than this, a landing shows.
const LANDING_S: f64 = 0.3;

/// The ground a walker walks on: `Ground`, or a stand-in in tests.
pub trait WalkGround {
    /// The ground at (x, z), or None where it can't be read.
    fn sample(&self, x: f64, z: f64) -> Option<Sample>;
    /// Whether the straight move from a to b runs into something in the way.
    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool;
    /// Whether a camera can go along the straight line from point a to point b, nothing in its way.
    /// Where the ground can only say what a move runs into, it's that.
    fn passes(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        !self.blocks(a, b)
    }
}

impl WalkGround for Ground {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        self.at(x, z).ok()
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.enters(a, b).ok().flatten().is_some()
    }

    fn passes(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        Ground::passes(self, a, b).unwrap_or(true)
    }
}

/// The ground as you find it, by the flags you have.
impl WalkGround for SeenBy<Arc<Ground>> {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        self.at(x, z).ok().flatten()
    }

    fn blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.enters(a, b).ok().flatten().is_some()
    }

    fn passes(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        match &self.flags {
            Some(flags) => self.ground.passes_for(a, b, flags),
            None => self.ground.passes(a, b),
        }
        .unwrap_or(true)
    }
}

/// Walking or running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Gait {
    Walk,
    #[default]
    Run,
}

/// What's held down this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    pub forward: bool,
    pub back: bool,
    pub turn_left: bool,
    pub turn_right: bool,
    pub strafe_left: bool,
    pub strafe_right: bool,
    /// Jumps, or swims up.
    pub jump: bool,
    /// Swims down while it's held.
    pub down: bool,
    /// The pitch to swim forward at while you steer with the camera, radians, down positive.
    pub swim_pitch: f64,
}

/// How it's moving now, as reports say it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Motion {
    /// 1 forward, -1 back.
    pub forward: i64,
    /// 1 left, -1 right.
    pub strafe: i64,
    /// 1 left, -1 right.
    pub turn: i64,
    /// Feet a second, 0 standing still.
    pub speed: f64,
    pub swimming: bool,
}

/// Where feet come to rest, as the old client's `stand.js` has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub height: f64,
    /// On a slab's face, not the ground.
    pub slab: bool,
    /// Swimming, a swimming depth under the water's surface.
    pub swim: bool,
}

/// A trip the server's carrying you on: straight from `from` to `to` over `seconds`, in an arc
/// `height` high.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trip {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub seconds: f64,
    pub height: f64,
    pub t: f64,
}

impl Trip {
    /// Where it's got to, and whether it's done.
    pub fn at(&self) -> ([f64; 3], bool) {
        let u = if self.seconds > 0.0 {
            (self.t / self.seconds).min(1.0)
        } else {
            1.0
        };
        let mut at = [0.0; 3];
        for (k, v) in at.iter_mut().enumerate() {
            *v = self.from[k] + (self.to[k] - self.from[k]) * u;
        }
        at[1] += self.height * 4.0 * u * (1.0 - u);
        (at, u >= 1.0)
    }
}

/// Your character, as it moves.
#[derive(Debug, Clone)]
pub struct Walker {
    pub at: [f64; 3],
    pub yaw: f64,
    /// Feet a second, up.
    pub vy: f64,
    pub gait: Gait,
    pub autorun: bool,
    /// Sitting down yourself.
    pub sitting: bool,
    /// Its share of plain speed by what it holds, 0 when something holds it in place, and of
    /// swimming speed on top of that.
    pub speed_share: f64,
    pub swim_share: f64,
    /// Dead, it doesn't move.
    pub dead: bool,
    /// How it moved in the last step.
    pub motion: Motion,
    /// The clock, seconds, and when it last jumped.
    pub t: f64,
    pub jumped_at: f64,
    /// How long it's been off the ground.
    pub air_time: f64,
    /// When it last came down from long enough in the air to show a landing.
    pub landed_at: f64,
    /// A trip the server's carrying it on.
    pub trip: Option<Trip>,
    /// Whether the last step went round something in the way rather than straight. The server
    /// checks the straight line between reports, so one's due at once, or the line between the
    /// last and the next would cut the corner it went round.
    pub slid: bool,
    was_swimming: bool,
    last_yaw: f64,
    /// Forward and back as held the step before, so autorun ends only as one's pressed.
    was_held: (bool, bool),
}

impl Walker {
    /// A walker standing at (x, z), its feet on what's there near `y`, facing `yaw`.
    pub fn new(at: [f64; 3], yaw: f64, ground: &dyn WalkGround) -> Walker {
        let mut walker = Walker {
            at,
            yaw,
            vy: 0.0,
            gait: Gait::Run,
            autorun: false,
            sitting: false,
            speed_share: 1.0,
            swim_share: 1.0,
            dead: false,
            motion: Motion::default(),
            t: 0.0,
            jumped_at: f64::NEG_INFINITY,
            air_time: 0.0,
            landed_at: f64::NEG_INFINITY,
            trip: None,
            slid: false,
            was_swimming: false,
            last_yaw: yaw,
            was_held: (false, false),
        };
        if let Some(stand) = walker.stand(ground, at[0], at[2], at[1]) {
            walker.at[1] = stand.height;
        }
        walker
    }

    /// Switches between walking and running.
    pub fn toggle_gait(&mut self) {
        self.gait = match self.gait {
            Gait::Walk => Gait::Run,
            Gait::Run => Gait::Walk,
        };
    }

    /// Starts or stops running forward.
    pub fn toggle_autorun(&mut self) {
        self.autorun = !self.autorun;
    }

    /// Sits down, or stands back up; not while moving, in the air or swimming.
    pub fn toggle_sit(&mut self) {
        if self.motion.speed > 0.0 || self.air_time > 0.0 || self.motion.swimming {
            return;
        }
        self.sitting = !self.sitting;
    }

    /// The server put it at `at` facing `yaw`, as a correction or a teleport.
    pub fn put(&mut self, at: [f64; 3], yaw: f64) {
        self.at = at;
        self.yaw = yaw;
        self.last_yaw = yaw;
        self.vy = 0.0;
        self.air_time = 0.0;
        self.trip = None;
    }

    /// The server's carrying it from where it is to `to`, as an effect does.
    pub fn travel(&mut self, from: [f64; 3], to: [f64; 3], yaw: f64, seconds: f64, height: f64) {
        self.trip = Some(Trip {
            from,
            to,
            seconds,
            height,
            t: 0.0,
        });
        self.yaw = yaw;
        self.sitting = false;
        self.vy = 0.0;
        self.air_time = 0.0;
    }

    /// Which way the keys take it: 1 forward, -1 back. Autorun runs forward until back's held.
    fn forward_of(&self, c: &Controls) -> i64 {
        if self.autorun && !c.back {
            return 1;
        }
        i64::from(c.forward) - i64::from(c.back)
    }

    /// Moves it on `dt` seconds by the controls, over `ground`.
    pub fn step(&mut self, dt: f64, c: &Controls, ground: &dyn WalkGround) {
        self.t += dt;
        self.slid = false;
        if let Some(trip) = &mut self.trip {
            trip.t += dt;
            let (at, done) = trip.at();
            self.at = at;
            self.last_yaw = self.yaw;
            self.motion = Motion::default();
            if done {
                self.trip = None;
            }
            return;
        }
        let key = |held: bool| if held { 1.0 } else { 0.0 };
        if !self.dead {
            self.yaw += (key(c.turn_left) - key(c.turn_right)) * TURN_RATE * dt;
        }
        let turn = (self.yaw - self.last_yaw).signum() as i64 * i64::from(self.yaw != self.last_yaw);
        self.last_yaw = self.yaw;
        // Something's holding it: the server won't take a step.
        let still = self.speed_share == 0.0 || self.dead;
        let forward = if still { 0 } else { self.forward_of(c) };
        if (c.forward && !self.was_held.0) || (c.back && !self.was_held.1) {
            self.autorun = false;
        }
        self.was_held = (c.forward, c.back);
        let strafe = if still {
            0
        } else {
            i64::from(c.strafe_left) - i64::from(c.strafe_right)
        };
        let (fx, fz) = (self.yaw.sin(), self.yaw.cos());
        let (f, s) = (forward as f64, strafe as f64);
        let (mut mx, mut mz) = (fx * f + fz * s, fz * f - fx * s);
        let length = mx.hypot(mz);
        let swimming = self.swimming(ground);
        // Swimming, jump swims up and down swims down, and forward goes the way the camera looks.
        let rise = if swimming && !still {
            key(c.jump) - key(c.down)
        } else {
            0.0
        };
        let pitch = if swimming && forward != 0 {
            c.swim_pitch
        } else {
            0.0
        };
        let swim_ft = SWIM_FT * self.swim_share;
        let mut plain = if swimming {
            swim_ft
        } else if self.gait == Gait::Walk {
            WALK_FT
        } else if forward < 0 {
            BACK_FT
        } else {
            RUN_FT
        };
        // Lava's thick: it's waded through slower than water's swum.
        let feet = self.at[1];
        if ground
            .sample(self.at[0], self.at[2])
            .is_some_and(|s| s.lava_for(feet).is_some())
        {
            plain = plain.min(LAVA_FT * self.swim_share);
        }
        let speed = if length > 0.0 || rise != 0.0 {
            self.speed_share * plain
        } else {
            0.0
        };
        self.motion = Motion {
            forward,
            strafe,
            turn,
            speed,
            swimming,
        };
        let (from_x, from_z) = (self.at[0], self.at[2]);
        let sliding = self.air_time == 0.0 && self.vy == 0.0 && self.on_steep(ground);
        if sliding {
            self.slide(dt, ground);
        }
        if length > 0.0 {
            self.sitting = false;
            let across = speed * pitch.cos();
            mx = mx / length * across * dt;
            mz = mz / length * across * dt;
            // Up a face too steep to walk, it slips along it instead.
            (mx, mz) = self.slipped(mx, mz, ground);
            // The whole step, or else turned a little either way and shortened to what goes the
            // way it meant, so it slides round what stops it.
            for (n, (dx, dz)) in tries(mx, mz).enumerate() {
                if self.can_step(self.at[0] + dx, self.at[2] + dz, ground) {
                    self.at[0] += dx;
                    self.at[2] += dz;
                    self.slid = n > 0;
                    break;
                }
            }
        }

        if swimming {
            let ahead = if length > 0.0 {
                forward.signum() as f64 * pitch.sin()
            } else {
                0.0
            };
            self.swim(dt, (rise - ahead) * self.speed_share * swim_ft, ground);
            return;
        }
        self.was_swimming = false;
        let ground_y = self
            .stand(ground, self.at[0], self.at[2], self.at[1])
            .map_or(self.at[1], |s| s.height);
        let across = (self.at[0] - from_x).hypot(self.at[2] - from_z);
        // Going down a slope gentle enough to walk, or sliding down one too steep, it stays on it
        // rather than falling.
        let drop = self.at[1] - ground_y;
        let keeps_to = sliding || drop <= across * max_climb();
        if self.air_time == 0.0 && self.vy == 0.0 && drop > 0.0 && keeps_to {
            self.at[1] = ground_y;
        }
        let on_ground = self.at[1] <= ground_y + 0.01;
        if on_ground && !still && !sliding && c.jump {
            self.vy = JUMP_FT;
            self.jumped_at = self.t;
            self.sitting = false;
        }
        self.vy -= GRAVITY * dt;
        self.at[1] += self.vy * dt;
        // Falling into water too deep to stand in, it goes on under, slowing, rather than landing.
        if let Some((bed, top)) = self.swim_span(ground, self.at[0], self.at[2], self.at[1])
            && self.air_time > 0.0
            && self.at[1] < top
            && self.at[1] > bed
        {
            self.air_time = 0.0;
            return;
        }
        if self.at[1] <= ground_y {
            self.at[1] = ground_y;
            self.vy = 0.0;
            if self.air_time > LANDING_S {
                self.landed_at = self.t;
            }
            self.air_time = 0.0;
        } else {
            self.air_time += dt;
        }
    }

    /// Where the feet rest at (x, z) for feet at `feet`: the ground (or a cave's floor within a
    /// step of the feet), a swimming depth under water too deep to stand in, or a slab's face,
    /// whichever's highest within a step of the feet.
    pub fn stand(&self, ground: &dyn WalkGround, x: f64, z: f64, feet: f64) -> Option<Stand> {
        let s = ground.sample(x, z)?;
        let stand = s.stand(feet, STEP_FT)?;
        Some(Stand {
            height: stand.at,
            slab: s.footholds.contains(&stand.at),
            swim: stand.swimming,
        })
    }

    /// Whether it's swimming: in water too deep to stand in, at the swimming depth under its
    /// surface or deeper.
    pub fn swimming(&self, ground: &dyn WalkGround) -> bool {
        if let Some((_, top)) = self.swim_span(ground, self.at[0], self.at[2], self.at[1])
            && self.at[1] < top - 0.01
        {
            return true;
        }
        self.stand(ground, self.at[0], self.at[2], self.at[1])
            .is_some_and(|s| s.swim && self.at[1] <= s.height + 0.01)
    }

    /// Where it can swim at (x, z), as (bed, top): from the bottom to the swimming depth under
    /// the surface, for feet there. None where the water's not deep enough to swim in.
    fn swim_span(&self, ground: &dyn WalkGround, x: f64, z: f64, feet: f64) -> Option<(f64, f64)> {
        let s = ground.sample(x, z)?;
        let water = s.water_for(feet);
        if water.is_nan() {
            return None;
        }
        let bed = ground_under(&s, feet.min(water) + STEP_FT)?;
        let top = s.swim_top(feet);
        (top > bed).then_some((bed, top))
    }

    /// Swims up or down at `vy` a second, easing into it from how fast it was going, so it slows
    /// to a stop going in from a fall. It keeps between the bottom and the surface.
    fn swim(&mut self, dt: f64, vy: f64, ground: &dyn WalkGround) {
        // Walked in, rather than falling or swimming in.
        let wading = !self.was_swimming && self.vy >= 0.0;
        self.was_swimming = true;
        self.vy += (vy - self.vy) * (dt * SWIM_EASE).min(1.0);
        self.at[1] += self.vy * dt;
        self.air_time = 0.0;
        let Some((bed, top)) = self.swim_span(ground, self.at[0], self.at[2], self.at[1]) else {
            return;
        };
        if self.at[1] >= top || wading {
            self.at[1] = top;
            self.vy = self.vy.min(0.0);
        }
        if self.at[1] <= bed {
            self.at[1] = bed;
            self.vy = self.vy.max(0.0);
        }
    }

    /// Whether it may move to (x, z): not into what's in the way, and not up a slope too steep
    /// to climb. Onto a slab it steps up at most a step, or lands from above.
    fn can_step(&self, x: f64, z: f64, ground: &dyn WalkGround) -> bool {
        let [px, py, pz] = self.at;
        // Under water, it swims up over the bottom however steep, but not into it.
        if let Some((_, top)) = self.swim_span(ground, px, pz, py)
            && py < top - 0.01
        {
            let Some(bed) = ground.sample(x, z).and_then(|s| ground_under(&s, py + STEP_FT)) else {
                return false;
            };
            return bed <= py + STEP_FT && !ground.blocks(self.at, [x, py, z]);
        }
        let here = self.stand(ground, px, pz, py).map(|s| s.height);
        let Some(there) = self.stand(ground, x, z, py) else {
            return false;
        };
        let up = py.max(there.height);
        if ground.blocks([px, up, pz], [x, up, z]) {
            return false;
        }
        let rise = there.height - here.unwrap_or(there.height);
        if there.slab {
            return rise <= STEP_FT || py >= there.height - 0.01;
        }
        let run = (x - px).hypot(z - pz);
        if here.is_none() || run == 0.0 || py > there.height + 2.0 {
            return true;
        }
        rise / run <= max_climb()
    }

    /// The step (dx, dz), but where that goes up a face of the ground too steep to walk, along it
    /// instead, without the part going up it.
    fn slipped(&self, dx: f64, dz: f64, ground: &dyn WalkGround) -> (f64, f64) {
        let [px, py, pz] = self.at;
        let (x, z) = (px + dx, pz + dz);
        let (Some(here), Some(there)) = (self.stand(ground, px, pz, py), self.stand(ground, x, z, py)) else {
            return (dx, dz);
        };
        if there.slab || there.swim || py > there.height + 2.0 {
            return (dx, dz);
        }
        if there.height - here.height <= LEVEL_RISE * dx.hypot(dz)
            || self.steepness(ground, x, z) <= max_climb()
        {
            return (dx, dz);
        }
        let (gx, gz) = downhill(ground, x, z, py + STEP_FT);
        let up = -(dx * gx + dz * gz);
        if up > 0.0 {
            (dx + up * gx, dz + up * gz)
        } else {
            (dx, dz)
        }
    }

    /// How steep what it stands on at (x, z) is, rise over run.
    fn steepness(&self, ground: &dyn WalkGround, x: f64, z: f64) -> f64 {
        let Some(s) = ground.sample(x, z) else {
            return 0.0;
        };
        match s.stand(self.at[1], STEP_FT) {
            Some(stand) if !stand.swimming => s.slope_of(stand.at),
            _ => 0.0,
        }
    }

    /// Whether it stands on ground too steep to walk on: not on a slab, and not swimming.
    fn on_steep(&self, ground: &dyn WalkGround) -> bool {
        let [x, y, z] = self.at;
        self.stand(ground, x, z, y)
            .is_some_and(|s| !s.slab && !s.swim && self.steepness(ground, x, z) > max_climb())
    }

    /// Slides it down the steep ground it stands on for `dt`, but not into what's in the way.
    fn slide(&mut self, dt: f64, ground: &dyn WalkGround) {
        let [px, py, pz] = self.at;
        let (gx, gz) = downhill(ground, px, pz, py + STEP_FT);
        if gx == 0.0 && gz == 0.0 {
            return;
        }
        let (x, z) = (px + gx * SLIDE_FT * dt, pz + gz * SLIDE_FT * dt);
        if self.stand(ground, x, z, py).is_some() && !ground.blocks(self.at, [x, py, z]) {
            self.at[0] = x;
            self.at[2] = z;
        }
    }
}

/// A step of (dx, dz) to try, in order: as it is, then turned further and further either way,
/// each shortened to its part along the step, so it slides along what's in the way.
pub fn tries(dx: f64, dz: f64) -> impl Iterator<Item = (f64, f64)> {
    const TURNS: [f64; 9] = [0.0, 0.3, -0.3, 0.6, -0.6, 0.9, -0.9, 1.2, -1.2];
    TURNS.into_iter().map(move |a: f64| {
        let (sin, cos) = a.sin_cos();
        ((dx * cos - dz * sin) * cos, (dx * sin + dz * cos) * cos)
    })
}

/// What feet stand on at a sample, under `under`: the highest of the ground (but at a cave's
/// mouth) and caves' floors no higher than that, or else the lowest of them.
pub fn ground_under(s: &Sample, under: f64) -> Option<f64> {
    let mut heights: Vec<f64> = s.floors.clone();
    if !s.open {
        heights.push(s.ground);
    }
    let below = heights
        .iter()
        .copied()
        .filter(|&h| h <= under)
        .fold(None, |best: Option<f64>, h| Some(best.map_or(h, |b| b.max(h))));
    below.or_else(|| heights.iter().copied().reduce(f64::min))
}

/// The way down the ground at (x, z), a unit (x, z), or (0, 0) where it's flat: from its heights
/// a hair either way, so on the face there.
fn downhill(ground: &dyn WalkGround, x: f64, z: f64, under: f64) -> (f64, f64) {
    let h = |a: f64, b: f64| {
        ground
            .sample(a, b)
            .and_then(|s| ground_under(&s, under))
            .unwrap_or(0.0)
    };
    let d = 0.05;
    let (gx, gz) = (h(x + d, z) - h(x - d, z), h(x, z + d) - h(x, z - d));
    let length = gx.hypot(gz);
    if length > 0.0 {
        (-gx / length, -gz / length)
    } else {
        (0.0, 0.0)
    }
}
