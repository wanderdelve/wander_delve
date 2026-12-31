use serde_json::Value;

use super::look::Look;
use super::math::hex;
use super::quat::rotate;
use super::recipe_tests::fixture;
use super::weapon_builder::{items, weapon_mesh};
use super::weapons::sheath_of;

fn near(a: &[f64], b: &[f64], tolerance: f64) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (x - y).abs() <= tolerance * (1.0 + y.abs()))
}

#[test]
fn every_item_is_made_as_the_browser_client_made_it() {
    let fixture = fixture("character-weapons.json");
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
    let along = rotate([0.0, 1.0, 0.0], sword.in_hand.turn);
    let l = (0.38f64 * 0.38 + 0.92 * 0.92).sqrt();
    assert!(near(&along, &[0.0, -0.38 / l, 0.92 / l], 1e-9), "{along:?}");
    // Put away, at the left hip for a cross draw; the shield on the back.
    assert_eq!(sword.away.bone, "pelvis");
    assert!(sword.away.at[0] > 0.0);
    let sheath = sheath_of("sword", false).unwrap();
    let hangs = rotate([0.0, 1.0, 0.0], sword.away.turn);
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

#[test]
fn items_made_from_their_models_are_the_items_built() {
    use super::export::export_weapon;
    use super::weapons::items_from;
    let models: std::collections::HashMap<String, super::gltf::Model> =
        [("axe", "crude"), ("shield", "fine")]
            .into_iter()
            .map(|(k, s)| {
                let file = super::gltf::write(&export_weapon(k, s).unwrap());
                (format!("{k}-{s}"), super::gltf::read(&file).unwrap())
            })
            .collect();
    let look = Look::from_value(&serde_json::json!({
        "weapon": "axe", "weaponStyle": "crude", "offhand": "shield",
        "colors": {"steel": "#9098a0", "wood": "#704828", "metal": "#b09040", "primary": "#2050a0"},
    }));
    let (built, made) = (items(&look), items_from(&look, &models));
    assert_eq!(built.len(), 2);
    for (a, b) in built.iter().zip(&made) {
        assert_eq!((&a.in_hand, &a.away), (&b.in_hand, &b.away));
        assert_eq!(a.positions.len(), b.positions.len());
        // A file keeps corners to a float's precision, so a rare corner hashes to another dent;
        // and a face seen edge-on from inside can be wound either way once dented, so faces are
        // held as sets of corners.
        let faces = |p: &[f64], c: &[f64]| -> Vec<Vec<[i64; 6]>> {
            (0..p.len() / 9)
                .map(|f| {
                    let mut corners: Vec<[i64; 6]> = (0..3)
                        .map(|k| {
                            let i = (f * 3 + k) * 3;
                            [p[i], p[i + 1], p[i + 2], c[i], c[i + 1], c[i + 2]]
                                .map(|v| (v * 1e4).round() as i64)
                        })
                        .collect();
                    corners.sort();
                    corners
                })
                .collect()
        };
        let (fa, fb) = (faces(&a.positions, &a.colors), faces(&b.positions, &b.colors));
        let apart = fa.iter().zip(&fb).filter(|(x, y)| x != y).count();
        assert!(apart * 50 <= fa.len(), "{apart} of {} faces apart", fa.len());
    }
}

#[test]
fn items_are_sized_partly_to_whoever_carries_them() {
    use super::weapons::item_size;
    let tallest = |height: f64| {
        let look = Look::from_value(&serde_json::json!({"height": height, "weapon": "greatsword"}));
        let held = items(&look).remove(0);
        let ys = held.positions.iter().skip(1).step_by(3);
        let (low, high) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &y| {
            (l.min(y), h.max(y))
        });
        high - low
    };
    let full = tallest(6.0);
    assert!((tallest(3.4) / full - item_size(3.4)).abs() < 1e-9);
    // A halfling's greatsword is three quarters of a person's, and so bigger against its body.
    assert!((item_size(3.4) - 0.75).abs() < 0.01, "{}", item_size(3.4));
    assert!(item_size(7.0) > 1.0);
}

#[test]
fn an_item_with_no_model_isnt_held() {
    use super::weapons::items_from;
    let look = Look::from_value(&serde_json::json!({"weapon": "sword", "offhand": "shield"}));
    let mut models = std::collections::HashMap::new();
    models.insert(
        "sword-fine".to_string(),
        super::export::export_weapon("sword", "fine").unwrap(),
    );
    let held = items_from(&look, &models);
    assert_eq!(held.len(), 1, "the sword, and no shield");
    assert_eq!(held[0].in_hand, super::weapon_builder::items(&look)[0].in_hand);
}
