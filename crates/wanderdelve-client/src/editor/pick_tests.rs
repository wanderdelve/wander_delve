use glam::Vec3;

use super::pick::ground_hit;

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
