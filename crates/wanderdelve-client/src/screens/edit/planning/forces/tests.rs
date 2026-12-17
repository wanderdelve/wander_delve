use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::*;
use crate::screens::edit::caves::tests::{Window, picture, press};
use crate::screens::edit::planning::tests::{click, drag, editing, fill, key, vale};

/// Opens the tool and adds a force called `name`, which starts it drawing.
fn add(h: &mut Window, name: &str) -> Force {
    if h.state().0.brush.tool != crate::editor::brush::Tool::Forces {
        press(h, "Adventure path");
        press(h, "Forces");
    }
    h.get_by_label("New force").focus();
    h.run_ok();
    h.get_by_label("New force").type_text(name);
    h.run_ok();
    press(h, "Add force");
    now(h)
}

/// The force picked, as it is now.
fn now(h: &Window) -> Force {
    h.state().0.force_picked().unwrap()
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0
}

#[test]
fn a_force_is_added_drawn_and_given_loci_each_one_change() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    press(&mut h, "Adventure path");
    press(&mut h, "Forces");
    assert!(h.query_by_label("None in this zone yet").is_some());
    let force = add(&mut h, "Bandits");
    assert_eq!((force.name.as_str(), force.zone.as_str()), ("Bandits", "vale"));

    drag(&mut h, &[[720.0, 800.0], [740.0, 790.0], [760.0, 800.0]]);
    let strokes = now(&h).strokes;
    assert_eq!((strokes.len(), strokes[0].len()), (1, 3));
    assert!(near(strokes[0][2], [760.0, 800.0]), "{strokes:?}");
    click(&mut h, [720.0, 820.0]);
    assert_eq!(now(&h).strokes.len(), 1, "a click draws nothing");

    press(&mut h, "Put loci");
    click(&mut h, [720.0, 830.0]);
    click(&mut h, [760.0, 830.0]);
    assert_eq!(now(&h).loci.len(), 2);
    assert!(h.query_by_label("1 stroke, 2 of 16 loci").is_some());
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(now(&h).loci.len(), 1);

    // Dragging a locus is one change too.
    press(&mut h, "Select");
    drag(&mut h, &[[720.0, 830.0], [730.0, 835.0], [721.0, 845.0]]);
    assert!(near(now(&h).loci[0], [721.0, 845.0]), "{:?}", now(&h).loci);
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(near(now(&h).loci[0], [720.0, 830.0]), "{:?}", now(&h).loci);
    click(&mut h, [720.0, 830.0]);
    press(&mut h, "Remove locus (Delete)");
    assert!(now(&h).loci.is_empty());
    click(&mut h, [730.0, 795.0]);
    key(&mut h, Key::Delete);
    assert!(now(&h).strokes.is_empty());

    press(&mut h, "Remove force");
    assert!(editing(&mut h).forces(None).is_empty());
}

#[test]
fn the_eraser_rubs_out_the_strokes_that_show() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    for name in ["Bandits", "Flood"] {
        add(&mut h, name);
        drag(&mut h, &[[660.0, 800.0], [700.0, 800.0], [740.0, 800.0]]);
    }
    // Bandits don't show, so theirs stays.
    h.get_all_by_role(egui::accesskit::Role::CheckBox)
        .next()
        .unwrap()
        .click();
    h.run_ok();
    let hidden = h.state().0.planning.forces.hidden.len();
    assert_eq!(hidden, 1);
    press(&mut h, "Erase strokes");
    drag(&mut h, &[[700.0, 780.0], [700.0, 800.0], [700.0, 815.0]]);
    let strokes = |h: &mut Window| -> Vec<(String, usize)> {
        let all = editing(h).forces(None);
        all.into_iter().map(|f| (f.name, f.strokes.len())).collect()
    };
    assert_eq!(strokes(&mut h), [("Bandits".into(), 1), ("Flood".into(), 2)]);
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(strokes(&mut h), [("Bandits".into(), 1), ("Flood".into(), 1)]);
}

#[test]
fn a_force_is_named_noted_and_coloured_and_escape_lets_go() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    add(&mut h, "Bandits");
    fill(&mut h, "Name", "The Reeve");
    fill(&mut h, "Notes", "Taxes every cart");
    press(&mut h, "Colour #e8c23c");
    let force = now(&h);
    assert_eq!(
        (force.name.as_str(), force.notes.as_deref(), force.color.as_str()),
        ("The Reeve", Some("Taxes every cart"), "#e8c23c")
    );
    assert!(h.query_by_label("The Reeve").is_some());
    key(&mut h, Key::Escape);
    assert_eq!(
        h.state().0.planning.forces.mode,
        Mode::Pick,
        "drawing stops first"
    );
    key(&mut h, Key::Escape);
    assert!(h.state().0.force_picked().is_none());
    press(&mut h, "The Reeve");
    click(&mut h, [700.0, 870.0]);
    assert!(h.state().0.force_picked().is_none(), "a click on nothing lets go");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_forces() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let force = json!({
        "id": "flood", "name": "Flood", "color": "#5a9ae8", "loci": [[640, 780]],
        "strokes": [[[640, 780], [660, 800], [690, 810]]],
    });
    let (_dir, mut h) = vale(Harness::builder().wgpu(), &[("vale/forces", force)]);
    add(&mut h, "Bandits");
    press(&mut h, "Colour #e8743c");
    drag(
        &mut h,
        &[[760.0, 780.0], [740.0, 775.0], [710.0, 790.0], [690.0, 835.0]],
    );
    press(&mut h, "Put loci");
    click(&mut h, [760.0, 780.0]);
    picture(&mut h, &gpu, "zone-flow-forces.png");
}

#[test]
fn an_undo_lets_go_of_the_part_picked_as_its_place_may_be_anothers() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    add(&mut h, "Bandits");
    press(&mut h, "Put loci");
    for at in [[720.0, 830.0], [740.0, 830.0], [760.0, 830.0]] {
        click(&mut h, at);
    }
    press(&mut h, "Select");
    click(&mut h, [720.0, 830.0]);
    key(&mut h, Key::Delete);
    click(&mut h, [740.0, 830.0]);
    press(&mut h, "Undo (Ctrl+Z)");
    key(&mut h, Key::Delete);
    assert_eq!(now(&h).loci.len(), 3);
}
