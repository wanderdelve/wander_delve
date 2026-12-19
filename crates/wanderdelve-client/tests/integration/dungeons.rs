//! The whole app going into a dungeon by its portal and coming out again.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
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

#[test]
fn a_portal_that_wont_have_you_stops_you_at_its_surface_and_an_alert_says_why() {
    let (data, shared) = testing::fresh();
    let mut package = wanderdelve_source::testing::dungeon_world();
    let cellar = package
        .dungeons
        .get_mut(wanderdelve_source::testing::DUNGEON)
        .unwrap();
    cellar
        .settings
        .insert("levels".into(), serde_json::json!([15, 20]));
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let start = Box::new(move || Host::play_test(world, "main", [116.0, 10.0, 140.0]));
    let mut app = App::new(Start::default(), shared);
    app.open(PlayingScreen::hosted("Bare", Host::tester(), start));
    let mut harness = testing::harness(app);
    let began = Instant::now();
    let why = "You need to be level 15 to enter The Cellar.";
    harness.key_down(egui::Key::S);
    let said = |harness: &Harness<'static, App>| harness.query_all_by_label_contains(why).count();
    while said(&harness) < 2 {
        assert!(
            began.elapsed() < testing::WAIT,
            "never told why in the alert and the log"
        );
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    // Still pushing at it says no more. The alert may fade meanwhile.
    for _ in 0..40 {
        harness.step();
        assert!(said(&harness) <= 2, "once in the alert and once in the log");
        std::thread::sleep(Duration::from_millis(5));
    }
    let view = harness.state().shared().view.as_ref().unwrap();
    assert_eq!(view.sight_ft, None, "still outside");
    drop(data);
}

#[test]
fn play_testing_a_dungeon_starts_you_in_a_copy_of_it_that_you_can_walk_out_of_and_back_into() {
    let (data, shared) = testing::fresh();
    let mut package = wanderdelve_source::testing::dungeon_world();
    let cellar = package
        .dungeons
        .get_mut(wanderdelve_source::testing::DUNGEON)
        .unwrap();
    cellar
        .settings
        .insert("levels".into(), serde_json::json!([15, 20]));
    // One without a class counts as level 1, and couldn't come back in.
    let class = serde_json::json!({"id": "frst0001", "name": "Frost", "primaryStats": ["intellect"],
        "resources": [{"key": "mana", "kind": "mana"}], "abilities": []});
    let class = class.as_object().unwrap().clone();
    package.records.insert("classes", "frst0001", class).unwrap();
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let place = wanderdelve_world::dungeons::ground_name(wanderdelve_source::testing::DUNGEON);
    let start = Box::new(move || Host::play_test(world, &place, [116.0, 10.0, 126.0]));
    let mut app = App::new(Start::default(), shared);
    app.open(PlayingScreen::hosted("Bare", Host::tester(), start));
    let mut harness = testing::harness(app);
    let began = Instant::now();
    while harness.state().shared().view.is_none() {
        assert!(began.elapsed() < testing::WAIT, "never entered the dungeon");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        harness.state().shared().view.as_ref().unwrap().sight_ft,
        Some(300.0)
    );
    // Facing the portal, out by it and, backwards, in again: it's at the level the dungeon needs.
    walk_till_seeing(&mut harness, egui::Key::W, None);
    walk_till_seeing(&mut harness, egui::Key::S, Some(300.0));
    drop(data);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the portals over"]
fn pictures_of_a_portal_in_every_pattern() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    let mut package = wanderdelve_source::testing::dungeon_world();
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
    let source = std::sync::Arc::new(wanderdelve_world::source::Source::package(set, "bare").unwrap());
    let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
    let cellar = &dungeons[wanderdelve_source::testing::DUNGEON];
    for (name, key, inside, at, heading) in [
        ("outside", "main", None, [121.0, 16.0, 156.0], 195.0),
        ("inside", "cellar~1", Some(cellar), [112.0, 16.0, 108.0], 10.0),
    ] {
        let ground = wanderdelve_ground::Ground::of_place(source.clone(), &dungeons, key);
        renderer.ground = Some(std::sync::Arc::new(ground));
        let mut portals = wanderdelve_client::portals::here(&source, &dungeons, "main", inside);
        wanderdelve_client::portals::pass(&mut portals, 12.3);
        let camera = wanderdelve_render::Camera {
            at: at.into(),
            heading,
            tilt: -3.0,
            fov: 60.0,
            aspect: 1.5,
        };
        renderer.settle(&gpu, &camera);
        for (pattern, called) in wanderdelve_world::dungeons::Pattern::ALL {
            portals[0].pattern = pattern;
            renderer.shapes = Some(std::sync::Arc::new(std::sync::Mutex::new(
                wanderdelve_client::portals::shapes(&portals),
            )));
            let picture = wanderdelve_render::Offscreen::new(&gpu, 960, 640);
            renderer.draw(&gpu, &camera, &picture.view(), (960, 640));
            let file = testing::pictures_dir().join(format!("portal-{name}-{called}.png"));
            picture.read(&gpu).save(file).unwrap();
        }
        portals[0].pattern = Default::default();
        portals[0].shut = Some("It's full.".into());
        wanderdelve_client::portals::pass(&mut portals, 10.0);
        renderer.shapes = Some(std::sync::Arc::new(std::sync::Mutex::new(
            wanderdelve_client::portals::shapes(&portals),
        )));
        let picture = wanderdelve_render::Offscreen::new(&gpu, 960, 640);
        renderer.draw(&gpu, &camera, &picture.view(), (960, 640));
        let file = testing::pictures_dir().join(format!("portal-{name}-shut.png"));
        picture.read(&gpu).save(file).unwrap();
    }
}
