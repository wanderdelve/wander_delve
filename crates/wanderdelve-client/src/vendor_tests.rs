use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    Character, ClientMessage, DialogueEndFromServer, InventoryFromServer, ServerMessage, ShownItem,
    VendorFromServer,
};

use crate::items::Inventory;
use crate::vendor::Shop;

fn vendor(at: [f64; 3]) -> Character {
    Character {
        id: 5,
        name: "Hilde".into(),
        npc: true,
        vendor: true,
        at,
        ..Default::default()
    }
}

fn goods() -> ServerMessage {
    ServerMessage::Vendor(VendorFromServer {
        npc: 5,
        items: vec![ShownItem {
            at: "vendor:0".into(),
            name: "Bread".into(),
            quality: "common".into(),
            price: 25,
            ..Default::default()
        }],
        repairs: true,
    })
}

fn carrying() -> Inventory {
    let mut inv = Inventory::default();
    let item = |at: &str, quality: &str, repair_cost| ShownItem {
        at: at.into(),
        name: at.into(),
        quality: quality.into(),
        sell_price: 3,
        repair_cost,
        count: 1,
        ..Default::default()
    };
    inv.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![item("bag:0", "poor", 0), item("chest", "common", 40)],
        gold: 100,
    }));
    inv
}

type Shown = (Shop, Character, Vec<ClientMessage>);

fn harness(shop: Shop, target: Character) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (shop, target, sent): &mut Shown| {
                let ctx = ui.ctx().clone();
                crate::theme::install(&ctx);
                sent.extend(shop.show(&ctx, &carrying(), Some(target), 1));
            },
            (shop, target, Vec::new()),
        );
    harness.run();
    harness
}

fn sent(harness: &mut Harness<'static, Shown>) -> Vec<serde_json::Value> {
    std::mem::take(&mut harness.state_mut().2)
        .iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect()
}

#[test]
fn the_shop_buys_sells_junk_and_repairs_till_its_closed() {
    let mut shop = Shop::default();
    shop.hear(&goods());
    assert_eq!(shop.npc(), Some(5));
    let mut harness = harness(shop, vendor([10.0, 0.0, 0.0]));
    assert!(harness.query_by_label("Hilde's shop").is_some());
    assert!(harness.query_by_label("25c").is_some());
    harness.get_by_label("Buy Bread").click();
    harness.run();
    harness.get_by_label("Sell junk").click();
    harness.run();
    harness.get_by_label("Repair all (40c)").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [
            serde_json::json!({"type": "buy", "id": 5, "slot": "vendor:0", "count": 1}),
            serde_json::json!({"type": "sell", "id": 5, "slot": "junk"}),
            serde_json::json!({"type": "repair", "id": 5}),
        ]
    );
    harness.get_by_label("Close window").click();
    harness.run();
    assert_eq!(sent(&mut harness), [serde_json::json!({"type": "talk", "id": 0})]);
    assert!(harness.state().0.npc().is_none());
}

#[test]
fn walking_off_ends_the_shop() {
    let mut shop = Shop::default();
    shop.hear(&goods());
    shop.hear(&ServerMessage::DialogueEnd(DialogueEndFromServer { npc: 4 }));
    assert_eq!(shop.npc(), Some(5), "another's talk ending");
    shop.hear(&ServerMessage::DialogueEnd(DialogueEndFromServer { npc: 5 }));
    assert_eq!(shop.npc(), None);
}

#[test]
fn on_a_phone_the_shop_opens_on_the_left_and_the_bags_on_the_right() {
    use crate::items_view::{ItemsWindows, Open, Wearer};
    let mut shop = Shop::default();
    shop.hear(&goods());
    let mut windows = ItemsWindows::default();
    windows.bags_open = true;
    let target = vendor([10.0, 0.0, 0.0]);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 740.0))
        .build_ui(move |ui| {
            let ctx = ui.ctx().clone();
            crate::theme::install(&ctx);
            crate::phone_windows::set(&ctx, true);
            shop.show(&ctx, &carrying(), Some(&target), 1);
            let wearer = Wearer {
                name: "Nev".into(),
                level: 3,
                class: "Knight".into(),
            };
            let open = Open {
                shop: Some(5),
                mail: false,
            };
            windows.show(&ctx, &carrying(), &wearer, 9, open);
        });
    harness.run();
    let shop = harness.get_by_label("Hilde's shop").rect();
    let bags = harness.get_by_label("Bags").rect();
    assert!(shop.right() < bags.left(), "shop {shop:?}, bags {bags:?}");
}
