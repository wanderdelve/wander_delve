//! Test helpers: the character bodies and models the tests draw from, read from
//! testdata/characters and the test packages.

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
