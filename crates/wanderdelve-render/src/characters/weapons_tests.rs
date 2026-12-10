use serde_json::Value;

use super::look::Look;
use super::math::hex;
use super::weapons::{items, sheath_of, weapon_mesh};

/// Turns `v` by quaternion `q` (x, y, z, w).
fn turned(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [x, y, z, w] = q;
    let t = [
        2.0 * (y * v[2] - z * v[1]),
        2.0 * (z * v[0] - x * v[2]),
        2.0 * (x * v[1] - y * v[0]),
    ];
    [
        v[0] + w * t[0] + (y * t[2] - z * t[1]),
        v[1] + w * t[1] + (z * t[0] - x * t[2]),
        v[2] + w * t[2] + (x * t[1] - y * t[0]),
    ]
}

fn near(a: &[f64], b: &[f64], tolerance: f64) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (x - y).abs() <= tolerance * (1.0 + y.abs()))
}

#[test]
fn every_item_is_made_as_the_browser_client_made_it() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/character-weapons.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let c = |name: &str| hex(fixture["colors"][name].as_str().unwrap());
    let colors = [c("steel"), c("wood"), c("metal"), c("primary")];
    let numbers = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect::<Vec<_>>()
    };
    for item in fixture["items"].as_array().unwrap() {
        let (kind, style) = (item["kind"].as_str().unwrap(), item["style"].as_str().unwrap());
        let (positions, rgb) = weapon_mesh(kind, colors, style).unwrap();
        let corners = positions.len() / 3;
        assert_eq!(
            corners as u64,
            item["corners"].as_u64().unwrap(),
            "{kind} {style}"
        );
        let sum = |a: &[f64]| {
            (0..3)
                .map(|k| a.iter().skip(k).step_by(3).sum())
                .collect::<Vec<f64>>()
        };
        assert!(
            near(&sum(&positions), &numbers(&item["positions"]), 1e-4),
            "{kind} {style} positions"
        );
        assert!(
            near(&sum(&rgb), &numbers(&item["colors"]), 1e-4),
            "{kind} {style} colors"
        );
        let picks = [0, corners / 3, 2 * corners / 3, corners - 1];
        for (sample, c) in item["sample"].as_array().unwrap().iter().zip(picks) {
            assert!(
                near(&positions[c * 3..c * 3 + 3], &numbers(&sample["at"]), 1e-5),
                "{kind} {style} corner {c}"
            );
            assert!(
                near(&rgb[c * 3..c * 3 + 3], &numbers(&sample["color"]), 1e-5),
                "{kind} {style} color {c}"
            );
        }
    }
    assert!(weapon_mesh("none", colors, "fine").is_none());
}

#[test]
fn items_ride_in_the_hand_and_are_put_away_at_the_hip_or_on_the_back() {
    let look = Look::from_value(&serde_json::json!({
        "height": 6.0, "weapon": "sword", "offhand": "shield",
        "colors": {"steel": "#b8bcc4", "wood": "#6b4a2e", "metal": "#c8a040", "primary": "#7a2a2a"},
    }));
    let held = items(&look);
    assert_eq!(held.len(), 2);
    let (sword, shield) = (&held[0], &held[1]);
    // The sword's grip, +y, points down ahead from the right hand.
    assert_eq!(sword.in_hand.bone, "hand_r");
    let along = turned(sword.in_hand.turn, [0.0, 1.0, 0.0]);
    let l = (0.38f64 * 0.38 + 0.92 * 0.92).sqrt();
    assert!(near(&along, &[0.0, -0.38 / l, 0.92 / l], 1e-9), "{along:?}");
    // Put away, at the left hip for a cross draw; the shield on the back.
    assert_eq!(sword.away.bone, "pelvis");
    assert!(sword.away.at[0] > 0.0);
    let sheath = sheath_of("sword", false).unwrap();
    let hangs = turned(sword.away.turn, [0.0, 1.0, 0.0]);
    let l = sheath.toward.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(near(&hangs, &sheath.toward.map(|v| v / l), 1e-9), "{hangs:?}");
    assert_eq!(
        (shield.in_hand.bone, shield.away.bone),
        ("lowerarm_l", "spine_03")
    );
    // An off hand's dagger goes to the left hand, and hangs at the right hip.
    let dual = Look::from_value(&serde_json::json!({"weapon": "dagger", "offhand": "dagger"}));
    let held = items(&dual);
    assert_eq!((held[1].in_hand.bone, held[1].away.at[0] < 0.0), ("hand_l", true));
    assert!(items(&Look::from_value(&serde_json::json!({}))).is_empty());
}
