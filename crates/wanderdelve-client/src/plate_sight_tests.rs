use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_protocol::messages::Character;

use super::PlateSight;
use crate::scene::Scene;

/// Flat ground, a chunk of it.
fn flat() -> (tempfile::TempDir, Arc<Ground>) {
    use wanderdelve_source::testing::{bare, set_with};
    let mut world = bare();
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, wanderdelve_source::Chunk::flat(40));
    let (dir, _, set) = set_with(&mut world);
    let source = wanderdelve_world::source::Source::package(set, &world.manifest.slug).unwrap();
    (dir, Arc::new(Ground::of(Arc::new(source), "main")))
}

#[test]
fn rock_hides_the_plates_of_those_under_the_ground_but_your_targets() {
    let (_dir, ground) = flat();
    let top = ground.height_at(100.0, 100.0).unwrap().unwrap();
    let mut scene = Scene::default();
    let unit = |id, y| Character {
        id,
        at: [130.0, y, 100.0],
        ..Default::default()
    };
    scene.you = Some(Character {
        id: 1,
        target: 4,
        ..unit(1, top)
    });
    for c in [unit(2, top), unit(3, top - 40.0), unit(4, top - 40.0)] {
        scene.near.insert(c.id, c);
    }
    let mut sight = PlateSight::default();
    sight.look(&ground, &scene, [100.0, top + 20.0, 100.0], 0.0);
    assert_eq!(
        sight.hidden().iter().copied().collect::<Vec<_>>(),
        vec![3],
        "the one on the ground and your target show"
    );

    // It looks again only a few times a second.
    scene.near.get_mut(&3).unwrap().at[1] = top;
    sight.look(&ground, &scene, [100.0, top + 20.0, 100.0], 0.1);
    assert!(sight.hidden().contains(&3));
    sight.look(&ground, &scene, [100.0, top + 20.0, 100.0], 0.5);
    assert!(sight.hidden().is_empty(), "it's come up");
}
