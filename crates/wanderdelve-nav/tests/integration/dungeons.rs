//! The test dungeon, walked from its portal: to the goblins in its far room, and not out of its door.

use wanderdelve_ground::Ground;
use wanderdelve_nav::{PATH_FAR_FT, find_path};
use wanderdelve_source::testing;
use wanderdelve_world::World;
use wanderdelve_world::dungeons::Way;

#[test]
fn the_test_dungeon_is_walked_from_its_portal_to_its_far_room_and_not_outside() {
    let mut package = testing::dungeon_world();
    let (_dir, path, set) = testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let dungeon = &world.dungeons[testing::DUNGEON];
    assert_eq!((dungeon.players, dungeon.placed.len()), (1, 3));
    let Way::Portal {
        inside, world: out, ..
    } = &dungeon.ways[0];
    let g = Ground::of_dungeon(world.source.clone(), dungeon).unwrap();
    for mob in &dungeon.placed {
        let to = [mob.at[0], mob.at[1], mob.at[2]];
        let way = find_path(&g, inside.at, to, 0.0, PATH_FAR_FT).unwrap_or_default();
        assert_eq!(way.last(), Some(&to), "no way to {}", mob.id);
        let mut from = inside.at;
        for p in way {
            assert_eq!(g.enters(from, p).unwrap(), None, "{from:?} to {p:?}");
            from = p;
        }
    }
    let way = find_path(&g, inside.at, out.end.at, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_ne!(way.last(), Some(&out.end.at), "a way out on foot");
    assert!(g.enters(inside.at, out.end.at).unwrap().is_some());

    // Its release plays the same.
    let built = wanderdelve_source::release::build(&path).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut paths = vec![built.write_to(dir.path()).unwrap()];
    paths.extend(testing::others());
    let set = wanderdelve_source::PackageSet::open(&paths).unwrap();
    let released = World::read_package(std::sync::Arc::new(set), &package.manifest.slug).unwrap();
    assert_eq!(released.dungeons, world.dungeons);
}

#[test]
fn no_path_goes_out_of_an_instanced_lands_boundary() {
    let mut package = testing::fen_world();
    let fen = package.lands.get_mut(testing::FEN).unwrap();
    fen.settings["instanced"]["boundary"] = serde_json::json!([[50, 50], [250, 50], [250, 250], [50, 250]]);
    let (_dir, _, set) = testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let g = Ground::of_dungeon(world.source.clone(), &world.dungeons[testing::FEN]).unwrap();
    let (inside, near, outside) = ([100.0, 20.0, 100.0], [200.0, 20.0, 100.0], [300.0, 20.0, 100.0]);
    let way = find_path(&g, inside, near, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(way.last(), Some(&near), "a way across it");
    let way = find_path(&g, inside, outside, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_ne!(way.last(), Some(&outside), "a way out of it");
    let knocked = wanderdelve_nav::stopping_at(&g, near, outside, false);
    assert!(knocked[0] < 250.0, "a knockback stops at it: {knocked:?}");
}
