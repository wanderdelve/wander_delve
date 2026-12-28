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
    let (dir, folder, set) = wanderdelve_source::testing::set_with(&mut package);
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
    let drawn = crate::editor::tiles::Drawn {
        grounds: Default::default(),
        catalogue: crate::packages::catalogue(&set),
        objects: std::sync::Arc::new(wanderdelve_edit::growing::Objects::read(&set).unwrap()),
        slug: package.manifest.slug.clone(),
    };
    h.state().0.tiles.as_ref().unwrap().set_objects(drawn);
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
    for gone in ["Raise", "Zones", "Graveyards", "Show too steep to walk"] {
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
fn a_mobs_patrol_is_drawn_on_the_floor_it_walks() {
    let (_dir, mut h) = cellar(Harness::builder());
    let patrol = serde_json::json!({"points": [[144, 108], [152, 108], [152, 124]]});
    let changes = serde_json::Map::from_iter([("patrol".to_string(), patrol)]);
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.change_units(&["goblin0".into()], &changes).unwrap();
    h.state_mut().0.brush.tool = Tool::Unit;
    h.state_mut().0.uniting.markers.picked = Some("goblin0".into());
    h.run_ok();
    let walked = &h.state().0.uniting.walked.as_ref().expect("worked out").1;
    let heights: Vec<f64> = walked.points.iter().map(|p| p[1]).collect();
    assert_eq!(heights, [10.0, 10.0, 10.0], "on the floor, not at 0");
    assert_eq!(walked.blocked, Vec::<usize>::new());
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
fn a_linkstone_is_placed_given_its_look_connected_moved_and_removed() {
    use wanderdelve_edit::linkstones::PackageStone;
    use wanderdelve_render::ground::tiles::TileSource;
    let (_dir, mut h) = cellar(Harness::builder());
    press(&mut h, "Linkstones");
    let stones = |h: &Window| -> Vec<PackageStone> {
        let screen = &h.state().0;
        screen.editing.as_ref().unwrap().package_linkstones()
    };
    click_at(&mut h, [145.0, 10.0, 118.0]);
    assert_eq!(h.state().0.problem, None);
    let first = stones(&h).remove(0).stone;
    assert_eq!(
        (&*first.name, first.at[1], first.yaw),
        ("linkstone-1", 10.0, 0.0),
        "on the floor, facing you"
    );
    h.get_by_label("Connected to nothing");
    let holder = |h: &Window| h.state().0.linkstone_holders().remove(0);
    assert!(holder(&h).kind.ends_with("stone-plinth"));
    h.get_by_label("Holder").click();
    h.run_ok();
    press(&mut h, "Iron claws");
    assert!(holder(&h).kind.ends_with("iron-claws"));
    press(&mut h, "Turns those who arrive");
    assert_eq!(stones(&h)[0].stone.arrive, Some(0.0));
    h.get_by_label("to face");
    press(&mut h, "Turns those who arrive");
    assert_eq!(stones(&h)[0].stone.arrive, None);
    h.get_by_label("Title").click();
    h.run_ok();
    h.get_by_label("Title").type_text("The Deeps");
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert_eq!(stones(&h)[0].stone.title.as_deref(), Some("The Deeps"));
    h.get_by_label("Fog runs").click();
    h.run_ok();
    press(&mut h, "Down");
    assert_eq!(stones(&h)[0].stone.flow.as_deref(), Some("down"));
    let screen = &h.state().0;
    assert_eq!(screen.linkstone_shapes(&h.ctx).len(), 1, "lit");
    let shown = screen.tiles.as_ref().unwrap().ghost_objects();
    assert_eq!(shown.len(), 1);
    assert!(shown[0].kind.ends_with("iron-claws") && shown[0].height > 4.0);

    click_at(&mut h, [152.0, 10.0, 110.0]);
    assert_eq!(stones(&h).len(), 2);
    h.get_by_label("Connect to").click();
    h.run_ok();
    press(&mut h, "linkstone-1 in cellar");
    assert!(stones(&h).iter().all(|s| s.connected.len() == 1), "both ways");
    press(&mut h, "Disconnect");
    assert!(stones(&h).iter().all(|s| s.connected.is_empty()));
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(
        stones(&h).iter().all(|s| s.connected.len() == 1),
        "one change each"
    );
    press(&mut h, "Remove");
    let left = stones(&h);
    assert_eq!((left.len(), left[0].connected.len()), (1, 0));
}

#[test]
fn the_button_lists_a_portal_joined_to_nothing_and_goes_there() {
    let (_dir, mut h) = cellar(Harness::builder());
    // Its goblins could attack you as you come in.
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    let goblins: Vec<String> = editing.units().into_iter().map(|u| u.id).collect();
    editing.remove_units(&goblins).unwrap();
    ready(&mut h);
    // The World's origins, and its way out standing 2 ft off its doorway.
    h.get_by_label("2 not ready");
    press(&mut h, "Portals");
    click_at(&mut h, [145.0, 10.0, 118.0]);
    ready(&mut h);
    press(&mut h, "3 not ready");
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
    press(&mut h, "Linkstones");
    click_at(&mut h, [150.0, 10.0, 106.0]);
    click_at(&mut h, [138.0, 10.0, 106.0]);
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.tilt) = (glam::Vec3::new(144.0, 34.0, 132.0), -42.0);
    picture(&mut h, &gpu, "editor-dungeon-linkstones.png");
}

#[test]
fn a_play_test_flown_to_starts_at_the_portal_or_with_none_the_linkstone() {
    let (_dir, mut h) = cellar(Harness::builder());
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    let inside = wanderdelve_edit::linkstones::LinkstoneChange {
        y: Some(10.0),
        ..Default::default()
    };
    let stone = editing.add_linkstone("deep", [112.0, 108.0], &inside).unwrap();
    let near = |at: Option<[f64; 3]>, x: f64, z: f64| {
        let [ax, _, az] = at.unwrap();
        (ax - x).hypot(az - z) < 5.0
    };
    assert!(near(first_way_in(editing), 116.0, 130.0));
    editing.remove_portal("door").unwrap();
    assert!(near(first_way_in(editing), 112.0, 108.0));
    editing.remove_linkstone(&stone.id).unwrap();
    assert_eq!(first_way_in(editing), None);
}

#[test]
fn a_bosss_spot_is_placed_by_a_click_on_the_floor_and_cleared() {
    let (_dir, mut h) = cellar(Harness::builder());
    h.state_mut().0.brush.tool = Tool::Unit;
    h.state_mut().0.uniting.markers.picked = Some("goblin0".into());
    h.state_mut().0.uniting.adding = Some(units::Adding::Spot("perch".into()));
    h.run_ok();
    click_at(&mut h, [145.0, 10.0, 118.0]);
    let screen = &h.state().0;
    assert_eq!(screen.problem, None);
    assert!(screen.uniting.adding.is_none(), "placed once");
    let spots = screen.unit_picked().unwrap().spots();
    let [x, y, z] = spots["perch"];
    assert!((x - 145.0).abs() < 1.0 && (z - 118.0).abs() < 1.0, "{x} {y} {z}");
    assert_eq!(y, 10.0, "on the floor");
    h.state_mut().0.put_boss_spot("perch", None);
    let u = h.state().0.unit_picked().unwrap();
    assert!(
        u.spots().is_empty() && !u.settings.contains_key("spots"),
        "cleared"
    );
}
