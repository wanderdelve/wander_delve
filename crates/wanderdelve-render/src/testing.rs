//! Test helpers: the character bodies and models the tests draw from, read from
//! testdata/characters and the test packages.

use std::collections::BTreeMap;

use crate::characters::assemble::put_together;
use crate::characters::gltf::{Model, read};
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

/// Test model `id`, from testdata/characters/models: a slime, a wolf, a tallow (an ite whose
/// flesh flows as flame), a fine sword, and a woman with plate on her chest, bare hands, a cowl
/// and a ritual knife. The model repos' builders made them.
pub fn model(id: &str) -> Model {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata/characters/models")
        .join(format!("{id}.glb"));
    read(&std::fs::read(path).unwrap()).unwrap()
}

/// The test packages' person model of body type `body_type`, with no options.
pub fn person_model(body_type: &str) -> Model {
    let (_, id) = wanderdelve_models::offers::PERSON_MODELS
        .iter()
        .find(|(t, _)| *t == body_type)
        .unwrap();
    let path = wanderdelve_source::testing::folder().join(format!("stock-models/assets/models/{id}.glb"));
    read(&std::fs::read(path).unwrap()).unwrap()
}

/// Person `look`'s mesh, put together from the person model of their body type.
pub fn person(look: &Look) -> BodyMesh {
    put_together(&person_model(&look.body_type), look, &sample_bodies())
}
