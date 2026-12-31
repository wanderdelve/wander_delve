use egui_kittest::kittest::Queryable;

use egui::accesskit::Role;
use egui_kittest::{Harness, Node};

use crate::App;
use crate::play_screen_tests::{FakeWorlds, harness, world};
use crate::testing::{click, disabled, settle, wait_for, wait_for_enabled};

/// The card to pick something by.
fn card<'h>(harness: &'h Harness<'_, App>, name: &'h str) -> Node<'h> {
    harness.get_by_role_and_label(Role::Button, name)
}
use crate::worlds::{ClassChoice, OriginChoice, WorldDetails};

fn class(id: &str, name: &str) -> ClassChoice {
    ClassChoice {
        id: id.into(),
        name: name.into(),
        description: format!("All about {name}s."),
        specializations: Default::default(),
    }
}

fn origin(id: &str, name: &str, classes: &[&str]) -> OriginChoice {
    OriginChoice {
        id: id.into(),
        name: name.into(),
        description: format!("All about {name}s."),
        body: "humanoid".into(),
        look: Default::default(),
        classes: classes.iter().map(|c| c.to_string()).collect(),
    }
}

fn two_origins() -> FakeWorlds {
    FakeWorlds {
        worlds: vec![world("ember", "Emberwake")],
        details: WorldDetails {
            origins: vec![
                origin(
                    "stock-gameplay:human",
                    "Human",
                    &["stock-gameplay:warrior", "stock-gameplay:mage"],
                ),
                origin("stock-gameplay:elf", "Elf", &["stock-gameplay:mage"]),
            ],
            classes: vec![
                class("stock-gameplay:warrior", "Knight"),
                class("stock-gameplay:mage", "Cleric"),
            ],
        },
        ..Default::default()
    }
}

#[test]
fn a_character_is_made_by_origin_then_class_then_look() {
    let mut harness = harness(two_origins());
    wait_for(&mut harness, "Emberwake");
    click(&mut harness, "Emberwake");
    wait_for_enabled(&mut harness, "New character");
    click(&mut harness, "New character");
    assert!(harness.query_by_label("1. Origin").is_some());

    card(&harness, "Elf").click();
    settle(&mut harness);
    assert!(harness.query_by_label("2. Class").is_some());
    assert!(harness.query_by_role_and_label(Role::Button, "Cleric").is_some());
    assert!(harness.query_by_role_and_label(Role::Button, "Knight").is_none());

    card(&harness, "Cleric").click();
    settle(&mut harness);
    assert!(harness.query_by_label("Elf Cleric").is_some());
    assert!(harness.query_by_role_and_label(Role::Slider, "Height").is_some());
    assert!(disabled(&harness, "Create"));
    click(&mut harness, "Randomize");

    // Back goes a step at a time, to pick another class.
    harness.get_by_label("‹ Back").click();
    settle(&mut harness);
    assert!(harness.query_by_label("2. Class").is_some());
    harness.get_by_label("‹ Back").click();
    settle(&mut harness);
    card(&harness, "Human").click();
    settle(&mut harness);
    assert!(harness.query_by_role_and_label(Role::Button, "Knight").is_some());
}

/// Picks Elf, then Cleric, reaching the Look step, with the test person models installed to draw
/// the character from.
fn to_the_look_step() -> Harness<'static, App> {
    let mut shared = crate::testing::fileless();
    shared.folders = crate::Folders::at(tempfile::tempdir().unwrap().keep());
    std::fs::create_dir_all(shared.folders.packages()).unwrap();
    wanderdelve_source::testing::install_stock_models(&shared.folders.packages());
    shared.worlds = std::sync::Arc::new(two_origins());
    let mut harness = crate::testing::harness(App::new(crate::screens::play::PlayScreen::default(), shared));
    wait_for(&mut harness, "Emberwake");
    click(&mut harness, "Emberwake");
    wait_for_enabled(&mut harness, "New character");
    click(&mut harness, "New character");
    card(&harness, "Elf").click();
    settle(&mut harness);
    card(&harness, "Cleric").click();
    settle(&mut harness);
    harness
}

#[test]
fn the_look_step_asks_for_the_character_drawn_alone() {
    let mut harness = to_the_look_step();
    let view = harness
        .state_mut()
        .shared_mut()
        .view
        .take()
        .expect("a view asked for");
    assert!(view.ground.is_none(), "no ground under it");
    let figures = view.figures.expect("figures");
    let figures = figures.lock().unwrap();
    assert_eq!(figures.len(), 1, "the one character");
    assert_eq!(figures[0].foot, [0.0; 3]);
    // Turned toward the camera, which sees all of it.
    let camera = view.camera;
    let middle = glam::Vec3::from(figures[0].middle);
    let seen = camera.to_screen(middle).expect("in front of the camera");
    assert!(seen.x.abs() < 0.2 && seen.y.abs() < 0.5, "{seen:?}");
}

#[test]
fn the_preview_camera_fits_the_whole_character() {
    use crate::screens::new_character::camera_on;
    for tall in [3.0, 6.0, 7.5] {
        let camera = camera_on(tall, 360.0 / 380.0);
        let head = camera.to_screen(glam::Vec3::new(0.0, tall, 0.0)).unwrap();
        let feet = camera.to_screen(glam::Vec3::ZERO).unwrap();
        assert!(head.y < 0.95 && head.y > 0.7, "{tall} ft: head at {head:?}");
        assert!(feet.y > -0.95 && feet.y < -0.7, "{tall} ft: feet at {feet:?}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn the_look_step_draws_the_character() {
    let mut harness = to_the_look_step();
    let view = harness.state_mut().shared_mut().view.take().unwrap();
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    renderer.sky = view.sky;
    renderer.figures = view.figures;
    renderer.settle(&gpu, &view.camera);
    let picture = wanderdelve_render::Offscreen::new(&gpu, view.size.0, view.size.1);
    renderer.draw(&gpu, &view.camera, &picture.view(), view.size);
    let image = picture.read(&gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        image.save(path).unwrap();
    }
    // The character stands in the middle, against the sky at the edge.
    let (w, h) = view.size;
    assert_ne!(image.get_pixel(w / 2, h / 2).0, image.get_pixel(2, h / 2).0);
}
