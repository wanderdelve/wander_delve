use crate::frame::{Air, Fog, FrameUniforms};
use crate::sky::Sky;
use glam::Vec3;
use wanderdelve_world::atmospheres::{Atmosphere, Tint};

fn atmosphere(v: serde_json::Value) -> Atmosphere {
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_surface_atmosphere_tints_the_sky_s_light_and_keeps_its_brightness() {
    let day = Sky::day();
    assert_eq!(Air::default().tinted(&day), day, "no tint, no change");
    let red = Air {
        tint: atmosphere(serde_json::json!({"light": "#ff0000", "share": 1.0})).tint(),
        ..Air::default()
    };
    let tinted = red.tinted(&day);
    let luma = |c: Vec3| c.dot(Vec3::new(0.3, 0.59, 0.11));
    assert!(
        tinted.sky_light.0.x > tinted.sky_light.0.y * 4.0,
        "{:?}",
        tinted.sky_light
    );
    assert!((luma(tinted.sky_light.0) - luma(day.sky_light.0)).abs() < 0.2);
    assert_eq!(tinted.sun, day.sun, "the sun's its own");
    let dim = Air {
        tint: atmosphere(serde_json::json!({"strength": 0.5, "share": 1.0})).tint(),
        ..Air::default()
    };
    assert_eq!(dim.tinted(&day).sky_light.1, day.sky_light.1 * 0.5);
}

#[test]
fn a_surface_atmosphere_brings_the_fog_in_but_never_further_out() {
    let sight = Fog {
        start_ft: 250.0,
        end_ft: 1000.0,
        cap: Fog::CAP,
    };
    let near = Air {
        tint: atmosphere(serde_json::json!({"fogFt": [50, 400], "share": 1.0})).tint(),
        ..Air::default()
    };
    let fog = near.fog(sight);
    assert_eq!((fog.start_ft, fog.end_ft), (50.0, 400.0));
    let far = Air {
        tint: atmosphere(serde_json::json!({"fogFt": [100, 5000], "share": 0.5})).tint(),
        ..Air::default()
    };
    assert_eq!(far.fog(sight).end_ft, 1000.0, "no further than you see");
    assert_eq!(Air::default().fog(sight), sight);
    assert_eq!(Air::default().fog(Fog::NONE), Fog::NONE, "no fog stays none");
}

#[test]
fn a_frame_s_fog_is_the_surface_atmosphere_s_in_the_open_and_the_dark_s_own_in_the_dark() {
    use crate::frame::Within;
    let sight = Fog {
        start_ft: 250.0,
        end_ft: 1000.0,
        cap: Fog::CAP,
    };
    let air = Air {
        tint: atmosphere(serde_json::json!({"fogFt": [40, 380], "share": 1.0})).tint(),
        dark: Some(atmosphere(serde_json::json!({"fogFt": [10, 90]})).whole()),
        ..Air::default()
    };
    let open = air.frame_fog(sight, false, Within::Air, true);
    assert_eq!((open.start_ft, open.end_ft), (40.0, 380.0), "the mist comes in");
    let dark = air.frame_fog(sight, true, Within::Air, true);
    assert_eq!((dark.start_ft, dark.end_ft, dark.cap), (10.0, 90.0, 1.0));
    assert_eq!(
        Air::default().frame_fog(sight, true, Within::Air, true),
        sight,
        "a dark with no fog of its own"
    );
    assert_eq!(air.frame_fog(Fog::WATER, false, Within::Water, true), Fog::WATER);
    assert_eq!(air.frame_fog(sight, false, Within::Air, false), sight, "unfogged");
}

#[test]
fn the_frame_carries_the_cave_s_atmosphere_and_the_surface_s_fog_tint() {
    let air = Air {
        cave: atmosphere(serde_json::json!({"fog": "#ff0000", "fogFt": [5, 50]})).whole(),
        tint: Tint {
            fog: [0.0, 1.0, 0.0],
            fog_share: 0.25,
            ..Tint::NONE
        },
        dark: None,
    };
    let camera = crate::Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let u = FrameUniforms::new(&camera, None, Fog::NONE, &Sky::day(), &air, 0.0);
    assert_eq!(u.cave_fog.truncate(), Vec3::X);
    assert_eq!((u.cave_air.z, u.cave_air.w), (5.0, 50.0));
    assert_eq!(u.fog_tint.to_array(), [0.0, 1.0, 0.0, 0.25]);
    let plain = FrameUniforms::new(&camera, None, Fog::NONE, &Sky::day(), &Air::default(), 0.0);
    assert!(
        (plain.cave_light.x - 0.0976).abs() < 1e-3,
        "a cave's cool dark, as before"
    );
}
