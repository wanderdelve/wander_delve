use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::screens::edit::caves::tests::{Window, picture, press};
use crate::screens::edit::planning::tests::{drag, editing, fill, key, vale};

const MILL: [f64; 2] = [670.0, 840.0];

fn tam() -> (&'static str, Value) {
    (
        "spawns",
        json!({"id": "tam", "npc": "guide", "name": "Tam", "at": [675, null, 835]}),
    )
}

fn plan(key: &str, note: Value) -> (&'static str, Value) {
    let mut note = note;
    note["id"] = json!(key);
    note["zone"] = json!("vale");
    ("notes", note)
}

/// Opens the tool on a Vale with `more`.
fn open(more: &[(&str, Value)]) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = vale(Harness::builder(), more);
    press(&mut h, "Adventure path");
    press(&mut h, "Quest plans");
    (dir, h)
}

fn add(h: &mut Window, name: &str, button: &str) {
    h.get_by_label("New").focus();
    h.run_ok();
    h.get_by_label("New").type_text(name);
    h.run_ok();
    press(h, button);
}

fn plans(h: &mut Window) -> QuestPlans {
    editing(h).quest_plans("vale").unwrap()
}

/// Each protoquest's name and what it comes after.
fn after(h: &mut Window) -> Vec<(String, Vec<String>)> {
    let all = plans(h).quests;
    all.into_iter().map(|q| (q.name, q.after)).collect()
}

/// Clicks the mark of the protoquest called `name`.
fn click_mark(h: &mut Window, name: &str) {
    let plans = plans(h);
    let at = {
        let screen = &h.state().0;
        let rect = screen.view_rect.unwrap();
        let camera = screen.fly.as_ref().unwrap().camera(rect.width() / rect.height());
        let view = Seen::of(&camera, rect, screen.editing.as_ref().unwrap());
        marks(&plans, &view)
            .into_iter()
            .find(|(q, _)| q.name == name)
            .unwrap()
            .1
    };
    h.event(egui::Event::PointerMoved(at));
    h.run_ok();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_ok();
    }
}

#[test]
fn quests_are_planned_in_lines_and_put_in_order() {
    let (_dir, mut h) = open(&[]);
    add(&mut h, "The flood", "Add line");
    let line = plans(&mut h).lines[0].clone();
    assert_eq!(h.state().0.planning.quests.line.as_ref(), Some(&line.key));
    fill(&mut h, "Summary", "The mill's going under");
    assert_eq!(plans(&mut h).lines[0].note["summary"], "The mill's going under");
    for name in ["Sandbags", "Bail out", "Dry land"] {
        add(&mut h, name, "Add to this line");
    }
    let order = |h: &mut Window| -> Vec<String> {
        let p = plans(h);
        let named = |id: &String| p.quests.iter().find(|q| q.id == *id).unwrap().name.clone();
        p.lines[0].quests.iter().map(named).collect()
    };
    assert_eq!(order(&mut h), ["Sandbags", "Bail out", "Dry land"]);
    h.get_all_by_label("Up").last().unwrap().click();
    h.run_ok();
    assert_eq!(order(&mut h), ["Sandbags", "Dry land", "Bail out"]);
    press(&mut h, "Undo (Ctrl+Z)");

    // One after another, and never round in a loop.
    press(&mut h, "?  Bail out");
    press(&mut h, "Sandbags");
    let first = plans(&mut h).lines[0].quests[0].clone();
    assert_eq!(after(&mut h)[1], ("Bail out".into(), vec![first]));
    press(&mut h, "?  Sandbags");
    press(&mut h, "Bail out");
    assert!(after(&mut h)[0].1.is_empty(), "it comes after this one");
    press(&mut h, "?  Bail out");
    press(&mut h, "Sandbags");
    assert!(after(&mut h)[1].1.is_empty());

    // Out of its line by its own box, it's still in the zone.
    h.get_by_label("Line").scroll_to_me();
    h.run_ok();
    press(&mut h, "Line");
    press(&mut h, "None: a side quest");
    assert_eq!(order(&mut h), ["Sandbags", "Dry land"]);
    press(&mut h, "Remove plan");
    assert_eq!(plans(&mut h).quests.len(), 2);
    assert!(h.state().0.planning.quests.quest.is_none());

    press(&mut h, "1. Sandbags");
    assert!(h.query_by_label("A plan, not made yet").is_some());
    key(&mut h, Key::Escape);
    press(&mut h, "Remove line");
    let left = plans(&mut h);
    assert_eq!((left.lines.len(), left.quests.len()), (0, 2));
    assert!(h.state().0.planning.quests.line.is_none());
}

#[test]
fn a_protoquest_dragged_onto_a_line_goes_in_it_and_onto_another_takes_its_place() {
    let more = [
        plan("chains/flood", json!({"name": "Flood", "quests": ["a", "b"]})),
        plan("quests/a", json!({"name": "First", "level": "1"})),
        plan("quests/b", json!({"name": "Second", "level": "2"})),
        plan("quests/c", json!({"name": "Third", "level": "3"})),
    ];
    let (_dir, mut h) = open(&more);
    let drag_row = |h: &mut Window, from: &str, to: &str| {
        let [a, b] = [from, to].map(|l| h.get_by_label(l).rect().center());
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        h.event(egui::Event::PointerMoved(a));
        h.run_ok();
        h.event(button(a, true));
        h.run_ok();
        for t in [0.5, 1.0] {
            h.event(egui::Event::PointerMoved(a + (b - a) * t));
            h.run_ok();
        }
        h.event(button(b, false));
        h.run_ok();
    };
    let order = |h: &mut Window| plans(h).lines[0].quests.clone();
    drag_row(&mut h, "3  Third", "Flood (2)");
    assert_eq!(order(&mut h), ["a", "b", "c"]);
    press(&mut h, "Flood (3)");
    drag_row(&mut h, "3  Third", "1  First");
    assert_eq!(order(&mut h), ["c", "a", "b"]);
    drag_row(&mut h, "3  Third", "1  First");
    assert_eq!(order(&mut h), ["a", "c", "b"], "onto the next");
    drag_row(&mut h, "1  First", "2  Second");
    assert_eq!(order(&mut h), ["c", "b", "a"], "onto the last");
    press(&mut h, "Show all");
    assert!(h.query_by_label("Protoquests").is_some());
}

#[test]
fn a_plan_shows_by_its_givers_hub_and_becomes_a_quest_beside_its_plan() {
    let more = [
        tam(),
        plan("quests/a", json!({"name": "Sandbags", "level": "4, or so"})),
        plan(
            "quests/b",
            json!({"name": "Bail out", "giver": "Mill", "handIn": "Ford"}),
        ),
    ];
    let (_dir, mut h) = open(&more);
    press(&mut h, "4  Sandbags");
    assert!(
        h.query_by_label_contains("It isn't on the ground till its giver")
            .is_some()
    );
    press(&mut h, "Giver: pick a hub or NPC");
    press(&mut h, "Tam");
    let of = |h: &mut Window, id: &str| plans(h).quests.into_iter().find(|q| q.id == id).unwrap();
    let a = of(&mut h, "a");
    assert_eq!((a.note["giver"].as_str(), a.at), (Some("Tam"), Some(MILL)));
    fill(&mut h, "Why", "The mill's wheel is under");
    fill(&mut h, "Summary", "Stack sandbags");

    // Both show round the mill, apart from each other, once it's out from under the plan's window.
    h.state_mut().0.fly.as_mut().unwrap().at.x -= 60.0;
    h.run_ok();
    click_mark(&mut h, "Bail out");
    assert_eq!(h.state().0.planning.quests.quest.as_deref(), Some("b"));
    assert_eq!(of(&mut h, "b").hand_in.as_deref(), Some("ford"));
    click_mark(&mut h, "Sandbags");
    assert_eq!(h.state().0.planning.quests.quest.as_deref(), Some("a"));

    press(&mut h, "Make the quest");
    assert_eq!(h.state().0.brush.tool, Tool::Quest);
    let quests = |h: &mut Window| -> Vec<Value> {
        let rows = editing(h).land_rows("quests");
        rows.map(|(_, q)| Value::Object(q.clone())).collect()
    };
    let made = quests(&mut h).remove(0);
    assert_eq!((&made["giver"], &made["level"]), (&json!("tam"), &json!(4)));
    h.run_ok();
    press(&mut h, "Its plan");
    assert!(h.query_by_label("The mill's wheel is under").is_some());
    press(&mut h, "Open its plan");
    assert_eq!(h.state().0.brush.tool, Tool::QuestPlans);
    assert!(h.query_by_label("A quest made from its plan").is_some());
    press(&mut h, "Edit the quest");
    assert_eq!(h.state().0.brush.tool, Tool::Quest);
    assert_eq!(quests(&mut h).len(), 1, "it's opened, not made again");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_quest_plans() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let quest = json!({"id": "a", "name": "Sandbags", "level": 4, "giver": "tam", "zone": "vale"});
    let more = [
        tam(),
        ("quests", quest),
        plan(
            "chains/flood",
            json!({"name": "The flood", "quests": ["a", "b", "c"]}),
        ),
        plan("chains/wolves", json!({"name": "Wolf winter", "quests": ["d"]})),
        plan(
            "quests/a",
            json!({"name": "Sandbags", "level": "4", "giver": "Tam", "summary": "Stack sandbags along the race",
                "why": "The mill's wheel is under water"}),
        ),
        plan(
            "quests/b",
            json!({"name": "Bail out", "level": "4", "giver": "Mill", "after": ["a"], "handIn": "Ford"}),
        ),
        plan(
            "quests/c",
            json!({"name": "Dry land", "level": "5", "giver": "Ford", "after": ["b"], "handIn": "Camp"}),
        ),
        plan(
            "quests/d",
            json!({"name": "Tracks in the snow", "level": "3", "giver": "Camp"}),
        ),
        plan(
            "quests/e",
            json!({"name": "Lost hat", "level": "2", "giver": "Ford"}),
        ),
    ];
    let (_dir, mut h) = vale(Harness::builder().wgpu(), &more);
    press(&mut h, "Adventure path");
    press(&mut h, "Quest plans");
    press(&mut h, "The flood (3)");
    drag(&mut h, &[[700.0, 870.0]]);
    press(&mut h, "4  Bail out");
    picture(&mut h, &gpu, "zone-flow-quests.png");
    press(&mut h, "4  Sandbags");
    press(&mut h, "Edit the quest");
    h.run_ok();
    press(&mut h, "Its plan");
    picture(&mut h, &gpu, "zone-flow-quest-editor.png");
}

#[test]
fn opening_a_plan_in_another_zone_lets_go_of_what_was_picked_in_this_one() {
    let (_dir, mut h) = open(&[plan("quests/a", json!({"name": "Sandbags"}))]);
    let square = [[0.0, 0.0], [90.0, 0.0], [90.0, 90.0]];
    let moor = editing(&mut h).add_zone("Moor", &square).unwrap().zone.id;
    let bandits = editing(&mut h).add_force(&moor, "Bandits").unwrap().id;
    editing(&mut h).end_stroke();
    let screen = &mut h.state_mut().0;
    screen.planning.zone = Some(moor);
    screen.planning.forces.pick_first(&bandits);
    screen.open_plan("a");
    assert_eq!(screen.planning.zone.as_deref(), Some("vale"));
    press(&mut h, "Forces");
    assert!(h.query_by_label("Picked force").is_none());
}
