use glam::Vec3;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::Within;
use wanderdelve_source::land::{Chunk, Ground};

use super::fly::Fly;

#[test]
fn it_starts_over_the_middle_looking_down() {
    let f = Fly::over([0.0, 0.0, 4096.0, 8192.0], Some(50.0));
    assert_eq!(f.at, Vec3::new(2048.0, 850.0, 4096.0));
    assert!(f.tilt < 0.0);
}

#[test]
fn looking_at_a_spot_puts_it_ahead_at_the_distance_asked_and_looks_down_on_it() {
    let mut fly = Fly::over([0.0, 0.0, 1000.0, 1000.0], Some(0.0));
    fly.tilt = 10.0;
    let target = Vec3::new(200.0, 30.0, 700.0);
    fly.look_at(target, 300.0);
    assert!(fly.tilt < 0.0, "looks down");
    assert!((fly.at.distance(target) - 300.0).abs() < 0.01);
    let ahead = (target - fly.at).normalize();
    assert!(ahead.dot(fly.camera(1.0).forward()) > 0.999, "straight ahead");
}

#[test]
fn its_in_the_water_under_its_surface_and_in_the_rock_only_if_you_went_there() {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let terrain = Terrain::new(ground);
    let at = |y: f32| Fly::at(Vec3::new(20.0, y, 20.0), 0.0, 0.0);
    assert_eq!(at(16.0).within(&terrain), Within::Air, "dry");
    terrain.edit(|g| {
        let (kind, level, wet) = (2, 120, u64::MAX);
        g.set_water(0, 0, wanderdelve_source::grid::Water { kind, level, wet });
        vec![(0, 0)]
    });
    assert_eq!(at(16.0).within(&terrain), Within::Water);
    assert_eq!(at(31.0).within(&terrain), Within::Air, "over its surface");
    // Ground raised over it isn't rock it's gone into.
    assert_eq!(at(5.0).within(&terrain), Within::Air);
    let gone = Fly {
        through: true,
        ..at(5.0)
    };
    assert_eq!(gone.within(&terrain), Within::Rock);
    let out = Fly {
        through: true,
        ..at(31.0)
    };
    assert_eq!(out.within(&terrain), Within::Air);
}
