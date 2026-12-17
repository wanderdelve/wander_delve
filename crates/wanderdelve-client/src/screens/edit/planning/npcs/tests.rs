use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::screens::edit::caves::tests::{Window, picture, press};
use crate::screens::edit::planning::tests::{click, editing, fill, key, vale};

fn tam() -> (&'static str, Value) {
    (
        "spawns",
        json!({"id": "tam", "npc": "guide", "name": "Tam", "at": [700, null, 835]}),
    )
}

fn open(more: &[(&str, Value)]) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = vale(Harness::builder(), more);
    press(&mut h, "Adventure path");
    press(&mut h, "NPC plans");
    (dir, h)
}

fn add(h: &mut Window, name: &str) {
    h.get_by_label("New NPC").focus();
    h.run_ok();
    h.get_by_label("New NPC").type_text(name);
    h.run_ok();
    press(h, "Add NPC");
}

fn plans(h: &mut Window) -> Vec<NpcPlan> {
    editing(h).npc_plans("vale").unwrap()
}

#[test]
fn an_npc_is_planned_at_a_hub_then_placed_as_the_next_one_put_down() {
    let (_dir, mut h) = open(&[]);
    assert!(
        h.query_by_label("None: add one for each NPC the zone needs")
            .is_some()
    );
    add(&mut h, "Old Wen");
    press(&mut h, "Hub");
    h.get_all_by_label("Mill").last().unwrap().click();
    h.run_ok();
    fill(&mut h, "Traits", "gruff, kind , ");
    fill(&mut h, "Voice", "Clipped");
    let wen = plans(&mut h).remove(0);
    assert_eq!((wen.hub.as_deref(), wen.at), (Some("mill"), Some([670.0, 840.0])));
    assert_eq!(wen.note["traits"], json!(["gruff", "kind"]));

    press(&mut h, "Place them");
    assert_eq!(h.state().0.brush.tool, Tool::Unit);
    assert!(h.query_by_label("Placing Old Wen, as planned").is_some());
    let at = h.state().0.fly.unwrap();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(715.0, 210.0, 805.0), 0.0, -89.0);
    assert_ne!(at.at, fly.at, "it flew to the hub");
    h.run_ok();
    // A click with no kind chosen places no one, and they're still to be placed.
    click(&mut h, [700.0, 800.0]);
    assert!(editing(&mut h).units().is_empty());
    h.get_by_label("Kind").focus();
    h.run_ok();
    h.get_by_label("Kind").type_text("gui");
    h.run_ok();
    h.get_by_label_contains("Guide (NPC").click();
    h.run_ok();
    click(&mut h, [700.0, 800.0]);
    let units = editing(&mut h).units();
    assert_eq!((units.len(), &units[0].id), (1, &wen.id));
    assert_eq!(units[0].settings["name"], "Old Wen");
    assert!(h.query_by_label("Placing Old Wen, as planned").is_none());

    press(&mut h, "Adventure path");
    press(&mut h, "NPC plans");
    let placed = plans(&mut h).remove(0);
    assert!(placed.placed && placed.note["voice"] == "Clipped", "{placed:?}");
    // A rest area being laid for another isn't theirs.
    h.state_mut().0.uniting.lay_rest();
    press(&mut h, "Go to them");
    assert!(h.query_by_label("Keep rest area").is_none());
    assert_eq!(h.state().0.brush.tool, Tool::Unit);
    assert_eq!(h.state().0.uniting.markers.picked.as_ref(), Some(&wen.id));
}

#[test]
fn placing_one_planned_is_put_off_by_cancel_escape_or_another_tool() {
    let (_dir, mut h) = open(&[]);
    add(&mut h, "Old Wen");
    let placing = |h: &Window| h.query_by_label("Placing Old Wen, as planned").is_some();
    for stop in ["Cancel", "Escape", "Places"] {
        press(&mut h, "Place them");
        assert!(placing(&h));
        if stop == "Escape" {
            key(&mut h, Key::Escape);
        } else {
            press(&mut h, stop);
        }
        if stop == "Places" {
            press(&mut h, "Mobs and NPCs");
        }
        assert!(!placing(&h), "{stop}");
        press(&mut h, "Adventure path");
        press(&mut h, "NPC plans");
    }
    press(&mut h, "Remove plan");
    assert!(plans(&mut h).is_empty());
}

#[test]
fn a_click_picks_a_placed_npc_who_takes_notes_too_and_annotate_opens_the_zones() {
    let (_dir, mut h) = open(&[tam()]);
    click(&mut h, [700.0, 835.0]);
    assert_eq!(h.state().0.planning.npcs.picked.as_deref(), Some("tam"));
    fill(&mut h, "Voice", "Sings");
    assert_eq!(plans(&mut h)[0].note["voice"], "Sings");
    click(&mut h, [700.0, 780.0]);
    assert!(h.state().0.planning.npcs.picked.is_none());
    press(&mut h, "Tam");
    key(&mut h, Key::Escape);
    assert!(h.state().0.planning.npcs.picked.is_none());

    press(&mut h, "Annotate…");
    assert_eq!(h.state().0.brush.tool, Tool::Finds);
    for name in ["Vale", "Mill", "Tam"] {
        assert!(h.query_all_by_label_contains(name).next().is_some(), "{name}");
    }
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_npc_plans() {
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let note = |id: &str, name: &str, hub: &str| {
        (
            "notes",
            json!({"id": id, "name": name, "zone": "vale", "hub": hub, "traits": ["gruff", "kind"]}),
        )
    };
    let more = [
        tam(),
        note("npcs/wen", "Old Wen", "mill"),
        note("npcs/ada", "Ada", "mill"),
        note("npcs/cob", "Cob", "camp"),
    ];
    let (_dir, mut h) = vale(Harness::builder().wgpu(), &more);
    press(&mut h, "Adventure path");
    press(&mut h, "NPC plans");
    press(&mut h, "Old Wen");
    picture(&mut h, &gpu, "zone-flow-npcs.png");
}
