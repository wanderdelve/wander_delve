use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::editor::brush::Tool;
use crate::screens::edit::caves::tests::{Window, picture, window};

/// Chooses `tool` by its button, which has to be in sight.
fn choose(h: &mut Window, tool: Tool) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, tool.name())
        .click();
    h.run_ok();
    assert_eq!(h.state().0.brush.tool, tool, "its button's out of reach");
}

#[test]
fn every_tools_settings_fit_the_panel_and_leave_the_view_its_size() {
    let (_dir, mut h) = window(Harness::builder());
    let view = h.state().0.view_rect.unwrap();
    assert!(view.width() > 900.0, "{view:?}");
    let right = h.ctx.content_rect().right();
    let mut wide = Vec::new();
    // On a Land, so not those only a dungeon has.
    for tool in Tool::ALL.into_iter().filter(|t| !t.dungeon_only()) {
        choose(&mut h, tool);
        assert_eq!(h.state().0.view_rect, Some(view), "{tool:?}");
        for node in h.root().children_recursive() {
            let node = node.accesskit_node();
            // A picture pixel is a point here.
            let Some(at) = node.bounding_box() else { continue };
            if at.x0 as f32 > view.right() && at.x1 as f32 > right {
                wide.push((tool, node.label().or(node.value()), at.x1));
            }
        }
    }
    assert!(wide.is_empty(), "{wide:#?}");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_every_tool() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = window(Harness::builder().wgpu());
    for tool in Tool::ALL.into_iter().filter(|t| !t.dungeon_only()) {
        choose(&mut h, tool);
        picture(&mut h, &gpu, &format!("editor-tool-{tool:?}.png"));
    }
}
