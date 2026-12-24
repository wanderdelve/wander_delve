//! The Graph tool in a dungeon open in the editor.

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_edit::Editing;
use wanderdelve_edit::graph::SpaceKind;

use super::super::caves::tests::{Window, press};
use super::*;
use crate::Shared;
use crate::editor::brush::Tool;
use crate::screen::Screen;
use crate::testing;

/// The test World's cellar open in the editor.
pub(in crate::screens::edit) fn cellar(
    builder: HarnessBuilder<(EditScreen, Shared)>,
) -> (tempfile::TempDir, Window) {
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
    (dir, h)
}

/// Clicks the graph's view at `at`, in the layout's pixels.
pub(in crate::screens::edit) fn click_graph(h: &mut Window, at: [f32; 2]) {
    let screen = &h.state().0;
    let (_, laid) = screen.graph_laid().unwrap();
    let fit = Fit::of(&laid, screen.view_rect.unwrap());
    let pos = fit.screen(at);
    h.event(egui::Event::PointerMoved(pos));
    h.run_ok();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_ok();
    }
}

pub(in crate::screens::edit) fn graph(h: &Window) -> Graph {
    h.state().0.editing.as_ref().unwrap().graph().unwrap()
}

/// The layout's pixels in the middle of section `n`'s box, under its spaces.
pub(in crate::screens::edit) fn in_section(h: &Window, n: usize) -> [f32; 2] {
    let (_, laid) = h.state().0.graph_laid().unwrap();
    let [l, _, r, b] = laid.sections[n];
    [(l + r) / 2.0, b - 8.0]
}

#[test]
fn the_graph_is_only_a_dungeons_and_takes_the_views_place() {
    let (_dir, h) = super::super::caves::tests::window(Harness::builder());
    assert!(h.query_by_label("Graph").is_none(), "not on a Land");
    let (_dir, mut h) = cellar(Harness::builder());
    press(&mut h, "Graph");
    assert_eq!(h.state().0.brush.tool, Tool::Graph);
    assert!(h.query_by_label_contains("No sections yet").is_some());
    assert!(h.query_by_label("Level").is_none());
}

#[test]
fn sections_are_added_named_moved_and_removed_in_the_panel() {
    let (_dir, mut h) = cellar(Harness::builder());
    press(&mut h, "Graph");
    for name in ["Main floor", "Tower"] {
        h.state_mut().0.graphing.new_section = name.into();
        h.run_ok();
        press(&mut h, "Add section");
    }
    let g = graph(&h);
    assert_eq!(g.sections.len(), 2);
    assert_eq!(h.state().0.graphing.picked, Some(Picked::Section("tower".into())));
    press(&mut h, "Earlier");
    assert_eq!(graph(&h).sections[0].id, "tower");
    h.state_mut().0.go_back(false);
    h.run_ok();
    assert_eq!(graph(&h).sections[0].id, "main-floor", "a move is undone");
    press(&mut h, "Remove");
    assert_eq!(graph(&h).sections.len(), 1);
    assert_eq!(h.state().0.graphing.picked, None);
}

#[test]
fn a_click_in_a_section_adds_a_space_and_its_settings_change_it() {
    let (_dir, mut h) = cellar(Harness::builder());
    press(&mut h, "Graph");
    for name in ["Main floor", "Tower"] {
        h.state_mut().0.graphing.new_section = name.into();
        h.run_ok();
        press(&mut h, "Add section");
    }
    let at = in_section(&h, 0);
    click_graph(&mut h, at);
    let g = graph(&h);
    assert_eq!(g.sections[0].spaces, ["new-space"]);
    assert_eq!(
        h.state().0.graphing.picked,
        Some(Picked::Space("new-space".into()))
    );
    assert!(h.query_by_label("Encounters").is_some());
    let right = h.ctx.content_rect().right();
    for node in h.root().children_recursive() {
        let Some(at) = node.accesskit_node().bounding_box() else {
            continue;
        };
        assert!(
            at.x1 as f32 <= right + 1.0,
            "{:?} runs out of the panel",
            node.accesskit_node().label()
        );
    }

    h.get_by_label("Kind").click();
    h.run_ok();
    press(&mut h, "boss");
    assert_eq!(graph(&h).spaces[0].kind, SpaceKind::Boss);
    h.get_by_label("Section").click();
    h.run_ok();
    press(&mut h, "Tower");
    assert_eq!(graph(&h).section_of("new-space").unwrap().id, "tower");

    let (_, laid) = h.state().0.graph_laid().unwrap();
    let [x, y] = laid.spaces["new-space"];
    click_graph(&mut h, [x, y + 200.0]);
    assert_eq!(h.state().0.graphing.picked, None, "a click outside lets go");
    click_graph(&mut h, [x, y]);
    assert_eq!(
        h.state().0.graphing.picked,
        Some(Picked::Space("new-space".into()))
    );
    press(&mut h, "Remove");
    assert!(graph(&h).spaces.is_empty());
}
