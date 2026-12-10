use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{
    ClientMessage, LootFromServer, LootRollEndFromServer, LootRollFromServer, LootableFromServer,
    LootableSpot, LootablesFromServer, ServerMessage, ShownItem,
};

use crate::loot::{AUTO_FIRST_S, AUTO_NEXT_S, LEAVING_S, Loot};

fn cloth() -> ShownItem {
    ShownItem {
        at: "loot:0".into(),
        name: "Linen Cloth".into(),
        quality: "common".into(),
        count: 2,
        ..Default::default()
    }
}

fn lootable(id: i64, key: &str, has: bool) -> ServerMessage {
    ServerMessage::Lootable(LootableFromServer {
        id,
        key: key.into(),
        has,
    })
}

fn opened(id: i64) -> ServerMessage {
    ServerMessage::Loot(LootFromServer {
        id,
        key: String::new(),
        items: vec![cloth()],
        gold: 35,
    })
}

fn roll(n: i64, need: bool) -> ServerMessage {
    ServerMessage::LootRoll(LootRollFromServer {
        roll: n,
        item: ShownItem {
            name: "Green Cloak".into(),
            quality: "uncommon".into(),
            ..Default::default()
        },
        seconds: 60.0,
        need,
    })
}

#[test]
fn what_you_opened_stays_open_till_it_holds_nothing_more() {
    let mut loot = Loot::default();
    loot.hear(&lootable(4, "", true), 0.0);
    assert!(loot.bodies.contains(&4));
    loot.hear(&opened(4), 0.0);
    assert!(loot.open.is_some());
    loot.hear(&lootable(4, "", false), 0.0);
    assert!(loot.open.is_none());
    assert!(loot.bodies.is_empty());
}

#[test]
fn rolls_wait_till_they_end_or_run_out() {
    let mut loot = Loot::default();
    loot.hear(&roll(1, true), 0.0);
    loot.hear(&roll(2, true), 30.0);
    assert_eq!(loot.rolls_at(10.0).len(), 2);
    loot.hear(
        &ServerMessage::LootRollEnd(LootRollEndFromServer { roll: 2 }),
        40.0,
    );
    assert_eq!(loot.rolls_at(40.0).len(), 1);
    assert!(loot.rolls_at(61.0).is_empty());
}

#[test]
fn a_lootable_object_in_reach_is_offered_till_its_known_empty() {
    let mut loot = Loot::default();
    loot.hear(
        &ServerMessage::Lootables(LootablesFromServer {
            lootables: vec![LootableSpot {
                key: "loot:9".into(),
                at: [100.0, 100.0],
            }],
        }),
        0.0,
    );
    assert!(loot.spot_near([110.0, 0.0, 110.0]).is_some());
    assert!(loot.spot_near([120.0, 0.0, 120.0]).is_none());
    loot.hear(&lootable(0, "loot:9", false), 0.0);
    assert!(loot.spot_near([110.0, 0.0, 110.0]).is_none());
}

/// The loot, what the window sent, and the clock in seconds.
type Shown = (Loot, Vec<ClientMessage>, f64);

fn harness(loot: Loot) -> Harness<'static, Shown> {
    harness_with(loot, false)
}

fn harness_with(loot: Loot, auto: bool) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            move |ui, (loot, sent, now): &mut Shown| {
                let ctx = ui.ctx().clone();
                crate::theme::install(&ctx);
                sent.extend(crate::loot_view::show(
                    &ctx,
                    loot,
                    Some([100.0, 0.0, 100.0]),
                    *now,
                    1,
                    auto,
                ));
            },
            (loot, Vec::new(), 0.0),
        );
    // Auto-loot draws every frame while it empties, so this runs a fixed few.
    harness.run_steps(2);
    harness
}

fn sent(harness: &mut Harness<'static, Shown>) -> Vec<serde_json::Value> {
    std::mem::take(&mut harness.state_mut().1)
        .iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect()
}

#[test]
fn the_loot_window_takes_gold_items_or_all() {
    for (button, slot) in [
        ("Take 35c", "gold"),
        ("Linen Cloth", "loot:0"),
        ("Take all", "all"),
    ] {
        let mut loot = Loot::default();
        loot.hear(&lootable(4, "", true), 0.0);
        loot.hear(&opened(4), 0.0);
        let mut harness = harness(loot);
        assert!(harness.query_by_label("Linen Cloth ×2").is_some());
        harness.get_by_label(button).click();
        harness.run();
        assert_eq!(
            sent(&mut harness),
            [serde_json::json!({"type": "takeLoot", "id": 4, "slot": slot})]
        );
        assert!(
            harness.query_by_label(button).is_none(),
            "{button} goes as it's taken"
        );
    }
}

#[test]
fn a_take_the_server_refuses_shows_again() {
    let mut loot = Loot::default();
    loot.hear(&lootable(4, "", true), 0.0);
    loot.hear(&opened(4), 0.0);
    loot.take("loot:0");
    assert_eq!(loot.shown().unwrap().items.len(), 0);
    // Your bags are full: the server says it still holds the cloth.
    loot.hear(&opened(4), 0.0);
    assert_eq!(loot.shown().unwrap().items.len(), 1);
}

#[test]
fn a_roll_asks_need_greed_or_pass_and_need_only_when_you_can() {
    let mut loot = Loot::default();
    loot.hear(&roll(3, false), 0.0);
    let mut harness = harness(loot);
    assert!(harness.query_by_label("60 s").is_some());
    assert!(harness.get_by_label("Need").accesskit_node().is_disabled());
    harness.get_by_label("Greed").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "lootRoll", "roll": 3, "want": "greed"})]
    );
    assert!(harness.query_by_label("Greed").is_none(), "answered");
}

#[test]
fn an_object_in_reach_is_looted_with_its_button() {
    let mut loot = Loot::default();
    loot.hear(
        &ServerMessage::Lootables(LootablesFromServer {
            lootables: vec![LootableSpot {
                key: "loot:9".into(),
                at: [105.0, 100.0],
            }],
        }),
        0.0,
    );
    let mut harness = harness(loot);
    harness.get_by_label("Loot").click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [serde_json::json!({"type": "openLoot", "key": "loot:9"})]
    );
}

/// Runs the window at `now`, giving what it sent.
fn at(harness: &mut Harness<'static, Shown>, now: f64) -> Vec<serde_json::Value> {
    harness.state_mut().2 = now;
    harness.run_steps(2);
    sent(harness)
}

#[test]
fn auto_loot_shows_the_window_then_takes_a_row_at_a_time_gold_first() {
    let mut loot = Loot::default();
    let open = loot.opening(4, String::new(), true);
    assert_eq!(
        serde_json::to_value(&open).unwrap(),
        serde_json::json!({"type": "openLoot", "id": 4})
    );
    loot.hear(&lootable(4, "", true), 0.0);
    loot.hear(&opened(4), 0.0);
    let mut harness = harness_with(loot, true);
    assert!(harness.query_by_label("Take 35c").is_some(), "it shows first");
    assert!(sent(&mut harness).is_empty());

    // The gold slides out, then goes.
    assert!(at(&mut harness, AUTO_FIRST_S).is_empty());
    assert!(harness.state().0.leaving(AUTO_FIRST_S).is_some());
    assert_eq!(
        at(&mut harness, AUTO_FIRST_S + LEAVING_S),
        [serde_json::json!({"type": "takeLoot", "id": 4, "slot": "gold"})]
    );
    assert!(harness.query_by_label("Take 35c").is_none());
    assert!(harness.query_by_label("Linen Cloth ×2").is_some());

    // Then the cloth, and with nothing left the window closes.
    let next = AUTO_FIRST_S + LEAVING_S + AUTO_NEXT_S;
    assert!(at(&mut harness, next).is_empty());
    assert_eq!(
        at(&mut harness, next + LEAVING_S),
        [serde_json::json!({"type": "takeLoot", "id": 4, "slot": "loot:0"})]
    );
    assert!(harness.query_by_label("Take all").is_none());
    assert!(!harness.state().0.emptying());
}

#[test]
fn auto_loot_stops_at_a_take_the_server_refuses() {
    let mut loot = Loot::default();
    loot.opening(4, String::new(), true);
    loot.hear(&opened(4), 0.0);
    let gold = AUTO_FIRST_S + LEAVING_S;
    loot.auto_step(AUTO_FIRST_S);
    assert!(loot.auto_step(gold).is_some());
    // The server answers the gold's take refusing it.
    loot.hear(&opened(4), gold);
    assert!(!loot.emptying());
    assert_eq!(loot.shown().unwrap().gold, 35);
    assert!(loot.auto_step(10.0).is_none());
}

#[test]
fn auto_loot_waits_for_what_it_opened() {
    let mut loot = Loot::default();
    loot.opening(5, String::new(), true);
    loot.hear(&opened(4), 0.0);
    assert!(!loot.emptying(), "something else opened");
}
