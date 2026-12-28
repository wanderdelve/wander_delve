//! The controls for a place's atmosphere.

use super::caves::tests::{Window, picture, press, window};
use crate::editor::brush::Tool;
use egui_kittest::Harness;
use serde_json::{Value, json};
use wanderdelve_edit::Editing;

/// Ticks or unticks the part `label`, whose controls go by the same name.
fn tick(h: &mut Window, label: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    h.get_by_role_and_label(Role::CheckBox, label).scroll_to_me();
    h.run_ok();
    h.get_by_role_and_label(Role::CheckBox, label).click();
    h.run_ok();
}

fn editing(h: &mut Window) -> &mut Editing {
    h.state_mut().0.editing.as_mut().unwrap()
}

/// The window `builder` makes, with zone Glen in it, picked under the Zone tool.
fn glen(
    builder: egui_kittest::HarnessBuilder<(super::EditScreen, crate::Shared)>,
) -> (tempfile::TempDir, Window, String) {
    let (dir, mut h) = window(builder);
    let square = vec![[100.0, 100.0], [700.0, 100.0], [700.0, 700.0], [100.0, 700.0]];
    let zone = editing(&mut h).add_zone("Glen", &square).unwrap().zone.id;
    h.state_mut().0.brush.tool = Tool::Zone;
    h.state_mut().0.zoning.picked = Some(zone.clone());
    h.run_ok();
    (dir, h, zone)
}

#[test]
fn a_zone_s_atmosphere_names_the_parts_ticked_and_none_when_none_are() {
    let (_dir, mut h, zone) = glen(Harness::builder());
    press(&mut h, "Atmosphere: as round it");
    tick(&mut h, "Fog");
    let rest = editing(&mut h).zone(&zone).unwrap().rest;
    assert_eq!(
        rest["atmosphere"],
        json!({"fog": "#b8c4d1"}),
        "a pale day's fog to start from"
    );
    tick(&mut h, "Share");
    let rest = editing(&mut h).zone(&zone).unwrap().rest;
    assert_eq!(rest["atmosphere"]["share"], json!(0.5));
    tick(&mut h, "Fog");
    tick(&mut h, "Share");
    let rest = editing(&mut h).zone(&zone).unwrap().rest;
    assert_eq!(rest.get("atmosphere"), None::<&Value>, "none named, none at all");
    press(&mut h, "Undo (Ctrl+Z)");
    let rest = editing(&mut h).zone(&zone).unwrap().rest;
    assert_eq!(
        rest["atmosphere"],
        json!({"share": 0.5}),
        "each tick undoes alone"
    );
}

#[test]
#[ignore = "draws on the GPU"]
fn picture_of_a_zone_s_atmosphere() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h, _) = glen(Harness::builder().wgpu());
    press(&mut h, "Atmosphere: as round it");
    tick(&mut h, "Light");
    tick(&mut h, "Fog distance");
    picture(&mut h, &gpu, "editor-atmosphere.png");
}
