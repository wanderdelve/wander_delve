use super::bridge_town::build;
use crate::kit::Made;
use serde_json::{Map, Value};

fn find(name: &str) -> Made {
    build()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn prepared(name: &str) -> Map<String, Value> {
    let mut d = find(name).definition().unwrap_or_else(|e| panic!("{e}"));
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    d
}

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

/// The highest any piece reaches, and the lowest any piece's middle sits.
fn reach(name: &str) -> (f64, f64) {
    let m = find(name);
    let top = m
        .pieces
        .iter()
        .map(|p| p.at[1] + p.size[1] / 2.)
        .fold(f64::MIN, f64::max);
    let low = m.pieces.iter().map(|p| p.at[1]).fold(f64::MAX, f64::min);
    (top, low)
}

#[test]
fn every_bridge_town_object_builds_with_tags() {
    let all = build();
    assert!(all.len() >= 90, "only {} objects", all.len());
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(m.tags.contains(&"bridge-town"), "{} lacks its theme tag", m.name);
        assert!(m.tags.len() >= 3, "{} has too few tags", m.name);
        if m.fields.contains_key("light") {
            assert!(
                m.tags.contains(&"light"),
                "{} shines but isn't tagged light",
                m.name
            );
        }
    }
}

#[test]
fn about_half_are_small_things() {
    let all = build();
    let small = all
        .iter()
        .filter(|m| {
            m.tags.iter().any(|t| ["scatter", "hanging"].contains(t)) || m.fields.contains_key("walkThrough")
        })
        .count();
    assert!(small * 5 >= all.len() * 2, "{small} of {} are small", all.len());
}

#[test]
fn hanging_things_hang_below_their_origin() {
    for (name, deep) in [
        ("basket lift 1", 5.),
        ("basket lift 2", 9.),
        ("under-braces 1", 9.),
        ("under-braces 2", 12.),
        ("counterweight", 4.),
        ("pulley blocks 2", 1.),
        ("rope buckets 1", 7.),
        ("rope buckets 2", 9.),
        ("hook lantern 1", 1.),
        ("hook lantern 2", 2.5),
        ("weed fringe 1", 0.5),
        ("weed fringe 2", 1.),
    ] {
        let (top, low) = reach(name);
        assert!(top < 0.1, "{name} reaches {top} ft above its origin");
        assert!(low < -deep, "{name} hangs only to {low} ft");
        assert!(
            find(name).tags.contains(&"hanging"),
            "{name} isn't tagged hanging"
        );
    }
}

#[test]
fn wall_things_keep_behind_the_wall_clear() {
    for name in [
        "scaffold 1",
        "scaffold 2",
        "scaffold 3",
        "cliff stair",
        "under-braces 1",
        "under-braces 2",
        "bridge shrine",
        "garderobe",
        "shop front 1",
        "shop front 2",
    ] {
        for p in &find(name).pieces {
            assert!(
                p.at[0] - p.size[0] / 2. > -0.3,
                "{name} has a piece behind its wall"
            );
        }
    }
}

#[test]
fn the_cliff_stairs_flights_stand_side_by_side_so_neither_runs_under_the_other() {
    // The footprint is centred on the origin, so it's twice as wide as the stair reaches out.
    let out = prepared("cliff stair")["footprint"]["rect"][0].as_f64().unwrap() / 2.;
    assert!(out > 7.5, "the stair reaches out only {out} ft");
}

#[test]
fn tall_things_are_tall() {
    assert!(height("treadwheel crane") > 17., "{}", height("treadwheel crane"));
    assert!(height("gibbet cage") > 13., "{}", height("gibbet cage"));
    assert!(height("arch waterwheel") > 14., "{}", height("arch waterwheel"));
    assert!(height("scaffold 3") > height("scaffold 1"));
    assert!(height("jib crane 2") > height("jib crane 1"));
    assert!(height("lantern post 2") > height("lantern post 1"));
}

#[test]
fn repeating_things_repeat() {
    for (name, step) in [
        ("chain boom", [10., 0., 0.]),
        ("cliff stair", [0., 8., 0.]),
        ("parapet", [8., 0., 0.]),
        ("railing", [6., 0., 0.]),
        ("plank walkway", [6., 0., 0.]),
    ] {
        let m = find(name);
        assert_eq!(m.fields["step"], serde_json::json!(step), "{name}");
        assert!(
            m.pieces
                .iter()
                .any(|p| p.fields.get("repeat") == Some(&serde_json::json!("each")))
        );
        assert!(m.tags.contains(&"repeating"), "{name}");
    }
}

#[test]
fn scatter_lies_low() {
    for name in [
        "tally sticks 1",
        "tally sticks 2",
        "coin spill 1",
        "coin spill 2",
        "droppings 1",
        "droppings 2",
        "broken staves 1",
        "broken staves 2",
        "road muck 1",
        "road muck 2",
        "keys and padlock",
    ] {
        let h = height(name);
        assert!(h < 0.6, "{name} is {h} ft tall");
    }
    for name in [
        "lost things 1",
        "lost things 2",
        "rope coils 1",
        "tar pot",
        "pulley blocks 1",
        "spent bolts 1",
        "ledger",
    ] {
        let h = height(name);
        assert!(h > 0.2 && h < 2.6, "{name} is {h} ft tall");
    }
}

#[test]
fn variants_differ() {
    for set in [
        "toll booth",
        "pilings",
        "scaffold",
        "seized goods",
        "rope coils",
        "strongbox",
        "prisoner cage",
    ] {
        let one = find(&format!("{set} 1"));
        let two = find(&format!("{set} 2"));
        assert_ne!(one.pieces, two.pieces, "{set}'s variants are the same");
    }
    assert!(find("pilings 3").pieces.len() > find("pilings 1").pieces.len());
}

#[test]
fn the_toll_pike_swings_open() {
    let closed = find("toll pike 1");
    let open = find("toll pike 2");
    let far = |m: &Made| m.pieces.iter().map(|p| p.at[2].abs()).fold(0., f64::max);
    assert!(
        far(&open) > far(&closed) + 4.,
        "the open pike doesn't swing aside"
    );
}

#[test]
fn water_names_its_foam() {
    for m in build() {
        let d = m.definition().unwrap();
        for p in d["pieces"].as_array().unwrap() {
            if let Some(over) = p.get("over") {
                let at = over["color"].as_u64().unwrap() as usize;
                assert_eq!(
                    d["palette"][at]["color"], "#eef3f2",
                    "{}'s foam is at {at}",
                    m.name
                );
            }
        }
    }
}
