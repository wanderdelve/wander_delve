use std::collections::HashMap;

use super::look::Look;
use super::quat::rotate;
use super::weapons::{items_from, sheath_of};

fn near(a: &[f64], b: &[f64], tolerance: f64) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (x - y).abs() <= tolerance * x.abs().max(y.abs()).max(1.0))
}

/// The test models' fine sword, by the name a package gives it.
fn swords() -> HashMap<String, super::gltf::Model> {
    HashMap::from([("sword-fine".to_string(), crate::testing::model("sword-fine"))])
}

#[test]
fn an_item_made_from_its_model_rides_in_the_hand_and_is_put_away_at_the_hip() {
    let look = Look::from_value(&serde_json::json!({"height": 6.0, "weapon": "sword"}));
    let held = items_from(&look, &swords());
    assert_eq!(held.len(), 1);
    let sword = &held[0];
    assert!(!sword.positions.is_empty() && sword.colors.len() == sword.positions.len());
    // The sword's grip, +y, points down ahead from the right hand.
    assert_eq!(sword.in_hand.bone, "hand_r");
    let along = rotate([0.0, 1.0, 0.0], sword.in_hand.turn);
    let l = (0.38f64 * 0.38 + 0.92 * 0.92).sqrt();
    assert!(near(&along, &[0.0, -0.38 / l, 0.92 / l], 1e-9), "{along:?}");
    // Put away, at the left hip for a cross draw.
    assert_eq!(sword.away.bone, "pelvis");
    assert!(sword.away.at[0] > 0.0);
    let sheath = sheath_of("sword", false).unwrap();
    let hangs = rotate([0.0, 1.0, 0.0], sword.away.turn);
    let l = sheath.toward.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(near(&hangs, &sheath.toward.map(|v| v / l), 1e-9), "{hangs:?}");
    assert!(items_from(&Look::from_value(&serde_json::json!({})), &swords()).is_empty());
}

#[test]
fn an_item_with_no_model_isnt_held() {
    let look = Look::from_value(&serde_json::json!({"weapon": "sword", "offhand": "shield"}));
    let held = items_from(&look, &swords());
    assert_eq!(held.len(), 1, "the sword, and no shield");
    assert_eq!(held[0].in_hand.bone, "hand_r");
}
