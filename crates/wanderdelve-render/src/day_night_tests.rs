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

#[test]
fn the_clouds_noise_tiles_and_covers_about_half_the_sky() {
    use crate::sky::{CLOUD_COVER, CLOUD_SIZE, cloud_noise};
    let noise = cloud_noise();
    assert_eq!(noise.len(), CLOUD_SIZE * CLOUD_SIZE);
    // Across the seam, neighbours are as alike as any.
    let at = |x: usize, y: usize| i32::from(noise[y * CLOUD_SIZE + x]);
    let seam: i32 = (0..CLOUD_SIZE)
        .map(|y| (at(0, y) - at(CLOUD_SIZE - 1, y)).abs())
        .max()
        .unwrap();
    let inside: i32 = (0..CLOUD_SIZE)
        .map(|y| (at(100, y) - at(101, y)).abs())
        .max()
        .unwrap();
    assert!(seam <= inside * 2 + 2, "{seam} vs {inside}");
    let cloudy = noise
        .iter()
        .filter(|&&v| f32::from(v) / 255.0 > 1.0 - CLOUD_COVER + 0.125)
        .count() as f32
        / noise.len() as f32;
    assert!((0.1..0.6).contains(&cloudy), "{cloudy}");
}

#[test]
fn a_place_with_no_outside_is_lit_the_same_at_every_hour() {
    let mut day = Sky::day();
    day.ghost = 0.5;
    let (noon, midnight) = (day.nowhere(), Sky::at(&sky_at(MIDNIGHT)).nowhere());
    for sky in [&noon, &midnight] {
        assert_eq!(sky.sun.1 + sky.moon.1, 0.0, "no sun or moon");
        assert_eq!(sky.darkness, 1.0, "its lights burn as at night");
        assert_eq!(sky.grade, 0.0, "its colours hold");
    }
    assert_eq!(noon.sky_light, midnight.sky_light);
    assert!(noon.sky_light.1 > 0.5, "enough light to see by");
    assert_eq!(noon.ghost, 0.5, "a ghost still sees it grey");
}

#[test]
fn a_dungeons_times_of_day_fall_in_their_parts_of_the_day_under_a_full_moon() {
    use crate::day_night::{at_time, darkness, moon_age, phase_at, sky_at};
    use wanderdelve_world::dungeons::SkyTime;
    assert_eq!(at_time(SkyTime::World), None, "the World's own runs");
    let phase = |t| phase_at(at_time(t).unwrap()).0;
    assert_eq!(phase(SkyTime::Dawn), "dawn");
    assert_eq!(phase(SkyTime::Dusk), "dusk");
    assert_eq!(phase(SkyTime::Midnight), "night");
    for t in [SkyTime::Morning, SkyTime::Noon, SkyTime::Afternoon] {
        assert_eq!(darkness(at_time(t).unwrap()), 0.0, "{t:?} is day");
    }
    let sun = |t| sky_at(at_time(t).unwrap()).sun_dir;
    let (morning, noon, afternoon) = (sun(SkyTime::Morning), sun(SkyTime::Noon), sun(SkyTime::Afternoon));
    assert!(
        noon.y > morning.y && noon.y > afternoon.y,
        "the sun's highest at noon"
    );
    assert!(
        morning.x * afternoon.x < 0.0,
        "east in the morning, west after noon"
    );
    let age = moon_age(at_time(SkyTime::Midnight).unwrap());
    assert!((age - 0.5).abs() < 0.05, "full at midnight: {age}");
}

#[test]
fn an_overcast_sky_is_all_grey_cloud_with_no_sun_and_its_light_spread_from_the_whole_sky() {
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::{OVERCAST_COVER, Sky};
    let clear = Sky::at(&sky_at(MIDDAY));
    let grey = clear.overcast();
    assert!(grey.cover >= 1.0 && grey.cover == OVERCAST_COVER, "no gap shows");
    assert_eq!(
        (grey.sun_up, grey.stars, grey.glow_amount),
        (0.0, 0.0, glam::Vec3::ZERO)
    );
    let spread = |c: glam::Vec3| c.max_element() - c.min_element();
    for (g, c) in grey.bands.iter().zip(&clear.bands) {
        assert!(spread(*g) < spread(*c) * 0.3, "greyed: {g} from {c}");
        assert!(g.element_sum() < c.element_sum(), "and a little darker");
    }
    assert!(grey.sun.1 < clear.sun.1 * 0.2, "no hard light");
    let light = |s: &Sky| s.sun.1 + s.sky_light.1;
    assert!(
        light(&grey) > light(&clear) * 0.6 && light(&grey) < light(&clear),
        "dimmer, not dark"
    );
    assert_eq!(
        (grey.sun_dir, grey.turn, grey.darkness),
        (clear.sun_dir, clear.turn, clear.darkness)
    );
}
