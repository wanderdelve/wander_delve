use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::screens::edit::caves::tests::{Window, picture, press};
use crate::screens::edit::planning::tests::{
    click, drag, editing, fill, hold, hover, key, let_go, tap, vale,
};

const MILL: [f64; 2] = [670.0, 840.0];
const FORD: [f64; 2] = [720.0, 790.0];
const CAMP: [f64; 2] = [775.0, 830.0];

fn order(h: &Window) -> Vec<String> {
    h.state().0.path_hubs()
}

fn quest(id: &str, level: i64, giver: &str, hub: &str) -> (&'static str, Value) {
    let mut q = json!({"id": id, "name": format!("Quest {id}"), "level": level, "giver": giver});
    if !hub.is_empty() {
        q["hub"] = json!(hub);
    }
    ("quests", q)
}

fn giver() -> (&'static str, Value) {
    (
        "spawns",
        json!({"id": "tam", "npc": "guide", "name": "Tam", "at": [675, null, 835]}),
    )
}

#[test]
fn dragging_from_hub_to_hub_puts_them_in_order() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    press(&mut h, "Adventure path");
    assert!(
        h.query_by_label("No path yet: drag from one hub to another, or add the first here.")
            .is_some()
    );
    drag(&mut h, &[MILL, [700.0, 800.0], FORD]);
    assert_eq!(order(&h), ["mill", "ford"]);
    // One put after a hub goes between it and the next.
    drag(&mut h, &[MILL, [700.0, 835.0], CAMP]);
    assert_eq!(order(&h), ["mill", "camp", "ford"]);
    assert!(h.query_by_label("2. Camp").is_some());
    h.get_all_by_label("Up").last().unwrap().click();
    h.run_ok();
    assert_eq!(order(&h), ["mill", "ford", "camp"]);
    h.get_all_by_label("Up").next().unwrap().click();
    h.run_ok();
    assert_eq!(order(&h), ["ford", "mill", "camp"]);
    h.get_all_by_label("Off").next().unwrap().click();
    h.run_ok();
    assert_eq!(order(&h), ["mill", "camp"]);

    // One off it isn't somewhere to come from.
    drag(&mut h, &[FORD, [700.0, 800.0], MILL]);
    assert_eq!(order(&h), ["mill", "camp"]);
    let why = "drag from a hub that's on the path, or add this one to it first";
    assert!(h.query_by_label(why).is_some());
    press(&mut h, "Add");
    assert_eq!(order(&h), ["mill", "camp", "ford"]);
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(order(&h), ["mill", "camp"]);
    press(&mut h, "2. Camp");
    assert_eq!(h.state().0.planning.path.hub.as_deref(), Some("camp"));
}

#[test]
fn a_press_on_the_path_bends_it_and_bends_drag_and_go() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    press(&mut h, "Adventure path");
    drag(&mut h, &[MILL, FORD]);
    let bends = |h: &Window| h.state().0.bends("mill");
    drag(&mut h, &[[695.0, 815.0], [700.0, 825.0], [705.0, 835.0]]);
    let bent = bends(&h);
    assert_eq!(bent.len(), 1);
    assert!(
        (bent[0][0] - 705.0).abs() < 1.0 && (bent[0][1] - 835.0).abs() < 1.0,
        "{bent:?}"
    );
    press(&mut h, "Undo (Ctrl+Z)");
    assert!(bends(&h).is_empty(), "laid and dragged in one change");
    assert_eq!(order(&h), ["mill", "ford"]);
    press(&mut h, "Redo (Ctrl+Shift+Z)");

    drag(&mut h, &[[705.0, 835.0], [712.0, 830.0], [715.0, 825.0]]);
    assert!((bends(&h)[0][0] - 715.0).abs() < 1.0, "{:?}", bends(&h));
    assert!(h.query_by_label("Picked bend").is_some());
    key(&mut h, Key::Delete);
    assert!(bends(&h).is_empty());
    assert!(h.query_by_label("Picked bend").is_none());

    click(&mut h, [695.0, 815.0]);
    press(&mut h, "Remove bend (Delete)");
    assert!(bends(&h).is_empty());
    click(&mut h, MILL);
    key(&mut h, Key::Escape);
    assert!(h.state().0.planning.path.hub.is_none());
}

#[test]
fn a_hub_takes_its_goal_and_the_quests_that_count_toward_it() {
    let more = [
        giver(),
        quest("a", 2, "tam", ""),
        quest("b", 2, "tam", "ford"),
        quest("c", 3, "", ""),
    ];
    let (_dir, mut h) = vale(Harness::builder(), &more);
    press(&mut h, "Adventure path");
    click(&mut h, MILL);
    assert!(h.query_by_label("0 XP, 0 quests, no goal").is_some());
    fill(&mut h, "Goal (levels)", "2");
    let hub = |h: &mut Window| editing(h).hub_goals("vale").unwrap()[2].clone();
    let goal = hub(&mut h).goal.unwrap();
    assert!(hub(&mut h).short().is_some());
    fill(&mut h, "Goal (levels)", "lots");
    assert!(h.query_by_label("a hub's goal is a number").is_some());
    assert_eq!(hub(&mut h).goal, Some(goal));
    fill(&mut h, "Levels", "nine");
    assert!(
        h.query_by_label("levels are a number or two, such as 3-7")
            .is_some()
    );
    fill(&mut h, "Levels", "2-4");
    assert_eq!(hub(&mut h).levels, Some([2, 4]));

    // Those near it are the two its giver gives, one counted elsewhere till it's linked here.
    press(&mut h, "Tick those near");
    press(&mut h, "Link ticked (2)");
    assert_eq!(hub(&mut h).quests, 2);
    h.get_all_by_label("Unlink").next().unwrap().click();
    h.run_ok();
    assert_eq!(hub(&mut h).quests, 1);
    h.get_by_label_contains("Quest c").scroll_to_me();
    h.run_ok();
    h.get_by_label_contains("Quest c").click();
    h.run_ok();
    assert!(h.query_by_label("Link ticked (1)").is_some());
    h.get_by_label_contains("Quest c").click();
    h.run_ok();
    assert!(h.query_by_label("Link ticked (0)").is_some());
}

#[test]
fn what_s_typed_is_kept_when_another_hub_is_picked() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    press(&mut h, "Adventure path");
    click(&mut h, MILL);
    h.get_by_label("Reach (ft)").focus();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.get_by_label("Reach (ft)").type_text("250");
    h.run_ok();
    click(&mut h, FORD);
    assert_eq!(h.state().0.planning.path.hub.as_deref(), Some("ford"));
    let reach = |h: &mut Window, id: &str| editing(h).pin("hubs", id).unwrap().rest.get("reach").cloned();
    assert_eq!(reach(&mut h, "mill"), Some(json!(250)));
    assert_eq!(reach(&mut h, "ford"), None);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_adventure_path() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let more = [giver(), quest("a", 2, "tam", "mill"), quest("b", 2, "tam", "")];
    let (_dir, mut h) = vale(Harness::builder().wgpu(), &more);
    press(&mut h, "Adventure path");
    drag(&mut h, &[MILL, FORD]);
    drag(&mut h, &[FORD, CAMP]);
    drag(&mut h, &[[747.0, 810.0], [750.0, 795.0]]);
    click(&mut h, MILL);
    fill(&mut h, "Goal (levels)", "2");
    picture(&mut h, &gpu, "zone-flow-path.png");
}

#[test]
fn a_quick_tap_on_a_bend_doesnt_hold_it() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    press(&mut h, "Adventure path");
    drag(&mut h, &[MILL, [700.0, 800.0], FORD]);
    let bent = [690.0, 800.0];
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.bend_route("vale", "mill", &[bent]).unwrap();
    editing.end_stroke();
    h.run_ok();
    tap(&mut h, bent);
    hover(&mut h, [660.0, 800.0]);
    hover(&mut h, [650.0, 790.0]);
    assert_eq!(h.state().0.bends("mill"), [bent]);
}

#[test]
fn an_undo_or_escape_in_the_middle_of_a_drag_ends_it() {
    let (_dir, mut h) = vale(Harness::builder(), &[]);
    press(&mut h, "Adventure path");
    drag(&mut h, &[MILL, [700.0, 800.0], FORD]);
    let bent = [690.0, 800.0];
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.bend_route("vale", "mill", &[bent]).unwrap();
    editing.end_stroke();
    h.run_ok();
    // Escape leaves the bend where it's been dragged, as a change of its own.
    hold(&mut h, bent);
    hover(&mut h, [670.0, 790.0]);
    key(&mut h, Key::Escape);
    let left = h.state().0.bends("mill");
    assert_ne!(left, [bent]);
    hover(&mut h, [650.0, 780.0]);
    assert_eq!(h.state().0.bends("mill"), left);
    let_go(&mut h, [650.0, 780.0]);
    drag(&mut h, &[FORD, [750.0, 800.0], CAMP]);
    h.state_mut().0.go_back(false);
    assert_eq!(h.state().0.bends("mill"), left);
    h.state_mut().0.go_back(false);
    assert_eq!(h.state().0.bends("mill"), [bent]);
    // An undo takes back the drag, and moving on doesn't start it again.
    hold(&mut h, bent);
    hover(&mut h, [670.0, 790.0]);
    h.state_mut().0.go_back(false);
    hover(&mut h, [650.0, 780.0]);
    assert_eq!(h.state().0.bends("mill"), [bent]);
}
