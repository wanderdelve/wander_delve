//! Day and night: one clock everyone shares, so everyone sees the same sky. A day runs dawn, day,
//! dusk and night; the sun rises halfway through dawn and sets halfway through dusk, crossing the
//! southern sky from east to west. The moon runs the same path, falling a turn behind the sun
//! each lunar month, so it's new beside the sun and full across from it. A port of the old
//! client's `world/dayNight.js`.
//!
//! Times are in cycles: the whole part counts days, the fraction is the time of day.

use std::f64::consts::{PI, TAU};

use glam::Vec3;

/// Each part of the day and how many minutes it lasts, as the game server's clock runs.
pub const PHASES: [(&str, f64); 4] = [("dawn", 12.0), ("day", 62.0), ("dusk", 12.0), ("night", 24.0)];
pub const CYCLE_MINUTES: f64 = 110.0;
/// Days a lunar month lasts.
pub const LUNAR_DAYS: f64 = 8.0;
/// How high the sun's path climbs, from straight up toward the south.
pub const PATH_TILT: f64 = 32.0 * PI / 180.0;
/// The moon's path leans a little further south, so it doesn't pass over the sun.
const MOON_TILT: f64 = 40.0 * PI / 180.0;

const SUNRISE: f64 = 12.0 / 2.0;
const SUNSET: f64 = 12.0 + 62.0 + 12.0 / 2.0;
/// The middle of the day, with the sun highest, and of the night, in cycles.
pub const MIDDAY: f64 = (SUNRISE + SUNSET) / 2.0 / CYCLE_MINUTES;
pub const MIDNIGHT: f64 = (12.0 + 62.0 + 12.0 + 12.0) / CYCLE_MINUTES;

/// The moment one of a dungeon's times of day stands for, in cycles, on a day the moon's full; None
/// for the World's own, which runs.
pub fn at_time(time: wanderdelve_world::dungeons::SkyTime) -> Option<f64> {
    use wanderdelve_world::dungeons::SkyTime;
    let minute = match time {
        SkyTime::World => return None,
        SkyTime::Dawn => SUNRISE + 1.5,
        SkyTime::Morning => 24.0,
        SkyTime::Noon => MIDDAY * CYCLE_MINUTES,
        SkyTime::Afternoon => 60.0,
        SkyTime::Dusk => SUNSET - 1.0,
        SkyTime::Midnight => MIDNIGHT * CYCLE_MINUTES,
    };
    Some(FULL_MOON_DAY + minute / CYCLE_MINUTES)
}

/// A day the moon's full on.
const FULL_MOON_DAY: f64 = 3.0;

/// The part of the day at `cycles`, and how far through it, 0 to 1.
pub fn phase_at(cycles: f64) -> (&'static str, f64) {
    let mut minute = cycles.rem_euclid(1.0) * CYCLE_MINUTES;
    for (name, minutes) in PHASES {
        if minute < minutes {
            return (name, minute / minutes);
        }
        minute -= minutes;
    }
    (PHASES[0].0, 0.0)
}

/// How dark it is: 0 by day, 1 at night, ramping through dusk and dawn.
pub fn darkness(cycles: f64) -> f64 {
    match phase_at(cycles) {
        ("day", _) => 0.0,
        ("dusk", t) => t,
        ("night", _) => 1.0,
        (_, t) => 1.0 - t,
    }
}

/// The sun's angle round its path: 0 rising in the east, half a turn setting in the west. Day is
/// longer than night, so it crosses the sky slower than it passes under it.
pub fn sun_angle(cycles: f64) -> f64 {
    let minute = cycles.rem_euclid(1.0) * CYCLE_MINUTES;
    let up = SUNSET - SUNRISE;
    let since = (minute - SUNRISE + CYCLE_MINUTES) % CYCLE_MINUTES;
    if since < up {
        PI * since / up
    } else {
        PI + PI * (since - up) / (CYCLE_MINUTES - up)
    }
}

/// The moon's age through its month: 0 new, 0.5 full.
pub fn moon_age(cycles: f64) -> f64 {
    (cycles / LUNAR_DAYS).rem_euclid(1.0)
}

/// The way toward a body `angle` round a path leaning `tilt` south (x east, y up, z south).
pub fn path_dir(angle: f64, tilt: f64) -> Vec3 {
    Vec3::new(
        angle.cos() as f32,
        (angle.sin() * tilt.cos()) as f32,
        (angle.sin() * tilt.sin()) as f32,
    )
}

/// Where the sky is at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyAt {
    pub sun_dir: Vec3,
    pub moon_dir: Vec3,
    pub moon_age: f64,
    /// How far the sky has turned through the day, radians, for wheeling the stars.
    pub turn: f64,
    pub darkness: f64,
}

/// The sky at `cycles`.
pub fn sky_at(cycles: f64) -> SkyAt {
    let sun = sun_angle(cycles);
    let age = moon_age(cycles);
    SkyAt {
        sun_dir: path_dir(sun, PATH_TILT),
        moon_dir: path_dir(sun - TAU * age, MOON_TILT),
        moon_age: age,
        turn: cycles.rem_euclid(1.0) * TAU,
        darkness: darkness(cycles),
    }
}

/// The day's clock, as the server's `welcome` gives it: it was `at` cycles when this clock read
/// `since` seconds, and a cycle lasts `length` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayClock {
    pub at: f64,
    pub length: f64,
    pub since: f64,
}

impl DayClock {
    /// The time `now` seconds by the same clock, in cycles.
    pub fn cycles(&self, now: f64) -> f64 {
        self.at + (now - self.since) / self.length.max(1.0)
    }
}
