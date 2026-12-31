//! Test helpers, public for the integration tests in tests/: the character bodies the tests build
//! from, read from testdata/characters.

use std::collections::BTreeMap;

use serde_json::json;

use crate::characters::assemble::put_together as person;
use crate::characters::beast_export::export;
use crate::characters::frames;
use crate::characters::gltf::{read, write};
use crate::characters::{Bodies, BodyDef, BodyMesh, Look};

/// The bodies in testdata/characters/`folder`, each by its file's name.
fn bodies_in(folder: &str, into: &mut Bodies) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata/characters")
        .join(folder);
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .trim_end_matches(".body.json")
            .to_string();
        // The old client's bodies, in format 2's terms, as format 3 reads them.
        let mut body: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        wanderdelve_formats::creature_body_in_3(&name, &mut body);
        into.insert(name, BodyDef::from_value(&body));
    }
}

/// The sample bodies the fixtures use, from testdata/characters/bodies.
pub fn sample_bodies() -> Bodies {
    let mut bodies = Bodies::new();
    bodies_in("bodies", &mut bodies);
    bodies
}

/// The sample bodies and every creature body, from testdata/characters/creatures.
pub fn creature_bodies() -> Bodies {
    let mut bodies = sample_bodies();
    bodies_in("creatures", &mut bodies);
    bodies
}

/// A mesh's corners by part: positions, then colors.
pub fn by_part(m: &BodyMesh) -> BTreeMap<String, (Vec<f32>, Vec<f32>)> {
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
pub fn off_by(a: &[f32], b: &[f32]) -> f32 {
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

/// Puts each of `names` together from its exported model at a few looks, held to the builder's.
pub fn put_together_as_built(names: &[&str], bodies: &Bodies) {
    for &body in names {
        let model = read(&write(&export(body, bodies, &[], None))).unwrap();
        assert!(model.extras["painter"]["unit"].as_f64().is_some(), "{body}");
        for raw in [
            json!({"body": body}),
            json!({"body": body, "height": 2.5, "build": 0.8, "coloration": "black"}),
            json!({"body": body, "height": 4.0, "coloration": "soot", "legs": 0.2, "head": 0.9}),
        ] {
            let mut look = Look::from_value(&raw);
            look.steady = true;
            let want = frames::mesh(&look, bodies).unwrap();
            look.steady = false;
            let got = person(&model, &look, bodies);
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
