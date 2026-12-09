use std::collections::BTreeMap;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{FightSource, FightSummaryFromServer, ServerMessage};

use crate::meter::{Meter, fight_lines};

fn fight(n: i64) -> FightSummaryFromServer {
    FightSummaryFromServer {
        fight: n,
        seconds: 12.34,
        why: "killed".into(),
        mobs: vec!["Wolf".into(), "Wolf".into()],
        taken: 40.4,
        dealt: 180.0,
        taken_from: vec![FightSource {
            name: "Bite".into(),
            amount: 40.0,
        }],
        dealt_with: vec![],
        health_start: 120.0,
        health_end: 79.6,
        max_health: 120.0,
        resources_start: BTreeMap::from([("mana".to_string(), 100.0)]),
        resources_end: BTreeMap::from([("mana".to_string(), 35.0)]),
        downtime: 8.0,
    }
}

#[test]
fn a_fight_reads_as_the_old_meter_has_it() {
    assert_eq!(
        fight_lines(&fight(1)),
        [
            "Wolf, Wolf: killed in 12.3 s",
            "dealt 180",
            "taken 40 (Bite 40)",
            "health 120 to 80 of 120; mana 100 to 35",
            "8.0 s since the fight before",
        ]
    );
}

#[test]
fn the_meter_keeps_the_last_five_fights_newest_first() {
    let mut meter = Meter::default();
    for n in 0..7 {
        meter.hear(&ServerMessage::FightSummary(fight(n)));
    }
    let kept: Vec<i64> = meter.fights.iter().map(|f| f.fight).collect();
    assert_eq!(kept, [6, 5, 4, 3, 2]);
    assert_eq!(meter.toggle_text(), "meter (5)");
}

#[test]
fn its_toggle_opens_the_list_and_with_no_fights_it_doesnt_show() {
    let mut harness = Harness::new_ui_state(
        |ui, meter: &mut Meter| {
            crate::theme::install(ui.ctx());
            crate::meter::show(ui, meter);
        },
        Meter::default(),
    );
    harness.run();
    assert!(harness.query_by_label_contains("meter").is_none());
    harness.state_mut().hear(&ServerMessage::FightSummary(fight(1)));
    harness.run();
    harness.get_by_label("meter (1)").click();
    harness.run();
    assert!(harness.query_by_label("dealt 180").is_some());
}
