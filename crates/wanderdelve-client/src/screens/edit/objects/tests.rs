use serde_json::json;
use wanderdelve_edit::Editing;
use wanderdelve_source::testing::{self, bare, own_kind};
use wanderdelve_source::{Chunk, Placement};

use crate::editor::brush::Tool;
use crate::screens::edit::EditScreen;

/// The Object tool armed with a ladder, on a flat Land at 10 ft: a ladder's kind has a rung each
/// 2 ft up.
pub(in crate::screens::edit) fn placing_a_ladder() -> (tempfile::TempDir, EditScreen) {
    let mut world = bare();
    world
        .lands
        .get_mut("main")
        .unwrap()
        .ground
        .insert(0, 0, Chunk::flat(40));
    let rung =
        json!({"type": "box", "size": [3, 0.4, 0.4], "at": [0, 1, 0], "turn": [0, 0, 0], "repeat": "each"});
    own_kind(
        &mut world,
        "ladder",
        json!({"footprint": {"radius": 1.5}, "height": 2, "step": [0, 2, 0], "solid": {"pieces": [rung]},
            "ladder": {"foot": [0, 0, 2.5], "top": [0, 0, -2]}}),
    );
    let (dir, path, _) = testing::set_with(&mut world);
    let mut editing = Editing::open(&path, None).unwrap();
    editing
        .read_biomes(&[testing::folder(), testing::stock_folder()])
        .unwrap();
    let kind = format!("{}:ladder", editing.slug());
    let mut screen = EditScreen::of(editing);
    screen.brush.tool = Tool::Object;
    screen.grid.on = false;
    screen.object.arm(&kind);
    (dir, screen)
}

fn placed(screen: &mut EditScreen) -> Vec<Placement> {
    screen.editing.as_mut().unwrap().objects_near([100.0, 127.0], 4.0)
}

#[test]
fn a_ladder_s_placed_by_its_foot_then_the_top_it_reaches_shown_reaching_between() {
    let (_d, mut screen) = placing_a_ladder();
    screen.place_object(Some([100.0, 127.0]), Some([100.0, 10.0, 127.0]), true);
    assert!(screen.object.foot.is_some(), "its foot's down");
    assert!(placed(&mut screen).is_empty(), "nothing's placed yet");
    screen.ghosts.clear();
    screen.place_object(Some([100.0, 126.0]), Some([100.0, 20.0, 126.0]), false);
    let shown = &screen.ghosts[0];
    assert_eq!(
        (shown.x(), shown.z(), shown.segments),
        (100.0, 127.0, 5),
        "it reaches up to the pointer"
    );
    screen.place_object(Some([100.0, 126.0]), Some([100.0, 20.0, 126.0]), true);
    let p = placed(&mut screen);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].segments, 5);
    assert!(p[0].tilt < -5.0, "it leans toward its top: {}", p[0].tilt);
    assert!(screen.object.foot.is_none(), "the next starts at its foot");
}

#[test]
fn a_ladder_s_foot_is_let_go_by_another_tool_or_a_top_lower_than_it() {
    let (_d, mut screen) = placing_a_ladder();
    screen.place_object(Some([100.0, 127.0]), Some([100.0, 10.0, 127.0]), true);
    screen.ghosts.clear();
    screen.place_object(Some([100.0, 130.0]), Some([100.0, 5.0, 130.0]), true);
    assert_eq!(screen.ghosts[0].segments, 1, "only its foot's shown");
    assert!(placed(&mut screen).is_empty());
    assert!(
        screen.problem.as_deref().is_some_and(|p| p.contains("higher")),
        "{:?}",
        screen.problem
    );
    screen.brush.tool = Tool::Pick;
    screen.place_object(None, None, false);
    assert!(screen.object.foot.is_none());
}
