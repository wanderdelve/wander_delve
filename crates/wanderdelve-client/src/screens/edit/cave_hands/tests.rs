use super::*;
use crate::editor::view::View;
use crate::screens::edit::caves::tests::{Window, caves, click_at, open_at, press, window};
use egui_kittest::Harness;

/// The window with a cave 64 ft long and a hall off it, seen from inside the hall, looking at its
/// far wall.
fn inside() -> (tempfile::TempDir, Window) {
    inside_of(Harness::builder())
}

fn inside_of(
    builder: egui_kittest::HarnessBuilder<(EditScreen, crate::Shared)>,
) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window(builder);
    open_at(&mut h, 800.0);
    let hall = serde_json::json!({"op": "caveRoughOut", "net": "cave-1", "connections": [],
        "caverns": [{"id": "hall", "shape": "square", "at": [1000, 20, 800], "size": [80, 32, 80]}]});
    h.state_mut().0.do_cave(&hall).unwrap();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(1000.0, 34.0, 800.0), 90.0, -20.0);
    h.run_ok();
    press(&mut h, "Pick entrances");
    (dir, h)
}

fn air(h: &Window, [x, y, z]: Place) -> bool {
    let spans = h.state().0.editing.as_ref().unwrap().terrain().cave_air(x, z);
    spans.iter().any(|s| s[0] <= y && y < s[1])
}

/// The floor's height in the hall.
fn floor(h: &Window, x: f64, z: f64) -> f64 {
    let spans = h.state().0.editing.as_ref().unwrap().terrain().cave_air(x, z);
    spans[0][0]
}

/// Where `at` is on the screen.
fn on_screen(h: &Window, at: Place) -> egui::Pos2 {
    let screen = &h.state().0;
    let rect = screen.view_rect.unwrap();
    let camera = screen.fly.as_ref().unwrap().camera(rect.width() / rect.height());
    let view = Seen::of(&camera, rect, screen.editing.as_ref().unwrap());
    view.screen([at[0], at[2]], at[1]).unwrap().into()
}

/// Drags the left button from `a` to `b` in steps, letting it go there where `lets_go`.
fn drag(h: &mut Window, a: Place, b: Place, lets_go: bool) {
    let (a, b) = (on_screen(h, a), on_screen(h, b));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(a));
    h.run_ok();
    h.event(button(a, true));
    h.run_ok();
    for n in 1..=12 {
        h.event(egui::Event::PointerMoved(a + (b - a) * n as f32 / 12.0));
        h.run_ok();
    }
    if lets_go {
        h.event(button(b, false));
        h.run_ok();
    }
}

#[test]
fn blocks_are_dug_put_back_and_undone_one_at_a_time() {
    let (_dir, mut h) = inside();
    press(&mut h, "Blocks");
    let y = floor(&h, 1022.0, 802.0);
    let under = [1022.0, y - 2.0, 802.0];
    assert!(!air(&h, under));
    click_at(&mut h, [1022.0, y, 802.0]);
    assert!(air(&h, under), "{}", h.state().0.caves.says);
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(!air(&h, under));
    press(&mut h, "Fill in");
    click_at(&mut h, [1022.0, y, 802.0]);
    assert!(!air(&h, [1022.0, y + 2.0, 802.0]), "a block stands on the floor");
}

#[test]
fn a_sculpting_drag_is_one_change() {
    let (_dir, mut h) = inside();
    press(&mut h, "Sculpt");
    press(&mut h, "8 ft");
    let y = floor(&h, 1022.0, 790.0);
    let before = caves(&h)[0].air.clone();
    let undos = |h: &Window| h.state().0.editing.as_ref().unwrap().can_undo();
    assert!(undos(&h));
    click_at(&mut h, [1022.0, y, 790.0]);
    assert!(air(&h, [1022.0, y - 6.0, 790.0]), "{}", h.state().0.caves.says);
    assert!(!air(&h, [1022.0, y - 10.0, 790.0]), "it doesn't bore on");
    press(&mut h, "Undo (Ctrl+Z)");
    let now = &caves(&h)[0].air;
    assert_eq!(
        now.spans_at(1022.0, 790.0).len(),
        before.spans_at(1022.0, 790.0).len()
    );
    assert!(!air(&h, [1022.0, y - 2.0, 790.0]));
}

#[test]
fn a_box_is_marked_by_two_blocks_and_dug_by_enter() {
    let (_dir, mut h) = inside();
    press(&mut h, "Sculpt");
    press(&mut h, "Box");
    let y = floor(&h, 1014.0, 790.0);
    click_at(&mut h, [1014.0, y, 790.0]);
    click_at(&mut h, [1026.0, y, 806.0]);
    let span = h.state().0.caves.hands.corners.as_ref().and_then(Corners::span);
    assert_eq!(span, Some([[1012.0, y - 4.0, 788.0], [1028.0, y, 808.0]]));
    assert!(!air(&h, [1020.0, y - 2.0, 798.0]), "only marked");
    h.key_press(Key::Enter);
    h.run_ok();
    assert!(air(&h, [1020.0, y - 2.0, 798.0]), "{}", h.state().0.caves.says);
    assert!(h.state().0.caves.hands.corners.is_none());
}

#[test]
fn a_stamp_shows_what_it_fills_and_is_put_by_a_click() {
    let (_dir, mut h) = inside();
    press(&mut h, "Stamp");
    let y = floor(&h, 1022.0, 802.0);
    let up = [1022.0, y + 10.0, 802.0];
    assert!(air(&h, up));
    click_at(&mut h, [1022.0, y, 802.0]);
    assert!(!air(&h, up), "a pillar: {}", h.state().0.caves.says);
    h.run_ok();
    let shown = h.state().0.caves.hands.shown.as_ref();
    assert!(shown.is_some(), "and the next one's outlined");
}

#[test]
fn a_long_drag_undoes_whole_and_another_tool_lets_it_go() {
    let (_dir, mut h) = inside();
    press(&mut h, "Sculpt");
    let y = floor(&h, 1014.0, 790.0);
    let hall = |h: &Window| -> i64 {
        let columns = &caves(h)[0].air.columns;
        columns.iter().flatten().map(|s| (s.ceiling - s.floor) / 4).sum()
    };
    let before = hall(&h);
    drag(&mut h, [1022.0, y, 790.0], [1022.0, y, 810.0], true);
    assert!(hall(&h) > before + 4, "{}", h.state().0.caves.says);
    assert!(h.state().0.caves.hands.drag.is_none());
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(hall(&h), before);
    drag(&mut h, [1022.0, y, 790.0], [1022.0, y, 810.0], false);
    assert!(h.state().0.caves.hands.drag.is_some());
    h.state_mut().0.brush.pick(Tool::Caves);
    h.run_ok();
    assert!(h.state().0.caves.hands.drag.is_none());
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(hall(&h), before);
}

#[test]
fn another_tool_drops_the_box() {
    let (_dir, mut h) = inside();
    press(&mut h, "Sculpt");
    press(&mut h, "Box");
    let y = floor(&h, 1014.0, 790.0);
    click_at(&mut h, [1014.0, y, 790.0]);
    assert!(h.state().0.caves.hands.corners.is_some());
    press(&mut h, "Blocks");
    assert!(h.state().0.caves.hands.corners.is_none());
}

#[test]
fn from_outside_they_say_to_go_in() {
    let (_dir, mut h) = inside();
    press(&mut h, "Go outside");
    press(&mut h, "Smooth rock");
    click_at(&mut h, [812.0, 40.0, 800.0]);
    let tool = &h.state().0.caves;
    assert!(
        tool.refused && tool.says.contains("from inside it"),
        "{}",
        tool.says
    );
    press(&mut h, "Show the rock as blocks");
    assert!(!h.state().0.caves.hands.as_blocks);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_hand_tools() {
    use crate::screens::edit::caves::tests::picture;
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = inside_of(Harness::builder().wgpu());
    let y = floor(&h, 1022.0, 790.0);
    press(&mut h, "Sculpt");
    press(&mut h, "8 ft");
    click_at(&mut h, [1022.0, y, 790.0]);
    press(&mut h, "Stamp");
    click_at(&mut h, [1030.0, y, 812.0]);
    h.event(egui::Event::PointerMoved(egui::pos2(500.0, 600.0)));
    h.run_ok();
    picture(&mut h, &gpu, "editor-cave-blocks.png");
    press(&mut h, "Show the rock as blocks");
    h.event(egui::Event::PointerMoved(egui::pos2(500.0, 600.0)));
    h.run_ok();
    picture(&mut h, &gpu, "editor-cave-rock.png");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_floor_view() {
    use crate::screens::edit::caves::tests::picture;
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let (_dir, mut h) = inside_of(Harness::builder().wgpu());
    press(&mut h, "Go outside");
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(880.0, 260.0, 700.0), 60.0, -55.0);
    h.run_ok();
    press(&mut h, "Show only the floors");
    picture(&mut h, &gpu, "editor-cave-floors.png");
    press(&mut h, "Colour them by who walks there");
    while h.state().0.caves.floors.finding() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_ok();
    }
    picture(&mut h, &gpu, "editor-cave-walkable.png");
}
