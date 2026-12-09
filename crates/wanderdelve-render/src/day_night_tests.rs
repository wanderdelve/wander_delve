use glam::Vec3;

use crate::day_night::{DayClock, MIDDAY, MIDNIGHT, darkness, moon_age, phase_at, sky_at, sun_angle};
use crate::sky::Sky;

#[test]
fn the_day_runs_dawn_day_dusk_and_night() {
    assert_eq!(phase_at(0.0).0, "dawn");
    assert_eq!(phase_at(MIDDAY).0, "day");
    assert_eq!(phase_at(MIDNIGHT).0, "night");
    assert_eq!(phase_at(1.0 + MIDDAY).0, "day", "every day alike");
    assert_eq!(darkness(MIDDAY), 0.0);
    assert_eq!(darkness(MIDNIGHT), 1.0);
    // Sunrise halfway through dawn, the sun highest at midday, set by night.
    assert!(sun_angle(6.0 / 110.0).abs() < 1e-9);
    assert!((sun_angle(MIDDAY) - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert!(sky_at(MIDDAY).sun_dir.y > 0.8);
    assert!(sky_at(MIDNIGHT).sun_dir.y < -0.5);
    // The sun crosses the south, east to west.
    assert!(sky_at(MIDDAY).sun_dir.z > 0.5);
    assert!(sky_at(0.2).sun_dir.x > 0.0 && sky_at(0.6).sun_dir.x < 0.0);
}

#[test]
fn the_moon_is_new_beside_the_sun_and_full_across_from_it() {
    let new = sky_at(MIDDAY);
    assert!(new.moon_age < 0.05);
    assert!(new.moon_dir.dot(new.sun_dir) > 0.9);
    let full = sky_at(3.0 + MIDNIGHT);
    assert!((moon_age(3.0 + MIDNIGHT) - 0.5).abs() < 0.02);
    assert!(full.moon_dir.y > 0.5 && full.moon_dir.dot(full.sun_dir) < -0.9);
}

#[test]
fn the_clock_runs_on_from_what_the_server_said() {
    let clock = DayClock {
        at: 10.25,
        length: 6600.0,
        since: 100.0,
    };
    assert_eq!(clock.cycles(100.0), 10.25);
    assert_eq!(clock.cycles(100.0 + 3300.0), 10.75);
}

#[test]
fn night_darkens_and_greys_and_brings_out_the_stars() {
    let day = Sky::day();
    let night = Sky::at(&sky_at(MIDNIGHT));
    assert_eq!(day.stars, 0.0);
    assert_eq!(night.stars, 1.0);
    assert_eq!(day.grade, 0.0);
    assert!(night.grade > 0.5);
    assert_eq!(night.sun.1, 0.0, "no sun by night");
    assert!(night.horizon().length() < day.horizon().length() * 0.6);
    // Twilight warms the horizon.
    let dusk = Sky::at(&sky_at(80.0 / 110.0));
    assert!(dusk.horizon().x > dusk.horizon().z, "{}", dusk.horizon());
    // The moon lights a full-moon night more than a new-moon one.
    let full = Sky::at(&sky_at(3.0 + MIDNIGHT));
    assert!(full.moon.1 > night.moon.1);
    assert_ne!(full.moon_dir, Vec3::ZERO);
}
