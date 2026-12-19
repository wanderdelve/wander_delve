use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::*;
use crate::screens::edit::caves::tests::{Window, click_at, open_at, press, window};

/// The window from inside `cave-1`'s hall, looking east at the wall with cave `far` behind it.
fn inside() -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window(Harness::builder());
    open_at(&mut h, 800.0);
    for (net, x) in [("cave-1", 1000), ("far", 1120)] {
        let hall = json!({"op": "caveRoughOut", "net": net, "connections": [],
            "caverns": [{"id": "hall", "shape": "square", "at": [x, 20, 800], "size": [80, 32, 80]}]});
        h.state_mut().0.do_cave(&hall).unwrap();
    }
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(1000.0, 34.0, 800.0), 90.0, 0.0);
    h.run_ok();
    press(&mut h, "Pick entrances");
    press(&mut h, "Join caves");
    (dir, h)
}

fn joins(h: &Window) -> Vec<Join> {
    h.state().0.editing.as_ref().unwrap().cave_joins()
}

#[test]
fn a_click_on_a_wall_joins_the_cave_behind_it() {
    let (_dir, mut h) = inside();
    press(&mut h, "Arch");
    click_at(&mut h, [1040.0, 34.0, 800.0]);
    assert_eq!(h.state().0.caves.says, "");
    let j = joins(&h).remove(0);
    assert_eq!(j.nets().collect::<Vec<_>>(), ["cave-1", "far"]);
    assert_eq!(j.style, Style::Arch);
    assert!(h.query_by_label("Join j1").is_some(), "it's picked");
    assert!(h.query_by_label("cave-1 to far").is_some());

    press(&mut h, "Timbered");
    assert_eq!(joins(&h)[0].style, Style::Timbered);
    h.key_press(Key::Escape);
    h.run_ok();
    assert!(h.query_by_label("The next join").is_some());
    let middle = crate::editor::cave_tool::join_middle(&joins(&h)[0]);
    click_at(&mut h, middle);
    assert_eq!(h.state().0.caves.join.as_deref(), Some("j1"), "by its dot");
    h.key_press(Key::Delete);
    h.run_ok();
    assert!(joins(&h).is_empty());
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(joins(&h).len(), 1);
    press(&mut h, "Pick entrances");
    assert!(h.query_by_label("1 entrance, 1 join").is_some());
}

#[test]
fn a_wall_with_nothing_behind_it_says_so() {
    let (_dir, mut h) = inside();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    fly.heading = 0.0;
    h.run_ok();
    click_at(&mut h, [1000.0, 34.0, 840.0]);
    assert!(joins(&h).is_empty());
    let tool = &h.state().0.caves;
    assert!(
        tool.refused && tool.says.contains("no way to another cave"),
        "{}",
        tool.says
    );
}

#[test]
fn you_walk_through_a_join_in_the_editor() {
    use crate::editor::footing::Footing;
    use crate::walker::WalkGround;
    let (_dir, mut h) = inside();
    click_at(&mut h, [1040.0, 34.0, 800.0]);
    let j = joins(&h).remove(0);
    let terrain = h.state().0.editing.as_ref().unwrap().terrain().clone();
    for baked in [false, true] {
        if baked {
            terrain.caves().iter().for_each(|c| {
                c.bake();
            });
        }
        let mut footing = Footing::new(terrain.clone(), None, "hills");
        footing.look_round(j.ends[0].at[0], 800.0);
        let mut at = [j.ends[0].at[0] - 4.0, j.ends[0].at[1], j.ends[0].at[2]];
        while at[0] < j.ends[1].at[0] + 4.0 {
            let (x, z) = (at[0] + 0.5, at[2]);
            let stand = footing.sample(x, z).unwrap().stand(at[1], 2.0).unwrap();
            let next = [x, stand.at, z];
            assert!(
                (next[1] - at[1]).abs() <= 2.0,
                "baked {baked}: {at:?} to {next:?}"
            );
            assert!(!footing.blocks(at, next), "baked {baked}: {at:?} to {next:?}");
            at = next;
        }
        let beside = [at[0] - 16.0, at[1], at[2]];
        assert!(
            footing.blocks(beside, [beside[0], beside[1], beside[2] + 8.0]),
            "its wall"
        );
    }
}
