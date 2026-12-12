//! The editor's view drawn on the GPU: its terrain, and the terrain again as it's changed.

use wanderdelve_client::App;
use wanderdelve_client::editor::Editing;
use wanderdelve_client::screens::edit::EditScreen;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::testing::{self, fileless};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

/// Draws the view the editor asked for, settled, and gives the picture.
fn draw(
    harness: &mut egui_kittest::Harness<'static, App>,
    renderer: &mut wanderdelve_render::Renderer,
    gpu: &wanderdelve_render::Gpu,
) -> image::RgbaImage {
    harness.run();
    let view = harness
        .state_mut()
        .shared_mut()
        .view
        .take()
        .expect("a view asked for");
    renderer.ground = view.ground.clone();
    renderer.sky = view.sky;
    renderer.settle(gpu, &view.camera);
    let picture = wanderdelve_render::Offscreen::new(gpu, view.size.0, view.size.1);
    renderer.draw(gpu, &view.camera, &picture.view(), view.size);
    picture.read(gpu)
}

#[test]
fn the_editor_draws_its_terrain_and_draws_it_again_as_it_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();

    let mut editing = Editing::open(dir.path(), None).unwrap();
    let terrain = editing.terrain().clone();
    let mut app = App::new(Start::default(), fileless());
    // A hill comes up under the middle of the view, after the first picture.
    let hill: Vec<_> = (230..=282)
        .flat_map(|gx| (300..=352).map(move |gz| (gx, gz)))
        .collect();
    app.open(EditScreen::of({
        editing.end_stroke();
        editing
    }));
    let mut harness = testing::harness(app);
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);

    let flat = draw(&mut harness, &mut renderer, &gpu);
    let (w, h) = flat.dimensions();
    assert_ne!(
        flat.get_pixel(w / 2, h - 2).0,
        flat.get_pixel(w / 2, 1).0,
        "ground below the sky"
    );

    terrain.edit(|ground| {
        for &(gx, gz) in &hill {
            ground.set_height(gx, gz, 400 * 4);
        }
        hill.clone()
    });
    let hilly = draw(&mut harness, &mut renderer, &gpu);
    let again = draw(&mut harness, &mut renderer, &gpu);
    assert!(
        hilly == again,
        "the hill was drawn whole the first time, no tile left as it was"
    );
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        flat.save(format!("{path}-flat.png")).unwrap();
        hilly.save(format!("{path}-hill.png")).unwrap();
    }
    let differ = flat.pixels().zip(hilly.pixels()).filter(|(a, b)| a != b).count();
    assert!(
        differ > (w * h / 100) as usize,
        "the hill is drawn: {differ} pixels changed"
    );
}
