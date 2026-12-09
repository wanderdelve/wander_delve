use egui_kittest::kittest::{NodeT, Queryable};

use egui::accesskit::Role;
use egui_kittest::{Harness, Node};

use crate::App;
use crate::play_screen_tests::{FakeWorlds, harness, wait_for, world};

/// The card to pick something by.
fn card<'h>(harness: &'h Harness<'_, App>, name: &'h str) -> Node<'h> {
    harness.get_by_role_and_label(Role::Button, name)
}
use crate::worlds::{ClassChoice, OriginChoice, WorldDetails};

fn class(id: &str, name: &str) -> ClassChoice {
    ClassChoice {
        id: id.into(),
        name: name.into(),
        description: format!("All about {name}s."),
        specializations: Default::default(),
    }
}

fn origin(id: &str, name: &str, classes: &[&str]) -> OriginChoice {
    OriginChoice {
        id: id.into(),
        name: name.into(),
        description: format!("All about {name}s."),
        body: "humanoid".into(),
        look: Default::default(),
        classes: classes.iter().map(|c| c.to_string()).collect(),
    }
}

fn two_origins() -> FakeWorlds {
    FakeWorlds {
        worlds: vec![world("ember", "Emberwake")],
        details: WorldDetails {
            origins: vec![
                origin("stock/human", "Human", &["stock/knight", "stock/cleric"]),
                origin("stock/elf", "Elf", &["stock/cleric"]),
            ],
            classes: vec![class("stock/knight", "Knight"), class("stock/cleric", "Cleric")],
        },
        ..Default::default()
    }
}

#[test]
fn a_character_is_made_by_origin_then_class_then_look() {
    let mut harness = harness(two_origins());
    wait_for(&mut harness, "Emberwake");
    harness.get_by_label("Emberwake").click();
    harness.run();
    wait_for(&mut harness, "New character");
    while harness
        .get_by_label("New character")
        .accesskit_node()
        .is_disabled()
    {
        std::thread::sleep(std::time::Duration::from_millis(5));
        harness.run();
    }
    harness.get_by_label("New character").click();
    harness.run();
    assert!(harness.query_by_label("1. Origin").is_some());

    card(&harness, "Elf").click();
    harness.run();
    assert!(harness.query_by_label("2. Class").is_some());
    assert!(harness.query_by_role_and_label(Role::Button, "Cleric").is_some());
    assert!(harness.query_by_role_and_label(Role::Button, "Knight").is_none());

    card(&harness, "Cleric").click();
    harness.run();
    assert!(harness.query_by_label("Elf Cleric").is_some());
    assert!(harness.query_by_role_and_label(Role::Slider, "Height").is_some());
    let create = harness.get_by_label("Create");
    assert!(create.accesskit_node().is_disabled());
    harness.get_by_label("Randomize").click();
    harness.run();

    // Back goes a step at a time, to pick another class.
    harness.get_by_label("‹ Back").click();
    harness.run();
    assert!(harness.query_by_label("2. Class").is_some());
    harness.get_by_label("‹ Back").click();
    harness.run();
    card(&harness, "Human").click();
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Button, "Knight").is_some());
}
