use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_edit::masses::{MarkChange, MarkEnd, MarkKind, MassChange, MassType};

use crate::editor::brush::Tool;
use crate::screens::edit::caves::tests::{Window, picture, window};

/// The test Land with a flow on its low ground holding a hall, a tower beside it, a yard round
/// them and a door from the hall to the yard, the Masses tool chosen.
fn keep(
    builder: egui_kittest::HarnessBuilder<(super::EditScreen, crate::Shared)>,
) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window(builder);
    let e = h.state_mut().0.editing.as_mut().unwrap();
    e.add_flow("Keep", &[300.0, 1000.0]).unwrap();
    e.pick_flow(Some("keep")).unwrap();
    let mass = |at: [f64; 2], size: [f64; 2], kind: MassType, height: Option<f64>| MassChange {
        at: Some(at.to_vec()),
        size: Some(size),
        kind: Some(kind),
        height,
        ..MassChange::default()
    };
    e.add_mass(
        "Yard",
        &mass([300.0, 1000.0], [160.0, 160.0], MassType::Surface, None),
    )
    .unwrap();
    e.add_mass(
        "Hall",
        &mass([280.0, 990.0], [60.0, 40.0], MassType::Structure, Some(16.0)),
    )
    .unwrap();
    let tower = MassChange {
        at: Some(vec![340.0, 1040.0]),
        radius: Some(14.0),
        height: Some(40.0),
        ..MassChange::default()
    };
    e.add_mass("Tower", &tower).unwrap();
    let y = e.masses().unwrap().iter().find(|m| m.id == "hall").unwrap().at[1];
    let door = MarkChange {
        kind: Some(MarkKind::Door),
        ..MarkChange::default()
    };
    let from = MarkEnd {
        mass: "hall".into(),
        at: [300.0, y, 990.0],
    };
    let to = MarkEnd {
        mass: "yard".into(),
        at: [320.0, y, 990.0],
    };
    e.add_mark(from, to, &door).unwrap();
    e.end_stroke();
    h.state_mut().0.brush.pick(Tool::Masses);
    h.run_ok();
    (dir, h)
}

#[test]
fn the_panel_counts_the_flow_s_masses_and_markings() {
    let (_dir, h) = keep(Harness::builder());
    assert!(h.query_by_label("3 masses, 1 marking").is_some());
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screen over"]
fn picture_of_a_flow_s_masses() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = keep(Harness::builder().wgpu());
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(300.0, 140.0, 860.0), 0.0, -40.0);
    picture(&mut h, &gpu, "editor-masses.png");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screen over"]
fn pictures_of_a_flow_s_groups_and_stages() {
    use wanderdelve_edit::groups::{Difficulty, GroupChange};
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = keep(Harness::builder().wgpu());
    let e = h.state_mut().0.editing.as_mut().unwrap();
    let y = e.masses().unwrap().iter().find(|m| m.id == "hall").unwrap().at[1];
    let guards = GroupChange {
        name: Some("Hall guards".into()),
        difficulty: Some(Difficulty::Hard),
        ..GroupChange::default()
    };
    e.add_group([280.0, y, 990.0], &guards).unwrap();
    let patrol = GroupChange {
        name: Some("Yard patrol".into()),
        path: Some(vec![[360.0, y, 960.0], [360.0, y, 1060.0], [250.0, y, 1060.0]]),
        ..GroupChange::default()
    };
    e.add_group([250.0, y, 950.0], &patrol).unwrap();
    e.end_stroke();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(300.0, 140.0, 860.0), 0.0, -40.0);
    h.state_mut().0.brush.pick(Tool::Groups);
    h.run_ok();
    picture(&mut h, &gpu, "editor-groups.png");
    h.state_mut().0.brush.pick(Tool::Flows);
    for _ in 0..20 {
        h.run_ok();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    picture(&mut h, &gpu, "editor-flows.png");
}
