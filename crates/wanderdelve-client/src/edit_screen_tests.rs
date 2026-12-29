use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::App;
use crate::editor::brush::Tool;
use crate::screens::edit::{EditScreen, HINT, PANEL_WIDTH};
use crate::screens::start::Start;
use crate::testing::{self, click, disabled, fileless, wait_for, wait_until_shows};
use wanderdelve_edit::Editing;

/// A package's source folder in a temp dir, with Land `main`, one flat chunk.
fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    dir
}

fn app_with(screen: EditScreen) -> App {
    let mut app = App::new(Start::default(), fileless());
    app.open(screen);
    app
}

/// The package in `dir`, opened in the editor.
fn opened(dir: &tempfile::TempDir) -> egui_kittest::Harness<'static, App> {
    let mut harness = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    wait_for(&mut harness, "Edit hills · main");
    testing::settle(&mut harness);
    harness
}

/// `editing`, shown in the editor.
fn showing(editing: Editing) -> egui_kittest::Harness<'static, App> {
    let mut harness = testing::harness(app_with(EditScreen::of(editing)));
    testing::settle(&mut harness);
    harness
}

#[test]
fn it_opens_a_land_and_draws_its_terrain_over_its_middle() {
    let dir = package();
    let harness = opened(&dir);
    assert!(harness.query_by_label(HINT).is_some());
    assert!(disabled(&harness, "Undo (Ctrl+Z)"));
    assert!(disabled(&harness, "Redo (Ctrl+Shift+Z)"));
    assert!(disabled(&harness, "Save (Ctrl+S)"));
    let view = harness
        .state()
        .shared()
        .view
        .as_ref()
        .expect("a view of the terrain");
    assert!(view.ground.is_some() && view.figures.is_some());
    assert_eq!((view.camera.at.x, view.camera.at.z), (2048.0, 2048.0));
}

#[test]
fn a_folder_that_isnt_a_package_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut harness = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    testing::wait_until_shows(&mut harness, "package.json");
}

#[test]
fn flying_forward_moves_the_camera_the_way_it_heads() {
    let dir = package();
    let mut harness = opened(&dir);
    let before = harness.state().shared().view.as_ref().unwrap().camera.at;
    harness.key_down(egui::Key::W);
    harness.run_steps(5);
    harness.key_up(egui::Key::W);
    testing::settle(&mut harness);
    let after = harness.state().shared().view.as_ref().unwrap().camera.at;
    assert!(after.z > before.z, "{before:?} to {after:?}");
}

#[test]
fn changes_undo_and_save_from_the_bar_and_back_asks_before_leaving_them() {
    let dir = package();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.set_height((10, 10), 80);
    let mut harness = showing(editing);
    wait_for(&mut harness, "Not saved");

    click(&mut harness, "‹ Back");
    wait_for(&mut harness, "Leave without saving?");
    click(&mut harness, "Stay");
    assert!(harness.query_by_label("Leave without saving?").is_none());

    click(&mut harness, "Undo (Ctrl+Z)");
    assert!(!disabled(&harness, "Redo (Ctrl+Shift+Z)"));
    click(&mut harness, "Redo (Ctrl+Shift+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    wait_for(&mut harness, "Saved");
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].ground.height(10, 10), Some(80));

    click(&mut harness, "‹ Back");
    assert!(
        harness.query_by_label("Edit hills · main").is_none(),
        "nothing to save, so it left"
    );
}

#[test]
fn leaving_without_saving_leaves_the_folder_as_it_was() {
    let dir = package();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.set_height((10, 10), 80);
    let mut harness = showing(editing);
    click(&mut harness, "‹ Back");
    wait_for(&mut harness, "Leave without saving?");
    click(&mut harness, "Leave without saving");
    assert!(harness.query_by_label("Edit hills · main").is_none());
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].ground.height(10, 10), Some(40));
}

#[test]
fn escape_closes_a_window_and_never_leaves() {
    let dir = package();
    let mut harness = opened(&dir);
    wait_for(&mut harness, "All ready");
    click(&mut harness, "All ready");
    wait_for(&mut harness, "Not ready");
    for _ in 0..2 {
        harness.key_press(egui::Key::Escape);
        testing::settle(&mut harness);
    }
    assert!(harness.query_by_label("Not ready").is_none(), "it closed");
    assert!(
        harness.query_by_label("Edit hills · main").is_some()
            && harness.query_by_label("Leave without saving?").is_none(),
        "it's still in the editor"
    );
}

/// A press of the left button at `at`, or its release.
fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

/// Holds the left button down at `at` for a few frames.
fn hold(harness: &mut egui_kittest::Harness<'_, App>, at: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(at));
    harness.run_steps(2);
    harness.event(button(at, true));
    harness.run_steps(6);
    harness.event(button(at, false));
    harness.run_steps(4);
}

/// How tall the view is, under the tools.
fn view_height(harness: &egui_kittest::Harness<'_, App>) -> f32 {
    testing::SIZE.y - harness.get_by_label(HINT).rect().bottom()
}

/// The middle of the view, left of the tools.
fn middle(harness: &egui_kittest::Harness<'_, App>) -> egui::Pos2 {
    let under = harness.get_by_label(HINT).rect().bottom();
    let right = testing::SIZE.x - PANEL_WIDTH;
    egui::pos2(right / 2.0, (under + testing::SIZE.y) / 2.0)
}

/// The heights the Land's saved with that aren't its flat 10 ft.
fn shaped(dir: &tempfile::TempDir) -> Vec<i32> {
    let read = Package::read(dir.path()).unwrap();
    let ground = &read.lands["main"].ground;
    (0..=512)
        .flat_map(|j| (0..=512).map(move |i| (i, j)))
        .filter_map(|(i, j)| ground.height(i, j))
        .filter(|&h| h != 40)
        .collect()
}

#[test]
fn holding_a_brush_on_the_ground_shapes_it_as_one_stroke_and_shows_where_it_is() {
    let dir = package();
    let mut harness = opened(&dir);
    assert!(harness.query_by_label(Tool::Raise.tip()).is_some());
    let at = middle(&harness);
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(&mut harness);
    let shapes = harness
        .state()
        .shared()
        .view
        .as_ref()
        .unwrap()
        .shapes
        .clone()
        .unwrap();
    assert_eq!(shapes.lock().unwrap().len(), 1, "the brush's ring");

    hold(&mut harness, at);
    assert!(!disabled(&harness, "Undo (Ctrl+Z)"));
    click(&mut harness, "Save (Ctrl+S)");
    let raised = shaped(&dir);
    assert!(
        !raised.is_empty() && raised.iter().all(|&h| h > 40),
        "{} raised",
        raised.len()
    );

    click(&mut harness, "Lower");
    wait_for(&mut harness, Tool::Lower.tip());
    hold(&mut harness, at);
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    assert_eq!(shaped(&dir), raised, "undo took back the whole stroke");
}

#[test]
fn a_ramp_takes_two_clicks_and_steep_ground_shows_red() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Ramp");
    let at = middle(&harness);
    hold(&mut harness, at);
    wait_for(&mut harness, "Click where the ramp ends");
    let shapes = harness
        .state()
        .shared()
        .view
        .as_ref()
        .unwrap()
        .shapes
        .clone()
        .unwrap();
    assert_eq!(
        shapes.lock().unwrap().len(),
        2,
        "the brush and where the ramp starts"
    );
    hold(&mut harness, at + egui::vec2(0.0, -40.0));
    assert!(harness.query_by_label("Click where the ramp ends").is_none());
    click(&mut harness, "Save (Ctrl+S)");
    assert!(shaped(&dir).is_empty(), "flat ground ramps flat");

    // Raise hard in one spot, with the steep ground asked for, and the overlay shows the steep sides.
    click(&mut harness, "Raise");
    click(&mut harness, "Show too steep to walk");
    let mut editing_steep = false;
    for _ in 0..8 {
        hold(&mut harness, at);
        harness.run_steps(20);
        if shapes.lock().unwrap().len() >= 2 {
            editing_steep = true;
            break;
        }
    }
    assert!(editing_steep, "the overlay over steep ground");
    click(&mut harness, "Show too steep to walk");
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(&mut harness);
    assert_eq!(shapes.lock().unwrap().len(), 1, "the overlay hidden");
}

#[test]
fn steep_ground_shows_only_once_asked_for_whatever_the_tool_and_in_the_next_land_too() {
    use egui_kittest::kittest::NodeT;
    let dir = package();
    let kept = tempfile::tempdir().unwrap();
    let on = |h: &egui_kittest::Harness<App>| {
        let ticked = h
            .get_by_label("Show too steep to walk")
            .accesskit_node()
            .toggled();
        ticked == Some(egui::accesskit::Toggled::True)
    };
    let open = || {
        let folders = crate::folders::Folders::at(kept.path());
        let options = crate::options::Options::load(&folders.options()).options;
        let mut shared = fileless();
        (shared.folders, shared.options) = (folders, options);
        let mut app = App::new(Start::default(), shared);
        app.open(EditScreen::open(dir.path(), None));
        let mut h = testing::harness(app);
        wait_for(&mut h, "Edit hills · main");
        testing::settle(&mut h);
        h
    };
    let mut h = open();
    assert!(!on(&h), "off to start with");
    click(&mut h, "Show too steep to walk");
    for tool in ["Raise", "Object", "Biomes", "Pick"] {
        click(&mut h, tool);
        assert!(on(&h), "as it was left, with {tool}");
    }
    h.state_mut().open(EditScreen::open(dir.path(), None));
    testing::settle(&mut h);
    assert!(on(&h), "in another Land");
    drop(h);
    assert!(on(&open()), "the next time the app runs");
}

#[test]
fn water_fills_from_a_click_at_the_level_set_and_drains_with_another() {
    let dir = package();
    let mut harness = opened(&dir);
    let at = middle(&harness);
    click(&mut harness, "Lower");
    for _ in 0..4 {
        hold(&mut harness, at);
    }
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(&mut harness);
    let node = harness.query_by_label_contains("· ground").unwrap();
    let said = node
        .accesskit_node()
        .label()
        .or(node.accesskit_node().value())
        .unwrap();
    let across: Vec<f64> = said["At ".len()..said.find(" ·").unwrap()]
        .split(", ")
        .map(|v| v.parse().unwrap())
        .collect();
    assert_eq!(across.len(), 2, "where it is on the map, then its height: {said}");

    click(&mut harness, "Fill water");
    wait_for(&mut harness, Tool::Fill.tip());
    // The level starts 10 ft over the ground in the middle of the view: over the flat ground
    // round the hollow, so it would spill; set it just under that ground instead.
    let level = harness.get_by_label("Level ft");
    level.click();
    testing::settle(&mut harness);
    harness.get_by_label("Level ft").type_text("9");
    harness.key_press(egui::Key::Enter);
    testing::settle(&mut harness);
    hold(&mut harness, at);
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label_contains("water 9.0 ft").is_some(),
        "filled"
    );

    click(&mut harness, "Drain water");
    hold(&mut harness, at);
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label_contains("water 9.0 ft").is_none(),
        "drained"
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label_contains("water 9.0 ft").is_some(),
        "the drain undone"
    );
}

/// Whether the screen says `said` of the ground under the pointer at `at`.
fn says_at(harness: &mut egui_kittest::Harness<'_, App>, at: egui::Pos2, said: &str) -> bool {
    harness.event(egui::Event::PointerMoved(at));
    testing::settle(harness);
    harness.query_by_label_contains(said).is_some()
}

#[test]
fn a_lake_fills_its_outline_as_its_laid_stays_once_its_kept_and_dries() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Lower");
    let at = middle(&harness);
    for _ in 0..4 {
        hold(&mut harness, at);
    }
    click(&mut harness, "Lake");
    assert!(disabled(&harness, "Done (Enter)"));
    let at = middle(&harness);
    let round = [[-120.0, -60.0], [120.0, -60.0], [120.0, 60.0], [-120.0, 60.0]];
    for [x, y] in round {
        hold(&mut harness, at + egui::vec2(x, y));
    }
    assert!(says_at(&mut harness, at, "water 9.0 ft"), "a foot under its rim");
    assert!(harness.query_by_label_contains("ft deep at most").is_some());
    click(&mut harness, "Done (Enter)");
    assert!(says_at(&mut harness, at, "water 9.0 ft"), "it's kept");
    assert!(disabled(&harness, "Clear points"));

    for [x, y] in round {
        hold(&mut harness, at + egui::vec2(x, y));
    }
    click(&mut harness, "Dry what's there");
    assert!(!says_at(&mut harness, at, "· water"), "dried");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert!(says_at(&mut harness, at, "water 9.0 ft"), "the drying undone");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert!(!says_at(&mut harness, at, "· water"), "and the lake, whole");
}

#[test]
fn a_river_is_set_along_its_line_warns_of_dry_ends_and_clears() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "River");
    let at = middle(&harness);
    for x in [-150.0, 150.0] {
        hold(&mut harness, at + egui::vec2(x, 0.0));
    }
    assert!(harness.query_by_label_contains("NO WATER AT ITS HEAD").is_some());
    assert!(says_at(&mut harness, at, "· water"), "it runs");
    click(&mut harness, "Dig its bed");
    assert!(harness.query_by_label_contains("Its bed cuts").is_some());
    click(&mut harness, "Clear points");
    assert!(!says_at(&mut harness, at, "· water"));
    assert!(disabled(&harness, "Undo (Ctrl+Z)"), "nothing's left of it");
}

#[test]
fn a_channel_is_dug_pools_scatter_and_water_is_touched_up_each_to_undo() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Channel");
    let at = middle(&harness);
    for x in [-150.0, 150.0] {
        hold(&mut harness, at + egui::vec2(x, 0.0));
    }
    harness.key_press(egui::Key::Enter);
    testing::settle(&mut harness);
    click(&mut harness, "Save (Ctrl+S)");
    let dug = shaped(&dir);
    assert!(!dug.is_empty() && dug.iter().all(|&h| h < 40));
    click(&mut harness, "Undo (Ctrl+Z)");

    click(&mut harness, "Touch up water");
    hold(&mut harness, at);
    testing::settle(&mut harness);
    assert!(harness.query_by_label_contains("Nothing to wet").is_some());
    assert!(disabled(&harness, "Undo (Ctrl+Z)"));

    click(&mut harness, "Pools");
    hold(&mut harness, at);
    click(&mut harness, "Save (Ctrl+S)");
    assert!(!shaped(&dir).is_empty(), "pools are dug");
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    assert!(shaped(&dir).is_empty());
}

#[test]
fn the_ridge_tool_lays_points_by_clicks_raises_a_ridge_and_undoes_it_whole() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Ridge");
    wait_for(&mut harness, "Right-click or Escape to stop");
    let at = middle(&harness);
    for dx in [-80.0, 0.0, 80.0] {
        hold(&mut harness, at + egui::vec2(dx, 0.0));
    }
    assert!(
        !disabled(&harness, "Undo (Ctrl+Z)"),
        "raised as the third point went down"
    );
    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label("Leave without saving?").is_none(),
        "Escape stopped laying points"
    );
    assert!(!disabled(&harness, "Done"));

    click(&mut harness, "Save (Ctrl+S)");
    let raised = shaped(&dir);
    assert!(
        raised.len() > 100 && raised.iter().all(|&h| h > 40),
        "{} raised: {:?}",
        raised.len(),
        raised.iter().filter(|&&h| h < 40).take(20).collect::<Vec<_>>()
    );
    assert!(
        raised.iter().any(|&h| h >= 4 * 100),
        "a peak 100 ft over the ground"
    );
    assert!(disabled(&harness, "Done"), "saving left it as plain ground");

    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    assert!(shaped(&dir).is_empty(), "the ridge undone whole");
}

#[test]
fn erosion_runs_over_points_laid_or_the_whole_land_and_undoes_whole() {
    let dir = package();
    let mut harness = opened(&dir);
    let at = middle(&harness);
    hold(&mut harness, at);
    click(&mut harness, "Save (Ctrl+S)");
    let raised = shaped(&dir);
    assert!(!raised.is_empty());

    click(&mut harness, "Erode");
    wait_for(&mut harness, Tool::Erode.tip());
    assert!(disabled(&harness, "Run"), "no area yet");
    for d in [egui::vec2(-60.0, -40.0), egui::vec2(60.0, -40.0)] {
        hold(&mut harness, at + d);
    }
    assert!(disabled(&harness, "Run"), "two points make no ring");
    hold(&mut harness, at + egui::vec2(0.0, 60.0));
    assert!(!disabled(&harness, "Run"));
    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    assert!(disabled(&harness, "Run"), "Escape took back the last point");
    assert!(harness.query_by_label("Leave without saving?").is_none());

    click(&mut harness, "Whole Land");
    click(&mut harness, "Run");
    assert!(harness.query_by_label("Stop").is_some() || harness.query_by_label("Run").is_some());
    testing::wait_for_enabled(&mut harness, "Run");
    click(&mut harness, "Save (Ctrl+S)");
    let worn = shaped(&dir);
    assert_ne!(worn, raised, "erosion wore the dome");

    click(&mut harness, "Undo (Ctrl+Z)");
    // With the whole Land chosen, Escape leaves the points laid alone: they don't show.
    click(&mut harness, "Whole Land");
    for d in [
        egui::vec2(-60.0, -40.0),
        egui::vec2(60.0, -40.0),
        egui::vec2(0.0, 60.0),
    ] {
        hold(&mut harness, at + d);
    }
    click(&mut harness, "Whole Land");
    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    click(&mut harness, "Whole Land");
    assert!(!disabled(&harness, "Run"), "all three points are there");
    click(&mut harness, "Save (Ctrl+S)");
    assert_eq!(shaped(&dir), raised, "one undo took back the erosion");
}

#[test]
fn the_flow_tool_shows_where_water_runs_and_the_pits_it_fills() {
    let dir = package();
    let mut harness = opened(&dir);
    let at = middle(&harness);
    click(&mut harness, "Lower");
    for _ in 0..4 {
        hold(&mut harness, at);
    }
    click(&mut harness, "Flow");
    wait_for(&mut harness, Tool::Flow.tip());
    testing::wait_until_shows(&mut harness, "1 pits");
    // The pit count shows in the tool's settings and the overlay in the view, each in its own part
    // of a frame, so it waits on the overlay too.
    let red = |h: &egui_kittest::Harness<'_, App>| {
        let shapes = h.state().shared().view.as_ref().and_then(|v| v.shapes.clone());
        shapes.map_or(0, |shapes| {
            shapes
                .lock()
                .unwrap()
                .iter()
                .filter(|s| s.look.color[0] > 0.8 && s.look.color[1] < 0.2 && s.look.color[3] > 0.8)
                .count()
        })
    };
    testing::wait_until(&mut harness, "the pit's red", "showed", |h| red(h) > 0);
    assert_eq!(red(&harness), 1, "the hollow's pit marked");
}

/// Package `hills` needing a package of biomes, `bio`, both in a temp dir, and the folder the
/// biomes are installed in.
pub(crate) fn with_biomes() -> (tempfile::TempDir, std::path::PathBuf) {
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    let root = installed.join("bio");
    std::fs::create_dir_all(root.join("assets/biomes")).unwrap();
    let manifest = json!({"slug": "bio", "name": "Bio", "version": "1.0", "format": 2});
    std::fs::write(root.join("package.json"), manifest.to_string()).unwrap();
    for (id, tags) in [("grass", ["flat", "temperate"]), ("woods", ["woods", "green"])] {
        let meta = json!({"name": id, "file": format!("{id}.biome.json")});
        std::fs::write(root.join(format!("assets/biomes/{id}.json")), meta.to_string()).unwrap();
        let def = json!({"name": id, "tags": tags, "color": "#808080", "ground": {}, "water": null,
            "clutter": [], "subBiomes": []});
        std::fs::write(
            root.join(format!("assets/biomes/{id}.biome.json")),
            def.to_string(),
        )
        .unwrap();
    }
    let mut manifest = Manifest::new("hills", "Hills");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "bio".into(),
            version: Some("1.0".parse().unwrap()),
            hash: None,
        });
    let mut package = Package::new(manifest);
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(&dir.path().join("hills")).unwrap();
    (dir, installed)
}

#[test]
fn the_biome_tool_fills_ground_with_a_biome_and_undoes_it() {
    let (dir, installed) = with_biomes();
    let hills = dir.path().join("hills");
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Biomes");
    wait_for(&mut harness, "Biome");
    harness.get_by_label("Biome").click();
    testing::settle(&mut harness);
    click(&mut harness, "bio:woods");
    click(&mut harness, "Fill");
    wait_for(
        &mut harness,
        "Click to paint over the ground painted as it is there",
    );
    hold(&mut harness, at);
    click(&mut harness, "Save (Ctrl+S)");
    let seeds = |dir: &std::path::Path| {
        let read = Package::read(dir).unwrap();
        let g = &read.lands["main"].ground;
        (g.seed(0, 0), g.seed(63, 63), g.terrain(256, 256))
    };
    let list = std::fs::read_to_string(hills.join("lands/main/biomes.json")).unwrap();
    let list: serde_json::Value = serde_json::from_str(&list).unwrap();
    let place = list["biomes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|n| n == "bio:woods");
    let woods = place.expect("woods listed") as u16 * 16;
    assert_eq!(
        seeds(&hills),
        (Some(woods), Some(woods), Some(woods)),
        "the whole chunk"
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    let (a, _, _) = seeds(&hills);
    assert_eq!(
        a,
        Some(wanderdelve_source::land::UNPAINTED),
        "one undo took it back"
    );
}

#[test]
fn the_climates_tool_adds_and_takes_away_areas_and_shows_the_picks() {
    let (dir, installed) = with_biomes();
    let hills = dir.path().join("hills");
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Climates");
    wait_for(&mut harness, Tool::Climate.tip());
    assert!(disabled(&harness, "Add area"));
    for d in [
        egui::vec2(-60.0, -40.0),
        egui::vec2(60.0, -40.0),
        egui::vec2(0.0, 60.0),
    ] {
        hold(&mut harness, at + d);
    }
    click(&mut harness, "Add area");
    wait_for(&mut harness, "Remove climate1, Cold");
    assert!(disabled(&harness, "Add area"), "the points are cleared");
    click(&mut harness, "Remove climate1, Cold");
    assert!(harness.query_by_label("Remove climate1, Cold").is_none());
    click(&mut harness, "Biomes for each…");
    wait_for(&mut harness, "Biomes for each climate and kind of ground");
    assert!(
        harness.query_by_label("Temperate Flat").is_some(),
        "a list for each climate and kind"
    );
}

#[test]
fn the_paint_tool_paints_a_look_while_held_and_undoes_it() {
    let (dir, installed) = with_biomes();
    let hills = dir.path().join("hills");
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Paint");
    wait_for(&mut harness, Tool::Paint.tip());
    harness.get_by_label("Look").click();
    testing::settle(&mut harness);
    click(&mut harness, "rock");
    hold(&mut harness, at);
    click(&mut harness, "Save (Ctrl+S)");
    let painted = |dir: &std::path::Path| {
        let read = Package::read(dir).unwrap();
        let g = &read.lands["main"].ground;
        (0..64 * 64)
            .filter(|n| !g.paint(n % 64, n / 64).unwrap().is_none())
            .count()
    };
    assert!(painted(&hills) > 0, "painted where it was held");
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    assert_eq!(painted(&hills), 0, "one undo took it back");
}

#[test]
fn the_grow_tool_grows_a_biomes_region_and_regrows_and_undoes_it() {
    use serde_json::json;
    let (dir, installed) = with_biomes();
    let root = installed.join("bio/assets");
    std::fs::create_dir_all(root.join("objects")).unwrap();
    let meta = json!({"name": "fir", "file": "fir.object.json", "collection": "trees", "set": "fir"});
    std::fs::write(root.join("objects/fir.json"), meta.to_string()).unwrap();
    let def = json!({"footprint": {"circle": 2.0}, "height": 20});
    std::fs::write(root.join("objects/fir.object.json"), def.to_string()).unwrap();
    let woods = root.join("biomes/woods.biome.json");
    let mut biome: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&woods).unwrap()).unwrap();
    biome["scatters"] = json!([{"objects": ["bio:trees/fir"], "spacing": 60}]);
    std::fs::write(&woods, biome.to_string()).unwrap();
    let hills = dir.path().join("hills");
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    editing
        .paint_biome(
            &wanderdelve_edit::biomes::paint::Shape::Fill { at: [10.0, 10.0] },
            &Default::default(),
            Some(("bio:woods", false)),
        )
        .unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Grow");
    wait_for(&mut harness, "Click points round the ground, then Grow");
    assert!(disabled(&harness, "Regrow"));
    click(&mut harness, "Biome's region");
    wait_for(&mut harness, "Click a biome to grow over its region");
    hold(&mut harness, at);
    wait_until_shows(&mut harness, "Cleared 0, placed");
    click(&mut harness, "Save (Ctrl+S)");
    let placed = |dir: &std::path::Path| {
        let read = Package::read(dir).unwrap();
        read.lands["main"].placements.all().cloned().collect::<Vec<_>>()
    };
    let first = placed(&hills);
    assert!(first.len() > 1000, "{}", first.len());
    click(&mut harness, "Regrow");
    wait_until_shows(&mut harness, &format!("Cleared {}, placed", first.len()));
    click(&mut harness, "Save (Ctrl+S)");
    assert_ne!(placed(&hills), first, "grown another way");
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    assert!(placed(&hills).is_empty(), "each growing undoes whole");
}

/// Package `hills` needing `bio`, as `with_biomes` makes them, `bio` with a post in its props and
/// a variant set of two firs in its trees, opened with its packages read. Hills has loot tables Box
/// and Sack, and items Bread and Bean Broth.
fn with_objects() -> (tempfile::TempDir, Editing) {
    use serde_json::json;
    let (dir, installed) = with_biomes();
    let root = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&root).unwrap();
    let objects = [
        ("post", json!({"name": "post", "collection": "props"})),
        (
            "fir1",
            json!({"name": "fir 1", "collection": "trees", "set": "fir"}),
        ),
        (
            "fir2",
            json!({"name": "fir 2", "collection": "trees", "set": "fir"}),
        ),
    ];
    for (id, mut meta) in objects {
        meta["file"] = json!(format!("{id}.object.json"));
        std::fs::write(root.join(format!("{id}.json")), meta.to_string()).unwrap();
        let def = json!({"footprint": {"circle": 1.0}, "height": 6});
        std::fs::write(root.join(format!("{id}.object.json")), def.to_string()).unwrap();
    }
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
    let records = [
        ("loot-tables", "box", json!({"id": "box", "name": "Box"})),
        ("loot-tables", "sack", json!({"id": "sack", "name": "Sack"})),
        ("items", "food/bread", json!({"id": "bread", "name": "Bread"})),
        (
            "items",
            "food/broth",
            json!({"id": "broth", "name": "Bean Broth"}),
        ),
    ];
    for (kind, id, record) in records {
        let serde_json::Value::Object(record) = record else {
            unreachable!("an object")
        };
        package.records.insert(kind, id, record).unwrap();
    }
    package.write(&hills).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    (dir, editing)
}

/// What's placed on the Land as it's saved.
fn placed(dir: &std::path::Path) -> Vec<wanderdelve_source::placements::Placement> {
    let read = Package::read(dir).unwrap();
    read.lands["main"].placements.all().cloned().collect()
}

#[test]
fn the_object_tool_places_a_kind_from_the_library_a_click_each_and_undoes_each() {
    let (dir, editing) = with_objects();
    let hills = dir.path().join("hills");
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Object");
    wait_for(&mut harness, "None used yet");
    harness.get_by_label("Turn at random").click();
    click(&mut harness, "Library…");
    click(&mut harness, "bio: props");
    click(&mut harness, "post");
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label("bio: props").is_none(),
        "choosing closes the library"
    );
    hold(&mut harness, at);
    hold(&mut harness, at + egui::vec2(40.0, 0.0));
    click(&mut harness, "Save (Ctrl+S)");
    let posts = placed(&hills);
    assert_eq!(posts.len(), 2);
    assert!(
        posts
            .iter()
            .all(|p| p.kind == "bio:post" && p.by_hand && p.scale == 1.0)
    );
    assert!(harness.query_by_label("None used yet").is_none());
    assert!(harness.query_by_label("post").is_some(), "in the strip");
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Save (Ctrl+S)");
    assert_eq!(placed(&hills).len(), 1, "each placing undoes alone");
}

#[test]
fn a_variant_set_places_another_of_its_variants_after_each_at_the_size_the_keys_set() {
    let (dir, editing) = with_objects();
    let hills = dir.path().join("hills");
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Object");
    click(&mut harness, "Library…");
    click(&mut harness, "bio: trees");
    click(&mut harness, "fir");
    harness.key_press(egui::Key::CloseBracket);
    for n in 0..4 {
        hold(&mut harness, at + egui::vec2(30.0 * n as f32, 0.0));
    }
    click(&mut harness, "Save (Ctrl+S)");
    let kinds: Vec<String> = placed(&hills).into_iter().map(|p| p.kind).collect();
    assert_eq!(kinds.len(), 4);
    assert!(placed(&hills).iter().all(|p| p.scale == 1.16), "] grows them");
    assert!(kinds.contains(&"bio:fir1".to_string()) && kinds.contains(&"bio:fir2".to_string()));
}

#[test]
fn placing_snaps_to_the_grid_when_its_on() {
    let (dir, editing) = with_objects();
    let hills = dir.path().join("hills");
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Object");
    click(&mut harness, "Library…");
    click(&mut harness, "bio: props");
    click(&mut harness, "post");
    click(&mut harness, "Snap to grid");
    click(&mut harness, "Grid");
    click(&mut harness, "4 ft");
    for n in 0..3 {
        hold(&mut harness, at + egui::vec2(13.0 * n as f32, 7.0 * n as f32));
    }
    click(&mut harness, "Save (Ctrl+S)");
    let posts = placed(&hills);
    assert_eq!(posts.len(), 3);
    for p in posts {
        assert_eq!((p.x() % 4.0, p.z() % 4.0), (0.0, 0.0), "{:?}", p.at);
    }
}

/// Drags with the left button from `from` to `to`, a few steps along the way.
fn drag(harness: &mut egui_kittest::Harness<'_, App>, from: egui::Pos2, to: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(from));
    harness.run_steps(2);
    harness.event(button(from, true));
    harness.run_steps(2);
    for n in 1..=4 {
        harness.event(egui::Event::PointerMoved(from + (to - from) * (n as f32 / 4.0)));
        harness.run_steps(2);
    }
    harness.event(button(to, false));
    harness.run_steps(2);
}

/// The screen with two posts placed by the Object tool, 120 points apart either side of the
/// view's middle, and the Pick tool chosen; and where they are.
fn two_posts() -> (
    tempfile::TempDir,
    egui_kittest::Harness<'static, App>,
    [egui::Pos2; 2],
) {
    two_posts_on(with_objects())
}

fn two_posts_on(
    (dir, editing): (tempfile::TempDir, Editing),
) -> (
    tempfile::TempDir,
    egui_kittest::Harness<'static, App>,
    [egui::Pos2; 2],
) {
    let mut harness = showing(editing);
    let at = middle(&harness);
    let posts = [at - egui::vec2(120.0, 0.0), at + egui::vec2(120.0, 0.0)];
    click(&mut harness, "Object");
    click(&mut harness, "Library…");
    click(&mut harness, "bio: props");
    click(&mut harness, "post");
    for p in posts {
        hold(&mut harness, p);
    }
    click(&mut harness, "Pick");
    (dir, harness, posts)
}

fn saved(
    harness: &mut egui_kittest::Harness<'_, App>,
    dir: &tempfile::TempDir,
) -> Vec<wanderdelve_source::placements::Placement> {
    click(harness, "Save (Ctrl+S)");
    let mut all = placed(&dir.path().join("hills"));
    // Left to right on the screen, which looks north, toward z.
    all.sort_by(|a, b| b.x().total_cmp(&a.x()));
    all
}

#[test]
fn the_pick_tool_turns_raises_and_takes_away_what_a_click_picks_each_to_undo() {
    let (dir, mut harness, posts) = two_posts();
    let before = saved(&mut harness, &dir);
    assert_eq!(before.len(), 2);
    hold(&mut harness, posts[1]);
    harness.key_press(egui::Key::C);
    harness.key_press(egui::Key::ArrowUp);
    harness.key_press(egui::Key::ArrowUp);
    testing::settle(&mut harness);
    let after = saved(&mut harness, &dir);
    assert_eq!(after[0], before[0], "only the one picked");
    assert_eq!(after[1].turn, (before[1].turn + 22.5) % 360.0);
    assert_eq!(after[1].lift, 1.0);
    assert_eq!(after[1].at, before[1].at, "turned about its own middle");
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert_eq!(saved(&mut harness, &dir).len(), 1);
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        saved(&mut harness, &dir)[1].lift,
        1.0,
        "taking it away undoes alone"
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir)[1].lift, 0.5, "each raise undoes alone");
}

#[test]
fn dragging_a_picked_object_moves_it_over_the_ground_as_one_change() {
    let (dir, mut harness, posts) = two_posts();
    let before = saved(&mut harness, &dir);
    drag(&mut harness, posts[0], posts[0] + egui::vec2(0.0, 60.0));
    let after = saved(&mut harness, &dir);
    assert_ne!(after[0].at, before[0].at);
    assert_eq!(after[1], before[1]);
    assert_eq!(after[0].x() % 0.25, 0.0);
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir), before, "the whole drag undoes at once");
}

#[test]
fn a_box_picks_every_object_in_it_and_shift_click_takes_one_back() {
    let (dir, mut harness, posts) = two_posts();
    let corner = egui::vec2(40.0, 40.0);
    drag(&mut harness, posts[0] - corner, posts[1] + corner);
    harness.key_press(egui::Key::ArrowUp);
    testing::settle(&mut harness);
    assert!(
        saved(&mut harness, &dir).iter().all(|p| p.lift == 0.5),
        "both raised"
    );
    harness.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    testing::settle(&mut harness);
    assert!(
        harness.query_by_label("Leave without saving?").is_none(),
        "Escape lets go first"
    );
    drag(&mut harness, posts[0] - corner, posts[1] + corner);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    hold(&mut harness, posts[0]);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    let left = saved(&mut harness, &dir);
    assert_eq!(left.len(), 1, "only the other taken away");
    assert_eq!(left[0].lift, 0.5);
}

#[test]
fn an_arrow_handle_moves_whats_picked_along_it_and_turning_freely_turns_by_64ths() {
    let (dir, mut harness, posts) = two_posts();
    let before = saved(&mut harness, &dir);
    // The left-hand post is clear of the picked window in the top right.
    hold(&mut harness, posts[0]);
    wait_for(&mut harness, "1 picked");
    // East's to the left, the view looking north.
    let arrow = posts[0] - egui::vec2(30.0, 0.0);
    drag(&mut harness, arrow, arrow - egui::vec2(40.0, 0.0));
    let after = saved(&mut harness, &dir);
    assert!(
        after[0].x() > before[0].x(),
        "{:?} to {:?}",
        before[0].at,
        after[0].at
    );
    assert_eq!((after[0].z(), after[0].turn), (before[0].z(), before[0].turn));
    assert_eq!(after[1], before[1]);
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir), before, "the drag undoes whole");
    hold(&mut harness, posts[1]);
    click(&mut harness, "Turn freely");
    harness.key_press(egui::Key::V);
    testing::settle(&mut harness);
    let turned = saved(&mut harness, &dir);
    assert_eq!(turned[1].turn, (before[1].turn - 5.625).rem_euclid(360.0));
}

#[test]
fn what_s_copied_pastes_a_click_each_till_escape() {
    let (dir, mut harness, posts) = two_posts();
    let corner = egui::vec2(40.0, 40.0);
    drag(&mut harness, posts[0] - corner, posts[1] + corner);
    wait_for(&mut harness, "2 picked");
    harness.event(egui::Event::Copy);
    testing::settle(&mut harness);
    harness.event(egui::Event::Paste(String::new()));
    testing::settle(&mut harness);
    wait_for(
        &mut harness,
        "Pasting 2: click to place, C and V turn, Escape stops",
    );
    let at = middle(&harness);
    hold(&mut harness, at + egui::vec2(0.0, 80.0));
    hold(&mut harness, at + egui::vec2(0.0, 140.0));
    let all = saved(&mut harness, &dir);
    assert_eq!(all.len(), 6);
    assert!(all.iter().all(|p| p.by_hand));
    // Each copy's two side by side, as far apart as the first two.
    let mut rows = std::collections::BTreeMap::<i64, Vec<f64>>::new();
    for p in &all {
        rows.entry(p.z().round() as i64).or_default().push(p.x());
    }
    let spreads: Vec<f64> = rows.values().map(|xs| (xs[0] - xs[1]).abs()).collect();
    assert_eq!(spreads.len(), 3, "{rows:?}");
    assert!(
        spreads.iter().all(|s| (s - spreads[0]).abs() < 0.01),
        "{spreads:?}"
    );
    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    assert!(harness.query_by_label("Leave without saving?").is_none());
    wait_for(&mut harness, "Nothing picked");
    hold(&mut harness, at + egui::vec2(0.0, 200.0));
    assert_eq!(saved(&mut harness, &dir).len(), 6, "Escape stopped pasting");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir).len(), 4, "each paste undoes alone");
}

#[test]
fn a_repeating_object_picked_takes_its_segments_to_undo() {
    let (dir, mut harness, posts) = two_posts_on({
        let (dir, _) = with_objects();
        let fence = serde_json::json!({"footprint": {"circle": 1.0}, "height": 6, "step": [4, 0, 0],
            "palette": [{"color": "#806040"}],
            "pieces": [{"type": "box", "size": [4, 3, 0.25], "at": [2, 2, 0], "turn": [0, 0, 0], "repeat": "each"}]});
        let installed = dir.path().join("installed");
        std::fs::write(
            installed.join("bio/assets/objects/post.object.json"),
            fence.to_string(),
        )
        .unwrap();
        let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
        editing.read_biomes(&[installed]).unwrap();
        (dir, editing)
    });
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    harness
        .get_by_role_and_label(egui::accesskit::Role::Slider, "Segments")
        .focus();
    testing::settle(&mut harness);
    harness.key_press(egui::Key::ArrowRight);
    testing::settle(&mut harness);
    let longer = saved(&mut harness, &dir)[1].segments;
    assert!(longer > 1, "{longer}");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir)[1].segments, 1);
}

#[test]
fn an_object_that_doesn_t_repeat_has_no_segments() {
    let (_dir, mut harness, posts) = two_posts();
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    assert!(harness.query_by_label("Segments").is_none());
}

#[test]
fn one_object_picked_tilts_and_spins_clockwise_each_to_undo() {
    let (dir, mut harness, posts) = two_posts();
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    click(&mut harness, "Tilt and spin");
    let nudge = |harness: &mut egui_kittest::Harness<'_, App>, label: &str| {
        harness
            .get_by_role_and_label(egui::accesskit::Role::Slider, label)
            .focus();
        testing::settle(harness);
        harness.key_press(egui::Key::ArrowRight);
        testing::settle(harness);
    };
    nudge(&mut harness, "Tilt");
    let tilt = saved(&mut harness, &dir)[1].tilt;
    assert!(tilt > 0.0, "leaning forward: {tilt}");
    nudge(&mut harness, "Spin");
    let p = saved(&mut harness, &dir)[1].clone();
    assert!(
        p.spin > 180.0 && p.spin < 360.0,
        "a little clockwise, kept counterclockwise: {}",
        p.spin
    );
    assert_eq!(p.tilt, tilt);
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir)[1].spin, 0.0);
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(saved(&mut harness, &dir)[1].tilt, 0.0);
}

#[test]
fn one_object_picked_takes_a_label_text_blocking_and_its_height_each_to_undo() {
    let (dir, mut harness, posts) = two_posts();
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    assert!(
        harness
            .query_by_label("Its kind isn't in any package, so it's drawn as a pink box")
            .is_none()
    );
    harness.get_by_label("Label").click();
    testing::settle(&mut harness);
    harness.get_by_label("Label").type_text("Old sign");
    testing::settle(&mut harness);
    harness.key_press(egui::Key::Tab);
    testing::settle(&mut harness);
    click(&mut harness, "Text to read");
    click(&mut harness, "Text to read, by clicking it");
    harness
        .get_by_label("Text to read, by clicking it")
        .type_text("Road north");
    testing::settle(&mut harness);
    harness.key_press(egui::Key::Tab);
    testing::settle(&mut harness);
    click(&mut harness, "Look");
    click(&mut harness, "wood");
    open_blocks(&mut harness);
    click(&mut harness, "Fully");
    click(&mut harness, "Keep its height");
    let p = saved(&mut harness, &dir)[1].clone();
    let settings = p.settings.clone().unwrap();
    assert_eq!(settings["label"], "Old sign");
    assert_eq!(
        (settings["text"].as_str(), settings["look"].as_str()),
        (Some("Road north"), Some("wood"))
    );
    assert!(p.id.is_some(), "settings give it an id");
    assert_eq!(p.blocking, Some(wanderdelve_source::placements::Blocking::Full));
    assert_eq!(p.y(), Some(10.0), "kept at its height");
    wait_for(&mut harness, &format!("Id {}", p.id.as_ref().unwrap()));
    for _ in 0..3 {
        click(&mut harness, "Undo (Ctrl+Z)");
    }
    let undone = saved(&mut harness, &dir)[1].clone();
    let settings = undone.settings.clone().unwrap();
    assert_eq!(
        (settings["label"].as_str(), settings["text"].as_str()),
        (Some("Old sign"), Some("Road north"))
    );
    assert!(settings.get("look").is_none() && undone.blocking.is_none() && undone.y().is_none());
    click(&mut harness, "Undo (Ctrl+Z)");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert!(
        saved(&mut harness, &dir)[1].settings.is_none(),
        "each run of typing undoes whole"
    );
}

#[test]
fn several_objects_picked_block_together() {
    let (dir, mut harness, posts) = two_posts();
    let corner = egui::vec2(40.0, 40.0);
    drag(&mut harness, posts[0] - corner, posts[1] + corner);
    wait_for(&mut harness, "2 objects picked");
    open_blocks(&mut harness);
    click(&mut harness, "Not at all");
    let all = saved(&mut harness, &dir);
    assert!(
        all.iter()
            .all(|p| p.blocking == Some(wanderdelve_source::placements::Blocking::None))
    );
}

/// Opens the list of what the objects picked block.
fn open_blocks(harness: &mut egui_kittest::Harness<'_, App>) {
    harness
        .get_by_role_and_label(egui::accesskit::Role::ComboBox, "Blocks")
        .scroll_to_me();
    testing::settle(harness);
    harness
        .get_by_role_and_label(egui::accesskit::Role::ComboBox, "Blocks")
        .click();
    testing::settle(harness);
}

/// Types `text` into the field labelled `label`, scrolled to first, then leaves it.
fn type_into(harness: &mut egui_kittest::Harness<'_, App>, label: &str, text: &str) {
    harness.get_by_label(label).scroll_to_me();
    testing::settle(harness);
    harness.get_by_label(label).click();
    testing::settle(harness);
    harness.get_by_label(label).type_text(text);
    testing::settle(harness);
    harness.key_press(egui::Key::Tab);
    testing::settle(harness);
}

#[test]
fn one_object_picked_takes_loot_and_a_secret_keeps_its_loot_to_a_secrets_rules() {
    use serde_json::json;
    let (dir, mut harness, posts) = two_posts();
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    assert!(
        harness.query_by_label("It's a secret").is_none(),
        "nothing to find yet"
    );
    click(&mut harness, "Loot");
    click(&mut harness, "Players can loot it");
    type_into(&mut harness, "Level", "3");
    click(&mut harness, "Add an item");
    wait_for(
        &mut harness,
        "each item needs naming: not kept till it's put right",
    );
    type_into(&mut harness, "Item", "stock-gameplay:bread");
    type_into(&mut harness, "to", "2");
    let p = saved(&mut harness, &dir)[1].clone();
    let loot = &p.settings.as_ref().unwrap()["loot"];
    assert_eq!(
        *loot,
        json!({"table": "stock-gameplay:crate", "level": 3, "items": [{"item": "stock-gameplay:bread", "count": [1, 2]}]})
    );
    click(&mut harness, "It's a secret");
    click(&mut harness, "Counted in its zone");
    let p = saved(&mut harness, &dir)[1].clone();
    let settings = p.settings.unwrap();
    assert_eq!(settings["secret"], "uncounted");
    assert_eq!(
        settings["loot"],
        json!({"refill": "never", "items": [{"item": "stock-gameplay:bread"}]})
    );
    click(&mut harness, "Players can loot it");
    let settings = saved(&mut harness, &dir)[1].settings.clone().unwrap();
    assert!(settings.get("loot").is_none());
    wait_for(&mut harness, "a secret needs loot, text to read or both");
}

/// The Land open with its biomes read, a farm collection of the test cottage in two variants,
/// cott0001 and cott0002, an older version of cott0001, cott0000, 2 ft west of it, and a post.
pub(crate) fn with_structures() -> (tempfile::TempDir, Editing) {
    use serde_json::json;
    let (dir, installed) = with_biomes();
    let hills = dir.path().join("hills");
    let records = hills.join("records");
    std::fs::create_dir_all(records.join("structures")).unwrap();
    std::fs::create_dir_all(records.join("structure-collections")).unwrap();
    std::fs::write(
        records.join("structure-collections/farm0000.json"),
        json!({"id": "farm0000", "name": "farm"}).to_string(),
    )
    .unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for id in ["cott0001", "cott0002"] {
        let mut cottage = file["structures"]["cottage"].clone();
        cottage["id"] = json!(id);
        cottage["collection"] = json!("farm0000");
        cottage["variantSet"] = json!("cottage");
        std::fs::write(records.join(format!("structures/{id}.json")), cottage.to_string()).unwrap();
    }
    let mut older = file["structures"]["cottage"].clone();
    older["id"] = json!("cott0000");
    older["revisionOf"] = json!("cott0001");
    older["revision"] = json!(1);
    older["shift"] = json!([2, 0, 0]);
    std::fs::write(records.join("structures/cott0000.json"), older.to_string()).unwrap();
    let objects = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&objects).unwrap();
    let meta = json!({"name": "post", "collection": "props", "file": "post.object.json"});
    std::fs::write(objects.join("post.json"), meta.to_string()).unwrap();
    let def = json!({"footprint": {"circle": 1.0}, "height": 6});
    std::fs::write(objects.join("post.object.json"), def.to_string()).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    (dir, editing)
}

#[test]
fn the_structure_tool_places_a_structure_from_the_library_and_refuses_overlaps() {
    let (dir, editing) = with_structures();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Structure");
    wait_for(&mut harness, "Choose a structure to place");
    click(&mut harness, "Library…");
    click(&mut harness, "hills: farm");
    click(&mut harness, "cottage");
    wait_for(&mut harness, "Placing cottage");
    harness.key_press(egui::Key::C);
    hold(&mut harness, at);
    let placed = records_saved(&mut harness, &dir, "placed-structures");
    assert_eq!(placed.len(), 1);
    let first = &placed[0];
    assert_eq!(first["turn"], 337.5, "turned by C, as objects turn");
    let anchor =
        |r: &serde_json::Value| -> [f64; 2] { [r["at"][0].as_f64().unwrap(), r["at"][2].as_f64().unwrap()] };
    assert!(anchor(first).iter().all(|v| v % 4.0 == 0.0), "on the grid");
    hold(&mut harness, at + egui::vec2(4.0, 0.0));
    assert!(harness.query_by_label_contains(") would overlap").is_some());
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures").len(),
        1,
        "refused"
    );
    hold(&mut harness, at + egui::vec2(160.0, 0.0));
    let placed = records_saved(&mut harness, &dir, "placed-structures");
    assert_eq!(placed.len(), 2);
    let kinds: std::collections::BTreeSet<&str> =
        placed.iter().map(|r| r["structure"].as_str().unwrap()).collect();
    assert_eq!(kinds.len(), 2, "the variant set takes turns: {kinds:?}");
    assert!(harness.query_by_label("cottage").is_some(), "in the strip");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures").len(),
        1,
        "each one undoes"
    );
}

#[test]
fn the_pick_tool_picks_a_structure_turns_raises_drags_and_takes_it_away_each_to_undo() {
    let (dir, editing) = with_structures();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Structure");
    click(&mut harness, "Library…");
    click(&mut harness, "hills: farm");
    click(&mut harness, "cottage");
    hold(&mut harness, at);
    let placed = records_saved(&mut harness, &dir, "placed-structures");
    let stood = placed[0]["at"].clone();
    click(&mut harness, "Pick");
    // Its floors run east and north of its anchor, so left of and up from it on the screen, a
    // few points across from this high.
    let on_it = at + egui::vec2(-5.0, -2.0);
    hold(&mut harness, on_it);
    wait_for(&mut harness, "1 picked");
    harness.key_press(egui::Key::C);
    harness.key_press(egui::Key::ArrowUp);
    let now = records_saved(&mut harness, &dir, "placed-structures");
    assert_eq!(now[0]["turn"], 337.5, "C turns it as it turns objects");
    assert_eq!(
        now[0]["at"][1].as_f64().unwrap(),
        stood[1].as_f64().unwrap() + 0.5,
        "raised"
    );
    let before = now[0]["at"].clone();
    drag(&mut harness, on_it, on_it + egui::vec2(-60.0, 0.0));
    let dragged = records_saved(&mut harness, &dir, "placed-structures");
    assert!(
        dragged[0]["at"][0].as_f64().unwrap() > before[0].as_f64().unwrap() + 10.0,
        "dragged east: {} from {}",
        dragged[0]["at"],
        before
    );
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert!(records_saved(&mut harness, &dir, "placed-structures").is_empty());
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures")[0]["at"],
        dragged[0]["at"]
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures")[0]["at"],
        before,
        "the drag undoes whole"
    );
}

#[test]
fn a_structure_picked_shows_objects_in_its_walls_and_upgrades_to_its_latest_version() {
    let (dir, mut editing) = with_structures();
    // Where the view's middle meets the ground, as the Structure tool puts it.
    editing
        .place_structure("cott0000", &[2048.0, 3128.0], 0.0)
        .unwrap();
    editing
        .place_object(wanderdelve_source::placements::Placement::new(
            "bio:post", 2048.0, 3140.0,
        ))
        .unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Pick");
    hold(&mut harness, at + egui::vec2(-5.0, -2.0));
    wait_for(&mut harness, "Picked structure");
    assert!(
        harness
            .query_by_label("On an older version of its structure")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("An object pokes into its walls")
            .is_some()
    );
    click(&mut harness, "Upgrade");
    let up = records_saved(&mut harness, &dir, "placed-structures");
    assert_eq!(up[0]["structure"], "cott0001");
    assert_eq!(up[0]["at"][0], 2050.0, "moved by its shift");
    assert!(
        harness
            .query_by_label("On an older version of its structure")
            .is_none()
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures")[0]["structure"],
        "cott0000"
    );
}

/// Writes a template of the package's own, a cottage with a post beside it, into `hills`.
fn farmstead(hills: &std::path::Path) {
    use serde_json::json;
    let root = hills.join("assets/templates");
    std::fs::create_dir_all(&root).unwrap();
    let meta = json!({"name": "Farmstead", "collection": "farm", "file": "farm0001.structure.json"});
    std::fs::write(root.join("farm0001.json"), meta.to_string()).unwrap();
    let t = json!({"id": "farm0001", "name": "Farmstead", "slabs": [],
        "objects": [{"type": "bio:post", "at": [-8, 0], "yaw": 0, "scale": 1}],
        "structures": [{"structure": "cott0001", "at": [0, 0, 0], "turn": 0}]});
    std::fs::write(root.join("farm0001.structure.json"), t.to_string()).unwrap();
}

#[test]
fn the_template_tool_stamps_a_template_whole_from_the_library_and_refuses_overlaps() {
    let (dir, _) = with_structures();
    let hills = dir.path().join("hills");
    farmstead(&hills);
    // Opened again, to read the template.
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[dir.path().join("installed")]).unwrap();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Template");
    wait_for(&mut harness, "Choose a template to stamp");
    click(&mut harness, "Library…");
    click(&mut harness, "hills: farm");
    click(&mut harness, "Farmstead");
    wait_for(&mut harness, "Stamping Farmstead");
    hold(&mut harness, at);
    assert_eq!(records_saved(&mut harness, &dir, "placed-structures").len(), 1);
    assert_eq!(placed(&hills).len(), 1, "its post");
    hold(&mut harness, at + egui::vec2(2.0, 0.0));
    assert!(harness.query_by_label_contains(") would overlap").is_some());
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures").len(),
        1,
        "refused whole"
    );
    assert_eq!(placed(&hills).len(), 1);
    assert!(harness.query_by_label("Farmstead").is_some(), "in the strip");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert!(records_saved(&mut harness, &dir, "placed-structures").is_empty());
    assert!(placed(&hills).is_empty(), "undone whole");
}

#[test]
fn a_structure_copied_pastes_with_the_objects_picked() {
    let (dir, mut editing) = with_structures();
    editing
        .place_structure("cott0001", &[2048.0, 3128.0], 0.0)
        .unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    let at = middle(&harness);
    click(&mut harness, "Pick");
    hold(&mut harness, at + egui::vec2(-5.0, -2.0));
    wait_for(&mut harness, "Picked structure");
    harness.event(egui::Event::Copy);
    testing::settle(&mut harness);
    harness.event(egui::Event::Paste(String::new()));
    testing::settle(&mut harness);
    wait_for(
        &mut harness,
        "Pasting 1: click to place, C and V turn, Escape stops",
    );
    hold(&mut harness, at + egui::vec2(-80.0, 0.0));
    let placed = records_saved(&mut harness, &dir, "placed-structures");
    assert_eq!(placed.len(), 2);
    let east: Vec<f64> = placed.iter().map(|r| r["at"][0].as_f64().unwrap()).collect();
    assert!(east.iter().any(|x| *x > 2100.0), "pasted east of it: {east:?}");
}

#[test]
fn what_s_picked_saves_as_a_template_and_replaces_one_showing_what_changes() {
    let (dir, mut harness, posts) = two_posts();
    let corner = egui::vec2(40.0, 40.0);
    drag(&mut harness, posts[0] - corner, posts[1] + corner);
    wait_for(&mut harness, "2 objects picked");
    click(&mut harness, "Save as template…");
    assert!(
        harness
            .query_by_label_contains("2 objects, 0 structures and 0 slabs, over 2 cells")
            .is_some()
    );
    let turning = |h: &egui_kittest::Harness<'_, App>| {
        h.state()
            .shared()
            .thumbnails
            .turning
            .as_ref()
            .map(|t| (t.key.clone(), t.heading, t.scene.ghost_objects().len()))
    };
    let (key, _, posts_shown) = turning(&harness).expect("asks for its picture, turning");
    assert_eq!(posts_shown, 2);
    testing::settle(&mut harness);
    assert_eq!(turning(&harness).unwrap().0, key, "the same scene each frame");
    type_into(&mut harness, "Name", "Two posts");
    click(&mut harness, "Make it");
    assert!(harness.query_by_label("Save as template").is_none(), "closed");
    let listed = |dir: &tempfile::TempDir| -> Vec<(String, serde_json::Value)> {
        let root = dir.path().join("hills/assets/templates");
        let mut out: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().ends_with(".structure.json"))
            .map(|p| {
                let t: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
                (t["name"].as_str().unwrap().to_string(), t)
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    };
    let saved = listed(&dir);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].0, "Two posts");
    assert_eq!(saved[0].1["collection"], "my templates");
    assert_eq!(saved[0].1["objects"].as_array().unwrap().len(), 2);

    // The same two, still picked, replace it.
    click(&mut harness, "Save as template…");
    click(&mut harness, "Replace one");
    wait_for(
        &mut harness,
        "The same things, though some may have moved or turned",
    );
    click(&mut harness, "Replace it");
    assert_eq!(listed(&dir).len(), 1, "replaced, not added");
}

#[test]
fn the_slab_tool_drags_a_floor_clicks_out_a_polygon_and_drops_one_half_drawn() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Slab");
    wait_for(&mut harness, "Thickness");
    click(&mut harness, "Snap to slabs");
    let at = middle(&harness);
    drag(&mut harness, at, at + egui::vec2(-40.0, -30.0));
    let slabs = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    let floor = slabs.len();
    assert!(floor >= 1, "a floor, in pieces as it needs");
    for slab in &slabs {
        assert_eq!(slab["surface"], "floorboards");
        assert!(
            (slab["at"][1].as_f64().unwrap() - 11.0).abs() < 0.01,
            "a foot over the ground"
        );
    }
    click(&mut harness, "Polygon");
    let corners = [
        at + egui::vec2(60.0, 0.0),
        at + egui::vec2(100.0, 0.0),
        at + egui::vec2(100.0, -40.0),
    ];
    for c in corners {
        hold(&mut harness, c);
    }
    harness.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Edit hills · main").is_some(),
        "Escape dropped it, staying"
    );
    for c in corners {
        hold(&mut harness, c);
    }
    hold(&mut harness, corners[0]);
    assert!(
        records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS).len() > floor,
        "closed on its first corner"
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS).len(),
        floor,
        "undone whole"
    );
    // Edges that cross make no floor, and Enter's refused, saying why.
    for c in [corners[0], corners[2], corners[1], at + egui::vec2(60.0, -40.0)] {
        hold(&mut harness, c);
    }
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    assert!(harness.query_by_label_contains("That can't be made").is_some());
    assert_eq!(
        records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS).len(),
        floor
    );
}

#[test]
fn the_slab_tool_draws_stairs_and_a_ramp_up_onto_a_floor() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Slab");
    wait_for(&mut harness, "Thickness");
    click(&mut harness, "Snap to slabs");
    let at = middle(&harness);
    drag(&mut harness, at, at + egui::vec2(-40.0, -30.0));
    let floor = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS).len();
    click(&mut harness, "Stairs");
    drag(
        &mut harness,
        at + egui::vec2(-35.0, 3.0),
        at + egui::vec2(-22.0, 3.0),
    );
    hold(&mut harness, at + egui::vec2(-28.0, -2.0));
    let slabs = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    assert_eq!(slabs.len(), floor + 1, "a flight");
    let flight = slabs.iter().find(|s| s["kind"] == "stairs").expect("stairs");
    assert!(flight["steps"].as_u64().unwrap() >= 1);
    click(&mut harness, "Slab ramp");
    drag(
        &mut harness,
        at + egui::vec2(-18.0, 3.0),
        at + egui::vec2(-5.0, 3.0),
    );
    drag(
        &mut harness,
        at + egui::vec2(-18.0, -2.0),
        at + egui::vec2(-5.0, -2.0),
    );
    let slabs = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    assert_eq!(slabs.len(), floor + 2, "a ramp");
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS).len(),
        floor + 1
    );
}

#[test]
fn the_pick_tool_picks_a_slab_changes_its_surface_turns_and_takes_it_away() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Slab");
    wait_for(&mut harness, "Thickness");
    click(&mut harness, "Snap to slabs");
    click(&mut harness, "Surface");
    click(&mut harness, "marble");
    let at = middle(&harness);
    // Big enough to be under the view's middle, which moves as the tool's settings change size.
    drag(
        &mut harness,
        at + egui::vec2(30.0, 20.0),
        at + egui::vec2(-30.0, -20.0),
    );
    let drawn = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    assert!(
        drawn.iter().all(|s| s["surface"] == "marble"),
        "in the surface chosen"
    );
    let pieces = drawn.len();
    click(&mut harness, "Pick");
    testing::settle(&mut harness);
    let at = middle(&harness);
    hold(&mut harness, at);
    wait_for(&mut harness, "Picked slab");
    click(&mut harness, "Surface");
    click(&mut harness, "brick");
    let bricks = |slabs: &[serde_json::Value]| -> Vec<serde_json::Value> {
        slabs
            .iter()
            .filter(|s| s["surface"] == "brick")
            .cloned()
            .collect()
    };
    let brick = bricks(&records_saved(
        &mut harness,
        &dir,
        wanderdelve_edit::templates::SLABS,
    ));
    assert_eq!(brick.len(), 1, "the one picked");
    harness.key_press(egui::Key::C);
    harness.run_steps(2);
    let turned = bricks(&records_saved(
        &mut harness,
        &dir,
        wanderdelve_edit::templates::SLABS,
    ));
    assert_ne!(turned[0]["turn"], brick[0]["turn"], "C turns it");
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    let left = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    assert!(left.len() == pieces - 1 && bricks(&left).is_empty(), "taken away");
    for _ in 0..3 {
        click(&mut harness, "Undo (Ctrl+Z)");
    }
    let back = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    assert!(
        back.len() == pieces && bricks(&back).is_empty(),
        "each its own change"
    );
}

#[test]
fn a_slab_copied_pastes_showing_its_ghost() {
    let (dir, mut editing) = with_structures();
    let y = editing.terrain().height_at(2048.0, 3128.0).unwrap();
    let stuff = wanderdelve_edit::slab_shapes::Stuff {
        thickness: 1.0,
        surface: serde_json::json!("stone"),
    };
    let floor = wanderdelve_edit::slabs::Draw::Floor {
        a: [2020.0, y, 3100.0],
        b: [2076.0, y, 3156.0],
        yaw: 0.0,
    };
    let drawn = editing.draw_slabs(&floor, &stuff).unwrap().len();
    editing.end_stroke();
    let mut harness = showing(editing);
    click(&mut harness, "Pick");
    testing::settle(&mut harness);
    let at = middle(&harness);
    hold(&mut harness, at);
    wait_for(&mut harness, "Picked slab");
    harness.event(egui::Event::Copy);
    testing::settle(&mut harness);
    harness.event(egui::Event::Paste(String::new()));
    testing::settle(&mut harness);
    wait_for(
        &mut harness,
        "Pasting 1: click to place, C and V turn, Escape stops",
    );
    let to = at + egui::vec2(-80.0, 0.0);
    harness.event(egui::Event::PointerMoved(to));
    harness.run_steps(3);
    let ghosts = harness
        .state()
        .shared()
        .view
        .as_ref()
        .and_then(|v| v.ground.as_ref())
        .map(|g| g.ghost_slabs().len());
    assert_eq!(ghosts, Some(1), "its ghost under the pointer");
    hold(&mut harness, to);
    let slabs = records_saved(&mut harness, &dir, wanderdelve_edit::templates::SLABS);
    assert_eq!(slabs.len(), drawn + 1);
    let east: Vec<f64> = slabs.iter().map(|r| r["at"][0].as_f64().unwrap()).collect();
    assert!(east.iter().any(|x| *x > 2150.0), "pasted east of it: {east:?}");
}

#[test]
fn loot_picks_its_table_from_a_list_and_items_from_suggestions() {
    use serde_json::json;
    let (dir, mut harness, posts) = two_posts();
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    click(&mut harness, "Loot");
    click(&mut harness, "Players can loot it");
    testing::settle(&mut harness);
    let shown = harness.get_by_label("Table").value();
    assert_eq!(shown.as_deref(), Some("stock-gameplay:crate, not in the world"));
    click(&mut harness, "Table");
    click(&mut harness, "Sack (sack)");
    click(&mut harness, "Add an item");
    type_into(&mut harness, "Item", "bro");
    click(&mut harness, "Bean Broth (food/broth)");
    testing::settle(&mut harness);
    let loot = saved(&mut harness, &dir)[1].settings.clone().unwrap()["loot"].clone();
    assert_eq!(loot, json!({"table": "sack", "items": [{"item": "food/broth"}]}));
    click(&mut harness, "Table");
    click(&mut harness, "none, its items only");
    let loot = saved(&mut harness, &dir)[1].settings.clone().unwrap()["loot"].clone();
    assert_eq!(loot, json!({"items": [{"item": "food/broth"}]}));
}

/// The graveyards the Land's saved with, or its arrivals.
fn records_saved(
    harness: &mut egui_kittest::Harness<'_, App>,
    dir: &tempfile::TempDir,
    kind: &str,
) -> Vec<serde_json::Value> {
    click(harness, "Save (Ctrl+S)");
    // A package of its own, or among others.
    let hills = dir.path().join("hills");
    let read = Package::read(if hills.exists() { &hills } else { dir.path() }).unwrap();
    read.lands["main"]
        .records
        .of(kind)
        .map(|(_, r)| serde_json::Value::Object(r.clone()))
        .collect()
}

#[test]
fn graveyards_are_added_by_a_click_renamed_dragged_and_taken_away() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Graveyards");
    wait_for(&mut harness, "No graveyards yet");
    let at = middle(&harness);
    hold(&mut harness, at);
    let added = records_saved(&mut harness, &dir, "graveyards");
    assert_eq!(added.len(), 1);
    assert_eq!(added[0]["name"], "Graveyard");
    harness.get_by_label("Name").click();
    testing::settle(&mut harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get_by_label("Name").type_text("Hollow rest");
    harness.key_press(egui::Key::Tab);
    testing::settle(&mut harness);
    drag(&mut harness, at, at + egui::vec2(-60.0, 0.0));
    let moved = records_saved(&mut harness, &dir, "graveyards");
    assert_eq!(moved[0]["name"], "Hollow rest");
    assert!(
        moved[0]["at"][0].as_f64().unwrap() > added[0]["at"][0].as_f64().unwrap() + 100.0,
        "dragged east"
    );
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert!(records_saved(&mut harness, &dir, "graveyards").is_empty());
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(
        records_saved(&mut harness, &dir, "graveyards")[0]["at"],
        moved[0]["at"],
        "a change each to undo"
    );
}

#[test]
fn an_arrival_faces_where_its_handle_s_dragged() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Arrivals");
    wait_for(&mut harness, "No arrivals yet");
    type_into(&mut harness, "Next one's name", "Dock");
    let at = middle(&harness);
    hold(&mut harness, at);
    let added = records_saved(&mut harness, &dir, "arrivals");
    assert_eq!(
        (added[0]["name"].as_str(), added[0]["yaw"].as_f64()),
        (Some("Dock"), Some(0.0))
    );
    // Its handle reaches 48 points' worth of feet out toward +z, up the screen and foreshortened
    // by the camera's tilt, and is dragged round to the screen's right, toward -x.
    drag(
        &mut harness,
        at + egui::vec2(0.0, -29.0),
        at + egui::vec2(80.0, 0.0),
    );
    let yaw = records_saved(&mut harness, &dir, "arrivals")[0]["yaw"]
        .as_f64()
        .unwrap();
    let off = (yaw + std::f64::consts::FRAC_PI_2).rem_euclid(std::f64::consts::TAU);
    assert!(off.min(std::f64::consts::TAU - off) < 0.3, "faces -x: {yaw}");
}

/// The Land with its biomes read, herbalism among its professions, gathering Sage and Burdock
/// from nodes, and a zone Glen of levels 1-4 round its middle.
fn with_herbs() -> (tempfile::TempDir, Editing) {
    use serde_json::json;
    let (dir, installed) = with_biomes();
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
    let herbalism = json!({"id": "herbalism", "name": "Herbalism", "kind": "primary",
        "gathers": {"from": "node"},
        "nodes": [{"id": "sage", "name": "Sage", "level": 1}, {"id": "burdock", "name": "Burdock", "level": 3}]});
    let serde_json::Value::Object(herbalism) = herbalism else {
        unreachable!("an object")
    };
    package
        .records
        .insert("professions", "herbalism", herbalism)
        .unwrap();
    package.write(&hills).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let square = [
        [1536.0, 2560.0],
        [2560.0, 2560.0],
        [2560.0, 3584.0],
        [1536.0, 3584.0],
    ];
    let zone = editing.add_zone("Glen", &square).unwrap().zone.id;
    let levels = wanderdelve_edit::zones::ZoneChange {
        levels: Some(Some([1, 4])),
        ..Default::default()
    };
    editing.change_zone(&zone, &levels).unwrap();
    editing.end_stroke();
    (dir, editing)
}

/// The gathering points saved: how many, and how many of them placed by hand.
fn gather_saved(harness: &mut egui_kittest::Harness<'_, App>, dir: &tempfile::TempDir) -> (usize, usize) {
    click(harness, "Save (Ctrl+S)");
    let read = Package::read(&dir.path().join("hills")).unwrap();
    let points: Vec<_> = read.lands["main"].records.of("gathering-points").collect();
    let hand = points.iter().filter(|(_, r)| r.get("filled").is_none()).count();
    (points.len(), hand)
}

#[test]
fn gathering_points_are_placed_and_taken_away_by_a_click_and_a_zone_filled_and_cleared() {
    let (dir, editing) = with_herbs();
    let mut harness = showing(editing);
    click(&mut harness, "Gathering");
    wait_until_shows(&mut harness, "Glen, Herbalism: ");
    let at = middle(&harness) + egui::vec2(-80.0, 30.0);
    hold(&mut harness, at);
    assert_eq!(gather_saved(&mut harness, &dir), (1, 1));
    hold(&mut harness, at);
    assert_eq!(
        gather_saved(&mut harness, &dir),
        (0, 0),
        "a click on one takes it away"
    );
    hold(&mut harness, at);
    click(&mut harness, "Fill");
    wait_until_shows(&mut harness, "Filled Glen with Herbalism");
    let (points, hand) = gather_saved(&mut harness, &dir);
    assert!(points > 1 && hand == 1, "{points} points, {hand} by hand");
    click(&mut harness, "Clear…");
    click(&mut harness, "Only filled ones");
    assert_eq!(
        gather_saved(&mut harness, &dir),
        (1, 1),
        "the one placed by hand stays"
    );
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(gather_saved(&mut harness, &dir).0, points);
}

#[test]
fn the_gathering_tool_says_when_the_world_gathers_from_no_nodes() {
    let (dir, installed) = with_biomes();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let mut harness = showing(editing);
    click(&mut harness, "Gathering");
    wait_until_shows(
        &mut harness,
        "The world has no profession that gathers from nodes.",
    );
    let at = middle(&harness);
    hold(&mut harness, at);
    let said = harness
        .query_all_by_label_contains("The world has no profession that gathers from nodes.")
        .count();
    assert_eq!(said, 2, "a click says so too");
}

/// Types `text` over what field `label` holds, and leaves it.
fn retype(harness: &mut egui_kittest::Harness<'_, App>, label: &str, text: &str) {
    harness.get_by_label(label).scroll_to_me();
    testing::settle(harness);
    harness.get_by_label(label).click();
    testing::settle(harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    if text.is_empty() {
        harness.key_press(egui::Key::Backspace);
    } else {
        harness.get_by_label(label).type_text(text);
    }
    harness.key_press(egui::Key::Tab);
    testing::settle(harness);
}

#[test]
fn a_zone_is_drawn_by_clicks_named_reshaped_labelled_and_taken_away() {
    let dir = package();
    let mut hills = Package::read(dir.path()).unwrap();
    let hub = serde_json::json!({"id": "far", "name": "Far", "at": [10.0, 10.0]});
    let serde_json::Value::Object(hub) = hub else {
        unreachable!("an object")
    };
    let land = hills.lands.get_mut("main").unwrap();
    land.records.insert("hubs", "far", hub).unwrap();
    hills.write(dir.path()).unwrap();
    let mut harness = opened(&dir);
    click(&mut harness, "Zones");
    wait_for(&mut harness, "No zones yet");
    // Where a spot first `by` from the view's middle shows now: the view shrinks as the panel
    // grows, and what's on it with it.
    let tall = view_height(&harness);
    let spot = |h: &egui_kittest::Harness<'_, App>, by: egui::Vec2| middle(h) + by * (view_height(h) / tall);
    let m = middle(&harness);
    let corners = [(-100.0, -60.0), (100.0, -60.0), (100.0, 60.0), (-100.0, 60.0)];
    for (x, y) in corners {
        hold(&mut harness, m + egui::vec2(x, y));
    }
    hold(&mut harness, m + egui::vec2(-100.0, -60.0));
    let zones = records_saved(&mut harness, &dir, "zones");
    assert_eq!(zones.len(), 1);
    wait_until_shows(&mut harness, "1 thing is outside every zone, marked red");
    assert_eq!(zones[0]["points"].as_array().unwrap().len(), 4);
    retype(&mut harness, "Name", "Glen");
    retype(&mut harness, "Levels", "3-7");
    wait_until_shows(&mut harness, "land");
    let zones = records_saved(&mut harness, &dir, "zones");
    assert_eq!(
        (zones[0]["name"].as_str(), &zones[0]["levels"]),
        (Some("Glen"), &serde_json::json!([3, 7]))
    );
    // Its corner drags out, and a press on its edge adds a point.
    let (from, to) = (
        spot(&harness, egui::vec2(100.0, 60.0)),
        spot(&harness, egui::vec2(140.0, 90.0)),
    );
    drag(&mut harness, from, to);
    let edge = spot(&harness, egui::vec2(0.0, -60.0));
    hold(&mut harness, edge);
    let points = records_saved(&mut harness, &dir, "zones")[0]["points"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(points, 5);
    click(&mut harness, "Take away point");
    assert_eq!(
        records_saved(&mut harness, &dir, "zones")[0]["points"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    click(&mut harness, "Label a stretch");
    let ends = [egui::vec2(-100.0, -20.0), egui::vec2(-100.0, 20.0)].map(|by| spot(&harness, by));
    hold(&mut harness, ends[0]);
    hold(&mut harness, ends[1]);
    retype(&mut harness, "Beyond", "the Marsh");
    let zones = records_saved(&mut harness, &dir, "zones");
    assert_eq!(zones[0]["beyond"][0]["label"], "the Marsh");
    retype(&mut harness, "Levels", "seven");
    wait_until_shows(&mut harness, "levels are a number or two");
    click(&mut harness, "Remove zone");
    assert!(records_saved(&mut harness, &dir, "zones").is_empty());
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(records_saved(&mut harness, &dir, "zones").len(), 1);
}

#[test]
fn locations_drawn_in_a_zone_grow_its_regions_which_edit_by_hand_and_grow_again() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Zones");
    let m = middle(&harness);
    let square = |half: egui::Vec2, at: egui::Vec2| {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
            .map(|(x, y)| m + at + egui::vec2(x * half.x, y * half.y))
    };
    for p in square(egui::vec2(160.0, 90.0), egui::Vec2::ZERO) {
        hold(&mut harness, p);
    }
    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    click(&mut harness, "Locations");
    wait_for(&mut harness, "No locations yet");
    for at in [egui::vec2(-80.0, 0.0), egui::vec2(80.0, 0.0)] {
        for p in square(egui::vec2(25.0, 20.0), at) {
            hold(&mut harness, p);
        }
    }
    let locations = records_saved(&mut harness, &dir, "locations");
    assert_eq!(locations.len(), 2);
    for l in &locations {
        assert!(l["region"].as_array().unwrap().len() >= 3, "{l}");
    }
    retype(&mut harness, "Name", "Old Mill");
    // A press on the zone's edge, away from either location, adds a region point there, and its
    // zone keeps its regions from then on.
    hold(&mut harness, m + egui::vec2(50.0, -90.0));
    let zones = records_saved(&mut harness, &dir, "zones");
    assert_eq!(zones[0]["regionsProtected"], true);
    assert!(!disabled(&harness, "Take away region point"));
    click(&mut harness, "Its zone keeps its regions as they are");
    let zones = records_saved(&mut harness, &dir, "zones");
    assert!(zones[0].get("regionsProtected").is_none());
    let locations = records_saved(&mut harness, &dir, "locations");
    assert!(locations.iter().any(|l| l["name"] == "Old Mill"));
    click(&mut harness, "Remove location");
    assert_eq!(records_saved(&mut harness, &dir, "locations").len(), 1);
}

/// Runs frames till the road being kept is routed and kept.
fn routed(harness: &mut egui_kittest::Harness<'_, App>) {
    harness.step();
    testing::wait_until(harness, "the road", "been kept", |h| {
        h.query_by_label("Routing…").is_none()
    });
}

#[test]
fn roads_are_laid_by_their_pins_routed_kept_reshaped_and_taken_away() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Roads");
    let m = middle(&harness);
    for x in [-150.0, 0.0, 150.0] {
        hold(&mut harness, m + egui::vec2(x, 40.0));
    }
    testing::wait_until(&mut harness, "the route", "showed its length", |h| {
        h.query_all_by_label_contains(" ft").count() >= 2
    });
    harness.key_press(egui::Key::Enter);
    routed(&mut harness);
    let roads = records_saved(&mut harness, &dir, "roads");
    assert_eq!(roads.len(), 1);
    assert_eq!(roads[0]["kind"], "trail");
    assert_eq!(roads[0]["pins"].as_array().unwrap().len(), 3);
    let start = roads[0]["points"][0].clone();
    // Picked as it's kept, its middle pin drags and the road routes again.
    drag(
        &mut harness,
        m + egui::vec2(0.0, 40.0),
        m + egui::vec2(0.0, -20.0),
    );
    routed(&mut harness);
    let roads = records_saved(&mut harness, &dir, "roads");
    assert_eq!(roads.len(), 1);
    assert_eq!(roads[0]["points"][0], start, "its first pin stays");
    let middle_z = |r: &serde_json::Value| {
        r["points"][r["pins"][1].as_u64().unwrap() as usize][1]
            .as_f64()
            .unwrap()
    };
    assert!(
        middle_z(&roads[0]) > start[1].as_f64().unwrap() + 20.0,
        "its middle pin went away from the camera"
    );
    click(&mut harness, "Kind");
    click(&mut harness, "road");
    assert_eq!(records_saved(&mut harness, &dir, "roads")[0]["kind"], "road");
    click(&mut harness, "Remove road");
    assert!(records_saved(&mut harness, &dir, "roads").is_empty());
    click(&mut harness, "Undo (Ctrl+Z)");
    assert_eq!(records_saved(&mut harness, &dir, "roads").len(), 1);
}

#[test]
fn places_are_placed_named_routed_hidden_from_the_map_and_taken_away() {
    let dir = package();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let square = [
        [1536.0, 2560.0],
        [2560.0, 2560.0],
        [2560.0, 3584.0],
        [1536.0, 3584.0],
    ];
    editing.add_zone("Glen", &square).unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    click(&mut harness, "Places");
    let m = middle(&harness);
    hold(&mut harness, m + egui::vec2(-80.0, 0.0));
    retype(&mut harness, "Name", "Elmford");
    retype(&mut harness, "Levels", "1-5");
    let hubs = records_saved(&mut harness, &dir, "hubs");
    assert_eq!(hubs.len(), 1);
    assert_eq!(
        (&hubs[0]["name"], &hubs[0]["type"], &hubs[0]["levels"]),
        (
            &serde_json::json!("Elmford"),
            &serde_json::json!("town"),
            &serde_json::json!([1, 5])
        )
    );
    hold(&mut harness, m + egui::vec2(80.0, 0.0));
    click(&mut harness, "Add it to the route's end");
    hold(&mut harness, m + egui::vec2(-80.0, 0.0));
    click(&mut harness, "Add it to the route's end");
    wait_until_shows(&mut harness, "Glen's route: ");
    let routes = records_saved(&mut harness, &dir, "routes");
    assert_eq!(routes[0]["hubs"].as_array().unwrap().len(), 2);
    let elmford =
        |hubs: &[serde_json::Value]| hubs.iter().find(|h| h["name"] == "Elmford").unwrap()["at"].clone();
    let was = elmford(&records_saved(&mut harness, &dir, "hubs"));
    drag(
        &mut harness,
        m + egui::vec2(-80.0, 0.0),
        m + egui::vec2(-80.0, 40.0),
    );
    let now = elmford(&records_saved(&mut harness, &dir, "hubs"));
    assert!(
        now[1].as_f64().unwrap() < was[1].as_f64().unwrap() - 20.0,
        "dragged toward the camera: {was} to {now}"
    );
    click(&mut harness, "Kind");
    click(&mut harness, "dungeons");
    hold(&mut harness, m + egui::vec2(0.0, -60.0));
    click(&mut harness, "Shows on the player's map");
    let dungeons = records_saved(&mut harness, &dir, "dungeons");
    assert_eq!(
        (&dungeons[0]["kind"], &dungeons[0]["shown"]),
        (&serde_json::json!("dungeon"), &serde_json::json!(false))
    );
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert!(records_saved(&mut harness, &dir, "dungeons").is_empty());
}

#[test]
fn flows_are_added_by_a_click_named_dragged_and_taken_away() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Flows");
    wait_for(&mut harness, "No flows yet: add one with the Flows tool");
    let m = middle(&harness);
    hold(&mut harness, m + egui::vec2(-80.0, 0.0));
    wait_for(&mut harness, "Working in this flow");
    retype(&mut harness, "Name", "Old keep");
    let flows = records_saved(&mut harness, &dir, "flows");
    assert_eq!(flows.len(), 1);
    assert_eq!(flows[0]["name"], "Old keep");
    let was = flows[0]["at"].clone();
    drag(
        &mut harness,
        m + egui::vec2(-80.0, 0.0),
        m + egui::vec2(-80.0, 40.0),
    );
    let now = records_saved(&mut harness, &dir, "flows")[0]["at"].clone();
    assert!(
        now[2].as_f64().unwrap() < was[2].as_f64().unwrap() - 20.0,
        "dragged toward the camera: {was} to {now}"
    );
    hold(&mut harness, m + egui::vec2(80.0, 0.0));
    let flows = records_saved(&mut harness, &dir, "flows");
    assert_eq!(flows.len(), 2);
    assert!(
        flows.iter().any(|f| f["name"] == "Flow 1"),
        "named for its number"
    );
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    let flows = records_saved(&mut harness, &dir, "flows");
    assert_eq!(flows.len(), 1, "the one picked is gone");
    assert_eq!(flows[0]["name"], "Old keep");
}

#[test]
fn masses_are_drawn_by_drags_changed_marked_between_and_taken_away() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Masses");
    wait_for(&mut harness, "No flows yet: add one with the Flows tool");
    click(&mut harness, "Flows");
    let m = middle(&harness);
    hold(&mut harness, m + egui::vec2(0.0, -120.0));
    click(&mut harness, "Masses");
    wait_for(&mut harness, "0 masses, 0 markings");
    drag(
        &mut harness,
        m + egui::vec2(-120.0, -30.0),
        m + egui::vec2(-20.0, 30.0),
    );
    wait_for(&mut harness, "Picked mass mass-1");
    retype(&mut harness, "Name", "Hall");
    let masses = records_saved(&mut harness, &dir, "masses");
    assert_eq!(masses.len(), 1);
    let hall = &masses[0];
    // A structure, as unsaid.
    assert_eq!(
        (&hall["name"], &hall["type"], &hall["height"]),
        (
            &serde_json::json!("Hall"),
            &serde_json::Value::Null,
            &serde_json::json!(16.0)
        )
    );
    assert_eq!(hall["flow"], "flow-1");
    assert!(hall["size"][0].as_f64().unwrap() > 20.0, "{hall}");
    let was = hall["at"].clone();
    drag(
        &mut harness,
        m + egui::vec2(-70.0, 0.0),
        m + egui::vec2(-70.0, 30.0),
    );
    let now = records_saved(&mut harness, &dir, "masses")[0]["at"].clone();
    assert!(
        now[2].as_f64().unwrap() < was[2].as_f64().unwrap() - 20.0,
        "dragged toward the camera: {was} to {now}"
    );
    drag(
        &mut harness,
        m + egui::vec2(-70.0, 30.0),
        m + egui::vec2(-70.0, 0.0),
    );
    click(&mut harness, "New type");
    click(&mut harness, "surface");
    drag(
        &mut harness,
        m + egui::vec2(20.0, -30.0),
        m + egui::vec2(120.0, 30.0),
    );
    let masses = records_saved(&mut harness, &dir, "masses");
    let yard = masses.iter().find(|m| m["type"] == "surface").unwrap();
    assert_eq!(yard.get("height"), None, "open to the sky");
    click(&mut harness, "Mark ways");
    hold(&mut harness, m + egui::vec2(-70.0, 0.0));
    wait_for(&mut harness, "From mass-1: click where it goes to");
    hold(&mut harness, m + egui::vec2(70.0, 0.0));
    let marks = records_saved(&mut harness, &dir, "mass-marks");
    assert_eq!(marks.len(), 1);
    assert_eq!(
        marks[0]["kind"], "door",
        "a door from a structure out to the yard"
    );
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert!(records_saved(&mut harness, &dir, "mass-marks").is_empty());
    click(&mut harness, "Draw masses");
    hold(&mut harness, m + egui::vec2(-70.0, 0.0));
    wait_for(&mut harness, "Picked mass mass-1");
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert_eq!(records_saved(&mut harness, &dir, "masses").len(), 1);
}

#[test]
fn a_flow_s_structure_masses_are_drafted_and_drafted_again_and_what_wasn_t_settled_is_marked_seen_to() {
    use wanderdelve_edit::masses::{MarkChange, MarkEnd, MarkKind, MassChange, MassType};
    let dir = package();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.add_flow("Keep", &[2100.0, 3000.0]).unwrap();
    editing.pick_flow(Some("keep")).unwrap();
    let mass = |at: [f64; 2], size: [f64; 2], kind: MassType, height: Option<f64>| MassChange {
        at: Some(at.to_vec()),
        size: Some(size),
        kind: Some(kind),
        height,
        ..MassChange::default()
    };
    editing
        .add_mass(
            "Hall",
            &mass([2100.0, 3000.0], [40.0, 30.0], MassType::Structure, Some(16.0)),
        )
        .unwrap();
    editing
        .add_mass(
            "Loft",
            &mass([2100.0, 3000.0], [40.0, 30.0], MassType::Structure, Some(10.0)),
        )
        .unwrap();
    let hall = editing
        .masses()
        .unwrap()
        .into_iter()
        .find(|m| m.id == "hall")
        .unwrap();
    let up = MassChange {
        at: Some(vec![2100.0, hall.at[1] + 16.0, 3000.0]),
        ..MassChange::default()
    };
    editing.change_mass("loft", &up).unwrap();
    let y = hall.at[1];
    let ladder = MarkChange {
        kind: Some(MarkKind::Ladder),
        ..MarkChange::default()
    };
    let from = MarkEnd {
        mass: "hall".into(),
        at: [2105.0, y, 3005.0],
    };
    let to = MarkEnd {
        mass: "loft".into(),
        at: [2105.0, y + 16.0, 3005.0],
    };
    editing.add_mark(from, to, &ladder).unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    click(&mut harness, "Masses");
    click(&mut harness, "Draft structures");
    wait_for(&mut harness, "Draft again");
    let structures = records_saved(&mut harness, &dir, "placed-structures");
    assert_eq!(structures.len(), 1, "the keep's structure stands");
    let read = Package::read(dir.path()).unwrap();
    let plans: Vec<_> = read.records.of("structures").collect();
    assert_eq!(plans.len(), 1);
    let unsettled = plans[0].1["draft"]["unsettled"].as_array().unwrap().clone();
    assert!(!unsettled.is_empty(), "a ladder's put up by hand");
    let id = unsettled[0]["id"].as_str().unwrap().to_string();
    let say = unsettled[0]["say"].as_str().unwrap();
    wait_for(&mut harness, &format!("{id}: {say}"));
    click(&mut harness, "Settled");
    wait_for(&mut harness, "Draft again");
    let read = Package::read(dir.path()).unwrap();
    let plan = read.records.of("structures").next().unwrap().1.clone();
    assert!(
        plan["draft"]["unsettled"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["id"] != id.as_str())
    );
    click(&mut harness, "Draft again");
    wait_for(&mut harness, &format!("{id}: {say}"));
    assert_eq!(
        records_saved(&mut harness, &dir, "placed-structures").len(),
        1,
        "drafted again in place"
    );
}

/// Package `hills` as `package` makes it, open with a flow Keep worked in round the view's middle
/// at the start, holding a yard 400 ft across.
fn keep_yard() -> (tempfile::TempDir, Editing) {
    keep_yard_in(package())
}

/// The package in `dir` as `keep_yard` makes it.
fn keep_yard_in(dir: tempfile::TempDir) -> (tempfile::TempDir, Editing) {
    use wanderdelve_edit::masses::{MassChange, MassType};
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.add_flow("Keep", &[2100.0, 3100.0]).unwrap();
    editing.pick_flow(Some("keep")).unwrap();
    let yard = MassChange {
        at: Some(vec![2100.0, 3100.0]),
        size: Some([600.0, 600.0]),
        kind: Some(MassType::Surface),
        ..MassChange::default()
    };
    editing.add_mass("Yard", &yard).unwrap();
    editing.end_stroke();
    (dir, editing)
}

#[test]
fn groups_and_patrols_are_placed_by_clicks_named_tagged_dragged_and_taken_away() {
    let (dir, editing) = keep_yard();
    let mut harness = showing(editing);
    click(&mut harness, "Groups");
    wait_for(&mut harness, "0 groups, 0 patrols");
    let m = middle(&harness);
    hold(&mut harness, m + egui::vec2(-60.0, 0.0));
    retype(&mut harness, "Name", "Gate guards");
    click(&mut harness, "Tag to add");
    click(&mut harness, "archer");
    click(&mut harness, "Add tag");
    wait_for(&mut harness, "archer ×");
    let groups = records_saved(&mut harness, &dir, "groups");
    assert_eq!(groups[0]["tags"], serde_json::json!(["archer"]));
    assert_eq!(groups.len(), 1);
    assert_eq!(
        (&groups[0]["name"], &groups[0]["flow"]),
        (&serde_json::json!("Gate guards"), &serde_json::json!("keep"))
    );
    assert_eq!(groups[0]["masses"], serde_json::json!(["yard"]));
    let was = groups[0]["at"].clone();
    drag(
        &mut harness,
        m + egui::vec2(-60.0, 0.0),
        m + egui::vec2(-60.0, 30.0),
    );
    let now = records_saved(&mut harness, &dir, "groups")[0]["at"].clone();
    assert!(
        now[2].as_f64().unwrap() < was[2].as_f64().unwrap() - 10.0,
        "dragged toward the camera: {was} to {now}"
    );
    click(&mut harness, "Draw patrols");
    wait_for(&mut harness, "Click where it starts");
    for dx in [-160.0, -100.0, -40.0] {
        hold(&mut harness, m + egui::vec2(dx, -60.0));
    }
    wait_for(&mut harness, "2 stops");
    click(&mut harness, "Finish patrol");
    wait_for(&mut harness, "1 group, 1 patrol");
    let groups = records_saved(&mut harness, &dir, "groups");
    let patrol = groups.iter().find(|g| g["path"].is_array()).unwrap();
    assert_eq!(patrol["path"].as_array().unwrap().len(), 2);
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    assert_eq!(
        records_saved(&mut harness, &dir, "groups").len(),
        1,
        "the patrol picked is gone"
    );
}

#[test]
fn units_are_placed_into_a_flow_s_group_in_its_ring_moved_between_groups_and_listed_by_group() {
    use wanderdelve_edit::groups::GroupChange;
    let (dir, mut editing) = keep_yard_in(with_kinds());
    let y = editing.masses().unwrap()[0].at[1];
    let named = |name: &str| GroupChange {
        name: Some(name.into()),
        radius: Some(30.0),
        ..GroupChange::default()
    };
    // The view's middle looks at about (2040, 3146).
    editing.add_group([2040.0, y, 3146.0], &named("Gate")).unwrap();
    editing.add_group([2250.0, y, 3146.0], &named("Well")).unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    click(&mut harness, "Mobs and NPCs");
    type_into(&mut harness, "Kind", "wol");
    click(&mut harness, "Wolf (creature, 2-6)");
    click(&mut harness, "Into group");
    click(&mut harness, "Gate");
    let m = middle(&harness);
    hold(&mut harness, m + egui::vec2(0.0, 150.0));
    wait_until_shows(&mut harness, "a unit placed in Gate stands in its ring");
    assert!(
        records_saved(&mut harness, &dir, "spawns").is_empty(),
        "outside the ring"
    );
    hold(&mut harness, m);
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns.len(), 1);
    assert_eq!(spawns[0]["group"], "gate");
    click(&mut harness, "Group");
    click(&mut harness, "Well");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns[0]["group"], "well");
    click(&mut harness, "List…");
    click(&mut harness, "In group");
    click(&mut harness, "Gate");
    wait_for(&mut harness, "0 shown");
}

#[test]
fn the_flows_tool_sums_up_the_flow_worked_in_s_stages_and_opens_what_isn_t_ready() {
    use wanderdelve_edit::groups::GroupChange;
    let (_dir, mut editing) = keep_yard();
    let y = editing.masses().unwrap()[0].at[1];
    editing
        .add_group([2100.0, y, 3100.0], &GroupChange::default())
        .unwrap();
    // A group out past the yard stands in no mass.
    editing
        .add_group([2600.0, y, 3100.0], &GroupChange::default())
        .unwrap();
    editing.end_stroke();
    let mut harness = showing(editing);
    click(&mut harness, "Flows");
    wait_for(&mut harness, "graph: not started");
    wait_for(&mut harness, "masses: 1 mass, all ready");
    wait_for(&mut harness, "groups: 2 groups and patrols, 1 not ready");
    click(&mut harness, "groups: 2 groups and patrols, 1 not ready");
    wait_for(&mut harness, "Flow keep");
}

/// Package `hills` as `package` makes it, with creature wolf (levels 2-6) and NPC kind townsman.
fn with_kinds() -> tempfile::TempDir {
    use serde_json::json;
    let dir = package();
    let mut read = Package::read(dir.path()).unwrap();
    let object = |v: serde_json::Value| v.as_object().unwrap().clone();
    read.records
        .insert(
            "creatures",
            "wolf",
            object(json!({"id": "wolf", "name": "Wolf", "levels": [2, 6]})),
        )
        .unwrap();
    read.records
        .insert(
            "npcs",
            "townsman",
            object(json!({"id": "townsman", "name": "Townsman"})),
        )
        .unwrap();
    let greet =
        json!({"id": "greet", "start": "hi", "lines": {"hi": {"text": "Room's two silver.", "at": [0, 0]}}});
    read.records.insert("dialogues", "greet", object(greet)).unwrap();
    read.write(dir.path()).unwrap();
    dir
}

#[test]
fn mobs_and_npcs_are_placed_set_patrolled_listed_and_taken_away() {
    use serde_json::json;
    let dir = with_kinds();
    let mut harness = opened(&dir);
    click(&mut harness, "Mobs and NPCs");
    wait_for(&mut harness, "Pick a kind to place");
    let m = middle(&harness);
    hold(&mut harness, m);
    wait_until_shows(&mut harness, "pick a kind to place first");
    type_into(&mut harness, "Kind", "wol");
    click(&mut harness, "Wolf (creature, 2-6)");
    wait_for(&mut harness, "Places Wolf");
    hold(&mut harness, m);
    retype(&mut harness, "Levels", "3-5");
    retype(&mut harness, "Pack", "den");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns.len(), 1);
    assert_eq!(
        (&spawns[0]["creature"], &spawns[0]["levels"], &spawns[0]["pack"]),
        (&json!("wolf"), &json!([3, 5]), &json!("den"))
    );

    click(&mut harness, "Lay patrol points");
    hold(&mut harness, m + egui::vec2(-60.0, 0.0));
    hold(&mut harness, m + egui::vec2(-60.0, 40.0));
    click(&mut harness, "Done laying points");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(
        spawns[0]["patrol"]["points"].as_array().unwrap().len(),
        3,
        "from where it stands"
    );

    click(&mut harness, "Draw leash region");
    for (x, y) in [(-120.0, -50.0), (-20.0, -50.0), (-20.0, 50.0), (-120.0, 50.0)] {
        hold(&mut harness, m + egui::vec2(x, y));
    }
    click(&mut harness, "Keep leash region");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns[0]["leash"]["corners"].as_array().unwrap().len(), 4);
    retype(&mut harness, "Lowest", "-1000");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    let stands = spawns[0]["leash"]["heights"][1].as_f64().unwrap();
    assert!(stands > -1000.0, "the other starts where it stands: {stands}");
    retype(&mut harness, "Highest", "1000");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns[0]["leash"]["heights"], json!([-1000, 1000]));
    retype(&mut harness, "Lowest", "2000");
    wait_until_shows(&mut harness, "lowest height is over its highest");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns[0]["leash"]["heights"], json!([-1000, 1000]), "refused");
    retype(&mut harness, "Lowest", "900");
    wait_until_shows(&mut harness, "its own leash would send it home");
    retype(&mut harness, "Highest", "");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert!(spawns[0]["leash"].get("heights").is_none(), "any height");
    assert_eq!(spawns[0]["leash"]["corners"].as_array().unwrap().len(), 4);
    click(&mut harness, "Clear leash region");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert!(spawns[0].get("leash").is_none(), "cleared");

    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    type_into(&mut harness, "Kind", "towns");
    click(&mut harness, "Townsman (NPC)");
    hold(&mut harness, m + egui::vec2(80.0, -60.0));
    retype(&mut harness, "Name", "Tam");
    click(&mut harness, "Innkeeper");
    click(&mut harness, "Tavern, with hirelings");
    click(&mut harness, "Dialogue");
    click(&mut harness, "greet: Room's two silver.");
    click(&mut harness, "Looks");
    click(&mut harness, "feminine");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    let tam = spawns.iter().find(|s| s["npc"] == "townsman").unwrap();
    assert_eq!((&tam["name"], &tam["innkeeper"]), (&json!("Tam"), &json!(true)));
    assert_eq!(tam["hirelings"], json!(true));
    assert_eq!(
        (&tam["dialogue"], &tam["lean"]),
        (&json!("greet"), &json!("feminine"))
    );
    retype(&mut harness, "Sells", "ruby, bread");
    retype(&mut harness, "Markup on ruby", "2.5");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    let tam = spawns.iter().find(|s| s["npc"] == "townsman").unwrap();
    assert_eq!(
        tam["vendor"],
        json!({"sells": ["ruby", "bread"], "markups": {"ruby": 2.5}})
    );
    retype(&mut harness, "Sells", "bread");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    let tam = spawns.iter().find(|s| s["npc"] == "townsman").unwrap();
    assert_eq!(
        tam["vendor"],
        json!({"sells": ["bread"]}),
        "its markup goes with it"
    );

    harness.key_press(egui::Key::Escape);
    testing::settle(&mut harness);
    click(&mut harness, "List…");
    type_into(&mut harness, "Filter", "ta");
    assert!(harness.query_by_label_contains("Wolf").is_none(), "filtered out");
    click(&mut harness, "Tam · 1 · vendor, innkeeper, tavern");
    wait_for(&mut harness, "NPC Townsman");
    harness.key_press(egui::Key::Delete);
    testing::settle(&mut harness);
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns.len(), 1);
    assert_eq!(spawns[0]["creature"], "wolf");
}

#[test]
fn spawn_areas_are_drawn_spawn_scatter_let_mobs_go_and_are_removed() {
    use serde_json::json;
    let dir = with_kinds();
    let mut harness = opened(&dir);
    click(&mut harness, "Spawn areas");
    wait_for(&mut harness, "No spawn areas yet");
    click(&mut harness, "Draw area");
    let m = middle(&harness);
    for (x, y) in [(-150.0, -100.0), (150.0, -100.0), (150.0, 100.0), (-150.0, 100.0)] {
        hold(&mut harness, m + egui::vec2(x, y));
    }
    click(&mut harness, "Keep area");
    wait_for(&mut harness, "Picked spawn area");
    retype(&mut harness, "Name", "Den");
    click(&mut harness, "Add spawn");
    let areas = records_saved(&mut harness, &dir, "spawn-areas");
    assert_eq!(
        (&areas[0]["name"], &areas[0]["spawns"][0]["creature"]),
        (&json!("Den"), &json!("wolf"))
    );
    assert_eq!(
        areas[0]["spawns"][0]["levels"],
        json!(2),
        "at the creature's lowest"
    );
    let points: Vec<[f64; 2]> = serde_json::from_value(areas[0]["points"].clone()).unwrap();
    let n = wanderdelve_edit::spawn_areas::mobs_for(4.0, &points);
    assert!(n > 1, "{n}");
    wait_until_shows(&mut harness, &format!("Gives {n} mobs"));

    click(&mut harness, "Scatter mobs");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns.len(), n);
    let id = areas[0]["id"].clone();
    assert!(spawns.iter().all(|s| s["spawnArea"] == id));
    click(&mut harness, "Scatter again…");
    wait_until_shows(&mut harness, &format!("in place of its {n} mobs"));
    click(&mut harness, "Cancel");
    click(&mut harness, "Reshape");
    drag(
        &mut harness,
        m + egui::vec2(150.0, 100.0),
        m + egui::vec2(220.0, 100.0),
    );
    click(&mut harness, "Keep outline");
    let reshaped = records_saved(&mut harness, &dir, "spawn-areas");
    assert_ne!(reshaped[0]["points"], areas[0]["points"]);
    assert_eq!(
        reshaped[0]["points"].as_array().unwrap().len(),
        4,
        "a corner moved, none added"
    );

    click(&mut harness, "Mobs and NPCs");
    click(&mut harness, "List…");
    harness.query_all_by_label("Wolf · 2").next().unwrap().click();
    testing::settle(&mut harness);
    click(&mut harness, "Spawn area");
    click(&mut harness, "none");
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(
        spawns.iter().filter(|s| s["spawnArea"] == id).count(),
        n - 1,
        "one let go"
    );

    click(&mut harness, "Spawn areas");
    hold(&mut harness, m);
    click(&mut harness, "Remove area…");
    click(&mut harness, "Remove it, leave its mobs");
    assert!(records_saved(&mut harness, &dir, "spawn-areas").is_empty());
    let spawns = records_saved(&mut harness, &dir, "spawns");
    assert_eq!(spawns.len(), n);
    assert!(spawns.iter().all(|s| s.get("spawnArea").is_none()));
}

#[test]
fn records_opens_the_package_s_records_and_back_returns_to_the_land() {
    let dir = package();
    let mut harness = opened(&dir);
    click(&mut harness, "Records…");
    wait_for(&mut harness, "Records of hills");
    click(&mut harness, "Loot tables");
    wait_for(&mut harness, "Pick a loot table, or add one");
    click(&mut harness, "‹ Back");
    wait_for(&mut harness, "Edit hills · main");
}

#[test]
fn land_quests_add_objectives_undo_redo_and_save() {
    let dir = package();
    let mut h = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    wait_for(&mut h, "Edit hills · main");
    click(&mut h, "Quests");
    retype(&mut h, "New quest", "The crossing");
    click(&mut h, "Add quest");
    click(&mut h, "Objectives");
    click(&mut h, "Add objective");
    click(&mut h, "Undo (Ctrl+Z)");
    assert!(h.query_by_label("Remove objective").is_none());
    click(&mut h, "Redo (Ctrl+Shift+Z)");
    wait_for(&mut h, "Remove objective");
    click(&mut h, "Rewards");
    retype(&mut h, "Copper", "25");
    click(&mut h, "Save (Ctrl+S)");
    let e = Editing::open(dir.path(), None).unwrap();
    let (_, q) = e.land_rows("quests").next().unwrap();
    assert_eq!(q["name"], "The crossing");
    assert_eq!(q["objectives"][0]["id"], "a");
    assert_eq!(q["rewards"]["money"], 25);
}

#[test]
fn a_reach_objectives_area_is_drawn_from_the_quest_as_one_step() {
    use serde_json::json;
    let dir = package();
    let mut e = Editing::open(dir.path(), None).unwrap();
    let id = e.new_quest("The crossing").unwrap();
    let mut q = e.land_rows("quests").next().unwrap().1.clone();
    q.insert(
        "objectives".into(),
        json!([{"id": "a", "bring": "pelt", "drops": [{"creature": "wolf", "chance": 1}]},
               {"id": "b", "reach": "", "text": "Get there"}]),
    );
    e.edit_quest(&id, Some(q)).unwrap();
    e.save().unwrap();
    let mut h = testing::harness(app_with(EditScreen::of(e)));
    testing::settle(&mut h);
    click(&mut h, "Quests");
    click(&mut h, "1  The crossing  (!6)");
    click(&mut h, "Objectives");
    let press = |h: &mut egui_kittest::Harness<'_, App>, last: bool| {
        let button = |h: &egui_kittest::Harness<'_, App>, click: bool| {
            let mut all = h.query_all_by_label("Draw area");
            let node = if last { all.next_back() } else { all.next() }.unwrap();
            if click { node.click() } else { node.scroll_to_me() }
        };
        button(h, false);
        testing::settle(h);
        button(h, true);
        testing::settle(h);
    };
    let corners = [(40.0, -60.0), (160.0, -60.0), (160.0, 60.0)];
    let lay = |h: &mut egui_kittest::Harness<'_, App>, keep: bool| {
        let m = middle(h);
        for (x, y) in corners {
            hold(h, m + egui::vec2(x, y));
        }
        if keep {
            click(h, "Keep area");
        }
    };
    press(&mut h, true);
    assert!(h.query_by_label("Objectives").is_none(), "out of the way");
    lay(&mut h, false);
    for _ in 0..4 {
        h.key_press(egui::Key::Escape);
        testing::settle(&mut h);
    }
    wait_for(&mut h, "Objectives");
    assert!(records_saved(&mut h, &dir, "regions").is_empty());
    press(&mut h, true);
    lay(&mut h, true);
    let area = records_saved(&mut h, &dir, "regions")[0]["id"].clone();
    let o = &records_saved(&mut h, &dir, "quests")[0]["objectives"];
    assert_eq!((&o[1]["reach"], &o[1]["mapAreas"]), (&area, &json!([area])));
    click(&mut h, "Undo (Ctrl+Z)");
    assert!(records_saved(&mut h, &dir, "regions").is_empty());
    assert_eq!(
        records_saved(&mut h, &dir, "quests")[0]["objectives"][1]["reach"],
        ""
    );

    press(&mut h, false);
    lay(&mut h, true);
    let area = records_saved(&mut h, &dir, "regions")[0]["id"].clone();
    let o = &records_saved(&mut h, &dir, "quests")[0]["objectives"][0];
    assert_eq!((&o["drops"][0]["area"], &o["mapAreas"]), (&area, &json!([area])));
}

#[test]
fn review_annotates_subjects_with_land_history_and_preserves_extra_fields() {
    let dir = package();
    let mut e = Editing::open(dir.path(), None).unwrap();
    let fields = serde_json::json!({"name":"Harbour master","custom":["a","b"]});
    e.change_note("npcs/master", fields.as_object()).unwrap();
    e.save().unwrap();
    let mut h = testing::harness(app_with(EditScreen::of(e)));
    testing::settle(&mut h);
    click(&mut h, "Zone checks");
    click(&mut h, "Finds");
    click(&mut h, "Annotate");
    click(&mut h, "Harbour master");
    type_into(&mut h, "traits (comma separated)", "quiet, watchful");
    click(&mut h, "Undo (Ctrl+Z)");
    click(&mut h, "Save (Ctrl+S)");
    let undone = Editing::open(dir.path(), None).unwrap();
    assert_eq!(undone.annotations(None, false).unwrap()[0]["note"], fields);
    click(&mut h, "Redo (Ctrl+Shift+Z)");
    click(&mut h, "Save (Ctrl+S)");
    let e = Editing::open(dir.path(), None).unwrap();
    let rows = e.annotations(None, false).unwrap();
    assert_eq!(
        rows[0]["note"]["traits"],
        serde_json::json!(["quiet", "watchful"])
    );
    assert_eq!(rows[0]["note"]["custom"], fields["custom"]);
}

#[test]
fn review_finds_a_readable_secret_and_opens_its_settings() {
    let (_dir, mut h, posts) = two_posts();
    hold(&mut h, posts[1]);
    wait_for(&mut h, "Picked object");
    type_into(&mut h, "Label", "Old sign");
    click(&mut h, "Text to read");
    type_into(&mut h, "Text to read, by clicking it", "Road north");
    click(&mut h, "It's a secret");
    click(&mut h, "Zone checks");
    click(&mut h, "Finds");
    wait_for(&mut h, "1 counted · 0 uncounted · 1 readable");
    click(&mut h, "Old sign");
    click(&mut h, "Edit object");
    wait_for(&mut h, "Picked object");
}

#[test]
fn review_checks_the_ground_around_the_camera() {
    let dir = package();
    let mut h = testing::harness(app_with(EditScreen::open(dir.path(), None)));
    wait_for(&mut h, "Edit hills · main");
    click(&mut h, "Zone checks");
    click(&mut h, "Finds");
    click(&mut h, "Traps");
    h.get_by_label("Check 500 ft around you").click();
    // A spinner turns while it checks, so the screen never settles.
    h.step();
    wait_for(&mut h, "0 traps found");
}

/// Adds the character flag "Cellar" to the package in `at`.
fn add_flag(at: &std::path::Path) {
    let mut package = Package::read(at).unwrap();
    let flag = serde_json::json!({"id": "cellar", "name": "Cellar"});
    package
        .records
        .insert("flags", "cellar", flag.as_object().unwrap().clone())
        .unwrap();
    package.write(at).unwrap();
}

#[test]
fn an_object_is_there_for_those_without_a_flag_and_then_for_all_again() {
    let (dir, mut harness, posts) = two_posts_on({
        let (dir, _) = with_objects();
        let hills = dir.path().join("hills");
        add_flag(&hills);
        let mut editing = Editing::open(&hills, None).unwrap();
        editing.read_biomes(&[dir.path().join("installed")]).unwrap();
        (dir, editing)
    });
    hold(&mut harness, posts[1]);
    wait_for(&mut harness, "Picked object");
    click(&mut harness, "Who it's there for");
    let mut check = |n: usize| {
        harness
            .query_all_by_label("Cellar")
            .nth(n)
            .unwrap()
            .scroll_to_me();
        testing::settle(&mut harness);
        harness.query_all_by_label("Cellar").nth(n).unwrap().click();
        testing::settle(&mut harness);
        let all = saved(&mut harness, &dir);
        assert!(all[0].settings.is_none(), "only the one picked");
        all[1].settings.as_ref().and_then(|s| s.get("present")).cloned()
    };
    assert_eq!(check(1), Some(serde_json::json!({"unless": ["cellar"]})));
    assert_eq!(check(1), None);
    assert_eq!(check(0), Some(serde_json::json!({"if": ["cellar"]})));
}

#[test]
fn a_quest_gives_a_flag_on_taking_it() {
    let dir = package();
    add_flag(dir.path());
    let mut h = opened(&dir);
    click(&mut h, "Quests");
    retype(&mut h, "New quest", "Rats");
    click(&mut h, "Add quest");
    click(&mut h, "Rewards");
    h.get_by_label_contains("Character flags it gives").scroll_to_me();
    testing::settle(&mut h);
    h.get_by_label_contains("Character flags it gives").click();
    testing::settle(&mut h);
    h.query_all_by_label("Cellar").next().unwrap().scroll_to_me();
    testing::settle(&mut h);
    h.query_all_by_label("Cellar").next().unwrap().click();
    testing::settle(&mut h);
    click(&mut h, "Save (Ctrl+S)");
    let e = Editing::open(dir.path(), None).unwrap();
    let (_, q) = e.land_rows("quests").next().unwrap();
    assert_eq!(q["flags"], serde_json::json!({"accept": ["cellar"]}));
}
