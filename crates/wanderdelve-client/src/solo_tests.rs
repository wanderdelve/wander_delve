use std::time::{Duration, Instant};

use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

use crate::net::{Heard, Login};
use crate::scene::Scene;
use crate::solo::Host;
use crate::worlds_tests::zip_world;

#[test]
fn the_app_runs_a_world_and_stopping_it_saves() {
    let dir = tempfile::tempdir().unwrap();
    let world = zip_world(dir.path(), "fixture", &[]);
    let saves = dir.path().join("fixture.sqlite");
    Saves::open(&saves)
        .unwrap()
        .import_characters(&[Character {
            id: 1,
            name: "Ada".into(),
            origin: Some("stock/human".into()),
            ..Default::default()
        }])
        .unwrap();

    let host = Host::start(&world, &saves).unwrap();
    assert_eq!(host.world().name, "Fixture");
    let mut ada = host.connect(&Login::Named("Ada".into()), || {});
    let mut scene = Scene::default();
    let deadline = Instant::now() + Duration::from_secs(5);
    while scene.you.is_none() {
        assert!(Instant::now() < deadline, "never welcomed");
        for heard in ada.heard() {
            match heard {
                Heard::Message(m) => scene.hear(&m),
                Heard::Closed(why) => panic!("closed: {why}"),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(ada);
    drop(host);
    let ada = Saves::open(&saves).unwrap().character(1).unwrap().unwrap();
    // She never moved, so what's saved is her health and the time she was last seen.
    assert!(ada.kept.is_some());
}
