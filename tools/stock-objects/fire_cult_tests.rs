use super::fire_cult::build;
use crate::kit::Made;
use serde_json::{Map, Value};

fn find(name: &str) -> Made {
    build()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn prepared(name: &str) -> Map<String, Value> {
    let mut d = find(name).definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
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
fn every_fire_cult_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 95);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(m.tags.contains(&"fire-cult"), "{} isn't tagged fire-cult", m.name);
        let lit = m.fields.contains_key("light");
        assert_eq!(
            lit,
            m.tags.contains(&"light"),
            "{}: light and its tag disagree",
            m.name
        );
    }
}

#[test]
fn idols_stand_eight_to_thirteen_feet_and_the_brazier_is_eight_across() {
    for name in ["obsidian idol 1", "obsidian idol 2"] {
        let h = height(name);
        assert!((8. ..=13.).contains(&h), "{name} is {h} ft tall");
    }
    let bowl = &find("great brazier").pieces[0];
    assert!(
        (bowl.size[0] * 1.75 - 8.).abs() < 0.3,
        "the brazier's bowl is {} ft across",
        bowl.size[0] * 1.75
    );
    assert!(height("flame pillar 2") > height("flame pillar 1") + 3.);
    assert!(height("cult banner 3") > height("cult banner 1"));
}

#[test]
fn hanging_things_hang_below_their_origin() {
    for name in [
        "hanging cage 1",
        "hanging cage 2",
        "prayer strips 1",
        "prayer strips 2",
        "hanging chains 1",
        "hanging chains 2",
        "hanging censer 1",
        "hanging censer 2",
    ] {
        let (top, low) = reach(name);
        assert!(top <= 0.01, "{name} reaches {top} ft above its origin");
        assert!(low < -1., "{name} hangs only to {low} ft");
    }
    assert!(reach("hanging cage 2").1 < -9., "the long cage hangs short");
}

/// Where `v`'s x goes when turned `[yaw, pitch, roll]` degrees, as a piece's turn turns it: roll
/// about z, then pitch about x, then yaw about up.
fn turned_x([x, y, z]: [f64; 3], [yaw, pitch, roll]: [f64; 3]) -> f64 {
    let (s, c) = roll.to_radians().sin_cos();
    let [x, y] = [x * c - y * s, x * s + y * c];
    let (s, c) = pitch.to_radians().sin_cos();
    let z = y * s + z * c;
    let (s, c) = yaw.to_radians().sin_cos();
    x * c + z * s
}

#[test]
fn wall_things_keep_behind_the_wall_clear() {
    for name in [
        "wall hanging 1",
        "wall hanging 2",
        "flame sigil disc 2",
        "wall shackles 1",
        "wall shackles 2",
        "offering niche",
        "wall sconce 1",
        "wall sconce 2",
        "ash drift 1",
        "ash drift 2",
        "labourers' tools 1",
        "labourers' tools 2",
    ] {
        for (i, p) in find(name).pieces.iter().enumerate() {
            let half: f64 = (0..3)
                .map(|a| {
                    let mut v = [0.; 3];
                    v[a] = p.size[a] / 2.;
                    turned_x(v, p.turn).abs()
                })
                .sum();
            assert!(p.at[0] - half > -0.05, "{name}'s piece {i} is behind its wall");
        }
    }
}

#[test]
fn the_pen_repeats_and_the_gantry_reaches_over_the_drop() {
    let pen = find("captives' pen");
    assert!(pen.fields.contains_key("step"));
    assert!(
        pen.pieces
            .iter()
            .any(|p| p.fields.get("repeat") == Some(&Value::from("each")))
    );
    assert!(
        pen.pieces
            .iter()
            .any(|p| p.fields.get("repeat") == Some(&Value::from("end")))
    );
    let gantry = find("cage gantry");
    assert!(
        gantry.pieces.iter().any(|p| p.at[0] > 7. && p.at[1] < 0.),
        "its cage doesn't hang past the ledge"
    );
}

#[test]
fn scatter_and_marks_lie_low() {
    for name in [
        "soot sigils 1",
        "soot sigils 2",
        "soot sigils 3",
        "ash handprints 1",
        "ash handprints 2",
        "burnt robe scraps 1",
        "burnt robe scraps 2",
        "scorched shards 1",
        "coal spill 1",
        "knapped blades",
        "ritual knife",
        "broken shackle",
        "fire irons 1",
    ] {
        let h = height(name);
        assert!(h < 0.6, "{name} is {h} ft tall");
    }
}

#[test]
fn variants_really_differ() {
    let all = build();
    for pair in all.windows(2) {
        let [a, b] = [&pair[0], &pair[1]];
        let set = |n: &str| n.rsplit_once(' ').map(|(s, _)| s.to_owned());
        if set(&a.name).is_some() && set(&a.name) == set(&b.name) {
            assert_ne!(a.pieces, b.pieces, "{} and {} are the same", a.name, b.name);
        }
    }
}
