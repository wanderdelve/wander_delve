use super::*;
use crate::screen::Screen;
use crate::{Shared, testing};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_edit::Editing;
use wanderdelve_source::Package;

type Window = Harness<'static, (EditScreen, Shared)>;

/// Flat ground at 10 ft west of x 800, and a hill 160 ft up east of x 840, steep between.
fn window(builder: HarnessBuilder<(EditScreen, Shared)>) -> (tempfile::TempDir, Window) {
    let (dir, installed) = crate::edit_screen_tests::with_biomes();
    let hills = dir.path().join("hills");
    let mut package = Package::read(&hills).unwrap();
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
    h.run();
    // Low over the flat, looking east at the hillside along z 800.
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(700.0, 40.0, 800.0), 90.0, -10.0);
    h.run();
    (dir, h)
}

fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

/// Clicks the view where (x, y, z) shows.
fn click_at(h: &mut Window, at: Place) {
    let screen = &h.state().0;
    let rect = screen.view_rect.unwrap();
    let camera = screen.fly.as_ref().unwrap().camera(rect.width() / rect.height());
    let view = Seen {
        camera: &camera,
        rect,
        editing: screen.editing.as_ref().unwrap(),
    };
    let [x, y] = view.screen([at[0], at[2]], at[1]).unwrap();
    let pos = egui::pos2(x, y);
    h.event(egui::Event::PointerMoved(pos));
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

/// Opens an entrance in the hillside at `z`.
fn open_at(h: &mut Window, z: f64) {
    press(h, "Caves");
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

fn caves(h: &Window) -> Arc<Vec<Arc<DrawnCave>>> {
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
    press(&mut h, "Caves");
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
    press(&mut h, "Go inside");
    let in_cave = |h: &Window| {
        let s = &h.state().0;
        let at = s.fly.as_ref().unwrap().at.to_array().map(f64::from);
        s.editing.as_ref().unwrap().terrain().cave_at(at)
    };
    assert_eq!(in_cave(&h).as_deref(), Some("cave-1"));
    h.run();
    assert!(
        h.state().0.under.is_none(),
        "there's no ground to point at from inside"
    );
    press(&mut h, "Go outside");
    assert_eq!(in_cave(&h), None);

    h.get_by_label("Cave name").focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label("Cave name").type_text("The Deep Den");
    h.run();
    h.key_press(Key::Tab);
    h.run();
    assert_eq!(caves(&h)[0].slug, "the-deep-den");
    assert_eq!(h.state().0.caves.current.as_deref(), Some("the-deep-den"));
    press(&mut h, "Hewn");
    assert_eq!(caves(&h)[0].record["hewn"], true);
    let west = caves(&h)[0].laid[0].entrance.mouth[0];
    press(&mut h, "East");
    assert_eq!(caves(&h)[0].laid[0].entrance.mouth[0], west + 8.0);
    h.get_by_label("Delete cave").scroll_to_me();
    h.run();
    press(&mut h, "Delete cave");
    assert!(caves(&h).is_empty(), "{}", h.state().0.caves.says);
}
