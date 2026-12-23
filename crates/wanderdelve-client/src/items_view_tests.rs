use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{ClientMessage, InventoryFromServer, ServerMessage, ShownItem};

use crate::items::Inventory;
use crate::items_view::{ItemsWindows, Open, Wearer, initials};

type Shown = (Inventory, ItemsWindows, Open, Vec<ClientMessage>);

fn item(at: &str, name: &str) -> ShownItem {
    ShownItem {
        at: at.into(),
        name: name.into(),
        quality: "common".into(),
        count: 1,
        ..Default::default()
    }
}

fn carrying() -> Inventory {
    let mut inv = Inventory::default();
    let ring = ShownItem {
        slot: "finger".into(),
        sell_price: 40,
        ..item("bag:0", "Copper Ring")
    };
    let potions = ShownItem {
        r#use: "minor-healing".into(),
        count: 4,
        ..item("bag:1", "Minor Healing Potion")
    };
    inv.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![ring, potions, item("head", "Old Hat")],
        gold: 10_203,
    }));
    inv
}

fn harness(open: Open) -> Harness<'static, Shown> {
    let mut windows = ItemsWindows::default();
    windows.bags_open = true;
    windows.character_open = true;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 900.0))
        .build_ui_state(
            |ui, (inv, windows, open, sent): &mut Shown| {
                let ctx = ui.ctx().clone();
                crate::theme::install(&ctx);
                let wearer = Wearer {
                    name: "Nev".into(),
                    level: 3,
                    class: "Knight".into(),
                };
                sent.extend(windows.show(&ctx, inv, &wearer, 9, *open));
            },
            (carrying(), windows, open, Vec::new()),
        );
    harness.run();
    harness
}

fn sent(harness: &mut Harness<'static, Shown>) -> Vec<serde_json::Value> {
    std::mem::take(&mut harness.state_mut().3)
        .iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect()
}

#[test]
fn the_windows_show_what_you_wear_carry_and_your_gold() {
    let harness = harness(Open::default());
    assert!(harness.query_by_label("Old Hat").is_some());
    assert!(
        harness.query_by_label("Neck").is_some(),
        "an empty equipment slot"
    );
    assert_eq!(harness.query_all_by_label("Empty bag slot").count(), 4);
    assert_eq!(harness.query_all_by_label("Empty slot").count(), 18);
    assert!(harness.query_by_label("1g 2s 3c").is_some());
    assert!(harness.query_by_label("Level 3 Knight").is_some());
    assert_eq!(initials("Minor Healing Potion"), "MHP");
}

#[test]
fn a_picked_item_is_worn_used_split_or_destroyed_once_youre_sure() {
    let mut harness = harness(Open::default());
    harness.get_by_label("Copper Ring").click();
    harness.run();
    harness.get_by_label("Wear").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "moveItem", "from": "bag:0", "to": "finger1"})]
    );

    harness.get_by_label("Minor Healing Potion").click();
    harness.run();
    harness.get_by_label("Use").click();
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [
            serde_json::json!({"type": "useItem", "slot": "bag:1", "target": 9}),
            serde_json::json!({"type": "moveItem", "from": "bag:1", "to": "bag:2", "count": 2}),
        ]
    );

    harness.get_by_label("Destroy").click();
    harness.run();
    assert!(harness.query_by_label_contains("It's gone for good.").is_some());
    harness.get_by_label("Keep it").click();
    harness.run();
    harness.get_by_label("Destroy").click();
    harness.run();
    harness.get_by_label("Destroy it").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "destroyItem", "slot": "bag:1"})]
    );
    harness.get_by_label("Sort").click();
    harness.run();
    assert_eq!(sent(&mut harness), [serde_json::json!({"type": "sortBags"})]);
}

#[test]
fn a_right_click_takes_off_or_sells_to_an_open_shop() {
    let mut harness = harness(Open::default());
    harness.get_by_label("Old Hat").click_secondary();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "moveItem", "from": "head", "to": "bag:2"})]
    );

    let mut harness = self::harness(Open {
        shop: Some(5),
        ..Default::default()
    });
    harness.get_by_label("Copper Ring").click_secondary();
    harness.run();
    harness.get_by_label("Copper Ring").click();
    harness.run();
    harness.get_by_label("Sell for 40c").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [
            serde_json::json!({"type": "sell", "id": 5, "slot": "bag:0"}),
            serde_json::json!({"type": "sell", "id": 5, "slot": "bag:0"}),
        ]
    );
}

#[test]
fn a_picked_bag_item_is_attached_to_the_letter_youre_writing() {
    let mut harness = harness(Open::default());
    harness.get_by_label("Copper Ring").click();
    harness.run();
    assert!(harness.query_by_label("Attach").is_none());
    let mut harness = harness_with_mail();
    harness.get_by_label("Copper Ring").click();
    harness.run();
    harness.get_by_label("Attach").click();
    harness.run();
    assert_eq!(harness.state().1.attach.as_deref(), Some("bag:0"));
}

fn harness_with_mail() -> Harness<'static, Shown> {
    harness(Open {
        mail: true,
        ..Default::default()
    })
}

#[test]
fn dragging_an_item_onto_another_place_moves_it_there() {
    let mut harness = harness(Open::default());
    let from = harness.get_by_label("Copper Ring").rect().center();
    let to = harness.get_by_label("Old Hat").rect().center();
    let pointer = |pos: egui::Pos2, pressed: Option<bool>| match pressed {
        None => egui::Event::PointerMoved(pos),
        Some(pressed) => egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    };
    harness.event(pointer(from, None));
    harness.step();
    harness.event(pointer(from, Some(true)));
    harness.step();
    for k in 1..=10 {
        harness.event(pointer(from + (to - from) * (k as f32 / 10.0), None));
        harness.step();
    }
    harness.event(pointer(to, Some(false)));
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "moveItem", "from": "bag:0", "to": "head"})]
    );
}

#[test]
fn hovering_an_item_in_the_bags_or_worn_shows_its_tooltip() {
    for name in ["Copper Ring", "Old Hat"] {
        let mut harness = harness(Open::default());
        harness.get_by_label(name).hover();
        for _ in 0..30 {
            harness.step();
        }
        assert!(
            harness.query_all_by_label(name).count() > 1,
            "{name}'s tooltip names it again"
        );
    }
}
