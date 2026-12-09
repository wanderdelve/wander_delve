use glam::{Vec3, Vec4};

use crate::Camera;
use crate::sky::Sky;

fn camera(heading: f32, tilt: f32) -> Camera {
    Camera {
        at: Vec3::new(100.0, 6.0, 200.0),
        heading,
        tilt,
        fov: 60.0,
        aspect: 16.0 / 9.0,
    }
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

#[test]
fn a_view_with_no_heading_looks_toward_plus_z_and_turns_as_the_old_client_turns() {
    assert!(close(camera(0.0, 0.0).forward(), Vec3::Z));
    assert!(close(camera(90.0, 0.0).forward(), Vec3::X));
    assert!(close(camera(180.0, 0.0).forward(), Vec3::NEG_Z));
    let up = camera(0.0, 30.0).forward();
    assert!((up.y - 0.5).abs() < 1e-4 && up.z > 0.0);
}

/// Where `place` lands on the screen, x and y from -1 to 1 and its depth.
fn on_screen(camera: &Camera, place: Vec3) -> Vec3 {
    let clip = camera.view_projection() * place.extend(1.0);
    clip.truncate() / clip.w
}

#[test]
fn depth_is_reversed_one_near_and_toward_nothing_far_off() {
    let camera = camera(0.0, 0.0);
    let ahead = |ft: f32| on_screen(&camera, camera.at + Vec3::Z * ft);
    assert!((ahead(crate::camera::NEAR_FT).z - 1.0).abs() < 1e-5);
    assert!(ahead(10.0).z > ahead(1000.0).z);
    assert!(ahead(100_000.0).z > 0.0 && ahead(100_000.0).z < 1e-5);
    // Straight ahead is the middle of the screen.
    assert!(ahead(50.0).truncate().length() < 1e-5);
}

#[test]
fn the_sky_from_the_screen_points_the_way_the_camera_looks() {
    let camera = camera(30.0, 10.0);
    let middle = camera.sky_from_clip() * Vec4::new(0.0, 0.0, 1.0, 1.0);
    assert!(close(
        (middle.truncate() / middle.w).normalize(),
        camera.forward()
    ));
    // The top of the screen is higher than the bottom.
    let top = camera.sky_from_clip() * Vec4::new(0.0, 1.0, 1.0, 1.0);
    let bottom = camera.sky_from_clip() * Vec4::new(0.0, -1.0, 1.0, 1.0);
    assert!((top.truncate() / top.w).normalize().y > (bottom.truncate() / bottom.w).normalize().y);
}

#[test]
fn the_sky_runs_from_the_pale_horizon_to_deep_blue_overhead() {
    let sky = Sky::day();
    assert_eq!(sky.color(Vec3::X), sky.horizon());
    assert_eq!(sky.color(Vec3::NEG_Y), sky.horizon());
    // Overhead, but for the glow of the sun high in the south.
    let glowless = Sky {
        glow_amount: Vec3::ZERO,
        ..sky
    };
    assert!(close(glowless.color(Vec3::Y), sky.bands[4]));
    let north = Vec3::new(sky.sun_dir.x, sky.sun_dir.y, -sky.sun_dir.z);
    assert!(sky.color(sky.sun_dir).x > sky.color(north).x, "the sun's glow");
    // Bluer higher up: the red goes out of it.
    assert!(sky.color(Vec3::new(1.0, 0.3, 0.0).normalize()).x < sky.horizon().x);
}

#[test]
fn a_ray_through_the_screen_lands_where_the_place_it_passes_is_drawn() {
    let camera = camera(30.0, -20.0);
    assert!(close(camera.ray(0.0, 0.0), camera.forward()));
    let place = Vec3::new(90.0, 0.0, 240.0);
    let shown = on_screen(&camera, place);
    let ray = camera.ray(shown.x, shown.y);
    assert!(close(ray, (place - camera.at).normalize()), "{ray}");
}

#[test]
fn a_point_ahead_shows_on_the_screen_and_one_behind_doesnt() {
    let c = camera(0.0, 0.0);
    let ahead = c.to_screen(Vec3::new(100.0, 6.0, 250.0)).unwrap();
    assert!(ahead.length() < 1e-4);
    let right = c.to_screen(Vec3::new(90.0, 6.0, 250.0)).unwrap();
    assert!(right.x > 0.0 && right.y.abs() < 1e-4);
    assert!(c.to_screen(Vec3::new(100.0, 6.0, 150.0)).is_none());
}
