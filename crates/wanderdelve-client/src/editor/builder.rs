//! You in the Land being edited: a builder with a body, who walks as in play and takes off to fly,
//! seen over the shoulder by play's camera (`camera_rig`). Space takes off and flies up, F flies
//! down, and touching the ground lands. Flying goes faster the higher you are. A moving key tapped
//! twice and held goes faster its way, and up or down also goes through whatever's there: slabs,
//! structures, a cave's roof, and the rock under the ground, where you go anywhere till you come
//! out in a cave or over the ground.
//!
//! The view's camera is a `Fly`. Anything may put it somewhere, to look at a thing say, and the
//! builder comes to stand or fly where that camera looks over their shoulder.

use glam::Vec3;
use wanderdelve_ground::STEP_FT;

use super::fly::Fly;
use crate::camera_rig::{Drag, Limits, Rig, eye_of, swim_pitch};
use crate::walker::{Controls, Motion, TURN_RATE, WalkGround, Walker, tries};

/// How tall the builder is, feet.
pub const BODY_FT: f64 = 6.0;
/// How soon a key's pressed again to be tapped twice, in seconds, and how many times as fast it
/// goes then.
const TWICE_S: f64 = 0.3;
const FAST: f64 = 3.0;
/// How fast flying goes, per foot above the ground, each second, and its least.
const SPEED_PER_FT: f64 = 1.5;
const SLOWEST: f64 = 40.0;
/// In rock, how deep it flies no faster than, feet.
const DEEP_FT: f64 = 100.0;
/// How far into the rock under the ground and its caves' floors you can go, feet.
const BOTTOM_FT: f64 = 1000.0;
/// How high taking off starts you, feet.
const LIFT_FT: f64 = 1.0;
/// The longest walking moves in one step, seconds, so a slow frame doesn't carry you through a wall.
const STEP_S: f64 = 1.0 / 30.0;
/// How near over a floor a camera put somewhere has you stand rather than fly, feet.
const STANDS_FT: f64 = 1.0;

/// What a builder moves over, besides what a walker does.
pub trait BuildGround: WalkGround {
    /// Whether a point is under the ground and in no cave.
    fn buried(&self, at: [f64; 3]) -> bool;
    /// The roof of the cave a point is in.
    fn roof(&self, at: [f64; 3]) -> Option<f64>;
}

/// The ways a key moves you.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Ahead,
    Back,
    Left,
    Right,
    Up,
    Down,
}

/// The moving keys held this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// By `Go`.
    pub going: [bool; 6],
    pub turn_left: bool,
    pub turn_right: bool,
}

impl Keys {
    fn has(&self, go: Go) -> bool {
        self.going[go as usize]
    }

    /// 1 with only `plus` held, -1 with only `minus`.
    fn axis(&self, plus: Go, minus: Go) -> f64 {
        f64::from(i8::from(self.has(plus)) - i8::from(self.has(minus)))
    }
}

/// Whether you go through things.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Through {
    #[default]
    No,
    /// Through whatever's met, while the key's held.
    Held,
    /// In the rock, anywhere till you come out of it.
    Rock,
}

/// You, building.
pub struct Builder {
    pub walker: Walker,
    pub rig: Rig,
    pub flying: bool,
    through: Through,
    /// How far down the way ahead goes, flying or swimming, radians.
    course: f64,
    was_going: bool,
    /// Whether they were in a cave when they last moved.
    in_cave: bool,
    /// When each key was last pressed, till it's tapped twice, and whether it's held since.
    tapped: [Option<f64>; 6],
    fast: [bool; 6],
    /// The camera as last placed, and whether it was put there rather than by the builder: it's
    /// left as it is till they move or look round.
    put: Fly,
    still: bool,
}

/// What's stood on at (x, z) by someone coming down on it from `y`, or a step under it: the highest
/// of the ground, caves' floors and slabs there.
fn floor_under(ground: &dyn BuildGround, x: f64, y: f64, z: f64) -> Option<f64> {
    let s = ground.sample(x, z)?;
    let land = (!s.open).then_some(s.ground);
    let all = s.floors.iter().chain(&s.footholds).copied().chain(land);
    all.filter(|&h| h <= y + STEP_FT).reduce(f64::max)
}

impl Builder {
    /// A builder where `fly` looks over their shoulder.
    pub fn at(fly: &Fly, ground: &dyn BuildGround) -> Builder {
        let mut builder = Builder {
            walker: Walker::new([0.0; 3], 0.0, ground),
            rig: Rig::within(Limits::BUILDING),
            flying: true,
            through: Through::No,
            course: 0.0,
            was_going: false,
            in_cave: false,
            tapped: [None; 6],
            fast: [false; 6],
            put: *fly,
            still: true,
        };
        builder.come_to(fly, ground);
        builder
    }

    /// Where the builder's eyes are.
    pub fn eyes(&self) -> [f64; 3] {
        let [x, y, z] = self.walker.at;
        [x, y + eye_of(BODY_FT), z]
    }

    /// Whether the camera `fly` is where the builder last placed it.
    pub fn is_by(&self, fly: &Fly) -> bool {
        self.put == *fly
    }

    /// Whether they're in the rock, gone into on purpose.
    pub fn in_rock(&self) -> bool {
        self.through == Through::Rock
    }

    /// How fast flying goes `above` feet over the ground, feet a second.
    pub fn speed(above: f64) -> f64 {
        (above * SPEED_PER_FT).max(SLOWEST)
    }

    /// Goes to where the camera `fly` looks over their shoulder: as far ahead of it as the camera
    /// keeps, or nearer where something's in the way. They stand there if that's on the ground.
    fn come_to(&mut self, fly: &Fly, ground: &dyn BuildGround) {
        self.put = *fly;
        self.still = true;
        self.through = Through::No;
        let yaw = f64::from(fly.heading.to_radians());
        self.rig.swung = 0.0;
        self.rig.pitch = f64::from(-fly.tilt.to_radians());
        self.course = self.course_of_view();
        let way = fly.camera(1.0).forward().to_array().map(f64::from);
        let eye = eye_of(BODY_FT);
        let feet = |reach: f64| {
            let [x, y, z] = fly.at.to_array().map(f64::from);
            [x + way[0] * reach, y + way[1] * reach - eye, z + way[2] * reach]
        };
        let clear = |to: [f64; 3]| {
            let over =
                ground.sample(to[0], to[2]).is_none() || floor_under(ground, to[0], to[1], to[2]).is_some();
            over && !ground.buried([to[0], to[1] + eye, to[2]]) && !ground.blocks(feet(0.0), to)
        };
        let reach = [1.0, 0.75, 0.5, 0.25]
            .map(|share| share * self.rig.distance)
            .into_iter()
            .find(|&reach| clear(feet(reach)))
            .unwrap_or(0.0);
        self.rig.start_at(reach);
        let at = feet(reach);
        // With the camera in the ground, or lower than their eyes, they stand on it.
        let floor = floor_under(ground, at[0], at[1], at[2])
            .or_else(|| ground.sample(at[0], at[2]).map(|s| s.ground))
            .filter(|&floor| at[1] < floor + STANDS_FT);
        self.flying = floor.is_none();
        self.walker.put([at[0], floor.unwrap_or(at[1]), at[2]], yaw);
        self.walker.motion = Motion::default();
        if self.walker.swimming(ground) {
            self.flying = false;
        }
        self.in_cave = ground.roof(self.waist()).is_some();
    }

    /// How far down the view looks, as the way ahead goes: level while the camera's about where
    /// it rests over the shoulder, and right where you look from your own eyes.
    fn course_of_view(&self) -> f64 {
        if self.rig.distance == 0.0 {
            self.rig.pitch
        } else {
            swim_pitch(self.rig.pitch)
        }
    }

    /// Drags the view by (dx, dy) points: round the builder, or turning them with it.
    pub fn drag(&mut self, dx: f64, dy: f64, drag: Drag) {
        self.rig.drag(dx, dy, drag, &mut self.walker);
        self.still = false;
    }

    /// Zooms by the wheel's turn, `delta` its points, positive out.
    pub fn zoom(&mut self, delta: f64) {
        self.rig.zoom(delta);
        self.still = false;
    }

    /// The key to go `go` is pressed at `now`, seconds. Twice running, it goes faster till it's let
    /// go, and up or down goes through what's in the way.
    pub fn tap(&mut self, go: Go, now: f64, ground: &dyn BuildGround) {
        let k = go as usize;
        let twice = self.tapped[k].is_some_and(|at| now - at <= TWICE_S);
        self.tapped = [None; 6];
        self.tapped[k] = (!twice).then_some(now);
        self.fast[k] = twice;
        if twice && matches!(go, Go::Up | Go::Down) && self.through == Through::No {
            self.through = Through::Held;
            self.flying = true;
        }
        if go == Go::Up && !self.flying && !self.walker.swimming(ground) {
            self.take_off(LIFT_FT);
        }
    }

    fn take_off(&mut self, up: f64) {
        let [x, y, z] = self.walker.at;
        self.walker.put([x, y + up, z], self.walker.yaw);
        self.flying = true;
    }

    /// Moves on `dt` seconds by the `keys` held over `ground`, no higher than `ceiling` ft, and
    /// places the camera `fly`. A camera put somewhere since is gone to first. Gives whether
    /// anything's moving.
    pub fn step(
        &mut self,
        dt: f64,
        keys: &Keys,
        ground: &dyn BuildGround,
        ceiling: f64,
        fly: &mut Fly,
    ) -> bool {
        if *fly != self.put {
            self.come_to(fly, ground);
        }
        let was = (self.walker.at, self.walker.yaw);
        self.unbury(ground);
        for (fast, held) in self.fast.iter_mut().zip(keys.going) {
            *fast &= held;
        }
        let soaring = self.fast[Go::Up as usize] || self.fast[Go::Down as usize];
        if self.through == Through::Held && !soaring {
            self.through = Through::No;
        }
        // Right-dragging steers. Swinging the camera round doesn't change the way they're going.
        let going = keys.has(Go::Ahead) || keys.has(Go::Back);
        let swinging = self.rig.dragging == Some(Drag::Swing);
        if self.rig.dragging == Some(Drag::Turn) || !(self.was_going || swinging) {
            self.course = self.course_of_view();
        }
        self.was_going = going;
        match self.flying {
            true => self.fly(dt, keys, ground, ceiling),
            false => self.walk(dt, keys, ground),
        }
        self.in_cave = ground.roof(self.waist()).is_some();
        self.rig.follow(dt, self.walker.motion.speed > 0.0);
        let moved = (self.walker.at, self.walker.yaw) != was;
        if moved || keys != &Keys::default() {
            self.still = false;
        }
        if self.still {
            return false;
        }
        let before = *fly;
        self.place(dt, ground, fly);
        self.put = *fly;
        moved || before != *fly
    }

    /// The point of them that's in a cave or rock when they are.
    fn waist(&self) -> [f64; 3] {
        let [x, y, z] = self.walker.at;
        [x, y + STEP_FT, z]
    }

    /// Where the ground's just been raised over them, or a cave's floor, they come up with it.
    /// Where a cave's been filled in round them, they're in the rock, and can go anywhere to get out of it.
    fn unbury(&mut self, ground: &dyn BuildGround) {
        if self.through != Through::No || !ground.buried(self.waist()) {
            return;
        }
        let [x, y, z] = self.walker.at;
        let sample = ground.sample(x, z);
        let floors = sample.iter().flat_map(|s| &s.floors).copied();
        let floor = floors.filter(|&f| f > y).min_by(f64::total_cmp);
        if let (true, Some(floor)) = (self.in_cave, floor) {
            self.walker.put([x, floor, z], self.walker.yaw);
        } else if self.in_cave {
            self.through = Through::Rock;
            self.flying = true;
        } else if let Some(s) = sample {
            self.walker.put([x, s.ground, z], self.walker.yaw);
        }
    }

    /// Walks, runs and swims as in play.
    fn walk(&mut self, dt: f64, keys: &Keys, ground: &dyn BuildGround) {
        let swimming = self.walker.swimming(ground);
        let controls = Controls {
            forward: keys.has(Go::Ahead),
            back: keys.has(Go::Back),
            turn_left: keys.turn_left,
            turn_right: keys.turn_right,
            strafe_left: keys.has(Go::Left),
            strafe_right: keys.has(Go::Right),
            jump: swimming && keys.has(Go::Up),
            down: keys.has(Go::Down),
            swim_pitch: self.course,
        };
        self.walker.speed_share = if self.fast.contains(&true) { FAST } else { 1.0 };
        let mut left = dt;
        while left > 0.0 {
            self.walker.step(left.min(STEP_S), &controls, ground);
            left -= STEP_S;
        }
        // Up out of the water, they take off.
        let [x, y, z] = self.walker.at;
        if controls.jump
            && let Some(top) = self.walker.stand(ground, x, z, y).filter(|s| s.swim)
            && y >= top.height - 0.05
        {
            self.take_off(wanderdelve_ground::SWIM_DEPTH + LIFT_FT);
        }
    }

    /// How high over the ground they are: deep in rock, how far under it.
    fn above(&self, ground: &dyn BuildGround) -> f64 {
        let [x, y, z] = self.walker.at;
        let above = ground.sample(x, z).map_or(800.0, |s| y - s.ground);
        match self.through {
            Through::Rock => above.abs().min(DEEP_FT),
            _ => above,
        }
    }

    fn fly(&mut self, dt: f64, keys: &Keys, ground: &dyn BuildGround, ceiling: f64) {
        let axis = |plus, minus| keys.axis(plus, minus);
        let (ahead, left, up) = (
            axis(Go::Ahead, Go::Back),
            axis(Go::Left, Go::Right),
            axis(Go::Up, Go::Down),
        );
        let turn = f64::from(i8::from(keys.turn_left) - i8::from(keys.turn_right));
        self.walker.yaw += turn * TURN_RATE * dt;
        let speed = Builder::speed(self.above(ground));
        let quick = |ways: [Go; 2]| {
            if ways.iter().any(|&w| self.fast[w as usize]) {
                FAST
            } else {
                1.0
            }
        };
        let (sin, cos) = self.walker.yaw.sin_cos();
        let along = ahead * quick([Go::Ahead, Go::Back]);
        let across = left * quick([Go::Left, Go::Right]);
        // Two ways at once go no faster than one.
        let share = if ahead != 0.0 && left != 0.0 {
            std::f64::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        let far = speed * dt * share;
        let level = along * self.course.cos();
        let dx = (sin * level + cos * across) * far;
        let dz = (cos * level - sin * across) * far;
        let rise = up * quick([Go::Up, Go::Down]) * speed * dt - along * self.course.sin() * far;

        let going = ahead != 0.0 || left != 0.0 || up != 0.0;
        self.walker.motion = Motion {
            forward: ahead as i64,
            strafe: left as i64,
            turn: turn as i64,
            speed: if going { speed } else { 0.0 },
            swimming: false,
        };
        let top = ceiling.max(self.walker.at[1]);
        if self.through == Through::No {
            self.glide(dx, dz, ground);
            self.rise(rise.min(top - self.walker.at[1]), ground);
        } else {
            let [x, y, z] = self.walker.at;
            let sample = ground.sample(x, z);
            let floors = sample.iter().flat_map(|s| s.floors.iter().chain([&s.ground]));
            let lowest = floors.copied().fold(f64::INFINITY, f64::min);
            let bottom = (lowest - BOTTOM_FT).min(y);
            self.walker.at = [x + dx, (y + rise).min(top).max(bottom), z + dz];
            self.come_out(ground);
        }
    }

    /// Goes (dx, dz) over the ground, sliding along what's in the way.
    fn glide(&mut self, dx: f64, dz: f64, ground: &dyn BuildGround) {
        if dx == 0.0 && dz == 0.0 {
            return;
        }
        let [x, y, z] = self.walker.at;
        let under = ground.sample(x, z).is_some_and(|s| y < s.ground - STEP_FT);
        for (dx, dz) in tries(dx, dz) {
            let (to_x, to_z) = (x + dx, z + dz);
            // Over the ground, they go up with it, but for into a cave by its mouth.
            let land = ground.sample(to_x, to_z).map_or(y, |s| s.ground);
            let into = ground.buried([to_x, y + STEP_FT, to_z]);
            let up = if into && !under { y.max(land) } else { y };
            let to = [to_x, up, to_z];
            if !ground.blocks([x, up, z], to) && !(under && into) {
                self.walker.at = to;
                return;
            }
        }
    }

    /// Goes up by `by`, or down, till something stops it: what's overhead, or the ground or floor
    /// it comes to, which lands them, or deep water, which they swim in.
    fn rise(&mut self, by: f64, ground: &dyn BuildGround) {
        let [x, y, z] = self.walker.at;
        let to = y + by;
        let floor = floor_under(ground, x, y, z);
        if let Some(floor) = floor.filter(|&floor| to <= floor) {
            self.walker.put([x, floor, z], self.walker.yaw);
            self.flying = false;
            return;
        }
        let stopped = |h: f64| {
            let roof = ground.roof([x, y + STEP_FT, z]);
            by != 0.0
                && (ground.blocks(self.walker.at, [x, h, z])
                    || by > 0.0 && roof.is_some_and(|roof| h + BODY_FT > roof))
        };
        let mut reached = to;
        if stopped(to) {
            let (mut open, mut shut) = (y, to);
            while (shut - open).abs() > 0.05 {
                let middle = (open + shut) / 2.0;
                match stopped(middle) {
                    true => shut = middle,
                    false => open = middle,
                }
            }
            reached = open;
        }
        self.walker.at[1] = reached;
        if self.walker.swimming(ground) {
            self.walker.put(self.walker.at, self.walker.yaw);
            self.flying = false;
        }
    }

    /// Going through things, keeps track of the rock: once in it, coming out of it into a cave
    /// stops that, and out over the ground does too unless the key's still held.
    fn come_out(&mut self, ground: &dyn BuildGround) {
        let [x, y, z] = self.walker.at;
        if ground.buried(self.walker.at) {
            self.through = Through::Rock;
            return;
        }
        if self.through != Through::Rock {
            return;
        }
        match ground.roof(self.walker.at) {
            Some(roof) => {
                self.through = Through::No;
                let floor = floor_under(ground, x, y, z).unwrap_or(y);
                self.walker.at[1] = y.min(roof - BODY_FT).max(floor);
            }
            None if self.fast[Go::Up as usize] => self.through = Through::Held,
            None => self.through = Through::No,
        }
    }

    /// Puts the camera over their shoulder. In the rock it's behind them while that's in the rock
    /// too, or else at their eyes.
    fn place(&mut self, dt: f64, ground: &dyn BuildGround, fly: &mut Fly) {
        let camera = match self.through {
            Through::No => self.rig.place(dt, &self.walker, eye_of(BODY_FT), ground, 1.0),
            _ => {
                let mut camera = self.rig.place_freely(&self.walker, eye_of(BODY_FT), 1.0);
                if self.in_rock() && !ground.buried(camera.at.to_array().map(f64::from)) {
                    camera.at = Vec3::from_array(self.eyes().map(|v| v as f32));
                }
                camera
            }
        };
        fly.at = camera.at;
        fly.heading = camera.heading.rem_euclid(360.0);
        fly.tilt = camera.tilt;
        fly.through = self.in_rock();
    }
}
