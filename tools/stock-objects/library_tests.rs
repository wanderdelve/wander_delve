use super::library::build;
use serde_json::{Map, Value};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

#[test]
fn every_library_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 37);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(m.tags.contains(&"library"), "{}", m.name);
        let shines = m.fields.contains_key("light");
        assert_eq!(shines, m.tags.contains(&"light"), "{}", m.name);
    }
}

#[test]
fn the_stacks_stand_twelve_feet_and_the_gallery_rises_over_them() {
    let ladder = height("library stacks 1");
    assert!((ladder - 12.).abs() < 0.5, "{ladder}");
    let gallery = height("library stacks 2");
    assert!(gallery > 14. && gallery < 16., "{gallery}");
}

#[test]
fn floating_things_hang_high_and_more_books_float_in_bigger_sets() {
    let pieces = |name: &str| prepared(name)["pieces"].as_array().unwrap().len();
    assert!(pieces("floating books 1") < pieces("floating books 2"));
    assert!(pieces("floating books 2") < pieces("floating books 3"));
    for k in 1..=3 {
        let h = height(&format!("floating books {k}"));
        assert!(h > 6. && h < 10., "books {k}: {h}");
    }
    let candles = height("floating candles");
    assert!(candles > 9. && candles < 11.5, "{candles}");
}

#[test]
fn the_lamp_is_about_eight_feet_and_the_orrery_about_five() {
    let lamp = height("arcane lamp");
    assert!((lamp - 8.5).abs() < 1., "{lamp}");
    let orrery = height("orrery");
    assert!((orrery - 5.).abs() < 0.7, "{orrery}");
}

#[test]
fn the_desks_repeat_in_four_foot_lengths() {
    let d = prepared("classroom desks");
    assert_eq!(d["step"], serde_json::json!([4.0, 0.0, 0.0]));
    let pieces = d["pieces"].as_array().unwrap();
    assert!(pieces.iter().any(|p| p["repeat"] == "each"));
    assert!(pieces.iter().any(|p| p["repeat"] == "end"));
}

#[test]
fn the_wall_rack_stays_on_the_wall_side() {
    let m = build().into_iter().find(|m| m.name == "scroll rack 1").unwrap();
    for p in &m.pieces {
        assert!(p.at[0] - p.size[0] / 2. >= -0.01, "{p:?}");
    }
}

#[test]
fn scatter_lies_low_and_hand_things_are_hand_sized() {
    for name in [
        "loose pages 1",
        "loose pages 2",
        "loose pages 3",
        "dropped book 1",
        "scroll tubes 1",
        "rune slates 1",
        "ink spill with quill",
        "magnifier and spectacles",
    ] {
        let h = height(name);
        assert!(h < 0.5, "{name} is {h} ft tall");
    }
    for name in [
        "candle stubs 1",
        "candle stubs 2",
        "dropped book 2",
        "scroll tubes 2",
        "rune slates 2",
        "sealed letters",
        "notebook stack",
        "hourglass",
        "sealing wax kit",
    ] {
        let h = height(name);
        assert!(h > 0.2 && h < 1.5, "{name} is {h} ft tall");
    }
    let hourglass = height("hourglass");
    assert!((hourglass - 1.05).abs() < 0.1, "{hourglass}");
}

#[test]
fn loose_pages_grow_and_hold_six_to_twenty_bits() {
    let pieces = |name: &str| build().into_iter().find(|m| m.name == name).unwrap().pieces.len();
    let counts: Vec<usize> = (1..=3).map(|k| pieces(&format!("loose pages {k}"))).collect();
    assert!(counts.windows(2).all(|w| w[0] < w[1]), "{counts:?}");
    assert!(counts.iter().all(|n| (6..=20).contains(n)), "{counts:?}");
}

#[test]
fn the_chalk_slate_leans_on_its_wall_side() {
    let m = build().into_iter().find(|m| m.name == "chalk slate").unwrap();
    for p in &m.pieces {
        assert!(p.at[0] >= 0., "{p:?}");
    }
    let h = height("chalk slate");
    assert!(h > 1.6 && h < 2.2, "{h}");
}

#[test]
fn dust_beams_fall_from_high_up() {
    for k in 1..=2 {
        let h = height(&format!("dust beam {k}"));
        assert!(h > 9. && h < 12., "dust beam {k}: {h}");
    }
}
