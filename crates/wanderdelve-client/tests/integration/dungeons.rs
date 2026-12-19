//! The whole app going into a dungeon by its portal and coming out again.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use wanderdelve_client::App;
use wanderdelve_client::screens::playing::PlayingScreen;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::solo::Host;
use wanderdelve_client::testing;
use wanderdelve_world::World;

/// Runs frames with `key` held until the view is drawn with fog at `sight`, the place's own.
fn walk_till_seeing(harness: &mut Harness<'static, App>, key: egui::Key, sight: Option<f64>) {
    let began = Instant::now();
    harness.key_down(key);
    loop {
        assert!(began.elapsed() < testing::WAIT, "never saw {sight:?} ft");
        harness.step();
        let view = harness.state().shared().view.as_ref();
        if view.is_some_and(|v| v.sight_ft == sight) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.key_up(key);
    harness.step();
}

#[test]
fn walking_into_a_portal_shows_the_dungeon_with_its_own_sight_and_back_out_the_land() {
    let (data, shared) = testing::fresh();
    let mut package = wanderdelve_source::testing::dungeon_world();
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    // Standing in front of the portal, facing away from it.
    let start = Box::new(move || Host::play_test(world, "main", [116.0, 10.0, 140.0]));
    let mut app = App::new(Start::default(), shared);
    app.open(PlayingScreen::hosted("Bare", Host::tester(), start));
    let mut harness = testing::harness(app);

    let began = Instant::now();
    while harness.state().shared().view.is_none() {
        assert!(began.elapsed() < testing::WAIT, "never entered the world");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(harness.state().shared().view.as_ref().unwrap().sight_ft, None);
    // Backwards in, and, facing away from it there too, backwards out.
    walk_till_seeing(&mut harness, egui::Key::S, Some(300.0));
    let inside = harness.state().shared().view.as_ref().unwrap().camera.at;
    assert!(inside.z < 132.0, "in the cellar: {inside:?}");
    walk_till_seeing(&mut harness, egui::Key::S, None);
    drop(data);
}
