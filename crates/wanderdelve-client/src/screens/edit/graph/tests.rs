//! The Graph tool working in a flow.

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

/// The test World's cellar, an instanced Land, open in the editor working in its one flow.
pub(in crate::screens::edit) fn cellar(
    builder: HarnessBuilder<(EditScreen, Shared)>,
) -> (tempfile::TempDir, Window) {
    use wanderdelve_source::testing::{DUNGEON, dungeon_world, set_with};
    let mut package = dungeon_world();
    let (dir, folder, set) = set_with(&mut package);
    let mut editing = Editing::open(&folder, Some(DUNGEON)).unwrap();
    let flow = editing.add_flow("Cellar", &[120.0, 120.0]).unwrap();
    editing.pick_flow(Some(&flow.id)).unwrap();
    editing.end_stroke();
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
    let fit = screen.graph_fit(&laid).unwrap();
    let pos = fit.screen(at);
    h.event(egui::Event::PointerMoved(pos));
    h.run_ok();
    // One step between, since run_ok steps on while the dungeon loads, and a press that long
    // isn't a click.
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    h.run_ok();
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
fn the_graph_takes_the_views_place_in_a_dungeon() {
    let (_dir, mut h) = cellar(Harness::builder());
    press(&mut h, "Graph");
    assert_eq!(h.state().0.brush.tool, Tool::Graph);
    assert!(h.query_by_label_contains("No sections yet").is_some());
    assert!(h.query_by_label("Level").is_none());
    assert!(
        h.query_by_label(super::super::you::HINT).is_none(),
        "nothing to fly over"
    );
}

#[test]
fn on_a_land_the_graph_is_the_flow_worked_ins_once_one_is_picked() {
    let (_dir, mut h) = super::super::caves::tests::window(Harness::builder());
    press(&mut h, "Graph");
    assert!(h.query_by_label_contains("No flows yet").is_some());
    assert!(
        h.query_by_label(super::super::you::HINT).is_some(),
        "the Land's still flown over"
    );
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.add_flow("Keep", &[50.0, 50.0]).unwrap();
    editing.add_flow("Mine", &[60.0, 60.0]).unwrap();
    editing.end_stroke();
    h.run_ok();
    press(&mut h, "Working in");
    press(&mut h, "Keep");
    assert_eq!(h.state().0.editing.as_ref().unwrap().flow(), Some("keep"));
    assert!(h.query_by_label_contains("No sections yet").is_some());
    h.state_mut().0.graphing.new_section = "Main floor".into();
    h.run_ok();
    press(&mut h, "Add section");
    assert_eq!(graph(&h).sections.len(), 1);
    press(&mut h, "Working in");
    press(&mut h, "Mine");
    assert_eq!(graph(&h).sections.len(), 0, "each flow has its own graph");
    assert_eq!(
        h.state().0.graphing.picked,
        None,
        "nothing of the keep's is picked"
    );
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

    press(&mut h, "Kind");
    press(&mut h, "boss");
    assert_eq!(graph(&h).spaces[0].kind, SpaceKind::Boss);
    press(&mut h, "Section");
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

/// Drags the graph's view from `from` to `to`, in the layout's pixels.
fn drag_graph(h: &mut Window, from: [f32; 2], to: [f32; 2]) {
    let screen = &h.state().0;
    let (_, laid) = screen.graph_laid().unwrap();
    let fit = screen.graph_fit(&laid).unwrap();
    let (a, b) = (fit.screen(from), fit.screen(to));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(a));
    h.run_ok();
    h.event(button(a, true));
    h.step();
    for n in 1..=8 {
        h.event(egui::Event::PointerMoved(a + (b - a) * (n as f32 / 8.0)));
        h.step();
    }
    h.event(button(b, false));
    h.run_ok();
}

/// A section with three spaces added by clicks: hall, then yard, then keep.
fn three_spaces(h: &mut Window) {
    press(h, "Graph");
    h.state_mut().0.graphing.new_section = "Main floor".into();
    h.run_ok();
    press(h, "Add section");
    // Apart, so no two clicks make a double-click.
    for n in 0..3 {
        let [x, y] = in_section(h, 0);
        click_graph(h, [x + (n as f32 - 1.0) * 60.0, y]);
    }
}

fn middle(h: &Window, id: &str) -> [f32; 2] {
    h.state().0.graph_laid().unwrap().1.spaces[id]
}

#[test]
fn a_drag_between_spaces_joins_them_and_a_click_on_the_path_picks_it() {
    let (_dir, mut h) = cellar(Harness::builder());
    three_spaces(&mut h);
    let ids: Vec<String> = graph(&h).spaces.iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids, ["new-space", "new-space-2", "new-space-3"]);
    let (a, b) = (middle(&h, "new-space"), middle(&h, "new-space-2"));
    drag_graph(&mut h, a, b);
    let g = graph(&h);
    assert_eq!(g.paths.len(), 1, "{:?}", h.state().0.problem);
    let id = g.paths[0].id.clone();
    assert_eq!(h.state().0.graphing.picked, Some(Picked::Path(id.clone())));
    press(&mut h, "Gated");
    assert!(graph(&h).paths[0].gate);

    h.state_mut().0.graphing.picked = None;
    // The path's middle, once the spaces have moved to rows of their own.
    let (a, b) = (middle(&h, "new-space"), middle(&h, "new-space-2"));
    click_graph(&mut h, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
    assert_eq!(h.state().0.graphing.picked, Some(Picked::Path(id)));
    press(&mut h, "Remove");
    assert!(graph(&h).paths.is_empty());
}

#[test]
fn a_route_is_drawn_by_clicking_its_spaces_in_order() {
    let (_dir, mut h) = cellar(Harness::builder());
    three_spaces(&mut h);
    let (a, b, _) = (
        middle(&h, "new-space"),
        middle(&h, "new-space-2"),
        middle(&h, "new-space-3"),
    );
    drag_graph(&mut h, a, b);
    let (b, c) = (middle(&h, "new-space-2"), middle(&h, "new-space-3"));
    drag_graph(&mut h, b, c);
    assert_eq!(graph(&h).paths.len(), 2);

    press(&mut h, "Draw a route");
    for id in ["new-space", "new-space-3"] {
        let at = middle(&h, id);
        click_graph(&mut h, at);
    }
    assert!(
        h.state()
            .0
            .problem
            .as_deref()
            .is_some_and(|p| p.contains("no path"))
    );
    assert_eq!(
        h.state().0.graphing.drawing.as_ref().unwrap().len(),
        1,
        "not joined, so not added"
    );
    for id in ["new-space-2", "new-space-3"] {
        let at = middle(&h, id);
        click_graph(&mut h, at);
    }
    h.state_mut().0.graphing.new_route = "Straight through".into();
    h.run_ok();
    press(&mut h, "Add route");
    let g = graph(&h);
    assert_eq!(g.routes.len(), 1);
    assert_eq!(g.routes[0].spaces, ["new-space", "new-space-2", "new-space-3"]);
    assert_eq!(h.state().0.graphing.drawing, None);
    assert_eq!(
        h.state().0.graphing.picked,
        Some(Picked::Route("straight-through".into()))
    );
    assert!(h.query_by_label("New space > New space > New space").is_some());

    press(&mut h, "Draw a route");
    assert!(h.state_mut().0.tool_escape(), "Escape stops drawing it");
    assert_eq!(h.state().0.graphing.drawing, None);
    press(&mut h, "Straight through");
    press(&mut h, "Remove");
    assert!(graph(&h).routes.is_empty());
}

#[test]
fn the_wheel_zooms_round_the_pointer_a_drag_off_the_spaces_pans_and_fit_shows_it_all() {
    let (_dir, mut h) = cellar(Harness::builder());
    three_spaces(&mut h);
    let fit_of = |h: &Window| {
        let (_, laid) = h.state().0.graph_laid().unwrap();
        h.state().0.graph_fit(&laid).unwrap()
    };
    let at = middle(&h, "new-space");
    let p = fit_of(&h).screen(at);
    let before = fit_of(&h).scale;
    h.event(egui::Event::PointerMoved(p));
    h.run_ok();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 200.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_ok();
    let fit = fit_of(&h);
    assert!(fit.scale > before * 1.3, "{} from {before}", fit.scale);
    assert!(
        fit.screen(at).distance(p) < 1.0,
        "what's under the pointer stays there"
    );

    // A drag that starts off the spaces moves the graph with it, and adds no path.
    let [x, y] = in_section(&h, 0);
    let start = fit_of(&h).screen([x - 60.0, y]);
    let was = fit_of(&h).screen(at);
    let from = fit.graph(start);
    drag_graph(&mut h, from, fit.graph(start + egui::vec2(-40.0, 30.0)));
    let moved = fit_of(&h).screen(at) - was;
    assert!((moved - egui::vec2(-40.0, 30.0)).length() < 1.0, "{moved:?}");
    assert!(graph(&h).paths.is_empty());

    // Clicks still land where they're drawn.
    let at = middle(&h, "new-space-2");
    click_graph(&mut h, at);
    assert_eq!(
        h.state().0.graphing.picked,
        Some(Picked::Space("new-space-2".into()))
    );
    press(&mut h, "Fit");
    assert_eq!(h.state().0.graphing.look, Look::default());
    assert!(h.query_by_label("Fit").is_none(), "only while zoomed or panned");
}
