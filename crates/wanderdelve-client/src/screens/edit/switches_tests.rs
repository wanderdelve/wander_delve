//! The Units tool's Switches window on the test fen, an instanced Land: flat ground at 20 ft with
//! three goblins.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use wanderdelve_edit::Editing;
use wanderdelve_world::switches::Condition;

use super::caves::tests::{Window, click_at, press};
use super::switches::{Names, part_mut};
use super::*;
use crate::screen::Screen;
use crate::testing;

/// The fen open in the editor with the Units tool, seen from over its goblins, the first two in
/// group `pack`.
fn fen() -> (tempfile::TempDir, Window) {
    let mut package = wanderdelve_source::testing::fen_world();
    let fen = package.lands.get_mut(wanderdelve_source::testing::FEN).unwrap();
    for id in ["goblin0", "goblin1"] {
        let mut spawn = fen.records.get("spawns", id).unwrap().clone();
        spawn.insert("group".into(), json!("pack"));
        fen.records.insert("spawns", id, spawn).unwrap();
    }
    let (dir, folder, _) = wanderdelve_source::testing::set_with(&mut package);
    let mut editing = Editing::open(&folder, Some(wanderdelve_source::testing::FEN)).unwrap();
    editing
        .read_biomes(&[
            wanderdelve_source::testing::folder(),
            wanderdelve_source::testing::stock_folder(),
        ])
        .unwrap();
    let mut h = Harness::builder().with_size(testing::SIZE).build_ui_state(
        |ui, (screen, shared): &mut (EditScreen, crate::Shared)| {
            crate::theme::install(ui.ctx());
            screen.ui(ui, shared);
        },
        (EditScreen::of(editing), testing::fileless()),
    );
    h.run_ok();
    let fly = h.state_mut().0.fly.as_mut().unwrap();
    (fly.at, fly.heading, fly.tilt) = (glam::Vec3::new(148.0, 120.0, 220.0), 180.0, -45.0);
    h.state_mut().0.brush.tool = Tool::Unit;
    h.run_ok();
    (dir, h)
}

fn switches(h: &Window) -> Vec<wanderdelve_world::switches::Switch> {
    h.state().0.editing.as_ref().unwrap().switches()
}

#[test]
fn a_switch_is_added_for_the_first_group_s_death_and_given_an_area_drawn_on_the_ground() {
    let (_dir, mut h) = fen();
    press(&mut h, "Switches…");
    press(&mut h, "Add switch");
    let s = switches(&h).remove(0);
    assert_eq!(s.when, Condition::GroupDead("pack".into()));
    h.state_mut().0.switching.setting = Some(switches::Setting::Area(
        switches::Part {
            switch: s.id.clone(),
            path: Vec::new(),
        },
        Default::default(),
    ));
    h.run_ok();
    for at in [[130.0, 20.0, 150.0], [170.0, 20.0, 150.0], [150.0, 20.0, 170.0]] {
        click_at(&mut h, at);
    }
    press(&mut h, "Keep area");
    let Condition::Entered(area) = &switches(&h)[0].when else {
        panic!("{:?}", switches(&h)[0].when);
    };
    assert_eq!(area.len(), 3);
    assert!(
        (area[0][0] - 130.0).abs() < 2.0 && (area[0][1] - 150.0).abs() < 2.0,
        "{area:?}"
    );
    assert!(h.state().0.switching.setting.is_none());
}

#[test]
fn a_condition_turned_into_a_sum_keeps_what_it_was_and_its_parts_are_reached_by_path() {
    let names = Names {
        groups: vec![("boss".into(), "boss (Boss)".into(), vec!["burn".into()])],
        switches: Vec::new(),
    };
    let died = Condition::GroupDead("imps".into());
    let mut all = switches::turned(&died, 5, &names);
    assert_eq!(all, Condition::And(vec![died.clone()]));
    let phase = switches::turned(&died, 3, &names);
    assert_eq!(
        phase,
        Condition::Phase {
            group: "boss".into(),
            phase: "burn".into()
        }
    );
    *part_mut(&mut all, &[0]).unwrap() = Condition::Not(Box::new(died.clone()));
    assert_eq!(part_mut(&mut all, &[0, 0]), Some(&mut died.clone()));
    assert_eq!(part_mut(&mut all, &[1]), None);
    let read: Condition = serde_json::from_value(json!({"and": [{"not": {"groupDead": "imps"}}]})).unwrap();
    assert_eq!(all, read);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the window over"]
fn picture_of_the_switches_window() {
    let mut package = wanderdelve_source::testing::fen_world();
    let fen = package.lands.get_mut(wanderdelve_source::testing::FEN).unwrap();
    let mut spawn = fen.records.get("spawns", "goblin1").unwrap().clone();
    spawn.insert("group".into(), json!("pack"));
    fen.records.insert("spawns", "goblin1", spawn).unwrap();
    let (_dir, folder, _) = wanderdelve_source::testing::set_with(&mut package);
    let mut editing = Editing::open(&folder, Some(wanderdelve_source::testing::FEN)).unwrap();
    let all = json!({"and": [{"groupDead": "pack"}, {"not": {"switch": "bridge"}}, {"entered": [[0, 0], [9, 0], [0, 9]]}]});
    let change = wanderdelve_edit::switches::SwitchChange {
        name: Some("Gate up".into()),
        fight: Some("pack".into()),
        ..Default::default()
    };
    editing
        .add_switch(serde_json::from_value(all).unwrap(), &change)
        .unwrap();
    let bridge = wanderdelve_edit::switches::SwitchChange {
        name: Some("Bridge".into()),
        ..Default::default()
    };
    editing
        .add_switch(Condition::Used("lever".into()), &bridge)
        .unwrap();
    let mut screen = EditScreen::of(editing);
    screen.view_rect = Some(egui::Rect::from_min_size(
        egui::pos2(0.0, 0.0),
        egui::vec2(700.0, 900.0),
    ));
    screen.brush.tool = Tool::Unit;
    screen.switching.open = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(700.0, 900.0))
        .wgpu()
        .build_ui_state(
            |ui, screen: &mut EditScreen| {
                crate::theme::install(ui.ctx());
                screen.switch_window(ui.ctx());
            },
            screen,
        );
    h.run();
    h.get_by_label("Gate up").click();
    h.run();
    let path = crate::testing::pictures_dir().join("switches-window.png");
    h.render().unwrap().save(&path).unwrap();
    println!("{}", path.display());
}
