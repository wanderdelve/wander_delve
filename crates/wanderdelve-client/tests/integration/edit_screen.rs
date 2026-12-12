//! The editor's view drawn on the GPU: its terrain, and the terrain again as it's changed.

use egui_kittest::kittest::Queryable;
use wanderdelve_client::App;
use wanderdelve_client::screens::edit::EditScreen;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::testing::{self, fileless};
use wanderdelve_edit::Editing;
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
    renderer.shapes = view.shapes.clone();
    renderer.sky = view.sky;
    renderer.fogged = view.fogged;
    renderer.settle(gpu, &view.camera);
    let picture = wanderdelve_render::Offscreen::new(gpu, view.size.0, view.size.1);
    renderer.draw(gpu, &view.camera, &picture.view(), view.size);
    picture.read(gpu)
}

#[test]
#[ignore = "needs a GPU"]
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

/// Where you stand in play, as the world's view says.
fn where_you_are(harness: &egui_kittest::Harness<'static, App>) -> Option<[f64; 3]> {
    use egui_kittest::kittest::{NodeT, Queryable};
    let view = harness.query_by_label("World view")?;
    let label = view.accesskit_node().value()?;
    let parts: Vec<f64> = label
        .split(", ")
        .map(|part| part.split(' ').nth(1).unwrap().parse().unwrap())
        .collect();
    Some([parts[0], parts[1], parts[2]])
}

#[test]
fn play_test_saves_the_land_and_plays_it_standing_under_the_camera() {
    use egui_kittest::kittest::Queryable;
    let (data, shared) = testing::fresh();
    let installed = wanderdelve_game::installed::Packages::new(shared.folders.packages());
    for release in testing::asset_releases() {
        installed.install(&release.bytes, None).unwrap();
    }
    let source = tempfile::tempdir().unwrap();
    copy(&wanderdelve_source::testing::fixture_path(), source.path());
    let mut editing = Editing::open(source.path(), Some("main")).unwrap();
    let [west, north, ..] = editing.terrain().bounds().expect("its ground");
    let corner = ((west / 8.0) as i64 + 3, (north / 8.0) as i64 + 3);
    editing.set_height(corner, 999);

    let mut app = App::new(Start::default(), shared);
    app.open(EditScreen::of(editing));
    let mut harness = testing::harness(app);
    harness.run();
    let camera = harness
        .state()
        .shared()
        .view
        .as_ref()
        .expect("the editor's view")
        .camera
        .at;
    // The next screen spins while it starts, so this runs a frame, not till still.
    harness.get_by_label("Save and play-test").click();
    harness.step();
    let read = Package::read(source.path()).unwrap();
    assert_eq!(
        read.lands["main"].ground.height(corner.0, corner.1),
        Some(999),
        "saved first"
    );

    let began = std::time::Instant::now();
    let at = loop {
        assert!(began.elapsed() < testing::WAIT, "never entered the play-test");
        if let Some(at) = where_you_are(&harness) {
            break at;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        harness.step();
    };
    assert!(
        (at[0] - f64::from(camera.x)).abs() < 1.0,
        "{at:?} under {camera:?}"
    );
    assert!(
        (at[2] - f64::from(camera.z)).abs() < 1.0,
        "{at:?} under {camera:?}"
    );
    assert!(harness.query_by_label("Save and play-test").is_none());
    drop(data);
}

/// Copies folder `from` into `to`, whole.
fn copy(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn the_editor_draws_the_brush_and_ground_too_steep_to_walk_in_red() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();

    let mut editing = Editing::open(dir.path(), None).unwrap();
    // A steep-sided knoll ahead of the camera, and a gentle hill beside it.
    let knoll = wanderdelve_edit::ops::Op::Raise {
        at: [2048.0, 3000.0],
        radius: 120.0,
        height: 200.0,
    };
    let hill = wanderdelve_edit::ops::Op::Raise {
        at: [2400.0, 3000.0],
        radius: 200.0,
        height: 40.0,
    };
    editing.apply(&knoll).unwrap();
    editing.apply(&hill).unwrap();
    editing.end_stroke();
    let mut app = App::new(Start::default(), fileless());
    app.open(EditScreen::of(editing));
    let mut harness = testing::harness(app);
    harness.run();
    let size = testing::SIZE;
    harness.event(egui::Event::PointerMoved(egui::pos2(size.x * 0.35, size.y * 0.7)));
    harness.run();
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    let picture = draw(&mut harness, &mut renderer, &gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        picture.save(format!("{path}-brush.png")).unwrap();
    }
    harness.get_by_label("Show ground too steep to walk").click();
    harness.run();
    harness.event(egui::Event::PointerMoved(egui::pos2(size.x * 0.35, size.y * 0.7)));
    harness.run();
    let plain = draw(&mut harness, &mut renderer, &gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        plain.save(format!("{path}-plain.png")).unwrap();
    }
    // Fogged, as far off as it is, but redder with the overlay than without it.
    let red = picture
        .pixels()
        .zip(plain.pixels())
        .filter(|(on, off)| i16::from(on[0]) > i16::from(off[0]) + 15 && on[1] <= off[1])
        .count();
    assert!(red > 500, "the knoll's steep sides show red: {red} pixels");
    // With the cursor up on the bar, off the ground, there's no ring.
    harness.event(egui::Event::PointerMoved(egui::pos2(size.x * 0.9, 4.0)));
    harness.run();
    let bare = draw(&mut harness, &mut renderer, &gpu);
    let ring = plain
        .pixels()
        .zip(bare.pixels())
        .filter(|(on, off)| (0..3).all(|k| i16::from(on[k]) > i16::from(off[k]) + 20))
        .count();
    assert!(ring > 100, "the brush's ring: {ring} pixels");
}

#[test]
#[ignore = "needs a GPU"]
fn the_editor_draws_still_water_and_takes_it_away_on_undo() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();

    let mut editing = Editing::open(dir.path(), None).unwrap();
    use wanderdelve_edit::ops::Op;
    editing
        .apply(&Op::Lower {
            at: [2048.0, 3000.0],
            radius: 300.0,
            height: 40.0,
        })
        .unwrap();
    editing.end_stroke();
    let fill = Op::Fill {
        at: [2048.0, 3000.0],
        level: 5.0,
        kind: wanderdelve_edit::water::Kind::Lake,
    };
    editing.apply(&fill).unwrap();
    editing.end_stroke();
    let mut app = App::new(Start::default(), fileless());
    app.open(EditScreen::of(editing));
    let mut harness = testing::harness(app);
    harness.run();
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    let wet = draw(&mut harness, &mut renderer, &gpu);
    harness.get_by_label("Undo (Ctrl+Z)").click();
    harness.run();
    let dry = draw(&mut harness, &mut renderer, &gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        wet.save(format!("{path}-lake.png")).unwrap();
        dry.save(format!("{path}-dry.png")).unwrap();
    }
    let bluer = wet
        .pixels()
        .zip(dry.pixels())
        .filter(|(w, d)| i16::from(w[2]) > i16::from(d[2]) + 20)
        .count();
    assert!(bluer > 2000, "the lake shows: {bluer} pixels bluer");
}

/// A click of the left button at `at`, held a few frames.
fn click_at(harness: &mut egui_kittest::Harness<'static, App>, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    harness.event(egui::Event::PointerMoved(at));
    harness.run_steps(2);
    harness.event(button(true));
    harness.run_steps(3);
    harness.event(button(false));
    harness.run_steps(2);
}

#[test]
#[ignore = "needs a GPU"]
fn the_editor_raises_a_ridge_from_clicks_and_draws_its_handles() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();

    let mut app = App::new(Start::default(), fileless());
    app.open(EditScreen::open(dir.path(), None));
    let mut harness = testing::harness(app);
    testing::wait_for(&mut harness, "Edit hills · main");
    harness.run();
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    let flat = draw(&mut harness, &mut renderer, &gpu);

    testing::click(&mut harness, "Ridge");
    let under = harness
        .get_by_label(wanderdelve_client::screens::edit::HINT)
        .rect()
        .bottom();
    let middle = egui::pos2(testing::SIZE.x / 2.0, (under + testing::SIZE.y) / 2.0 + 60.0);
    for d in [
        egui::vec2(-260.0, 40.0),
        egui::vec2(-90.0, -10.0),
        egui::vec2(90.0, 0.0),
        egui::vec2(260.0, 50.0),
    ] {
        click_at(&mut harness, middle + d);
    }
    harness.key_press(egui::Key::Escape);
    harness.run();
    let ridged = draw(&mut harness, &mut renderer, &gpu);
    // Click a crest where the screen draws it, nearest the middle, to add a point there and
    // select it, showing its handles.
    let screen = harness.render().expect("the GPU draws the screen");
    let scale = screen.width() as f32 / testing::SIZE.x;
    let on_crest = screen
        .enumerate_pixels()
        .filter(|(_, _, p)| p[0] > 245 && (220..=240).contains(&p[1]) && (150..=170).contains(&p[2]))
        .map(|(x, y, _)| egui::pos2(x as f32 / scale, y as f32 / scale))
        .min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)))
        .expect("the crests drawn");
    click_at(&mut harness, on_crest);
    let selected = harness.render().expect("the GPU draws the screen");
    let handles = selected
        .pixels()
        .filter(|p| p[0] > 245 && (200..=215).contains(&p[1]) && p[2] < 60)
        .count();
    assert!(handles > 50, "the side handles show: {handles} pixels");
    let changed = flat
        .pixels()
        .zip(ridged.pixels())
        .filter(|(a, b)| a.0 != b.0)
        .count();
    assert!(changed > 5000, "the ridge shows: {changed} pixels changed");
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        ridged.save(format!("{path}-ridge.png")).unwrap();
        selected.save(format!("{path}-ridge-screen.png")).unwrap();
    }
}

/// The editor's view of a flat Land, with a big walled barn placed ahead of the camera when asked.
fn barn_view(
    build: Option<fn(&mut Editing)>,
    renderer: &mut wanderdelve_render::Renderer,
    gpu: &wanderdelve_render::Gpu,
) -> image::RgbaImage {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let ring = [[0, 0], [160, 0], [160, 100], [0, 100]];
    let walls: Vec<_> = (0..4)
        .map(|k| serde_json::json!({"from": ring[k], "to": ring[(k + 1) % 4]}))
        .collect();
    let structure = serde_json::json!({
        "id": "barn0001", "version": 1, "name": "Barn", "ground": "ground",
        "floors": [{"id": "ground", "y": 0, "height": 40, "areas": [ring], "walls": walls}],
        "roofs": [{"outline": ring, "y": 40, "style": "gable", "pitch": 40, "overhang": 2, "ridge": 0}]
    });
    let serde_json::Value::Object(record) = structure else {
        unreachable!()
    };
    package.records.insert("structures", "barn0001", record).unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    if let Some(build) = build {
        build(&mut editing);
        editing.end_stroke();
    }
    let mut app = App::new(Start::default(), fileless());
    app.open(EditScreen::of(editing));
    let mut harness = testing::harness(app);
    harness.run();
    draw(&mut harness, renderer, gpu)
}

#[test]
#[ignore = "needs a GPU"]
fn the_editor_draws_the_structures_placed() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    let bare = barn_view(None, &mut renderer, &gpu);
    let barn: fn(&mut Editing) = |e| {
        e.place_structure("barn0001", &[1970.0, 2900.0], 0.0).unwrap();
    };
    let built = barn_view(Some(barn), &mut renderer, &gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        built.save(format!("{path}-barn.png")).unwrap();
    }
    let changed = built
        .pixels()
        .zip(bare.pixels())
        .filter(|(a, b)| (0..3).any(|k| i16::from(a[k]).abs_diff(i16::from(b[k])) > 20))
        .count();
    assert!(changed > 2000, "the barn: {changed} pixels");
}

#[test]
#[ignore = "needs a GPU"]
fn the_editor_draws_the_slabs_drawn() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    let bare = barn_view(None, &mut renderer, &gpu);
    let room: fn(&mut Editing) = |e| {
        let roof = wanderdelve_edit::slab_shapes::Roof {
            style: "gable".into(),
            pitch: 35.0,
            overhang: 2.0,
            ridge: None,
            rising: None,
        };
        let draw = wanderdelve_edit::slabs::Draw::Room {
            a: [1970.0, 10.0, 2900.0],
            b: [2130.0, 10.0, 3000.0],
            yaw: 0.0,
            height: 20.0,
            roof: Some(roof),
        };
        let stuff = wanderdelve_edit::slab_shapes::Stuff {
            thickness: 1.0,
            surface: serde_json::json!("brick"),
        };
        e.draw_slabs(&draw, &stuff, false).unwrap();
    };
    let built = barn_view(Some(room), &mut renderer, &gpu);
    if let Ok(path) = std::env::var("WANDERDELVE_SHOT") {
        built.save(format!("{path}-room.png")).unwrap();
    }
    let changed = built
        .pixels()
        .zip(bare.pixels())
        .filter(|(a, b)| (0..3).any(|k| i16::from(a[k]).abs_diff(i16::from(b[k])) > 20))
        .count();
    assert!(changed > 1000, "the room: {changed} pixels");
}
