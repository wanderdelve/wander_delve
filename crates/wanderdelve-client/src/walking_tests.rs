use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_protocol::messages::Character;
use wanderdelve_world::dungeons::{Color, End};

use crate::portals::Portal;
use crate::walking::Walking;

fn walking_by(shut: Option<&str>) -> Walking {
    let set = wanderdelve_source::testing::fixture_set();
    let source =
        wanderdelve_world::source::Source::package(set, wanderdelve_source::testing::FIXTURE).unwrap();
    let ground = Arc::new(Ground::of(Arc::new(source), "main"));
    let you = Character {
        at: [100.0, 10.0, 60.0],
        ..Default::default()
    };
    let mut walking = Walking::new(ground, &you, "main");
    walking.portals = vec![Portal {
        id: "door".into(),
        shut: shut.map(String::from),
        dormant: false,
        pattern: Default::default(),
        color: Color([0, 0, 0]),
        inward: false,
        clock: 0.0,
        still: 0.0,
        end: End::new([100.0, 10.0, 50.0], 0.0),
        place: "main".into(),
        to: "cellar".into(),
    }];
    walking
}

#[test]
fn a_step_however_long_stops_at_a_portal_s_surface_open_or_shut() {
    for shut in [None, Some("Not yet.")] {
        let mut walking = walking_by(shut);
        walking.walker.at = [100.0, 10.0, 30.0];
        walking.stop_at_portals([100.0, 10.0, 60.0]);
        let at = walking.walker.at;
        assert!((at[2] - 51.05).abs() < 1e-9, "held at its surface: {at:?}");
        let end = &walking.portals[0].end;
        assert!(end.touches([100.0, 10.0, 60.0], at), "which goes into it");
        assert_eq!(walking.refused().as_deref(), shut, "only a shut one says why");
    }
}

#[test]
fn a_dungeon_under_a_sky_has_scenery_round_its_structures_and_one_in_the_dark_none() {
    use wanderdelve_world::dungeons::{Scenery, SkyKind};
    let mut package = wanderdelve_source::testing::dungeon_world();
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
    let source = Arc::new(wanderdelve_world::source::Source::package(set, &package.manifest.slug).unwrap());
    let mut dungeon = wanderdelve_world::dungeons::dungeons_in(&source)
        .into_values()
        .next()
        .unwrap();
    let ground = Arc::new(Ground::of_dungeon(source.clone(), &dungeon).unwrap());
    let land = Walking::new(
        Arc::new(Ground::of(source, "main")),
        &Character::default(),
        "main",
    );
    assert_eq!(land.backdrop(), None, "a Land has its own");
    dungeon.sky.scenery = Scenery::Mountains;
    let mut inside = Walking::new(ground, &Character::default(), &dungeon.id);
    inside.dungeon = Some(dungeon.clone());
    let backdrop = inside.backdrop().expect("a sky over it");
    assert_eq!(backdrop.scenery, Scenery::Mountains);
    assert!(backdrop.inner_ft() > 10.0, "round its structures: {backdrop:?}");
    inside.dungeon.as_mut().unwrap().sky.kind = SkyKind::Black;
    assert_eq!(inside.backdrop(), None, "in the dark");
}
