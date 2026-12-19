//! A dungeon open in the editor: its tools, and where things go in it.

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_edit::Editing;

use super::caves::tests::{Window, click_at, picture, press};
use super::review::tests::ready;
use super::*;
use crate::screen::Screen;
use crate::testing;

/// The test World's cellar open, its floor at 10 ft, seen from over its east room.
fn cellar(builder: HarnessBuilder<(EditScreen, Shared)>) -> (tempfile::TempDir, Window) {
    let mut package = wanderdelve_source::testing::dungeon_world();
    let (dir, folder, _) = wanderdelve_source::testing::set_with(&mut package);
    let mut editing = Editing::open_dungeon(&folder, wanderdelve_source::testing::DUNGEON).unwrap();
    let stock = [
        wanderdelve_source::testing::folder(),
        wanderdelve_source::testing::stock_folder(),
    ];
    editing.read_biomes(&stock).unwrap();
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (screen, shared): &mut (EditScreen, Shared)| {
            crate::theme::install(ui.ctx());
            screen.ui(ui, shared);
        },
        (EditScreen::of(editing), testing::fileless()),
    );
    h.run_ok();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(140.0, 60.0, 180.0), 180.0, -40.0);
    h.run_ok();
    (dir, h)
}

#[test]
fn a_dungeons_tools_place_things_on_the_floor_pointed_at_or_at_the_level() {
    let (_dir, mut h) = cellar(Harness::builder());
    assert_eq!(h.state().0.brush.tool, Tool::Structure);
    for gone in [
        "Raise",
        "Zones",
        "Graveyards",
        "Play-test",
        "Show too steep to walk",
    ] {
        let there = h.query_by_label(gone);
        assert!(there.is_none_or(|n| n.accesskit_node().is_disabled()), "{gone}");
    }
    h.state_mut().0.level = 4.0;
    h.state_mut().0.structure.kind = Some("cellar".into());
    click_at(&mut h, [140.0, 4.0, 40.0]);
    let screen = &h.state().0;
    assert_eq!(screen.problem, None);
    let placed = screen.editing.as_ref().unwrap().structures();
    let new = placed.iter().find(|p| p.id != "rooms").expect("another");
    assert_eq!(new.at[1], 4.0, "at the level");

    press(&mut h, "Object");
    h.state_mut().0.object.arm("stock-objects:barrel");
    click_at(&mut h, [145.0, 10.0, 118.0]);
    let screen = &h.state().0;
    assert_eq!(screen.problem, None);
    let heights: Vec<Option<f64>> = screen
        .editing
        .as_ref()
        .unwrap()
        .terrain()
        .read_placed(|placed| placed.all().map(|p| p.y()).collect());
    assert_eq!(heights, [Some(10.0)], "on the floor");
}

#[test]
fn a_portals_end_is_placed_joined_sized_colored_moved_and_removed() {
    let (_dir, mut h) = cellar(Harness::builder());
    press(&mut h, "Portals");
    let ends = |h: &Window| h.state().0.editing.as_ref().unwrap().portals_seen();
    let door = ends(&h).remove(0);
    assert_eq!(door.joined.as_ref().map(|o| o.place()), Some("main"));
    click_at(&mut h, [145.0, 10.0, 118.0]);
    assert_eq!(h.state().0.problem, None);
    let new = |h: &Window| ends(h).into_iter().find(|e| e.portal.id != "door");
    let end = new(&h).expect("another");
    assert_eq!(
        (&*end.portal.name, end.portal.at[1]),
        ("portal-1", 10.0),
        "on the floor"
    );
    assert_eq!(end.portal.yaw, 0.0, "facing you");
    h.get_by_label("Joined to nothing");

    h.get_by_label("Pattern").click();
    h.run_ok();
    press(&mut h, "Ink veins");
    assert_eq!(new(&h).unwrap().portal.pattern.as_deref(), Some("ink-veins"));
    press(&mut h, "Usual look");
    assert_eq!(new(&h).unwrap().portal.pattern, None);

    let name = h.get_by_label("Name");
    name.click();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label("Name").type_text("well");
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert_eq!(new(&h).unwrap().portal.name, "well");
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(new(&h).unwrap().portal.name, "portal-1", "one change each");
    press(&mut h, "Remove");
    assert!(new(&h).is_none() && ends(&h).len() == 1);
}

#[test]
fn the_button_lists_a_portal_joined_to_nothing_and_goes_there() {
    let (_dir, mut h) = cellar(Harness::builder());
    ready(&mut h);
    h.get_by_label("1 not ready"); // the World's origins
    press(&mut h, "Portals");
    click_at(&mut h, [145.0, 10.0, 118.0]);
    ready(&mut h);
    press(&mut h, "2 not ready");
    let before = h.state().0.fly.unwrap().at;
    press(&mut h, "portal portal-1: it isn't joined to another end");
    assert_ne!(h.state().0.fly.unwrap().at, before);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_a_dungeon() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = cellar(Harness::builder().wgpu());
    picture(&mut h, &gpu, "editor-dungeon.png");
    press(&mut h, "Portals");
    click_at(&mut h, [145.0, 10.0, 112.0]);
    picture(&mut h, &gpu, "editor-dungeon-portals.png");
}
