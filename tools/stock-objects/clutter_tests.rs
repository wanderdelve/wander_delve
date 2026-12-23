use super::clutter::build;
use serde_json::{Map, Value, json};

const OLD: &str = include_str!("clutter.json");

fn built() -> Vec<(String, Map<String, Value>)> {
    build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
            let old: Map<String, Value> = serde_json::from_str(OLD).unwrap();
            let before = old[&m.name].as_object().unwrap().clone();
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, Some(&before))
                .unwrap_or_else(|e| panic!("{}: {e}", m.name));
            (m.name, d)
        })
        .collect()
}

#[test]
fn clutter_keeps_every_kind_with_its_pieces_and_fields() {
    let old: Map<String, Value> = serde_json::from_str(OLD).unwrap();
    let now = built();
    assert_eq!(now.len(), 95);
    for (name, d) in &now {
        let was = &old[name];
        for key in ["pieces", "size", "lie", "walkThrough", "blocksSight"] {
            assert_eq!(d[key], was[key], "{name}'s {key}");
        }
        for key in ["footprint", "height", "solid"] {
            assert_eq!(d[key], was[key], "{name}'s {key}");
        }
    }
}

#[test]
fn a_retuned_colour_takes_its_spread_with_it() {
    let now = built();
    let stone = &now.iter().find(|(n, _)| n == "stone 1").unwrap().1["palette"][0];
    assert_eq!(stone["color"], json!("#7a828c"));
    let hue = stone["ranges"][0]["hue"].as_array().unwrap();
    let [a, b] = [hue[0].as_f64().unwrap(), hue[1].as_f64().unwrap()];
    assert!(
        (200.0..=225.0).contains(&a) && (b - a - 14.4).abs() < 0.2,
        "{hue:?}"
    );
    // A grey's spread runs all the way round, so it stays as it was.
    let ash = &now.iter().find(|(n, _)| n == "ash patch 1").unwrap().1["palette"][0];
    assert_eq!(ash["ranges"][0]["hue"], json!([0.0, 360.0]));
}

#[test]
fn every_spread_stays_in_bounds() {
    for (name, d) in built() {
        for entry in d["palette"].as_array().unwrap() {
            for range in entry["ranges"].as_array().unwrap() {
                for (key, top) in [("hue", 360.), ("sat", 100.), ("light", 100.)] {
                    let v = range[key].as_array().unwrap();
                    let [a, b] = [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
                    assert!(0. <= a && a <= b && b <= top, "{name}'s {key}: {v:?}");
                }
            }
        }
    }
}
