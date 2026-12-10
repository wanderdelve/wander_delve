use super::sources::{Light, sources_of};
use crate::ground::tiles::PlacedObject;

fn fixture(name: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn placed_lights_shine_from_where_the_old_client_puts_them() {
    for case in fixture("lights.json").as_array().unwrap() {
        let light: Light = serde_json::from_value(case["light"].clone()).unwrap();
        let o = &case["object"];
        let f = |v: &serde_json::Value| v.as_f64().unwrap();
        let object = PlacedObject {
            kind: "built:lamp".into(),
            at: [f(&o["at"][0]), f(&case["y"]), f(&o["at"][1])],
            yaw: f(&o["yaw"]),
            scale: f(&o["scale"]),
            height: 1.0,
            looks: None,
            night: None,
        };
        let sources = sources_of(&object, &light, 1.0);
        let points = case["points"].as_array().unwrap();
        assert_eq!(sources.len(), points.len());
        for ((s, p), key) in sources.iter().zip(points).zip(case["keys"].as_array().unwrap()) {
            assert!(
                (0..3).all(|k| (s.at[k] - f(&p[k])).abs() < 1e-9),
                "{:?} {p}",
                s.at
            );
            assert_eq!(s.key(), key.as_str().unwrap());
            assert_eq!(s.radius, light.radius * object.scale);
        }
    }
}

#[test]
fn a_placements_own_night_setting_wins_over_its_kinds() {
    let light: Light = serde_json::from_value(serde_json::json!({
        "color": "#ffffff", "night": true, "radius": 10, "strength": 1, "at": [0, 1, 0]
    }))
    .unwrap();
    let mut object = PlacedObject {
        kind: "built:lamp".into(),
        at: [0.0; 3],
        yaw: 0.0,
        scale: 2.0,
        height: 1.0,
        looks: None,
        night: None,
    };
    assert!(sources_of(&object, &light, 1.0)[0].night);
    object.night = Some(false);
    let day = &sources_of(&object, &light, 0.5)[0];
    assert!(!day.night);
    assert_eq!(day.radius, 10.0, "scaled with the object and the setting");
}
