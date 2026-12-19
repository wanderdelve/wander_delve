use glam::Vec3;

use super::pick::{floor_hit, ground_hit};

#[test]
fn a_ray_meets_flat_ground_where_it_crosses_it() {
    let flat = |_: f32, _: f32| Some(10.0);
    let way = Vec3::new(1.0, -1.0, 0.0).normalize();
    let hit = ground_hit(Vec3::new(0.0, 110.0, 0.0), way, flat).unwrap();
    assert!(
        (hit.x - 100.0).abs() < 0.01 && hit.y == 10.0 && hit.z.abs() < 0.01,
        "{hit}"
    );
}

#[test]
fn a_ray_meets_the_first_hill_in_its_way_and_misses_ground_it_never_reaches() {
    // A wall 200 ft up from x = 50, which the ray meets before the ground beyond.
    let wall = |x: f32, _: f32| Some(if x >= 50.0 { 200.0 } else { 0.0 });
    let level = Vec3::X;
    let hit = ground_hit(Vec3::new(0.0, 100.0, 0.0), level, wall).unwrap();
    assert!((hit.x - 50.0).abs() < 0.01, "{hit}");
    assert!(
        ground_hit(Vec3::new(0.0, 100.0, 0.0), Vec3::Y, wall).is_none(),
        "looking up"
    );
    let island = |x: f32, _: f32| (x > 1000.0).then_some(0.0);
    let hit = ground_hit(
        Vec3::new(0.0, 100.0, 0.0),
        Vec3::new(1.0, -0.05, 0.0).normalize(),
        island,
    );
    assert!(
        hit.is_some_and(|h| (h.x - 2000.0).abs() < 0.5),
        "{hit:?} over no ground first"
    );
}

#[test]
fn a_ray_lands_on_the_first_floor_under_it_or_on_the_level() {
    // Two stories over x from 0 to 20, at 4 and 16 ft.
    let floors = |x: f32, _: f32| match (0.0..20.0).contains(&x) {
        true => vec![4.0, 16.0],
        false => Vec::new(),
    };
    let down = |x: f32, y: f32| floor_hit(Vec3::new(x, y, 5.0), Vec3::NEG_Y, floors, 2.0);
    let close = |hit: Option<Vec3>, y: f32| (hit.unwrap().y - y).abs() < 0.01;
    assert!(close(down(10.0, 30.0), 16.0), "the upper story from over it");
    assert!(close(down(10.0, 12.5), 4.0), "the lower from within it");
    assert!(close(down(40.0, 30.0), 2.0), "the level where there's no floor");
    let slant = floor_hit(
        Vec3::new(-10.0, 12.0, 5.0),
        Vec3::new(1.0, -0.5, 0.0).normalize(),
        floors,
        2.0,
    );
    let slant = slant.unwrap();
    assert!(
        (slant.x - 6.0).abs() < 0.05 && (slant.y - 4.0).abs() < 0.01,
        "{slant}"
    );
    assert_eq!(
        floor_hit(Vec3::new(10.0, 12.0, 5.0), Vec3::Y, floors, 2.0),
        None,
        "looking up"
    );
}
