use glam::Vec3;
use serde_json::json;

use crate::particles::{
    CAPACITY, PARTICLE_EFFECTS, ParticleSpec, Particles, Rand, aimed, stock_sheet, texture_cell,
};

const WHITE: [[f32; 3]; 2] = [[1.0; 3], [1.0; 3]];

#[test]
fn a_visual_sets_its_parameters_over_the_stock_effect_and_scales_its_reach() {
    let params = json!({"count": 9, "texture": "star", "radius": 2});
    let spec = ParticleSpec::of("sparks", params.as_object().unwrap(), 2.0).unwrap();
    assert_eq!(spec.count, 9.0);
    assert_eq!(spec.texture, "star");
    assert_eq!(spec.radius, 4.0);
    assert_eq!(spec.speed, 48.0);
    assert_eq!(spec.lifetime, 0.55);
    assert!(ParticleSpec::of("nope", &Default::default(), 1.0).is_none());
    assert!(PARTICLE_EFFECTS.iter().all(|n| ParticleSpec::stock(n).is_some()));
}

#[test]
fn an_effect_lets_go_its_count_at_once_then_its_rate() {
    let embers = ParticleSpec {
        count: 2.0,
        ..ParticleSpec::stock("embers").unwrap()
    };
    assert_eq!(embers.emits_for(), 1.2);
    assert_eq!(embers.due_by(0.0), 2);
    assert_eq!(embers.due_by(0.5), 2 + 18);
    assert_eq!(embers.due_by(2.0), 2 + 36);
    assert_eq!(ParticleSpec::stock("sparks").unwrap().emits_for(), 0.0);
}

#[test]
fn particles_go_within_their_spread() {
    let mut rand = Rand::new(7);
    for _ in 0..200 {
        let v = aimed(Vec3::Y, 50.0, &mut rand);
        assert!((v.length() - 1.0).abs() < 1e-4);
        assert!(v.y >= 25f32.to_radians().cos() - 1e-4, "{v}");
    }
}

#[test]
fn the_ring_lets_the_oldest_make_way_and_fades_what_it_is_told() {
    let mut field = Particles::new(4);
    let spec = ParticleSpec::stock("sparks").unwrap();
    field.time = 1.0;
    let first = field.emit(&spec, 3, Vec3::new(1.0, 2.0, 3.0), WHITE, Vec3::Y, Some(0.5));
    assert_eq!(first, crate::particles::Emitted { first: 0, n: 3 });
    assert!(field.any());
    assert_eq!(field.ring()[0].birth, 1.0);
    assert_eq!(field.ring()[0].floor, 0.5);
    assert_eq!(field.ring()[0].cell, texture_cell("spark") as f32);
    field.time = 2.0;
    let second = field.emit(&spec, 2, Vec3::ZERO, WHITE, Vec3::Y, None);
    assert_eq!(second.first, 3);
    assert_eq!(field.ring()[0].birth, 2.0, "the oldest made way");
    field.fade_out(second);
    assert_eq!(field.ring()[3].look[3], 2.0);
    assert_eq!(field.ring()[1].look[3], 1e9);
    let generation = field.generation;
    field.clear();
    assert!(!field.any());
    assert!(field.generation > generation);
    assert_eq!(Particles::default().ring().len(), CAPACITY);
}

#[test]
fn a_texture_that_is_not_on_the_sheet_shows_as_the_dot() {
    let sheet = stock_sheet();
    assert_eq!(sheet.textures.len(), 28);
    assert_eq!(texture_cell("dot"), 0);
    assert_eq!(texture_cell("scorch"), 27);
    assert_eq!(texture_cell("nope"), 0);
}
