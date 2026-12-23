//! Falling damage.

use std::sync::Arc;

use serde_json::json;

use crate::harness::Fight;
use crate::{Held, StatusKey, fall_share};

fn health(f: &Fight, p: i64) -> (f64, f64) {
    let u = f.cm.get(p).unwrap();
    (u.health, u.max_health)
}

#[test]
fn a_fall_costs_nothing_to_40_ft_then_more_evenly_to_all_at_200() {
    let shares: Vec<f64> = [10.0, 40.0, 80.0, 120.0, 200.0, 500.0]
        .iter()
        .map(|&ft| fall_share(ft))
        .collect();
    assert_eq!(shares, [0.0, 0.0, 0.25, 0.5, 1.0, 1.0]);
}

#[test]
fn landing_hurts_by_the_fall_and_says_so() {
    let (mut f, p) = Fight::fighting();
    let (_, most) = health(&f, p);
    f.heard(p, &["hit"]);
    let now = f.now();
    f.cm.fell(p, 30.0, now);
    assert!(f.heard(p, &["hit"]).is_empty(), "a short fall hurt");
    f.cm.fell(p, 80.0, now);
    let (left, _) = health(&f, p);
    assert!(
        (most - left - most * 0.25).abs() < 1e-6,
        "took {} of {most}",
        most - left
    );
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.len() == 1 && hits[0]["environment"] == "falling" && hits[0]["on"] == p,
        "heard {hits:?}"
    );
}

#[test]
fn a_fall_of_200_ft_kills_through_an_absorb() {
    let (mut f, p) = Fight::fighting();
    let def = serde_json::from_value(json!({"id": "ward", "effects": [{"type": "absorb", "amount": 1000}]}))
        .unwrap();
    let now = f.now();
    let mut held = Held::new(Arc::new(def), "", None, now);
    held.serial = f.cm.serial();
    held.absorb = 1e9;
    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .insert(StatusKey::new("ward", p), held);
    f.cm.fell(p, 200.0, now);
    assert!(
        health(&f, p).0 <= 0.0,
        "lived through 200 ft, health {:?}",
        health(&f, p)
    );
}
