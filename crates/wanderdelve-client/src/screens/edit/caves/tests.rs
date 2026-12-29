use super::*;
use crate::screen::Screen;
use crate::{Shared, testing};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_edit::Editing;
use wanderdelve_source::Package;

pub(in crate::screens::edit) type Window = Harness<'static, (EditScreen, Shared)>;

/// Flat ground at 10 ft west of x 800, and a hill 160 ft up east of x 840, steep between.
pub(in crate::screens::edit) fn window(
    builder: HarnessBuilder<(EditScreen, Shared)>,
) -> (tempfile::TempDir, Window) {
    let (dir, installed) = crate::edit_screen_tests::with_biomes();
    // A cave theme, scattering a rock over floors.
    let themes = installed.join("bio/assets/cave-themes");
    std::fs::create_dir_all(&themes).unwrap();
    let meta = json!({"name": "Grotto", "file": "grotto.cave-theme.json"});
    std::fs::write(themes.join("grotto.json"), meta.to_string()).unwrap();
    let def = json!({"rock": [90, 90, 90], "floor": [120, 110, 100], "grain": "smooth",
        "scatters": [{"objects": ["rock"], "spacing": 6}]});
    std::fs::write(themes.join("grotto.cave-theme.json"), def.to_string()).unwrap();
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
    let wolf = json!({"id": "wolf", "name": "Wolf", "levels": [2, 6]});
    let wolf = wolf.as_object().unwrap().clone();
    package.records.insert("creatures", "wolf", wolf).unwrap();
    let ground = &mut package.lands.get_mut("main").unwrap().ground;
    for gz in 0..=512 {
        for gx in 101..=512 {
            ground.set_height(gx, gz, 40 + (gx as i32 - 100).min(5) * 120);
        }
    }
    package.write(&hills).unwrap();
    let mut editing = Editing::open(&hills, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (screen, shared): &mut (EditScreen, Shared)| {
            crate::theme::install(ui.ctx());
            screen.ui(ui, shared);
        },
        (EditScreen::of(editing), testing::fileless()),
    );
    h.run_ok();
    // Low over the flat, looking east at the hillside along z 800.
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(700.0, 40.0, 800.0), 90.0, -10.0);
    h.run_ok();
    (dir, h)
}

/// Presses `label`, scrolled to first.
pub(in crate::screens::edit) fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_ok();
    h.get_by_label(label).click();
    h.run_ok();
}

/// Clicks the view where (x, y, z) shows.
pub(in crate::screens::edit) fn click_at(h: &mut Window, at: Place) {
    let screen = &h.state().0;
    let rect = screen.view_rect.unwrap();
    let camera = screen.fly.as_ref().unwrap().camera(rect.width() / rect.height());
    let view = Seen::of(&camera, rect, screen.editing.as_ref().unwrap());
    let [x, y] = view.screen([at[0], at[2]], at[1]).unwrap();
    let pos = egui::pos2(x, y);
    h.event(egui::Event::PointerMoved(pos));
    h.run_ok();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run_ok();
    }
}

/// Opens an entrance in the hillside at `z`.
pub(in crate::screens::edit) fn open_at(h: &mut Window, z: f64) {
    press(h, "Pick entrances");
    press(h, "Cave entrance");
    let height = h
        .state()
        .0
        .editing
        .as_ref()
        .unwrap()
        .terrain()
        .height_at(812.0, z);
    click_at(h, [812.0, height.unwrap(), z]);
}

pub(in crate::screens::edit) fn caves(h: &Window) -> Arc<Vec<Arc<DrawnCave>>> {
    h.state().0.drawn_caves()
}

#[test]
fn a_click_on_a_hillside_opens_an_entrance_and_one_on_its_dot_picks_it() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    let all = caves(&h);
    assert_eq!(h.state().0.caves.says, "");
    assert_eq!((all.len(), all[0].slug.as_str()), (1, "cave-1"));
    let e = all[0].laid[0].entrance.clone();
    assert_eq!((e.yaw, e.width, e.length), (90.0, 18.0, 48), "the way you look");
    assert_eq!(h.state().0.caves.picked.as_deref(), Some("e1"));
    assert!(h.query_by_label("Entrance e1 into cave-1").is_some());

    press(&mut h, "Mine");
    h.get_by_label("Length").click();
    h.run_ok();
    press(&mut h, "64 ft");
    let e = caves(&h)[0].laid[0].entrance.clone();
    assert_eq!((e.style.as_str(), e.length), ("mine", 64));
    press(&mut h, "Lock its mouth");
    assert!(caves(&h)[0].laid[0].locked);
    press(&mut h, "Lock its mouth");

    press(&mut h, "Pick entrances");
    click_at(&mut h, [700.0 + 60.0, 10.0, 830.0]);
    assert_eq!(h.state().0.caves.picked, None, "a click off it lets go");
    click_at(&mut h, e.mouth);
    assert_eq!(h.state().0.caves.picked.as_deref(), Some("e1"));
    press(&mut h, "Delete entrance");
    assert!(caves(&h).iter().all(|c| c.laid.is_empty()));
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(caves(&h)[0].laid.len(), 1);
}

#[test]
fn an_entrance_that_cant_go_there_says_why() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Pick entrances");
    press(&mut h, "Cave entrance");
    click_at(&mut h, [760.0, 10.0, 800.0]);
    assert!(caves(&h).is_empty());
    let tool = &h.state().0.caves;
    assert!(
        tool.refused && tool.says.starts_with("It can't: "),
        "{}",
        tool.says
    );
    assert!(!h.state().0.editing.as_ref().unwrap().can_undo());
}

#[test]
fn the_panel_names_the_cave_and_takes_you_in_and_out() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    press(&mut h, "Pick entrances");
    press(&mut h, "Go inside");
    let in_cave = |h: &Window| {
        let s = &h.state().0;
        let at = s.fly.as_ref().unwrap().at.to_array().map(f64::from);
        s.editing.as_ref().unwrap().terrain().cave_at(at)
    };
    assert_eq!(in_cave(&h).as_deref(), Some("cave-1"));
    h.run_ok();
    assert!(
        h.state().0.under.is_none(),
        "there's no ground to point at from inside"
    );
    press(&mut h, "Go outside");
    assert_eq!(in_cave(&h), None);

    h.get_by_label("Cave name").focus();
    h.run_ok();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.get_by_label("Cave name").type_text("The Deep Den");
    h.run_ok();
    h.key_press(Key::Tab);
    h.run_ok();
    assert_eq!(caves(&h)[0].slug, "the-deep-den");
    assert_eq!(h.state().0.caves.current.as_deref(), Some("the-deep-den"));
    press(&mut h, "Hewn");
    assert_eq!(caves(&h)[0].record["hewn"], true);
    let west = caves(&h)[0].laid[0].entrance.mouth[0];
    press(&mut h, "East");
    assert_eq!(caves(&h)[0].laid[0].entrance.mouth[0], west + 8.0);
    press(&mut h, "Delete cave");
    assert!(caves(&h).is_empty(), "{}", h.state().0.caves.says);
}

#[test]
fn a_themed_cave_scatters_its_themes_things_from_a_seed_rolled_again() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    press(&mut h, "Pick entrances");
    let button = h.get_by_label("Scatter its theme's things");
    assert!(button.accesskit_node().is_disabled(), "no theme yet");
    let theme = {
        let editing = h.state().0.editing.as_ref().unwrap();
        editing.cave_looks("cave-themes")[0].name.clone()
    };
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing
        .cave_op(&json!({"op": "caveTheme", "net": "cave-1", "theme": theme}))
        .unwrap();
    editing.end_stroke();
    h.run_ok();
    press(&mut h, "Scatter its theme's things");
    let says = h.state().0.caves.says.clone();
    assert!(says.starts_with("Scattered "), "{says}");
    press(&mut h, "Another");
    assert_eq!(h.state().0.caves.scatter_seed, 1);
    assert!(h.state().0.caves.says.starts_with("Scattered "));
}

#[test]
fn a_region_is_drawn_round_where_you_are_in_the_theme_picked_and_taken_away() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    press(&mut h, "Pick entrances");
    let here = h.get_by_label("Here");
    assert!(here.accesskit_node().is_disabled(), "no theme picked");
    let theme = {
        let editing = h.state().0.editing.as_ref().unwrap();
        editing.cave_looks("cave-themes")[0].name.clone()
    };
    let floor = caves(&h)[0].air.spans_at(850.0, 800.0)[0].floor as f32;
    h.state_mut().0.caves.region_theme = Some(theme.clone());
    h.state_mut().0.fly.as_mut().unwrap().at = glam::Vec3::new(850.0, floor + 5.0, 800.0);
    h.run_ok();
    press(&mut h, "Here");
    let says = h.state().0.caves.says.clone();
    assert_eq!(says, "Region r1 added.");
    let regions = caves(&h)[0].cave_regions();
    assert_eq!((regions.len(), regions[0].theme.as_str()), (1, theme.as_str()));
    assert_eq!(regions[0].sphere.as_ref().unwrap().radius, 30.0);
    assert_eq!(caves(&h)[0].regions.len(), 1, "drawn in its theme");
    // A cave carved by hand has no drafted caverns to cover.
    press(&mut h, "This cavern");
    assert!(h.state().0.caves.refused, "{}", h.state().0.caves.says);
    h.get_by_label("Region r1, a sphere");
    press(&mut h, "Remove");
    assert!(caves(&h)[0].cave_regions().is_empty());
}

#[test]
fn a_cave_is_flooded_from_where_you_are_its_pool_turned_to_lava_and_drained() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    press(&mut h, "Pick entrances");
    let floor = caves(&h)[0].air.spans_at(850.0, 800.0)[0].floor as f32;
    h.state_mut().0.fly.as_mut().unwrap().at = glam::Vec3::new(850.0, floor + 5.0, 800.0);
    h.run_ok();
    press(&mut h, "Flood from here");
    let says = h.state().0.caves.says.clone();
    assert!(says.starts_with("Pool "), "{says}");
    let pools = caves(&h)[0].pool_records().to_vec();
    assert_eq!(pools.len(), 1);
    let (id, r) = &pools[0];
    assert_eq!(r["level"], json!(f64::from(floor) + 3.0));
    assert!(!caves(&h)[0].pools.is_empty(), "it floods the cave");

    press(&mut h, "Holds");
    press(&mut h, "lava");
    assert_eq!(caves(&h)[0].pool_records()[0].1["liquid"], "lava");
    press(&mut h, "Steady");
    press(&mut h, "Lights the cave");
    let light = caves(&h)[0].pool_records()[0].1["light"].clone();
    assert_eq!(light, json!({"on": false, "steady": true}));
    press(&mut h, "Moving");
    assert_eq!(
        caves(&h)[0].pool_records()[0].1["flow"],
        json!({"way": 0, "speed": 3})
    );
    press(&mut h, "Drain");
    assert!(caves(&h)[0].pool_records().is_empty(), "pool {id} drained");
}

#[test]
fn a_spawn_area_over_a_cave_can_stand_its_mobs_on_the_caves_floors() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    let id = {
        let editing = h.state_mut().0.editing.as_mut().unwrap();
        let outline = vec![[780.0, 780.0], [880.0, 780.0], [880.0, 820.0], [780.0, 820.0]];
        let (a, _) = editing
            .add_spawn_area("Den", outline, Vec::new(), false, 0)
            .unwrap();
        editing.end_stroke();
        a.id
    };
    let screen = &mut h.state_mut().0;
    screen.brush.tool = crate::editor::brush::Tool::SpawnArea;
    screen.spawning.picked = Some(id.clone());
    h.run_ok();
    press(&mut h, "Stands in");
    press(&mut h, "cave cave-1");
    let cave = |h: &Window| {
        h.state()
            .0
            .editing
            .as_ref()
            .unwrap()
            .spawn_area(&id)
            .unwrap()
            .cave
    };
    assert_eq!(cave(&h), "cave-1");
    press(&mut h, "Stands in");
    press(&mut h, "the ground");
    assert_eq!(cave(&h), "");
}

/// Saves the window as it looks, the world drawn under what's over it, as `target/screens/<name>`.
pub(in crate::screens::edit) fn picture(h: &mut Window, gpu: &wanderdelve_render::Gpu, name: &str) {
    use wanderdelve_render::{Offscreen, Renderer};
    h.state_mut().1.view_texture = None;
    h.run_ok();
    let shot = {
        let view = h.state().1.view.as_ref().unwrap();
        let mut renderer = Renderer::new(gpu);
        renderer.sky = view.sky;
        renderer.fogged = view.fogged;
        renderer.ground = view.ground.clone();
        renderer.shapes = view.shapes.clone();
        renderer.figures = view.figures.clone();
        renderer.left_out = view.left_out.clone();
        renderer.settle(gpu, &view.camera);
        let shot = Offscreen::new(gpu, view.size.0, view.size.1);
        renderer.draw(gpu, &view.camera, &shot.view(), view.size);
        shot.read(gpu)
    };
    let size = [shot.width() as usize, shot.height() as usize];
    let seen = egui::ColorImage::from_rgba_unmultiplied(size, shot.as_raw());
    let texture = h.ctx.load_texture("world", seen, Default::default());
    h.state_mut().1.view_texture = Some(texture.id());
    h.run_ok();
    let dir = crate::testing::pictures_dir();
    h.render().unwrap().save(dir.join(name)).unwrap();
}

#[test]
fn flying_down_twice_running_goes_into_the_rock_and_up_comes_out() {
    use wanderdelve_render::Within;
    let (_dir, mut h) = window(Harness::builder().with_step_dt(1.0 / 60.0));
    let within = |h: &Window| h.state().1.view.as_ref().unwrap().within;
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    fly.at = [700.0, 17.0, 800.0].into();
    h.run_ok();
    let down = |h: &mut Window, frames| {
        h.key_down(Key::F);
        h.run_steps(frames);
        h.key_up(Key::F);
        h.run_steps(1);
    };
    down(&mut h, 30);
    assert_eq!(within(&h), Within::Air, "once, it stays over the ground");
    h.run_steps(60);
    h.key_down(Key::F);
    h.key_up(Key::F);
    down(&mut h, 60);
    assert_eq!(within(&h), Within::Rock);
    assert!(h.query_by_label(super::super::ROCK_HINT).is_some());
    assert!(h.state().0.under.is_none(), "there's no ground to point at");
    h.key_down(Key::Space);
    h.run_steps(300);
    h.key_up(Key::Space);
    h.run_steps(2);
    assert_eq!(within(&h), Within::Air);
    assert!(h.query_by_label(super::super::HINT).is_some());
}

#[test]
fn the_floor_view_shows_only_floors_coloured_by_who_walks_there_and_finds_the_lips() {
    use wanderdelve_render::ground::caves::CavesAs;
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    press(&mut h, "Pick entrances");
    press(&mut h, "Show only the floors");
    assert_eq!(h.state().0.caves_shown(), CavesAs::Floors);
    let drawn = |h: &Window| {
        let tiles = h.state().0.tiles.clone().expect("the editor's tiles");
        wanderdelve_render::ground::TileSource::cave_mesh(&*tiles, "cave-1").unwrap()
    };
    let floors = drawn(&h);
    assert!(!floors.is_empty() && floors.iter().all(|v| v.normal[1] > 0.3 && v.ground == 1.0));
    press(&mut h, "Colour them by who walks there");
    assert_eq!(h.state().0.caves_shown(), CavesAs::Walkable);
    let walkable = drawn(&h);
    assert_eq!(walkable.len(), floors.len());
    assert_ne!(walkable[0].color, floors[0].color, "coloured by who walks there");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while h.state().0.caves.floors.finding() {
        assert!(std::time::Instant::now() < deadline, "never found");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_ok();
    }
    h.run_ok();
    assert_eq!(h.state().0.caves.floors.failed, None);
    // Another tool shows the caves as played; coming back shows the floors again.
    press(&mut h, "Paint");
    assert_eq!(h.state().0.caves_shown(), CavesAs::Played);
    assert!(drawn(&h).len() > floors.len(), "walls and roof too");
    press(&mut h, "Pick entrances");
    press(&mut h, "Show only the floors");
    assert_eq!(h.state().0.caves_shown(), CavesAs::Played);
}
