use super::*;
use crate::screens::edit::caves::tests::{Window, caves, click_at, open_at, press, reach, window};
use egui_kittest::Harness;

/// Looks down on the hilltop, 160 ft up, round (x, 800).
fn look_down(h: &mut Window, x: f32) {
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(x - 250.0, 900.0, 800.0), 90.0, -70.0);
    h.run_ok();
}

/// Waits for the draft's passages to be worked out.
fn planned(h: &mut Window) {
    for _ in 0..500 {
        h.run_ok();
        let s = &h.state().0;
        let made = s.draft_made().unwrap();
        if !s.caves.draft.says(&made).0.starts_with("Working out") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("its passages were never worked out");
}

/// Drags from where `from` shows to where `to` does.
fn drag(h: &mut Window, from: Place, to: Place) {
    let spot = |h: &Window, at: Place| {
        let s = &h.state().0;
        let rect = s.view_rect.unwrap();
        let camera = s.fly.as_ref().unwrap().camera(rect.width() / rect.height());
        let view = Seen {
            camera: &camera,
            rect,
            editing: s.editing.as_ref().unwrap(),
        };
        let [x, y] = view.screen([at[0], at[2]], at[1]).unwrap();
        egui::pos2(x, y)
    };
    for (at, pressed) in [(from, true), (to, false)] {
        let pos = spot(h, at);
        h.event(egui::Event::PointerMoved(pos));
        h.run_ok();
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_ok();
    }
}

#[test]
fn caverns_laid_out_and_joined_to_an_entrance_are_carved_as_one_change() {
    let (_dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    let mouth = caves(&h)[0].laid[0].entrance.mouth;
    look_down(&mut h, 1100.0);
    press(&mut h, "Cavern");
    click_at(&mut h, [1100.0, 160.0, 800.0]);
    let draft = &h.state().0.caves.draft;
    assert_eq!(
        (draft.caverns.len(), draft.net.as_str()),
        (1, "cave-1"),
        "the nearest"
    );
    let at = draft.caverns[0].cavern.at;
    assert_eq!(at[1], 96.0, "24 ft of rock over a 40 ft roof");
    assert!(!caves(&h)[0].air.spans_at(830.0, 800.0).is_empty());
    assert!(
        caves(&h)[0].air.spans_at(at[0], at[2]).is_empty(),
        "not carved yet"
    );

    press(&mut h, "Passage");
    drag(&mut h, mouth, at);
    assert_eq!(
        h.state().0.caves.draft.links.len(),
        1,
        "{}",
        h.state().0.caves.says
    );
    planned(&mut h);
    let s = &h.state().0;
    let link = &s.caves.draft.links[0];
    assert!(s.caves.draft.planned(link).unwrap().passage.found);
    press(&mut h, "Carve");
    let s = &h.state().0;
    assert!(s.caves.draft.is_empty() && !s.caves.refused, "{}", s.caves.says);
    assert!(!caves(&h)[0].air.spans_at(at[0], at[2]).is_empty());
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(caves(&h)[0].air.spans_at(at[0], at[2]).is_empty());
    assert_eq!(caves(&h)[0].laid.len(), 1, "the entrance is a change of its own");
}

#[test]
fn a_cavern_is_dragged_by_its_dot_and_deleted_with_its_passages() {
    let (_dir, mut h) = window(Harness::builder());
    look_down(&mut h, 1300.0);
    press(&mut h, "Caves");
    press(&mut h, "Cavern");
    click_at(&mut h, [1250.0, 160.0, 750.0]);
    click_at(&mut h, [1450.0, 160.0, 850.0]);
    let at = |h: &Window, n: usize| h.state().0.caves.draft.caverns[n].cavern.at;
    press(&mut h, "Passage");
    let (a, b) = (at(&h, 0), at(&h, 1));
    drag(&mut h, a, b);
    press(&mut h, "Cavern");
    drag(&mut h, b, [1400.0, 160.0, 650.0]);
    let moved = at(&h, 1);
    assert!(
        (moved[0] - 1400.0).abs() < 3.0 && (moved[2] - 650.0).abs() < 3.0,
        "{moved:?}"
    );
    assert_eq!(h.state().0.caves.picked.as_deref(), Some("c2"));
    reach(&mut h, "Delete cavern");
    let draft = &h.state().0.caves.draft;
    assert_eq!((draft.caverns.len(), draft.links.len()), (1, 0));
    press(&mut h, "Clear draft");
    assert!(h.state().0.caves.draft.is_empty());
    assert!(
        !h.state().0.editing.as_ref().unwrap().can_undo(),
        "a draft's no change"
    );
}

#[test]
fn a_cavern_too_big_for_the_hill_isnt_laid() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Caves");
    press(&mut h, "Cavern");
    // Over the foot of the hill, where its far side would be out of the ground.
    look_down(&mut h, 850.0);
    click_at(&mut h, [845.0, 160.0, 800.0]);
    let tool = &h.state().0.caves;
    assert!(tool.draft.is_empty() && tool.refused, "{}", tool.says);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_a_draft() {
    use crate::screens::edit::caves::tests::picture;
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = window(Harness::builder().wgpu());
    open_at(&mut h, 800.0);
    picture(&mut h, &gpu, "editor-cave-entrance.png");
    let mouth = caves(&h)[0].laid[0].entrance.mouth;
    look_down(&mut h, 1150.0);
    press(&mut h, "Cavern");
    click_at(&mut h, [1100.0, 160.0, 750.0]);
    h.state_mut().0.caves.draft.next.take_shape("hall");
    click_at(&mut h, [1350.0, 160.0, 950.0]);
    press(&mut h, "Passage");
    let at = |h: &Window, n: usize| h.state().0.caves.draft.caverns[n].cavern.at;
    let (a, b) = (at(&h, 0), at(&h, 1));
    drag(&mut h, mouth, a);
    drag(&mut h, a, b);
    planned(&mut h);
    picture(&mut h, &gpu, "editor-cave-draft.png");
    press(&mut h, "Cavern");
    picture(&mut h, &gpu, "editor-cave-cavern.png");
    press(&mut h, "Carve");
    press(&mut h, "Pick entrances");
    press(&mut h, "Go inside");
    picture(&mut h, &gpu, "editor-cave-panel.png");
}
