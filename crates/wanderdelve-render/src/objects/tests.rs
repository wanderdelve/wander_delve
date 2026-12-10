use std::path::PathBuf;

use super::build::object_mesh;
use super::primitives::{TYPES, primitive};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/objects")
}

/// The greatest difference between two lists of numbers, which must be as long.
fn worst(ours: impl Iterator<Item = f32>, theirs: &[serde_json::Value]) -> f64 {
    let ours: Vec<f32> = ours.collect();
    assert_eq!(ours.len(), theirs.len());
    ours.iter()
        .zip(theirs)
        .map(|(a, b)| (f64::from(*a) - b.as_f64().unwrap()).abs())
        .fold(0.0, f64::max)
}

#[test]
fn objects_are_built_as_the_old_client_builds_them_corner_for_corner() {
    let package = wanderdelve_source::package::Package::read(&fixture().join("stock-sample")).unwrap();
    let recipes = super::recipes(&package).unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("meshes.json")).unwrap()).unwrap();
    let theirs = theirs.as_object().unwrap();
    assert_eq!(recipes.len(), theirs.len());
    for (id, mesh) in theirs {
        let ours = object_mesh(&recipes[id], &[]).unwrap();
        let at = worst(
            ours.positions.iter().flatten().copied(),
            mesh["position"].as_array().unwrap(),
        );
        assert!(at < 1e-4, "{id}: corners off by {at}");
        let color = worst(
            ours.colors.iter().flatten().copied(),
            mesh["color"].as_array().unwrap(),
        );
        assert!(color < 1e-4, "{id}: colours off by {color}");
    }
}

#[test]
fn each_primitive_fills_its_unit_box() {
    for kind in TYPES {
        for crude in [false, true] {
            let tris = primitive(kind, 1.0, crude).unwrap();
            let (mut lo, mut hi) = (glam::DVec3::splat(9.0), glam::DVec3::splat(-9.0));
            for p in tris.iter().flatten() {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
            assert!(
                hi.max_element() <= 0.5 + 1e-9 && lo.min_element() >= -0.5 - 1e-9,
                "{kind}"
            );
            assert!((hi.y - lo.y - 1.0).abs() < 1e-9, "{kind} stands a foot high");
        }
    }
    assert_eq!(primitive("sphere", 1.0, false).unwrap().len(), 80);
    assert_eq!(primitive("sphere", 1.0, true).unwrap().len(), 20);
    assert_eq!(primitive("cylinder", 1.0, false).unwrap().len(), 32);
    assert_eq!(primitive("cylinder", 1.0, true).unwrap().len(), 24);
    assert!(primitive("tubes", 1.0, false).is_none());
}

#[test]
fn a_placements_params_take_the_palettes_param_colours_in_turn() {
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#ff0000", "param": true}, {"color": "#00ff00"}, {"color": "#0000ff", "param": true}],
        "pieces": []
    }))
    .unwrap();
    assert_eq!(
        recipe.colors(&["#111111".into()]),
        ["#111111", "#00ff00", "#0000ff"]
    );
    assert!(object_mesh(&recipe, &[]).is_none(), "nothing to draw");
}
