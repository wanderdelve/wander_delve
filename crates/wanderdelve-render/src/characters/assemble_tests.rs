use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::assemble::put_together as person;
use super::body::{BodyMesh, body_mesh};
use super::export::{choices, export};
use super::gltf::{Model, read, write};
use super::look::Look;
use super::recipe_tests::sample_bodies;

/// A person exported with a few options, read back from its file.
fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        let wanted = [
            ("hair", "long"),
            ("ears", "pointed"),
            ("flesh", "rotting"),
            ("flesh", "fur"),
            ("armor:chest", "plate"),
            ("face", "scar"),
        ];
        let some: Vec<_> = choices()
            .into_iter()
            .filter(|c| wanted.contains(&(c.key.as_str(), c.value.as_str())))
            .collect();
        read(&write(&export("humanoid", &sample_bodies(), &some, None))).unwrap()
    })
}

/// A mesh's corners by part: positions, then colors.
fn by_part(m: &BodyMesh) -> BTreeMap<String, (Vec<f32>, Vec<f32>)> {
    let mut out: BTreeMap<String, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
    for c in 0..m.parts.len() {
        let e = out.entry(m.part_names[m.parts[c] as usize].clone()).or_default();
        e.0.extend_from_slice(&m.positions[c * 3..c * 3 + 3]);
        e.1.extend_from_slice(&m.colors[c * 3..c * 3 + 3]);
    }
    out
}

/// How far apart two lists of faces' corners are, each corner held to the nearest corner of the
/// same face in the other, as a dent can wind a face either way.
fn off_by(a: &[f32], b: &[f32]) -> f32 {
    let mut worst = 0.0f32;
    for f in 0..a.len().min(b.len()) / 9 {
        for k in 0..3 {
            let p = &a[(f * 3 + k) * 3..(f * 3 + k) * 3 + 3];
            let near = (0..3)
                .map(|j| {
                    let q = &b[(f * 3 + j) * 3..(f * 3 + j) * 3 + 3];
                    (0..3).map(|i| (p[i] - q[i]).abs()).fold(0.0, f32::max)
                })
                .fold(f32::MAX, f32::min);
            worst = worst.max(near);
        }
    }
    worst
}

fn both(raw: &Value, steady: bool) -> (BodyMesh, BodyMesh) {
    let bodies = sample_bodies();
    let mut look = Look::from_value(raw);
    let assembled = person(model(), &look, &bodies);
    look.steady = steady;
    (assembled, body_mesh(&look, &bodies))
}

#[test]
fn a_person_put_together_from_the_model_is_shaped_and_painted_as_built() {
    let armor = json!({"chest": {"type": "plate", "colors": ["#a05020", "#3060c0"]}});
    // Plate's trim bands go by height in feet, so armor is held to it at the plain height only.
    for raw in [
        json!({"body": "humanoid", "hair": "long", "ears": "pointed", "colors": {"skin": "#c08060", "hair": "#203040"}}),
        json!({"body": "humanoid", "hair": "bald", "build": 0.9, "legs": 0.2, "chin": 0.7, "rear": 0.6, "height": 7.0}),
        json!({"body": "humanoid", "hair": "bald", "face": ["scar"], "armor": armor, "shoulders": 0.1}),
        json!({"body": "humanoid", "hair": "bald", "flesh": "fur", "jaw": 0.8}),
    ] {
        let (got, want) = both(&raw, true);
        // The bones, in the order the rig poses them, where the builder puts them.
        assert_eq!(got.bones.len(), want.bones.len(), "{raw}");
        for (a, b) in got.bones.iter().zip(&want.bones) {
            assert_eq!(a.name, b.name, "{raw}");
            let off = (0..3).map(|k| (a.at[k] - b.at[k]).abs()).fold(0.0, f64::max);
            assert!(off < 0.05, "{} in {raw} is off by {off} ft", a.name);
        }
        assert!((got.scale - want.scale).abs() < 0.01, "{raw}");
        let (got, want) = (by_part(&got), by_part(&want));
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>(),
            "{raw}"
        );
        for (name, (at, rgb)) in &want {
            let (got_at, got_rgb) = &got[name];
            assert_eq!(at.len(), got_at.len(), "{name} in {raw}");
            let off = off_by(at, got_at);
            assert!(off < 0.05, "{name} in {raw} is off by {off} ft");
            let off = rgb
                .iter()
                .zip(got_rgb)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            // A flesh's wear goes on as it's put together; the builder held to it leaves it off.
            assert!(
                off < 1e-3 || raw.get("flesh").is_some(),
                "{name} in {raw} is colored off by {off}"
            );
        }
    }
}

#[test]
fn a_person_put_together_from_the_model_wears_its_flesh() {
    // The builder dents corners before it proportions the body, so a file's corners hash to
    // other dents and shades than the builder's: the same wear, falling elsewhere.
    let bodies = sample_bodies();
    let living = person(
        model(),
        &Look::from_value(&json!({"body": "humanoid", "hair": "bald"})),
        &bodies,
    );
    let raw = json!({"body": "humanoid", "hair": "bald", "flesh": "rotting"});
    let rotting = person(model(), &Look::from_value(&raw), &bodies);
    assert_eq!(rotting.positions.len(), living.positions.len());
    let corners = living.positions.len() / 3;
    let corner = |m: &BodyMesh, c: usize, of: fn(&BodyMesh) -> &Vec<f32>| -> Vec<f32> {
        of(m)[c * 3..c * 3 + 3].to_vec()
    };
    let (mut dented, mut recolored) = (0, 0);
    for c in 0..corners {
        let (a, b) = (
            corner(&living, c, |m| &m.positions),
            corner(&rotting, c, |m| &m.positions),
        );
        let off = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
        dented += usize::from(off > 1e-5);
        recolored += usize::from(corner(&living, c, |m| &m.colors) != corner(&rotting, c, |m| &m.colors));
    }
    let off = off_by(&living.positions, &rotting.positions);
    assert!(off <= 0.0081, "dented {off} ft");
    assert!(dented * 10 > corners * 9, "{dented} of {corners} dented");
    assert!(recolored * 10 > corners * 9, "{recolored} of {corners} recolored");
}

#[test]
fn at_the_plain_sliders_a_worn_person_is_worn_as_built() {
    // The builder dents corners before it proportions the body; at the plain sliders that moves
    // nothing, so corners hash to the builder's shades, and nearly all to its dents: a few faces,
    // mostly at tips, are dented apart. The head's brow is built a little apart.
    let (got, want) = both(
        &json!({"body": "humanoid", "hair": "bald", "flesh": "rotting"}),
        false,
    );
    let (got, want) = (by_part(&got), by_part(&want));
    let (mut faces, mut apart) = (0, 0);
    for (name, (at, rgb)) in want.iter().filter(|(n, _)| *n != "head") {
        let (got_at, got_rgb) = &got[name];
        assert_eq!(at.len(), got_at.len(), "{name}");
        let off = off_by(rgb, got_rgb);
        assert!(off < 1e-4, "{name} is colored off by {off}");
        let off = off_by(at, got_at);
        assert!(off < 2.0 * 0.0081, "{name} is off by {off} ft");
        faces += at.len() / 9;
        apart += (0..at.len() / 9)
            .filter(|&f| off_by(&at[f * 9..f * 9 + 9], &got_at[f * 9..f * 9 + 9]) > 1e-4)
            .count();
    }
    assert!(apart * 25 < faces, "{apart} of {faces} faces dented apart");
}

#[test]
fn a_creature_put_together_from_its_model_is_shaped_and_painted_as_built() {
    let bodies = super::frames::tests::creature_bodies();
    let names: Vec<String> = bodies
        .iter()
        .filter(|(_, b)| b.skeleton != "humanoid")
        .map(|(n, _)| n.to_string())
        .collect();
    assert!(names.len() > 5);
    for body in names.iter().map(String::as_str) {
        let model = read(&write(&export(body, &bodies, &[], None))).unwrap();
        assert!(model.extras["painter"]["unit"].as_f64().is_some(), "{body}");
        for raw in [
            json!({"body": body}),
            json!({"body": body, "height": 2.5, "build": 0.8, "coloration": "black"}),
            json!({"body": body, "height": 4.0, "coloration": "soot", "legs": 0.2, "head": 0.9}),
        ] {
            let mut look = Look::from_value(&raw);
            look.steady = true;
            let want = super::frames::mesh(&look, &bodies).unwrap();
            look.steady = false;
            let got = person(&model, &look, &bodies);
            // A frame's size goes with its sliders the way they shape it, so in between their
            // ends it's near, not exact.
            assert!(
                (got.scale / want.scale - 1.0).abs() < 0.005,
                "{raw}: {} {}",
                got.scale,
                want.scale
            );
            assert_eq!(got.bones.len(), want.bones.len(), "{raw}");
            // A worn flesh, as coalhounds' molten one, wears faces as it's put together; the
            // builder held to it leaves it off. The rest are held to it face by face.
            if model.extras["wears"].as_array().is_none_or(Vec::is_empty) {
                let (got, want) = (by_part(&got), by_part(&want));
                for (name, (at, rgb)) in &want {
                    let (got_at, got_rgb) = &got[name];
                    assert_eq!(at.len(), got_at.len(), "{name} in {raw}");
                    let off = off_by(at, got_at);
                    // Sliders are morphs from either end, so a few frames' in-betweens bend apart:
                    // a dragon's and a duneshk's build, by a few hundredths of their height.
                    assert!(
                        f64::from(off) < 0.04 * look.height,
                        "{name} in {raw} is off by {off} ft"
                    );
                    // A chimera's goat and snake heads keep the colors the plain look painted them.
                    let off = off_by(rgb, got_rgb);
                    let plain = raw.as_object().is_some_and(|o| o.len() == 1);
                    assert!(
                        off < 2e-3 || (body == "chimera" && !plain),
                        "{name} in {raw} is colored off by {off}"
                    );
                }
            } else {
                assert!(
                    got.positions.len().abs_diff(want.positions.len()) * 20 < want.positions.len(),
                    "{raw}"
                );
            }
        }
    }
}
