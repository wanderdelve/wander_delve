use super::*;
use crate::screen::Screen;
use crate::{Shared, testing};
use egui_kittest::{Harness, HarnessBuilder};
use serde_json::json;
use wanderdelve_edit::Editing;
use wanderdelve_source::Package;
use wanderdelve_source::grid::Water;

type Window = Harness<'static, (EditScreen, Shared)>;

/// A river's valley: a hollow from x 400 to 900 ft, then a channel along z 1056 to a drop at x 2048,
/// and a pond 10 ft under it past that.
fn valley(dir: &std::path::Path) -> Editing {
    let installed = dir.join("installed");
    let root = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&root).unwrap();
    let meta = json!({"name": "plunge", "collection": "falls", "tags": ["waterfall", "plunge"],
        "file": "fall.object.json"});
    std::fs::write(root.join("fall.json"), meta.to_string()).unwrap();
    let def = json!({"palette": [{"color": "#9fd0ff"}], "footprint": {"circle": 8.0}, "height": 12,
        "pieces": [{"type": "box", "size": [24, 12, 3], "at": [0, 6, -4], "turn": [0, 0, 0], "color": 0}]});
    std::fs::write(root.join("fall.object.json"), def.to_string()).unwrap();
    let hills = dir.join("hills");
    let mut package = Package::read(&hills).unwrap();
    let ground = &mut package.lands.get_mut("main").unwrap().ground;
    for gz in 0..=512_i64 {
        for gx in 0..=512_i64 {
            // Up gently from the channel's banks, and flat by the pond.
            let off = (gz - 132).abs();
            let height = match gx {
                257.. => 40,
                50..=112 if off <= 30 => 70,
                _ if off <= 4 => 80,
                _ => 120 + (off - 4).min(60) as i32,
            };
            ground.set_height(gx, gz, height);
        }
    }
    for sz in 0..64 {
        for sx in 33..64 {
            let pond = Water {
                kind: 3,
                level: 56,
                wet: u64::MAX,
            };
            ground.set_water(sx, sz, pond);
        }
    }
    package.write(&hills).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    editing
}

fn window(builder: HarnessBuilder<(EditScreen, Shared)>) -> (tempfile::TempDir, Window) {
    let (dir, _) = crate::edit_screen_tests::with_biomes();
    let screen = EditScreen::of(valley(dir.path()));
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (screen, shared): &mut (EditScreen, Shared)| {
            crate::theme::install(ui.ctx());
            screen.ui(ui, shared);
        },
        (screen, testing::fileless()),
    );
    h.run();
    (dir, h)
}

/// Takes up `tool` and lays `points`.
fn lay(h: &mut Window, tool: Tool, points: &[[f64; 2]]) {
    let screen = &mut h.state_mut().0;
    screen.harden();
    screen.brush.pick(tool);
    screen.water.start_over(tool);
    screen.water.shape.points = points.to_vec();
    screen.work_water();
    h.run();
}

const LAKE: [[f64; 2]; 4] = [[390.0, 800.0], [904.0, 800.0], [904.0, 1310.0], [390.0, 1310.0]];
const RIVER: [[f64; 2]; 2] = [[890.0, 1056.0], [2100.0, 1056.0]];

fn water_at(h: &Window, x: f64, z: f64) -> Option<f64> {
    h.state().0.editing.as_ref().unwrap().terrain().water_at(x, z)
}

/// Sets the lake at 25 ft and the river out of it at 24.
fn set_both(h: &mut Window) {
    lay(h, Tool::Lake, &LAKE);
    let screen = &mut h.state_mut().0;
    (screen.water.level, screen.water.level_set) = (25.0, true);
    screen.work_water();
    h.run();
    lay(h, Tool::River, &RIVER);
    let screen = &mut h.state_mut().0;
    (screen.water.level, screen.water.level_set) = (24.0, true);
    screen.work_water();
    h.run();
}

#[test]
fn a_river_leaves_its_lake_and_a_fall_stands_where_it_drops() {
    let (_dir, mut h) = window(Harness::builder());
    set_both(&mut h);
    assert_eq!(water_at(&h, 640.0, 1056.0), Some(25.0), "the lake's kept");
    assert_eq!(water_at(&h, 1500.0, 1056.0), Some(24.0), "along its channel");
    let w = &h.state().0.water;
    assert!(!w.headless && !w.footless && !w.refused, "{}", w.says);
    assert!(w.says.contains("It drops 10 ft to the pond"), "{}", w.says);
    assert_eq!(w.fall_shape.as_deref(), Some("plunge"));
    let fall = w.fall.clone().expect("a fall fits");
    assert_eq!((fall.at[1], fall.scale), (14.0, 0.83));

    testing_click(&mut h, "Place the fall");
    let screen = &mut h.state_mut().0;
    assert_eq!(screen.problem, None);
    assert!(screen.water.shape.is_empty(), "the river's kept");
    let placed = |s: &EditScreen| {
        let terrain = s.editing.as_ref().unwrap().terrain().clone();
        terrain.read_placed(|p| p.all().count())
    };
    assert_eq!(placed(screen), 1);
    screen.editing.as_mut().unwrap().undo();
    assert_eq!(placed(screen), 0, "it undoes alone");
    assert_eq!(
        water_at(&h, 1500.0, 1056.0),
        Some(24.0),
        "and the river's still there"
    );
}

#[test]
fn a_level_set_moves_the_water_and_bad_shapes_say_why() {
    let (_dir, mut h) = window(Harness::builder());
    lay(&mut h, Tool::River, &RIVER);
    let screen = &mut h.state_mut().0;
    (screen.water.level, screen.water.level_set) = (27.0, true);
    screen.work_water();
    h.run();
    assert_eq!(
        water_at(&h, 1500.0, 1056.0),
        Some(27.0),
        "its own water doesn't hold it"
    );
    // A lake over the pond and the ground by it can't stand at another level in the pond's squares.
    let over = [
        [1900.0, 900.0],
        [2300.0, 900.0],
        [2300.0, 1200.0],
        [1900.0, 1200.0],
    ];
    lay(&mut h, Tool::Lake, &over);
    let screen = &mut h.state_mut().0;
    (screen.water.level, screen.water.level_set) = (20.0, true);
    screen.work_water();
    h.run();
    let w = &h.state().0.water;
    assert!(w.refused && w.says.starts_with("It can't: "), "{}", w.says);
    assert_eq!(
        water_at(&h, 2200.0, 1056.0),
        Some(14.0),
        "the pond's left as it was"
    );
}

#[test]
fn shallows_say_when_theres_no_sea_floor_to_raise() {
    let (_dir, mut h) = window(Harness::builder());
    lay(&mut h, Tool::Shallows, &LAKE);
    testing_click(&mut h, "Raise the sea floor");
    let screen = &h.state().0;
    assert_eq!(screen.water.says, "There's no sea floor inside to raise.");
    assert!(!screen.editing.as_ref().unwrap().can_undo());
}

fn testing_click(h: &mut Window, label: &str) {
    use egui_kittest::kittest::Queryable;
    h.get_by_label(label).click();
    h.run();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_water_tools() {
    use wanderdelve_render::{Gpu, Offscreen, Renderer};
    let gpu = Gpu::headless().unwrap();
    let (_dir, mut h) = window(Harness::builder().wgpu());
    set_both(&mut h);
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(2500.0, 520.0, 1750.0), 235.0, -27.0);
    h.run();
    // The world drawn as the window would, and put under what's drawn over it.
    let shot = {
        let view = h.state().1.view.as_ref().unwrap();
        let mut renderer = Renderer::new(&gpu);
        renderer.sky = view.sky;
        renderer.fogged = view.fogged;
        renderer.ground = view.ground.clone();
        renderer.settle(&gpu, &view.camera);
        let shot = Offscreen::new(&gpu, view.size.0, view.size.1);
        renderer.draw(&gpu, &view.camera, &shot.view(), view.size);
        shot.read(&gpu)
    };
    let size = [shot.width() as usize, shot.height() as usize];
    let seen = egui::ColorImage::from_rgba_unmultiplied(size, shot.as_raw());
    let texture = h.ctx.load_texture("world", seen, Default::default());
    h.state_mut().1.view_texture = Some(texture.id());
    h.run();
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir).unwrap();
    h.render().unwrap().save(dir.join("editor-water.png")).unwrap();
}
