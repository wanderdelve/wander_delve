use glam::{Mat4, Quat, Vec3};
use serde_json::json;

use crate::shapes::{Geometry, SHAPE_EFFECTS, ShapeSpec, fade_at, repeating_layer};

const COLORS: [[f32; 3]; 2] = [[1.0, 0.4, 0.1], [1.0, 0.8, 0.2]];

fn model(spec: &ShapeSpec, u: f32, to: Option<Vec3>) -> Vec<Mat4> {
    spec.draws(u, 0.0, 1.0, Vec3::ZERO, to, Quat::IDENTITY, 6.0, 1.0, COLORS)
        .iter()
        .map(|s| Mat4::from_cols_array_2d(&s.look.model))
        .collect()
}

#[test]
fn every_stock_shape_has_its_layers_and_meshes_that_hold_together() {
    for name in SHAPE_EFFECTS {
        let spec = ShapeSpec::stock(name).unwrap();
        assert!(!spec.layers.is_empty(), "{name}");
        for shape in spec.draws(0.5, 0.2, 1.0, Vec3::ZERO, None, Quat::IDENTITY, 6.0, 1.0, COLORS) {
            let (corners, triangles) = shape.geometry.mesh();
            assert!(triangles.iter().all(|&i| (i as usize) < corners.len()), "{name}");
            assert_eq!(triangles.len() % 3, 0);
        }
    }
    assert!(ShapeSpec::stock("nope").is_none());
}

#[test]
fn a_visual_sets_its_parameters_over_each_layer() {
    let params = json!({"texture": "hex", "scroll": 3, "repeatAcross": 5, "opacity": 0.5, "duration": 2, "fade": "hold"});
    let spec = ShapeSpec::of("burst", params.as_object().unwrap()).unwrap();
    assert_eq!(spec.duration, 2.0);
    assert_eq!(spec.fade, "hold");
    assert!(
        spec.layers
            .iter()
            .all(|l| l.texture == "hex" && l.scroll[1] == 3.0 && l.repeat[0] == 5.0)
    );
    assert_eq!(spec.layers[0].opacity, 0.45);
    assert_eq!(spec.layers[0].scroll[0], 0.3, "what it doesn't set stays");
}

#[test]
fn a_burst_grows_as_it_plays_and_stands_half_way_up() {
    let spec = ShapeSpec::stock("burst").unwrap();
    let (start, end) = (model(&spec, 0.0, None)[0], model(&spec, 1.0, None)[0]);
    assert!((start.x_axis.x - 0.6).abs() < 1e-5);
    assert!((end.x_axis.x - 3.8).abs() < 1e-5);
    assert_eq!(start.w_axis.y, 3.0);
}

#[test]
fn a_beam_reaches_from_one_point_to_the_other() {
    let spec = ShapeSpec::stock("beam").unwrap();
    let to = Vec3::new(0.0, 0.0, 20.0);
    let m = model(&spec, 0.5, Some(to))[0];
    let tip = m.transform_point3(Vec3::Y);
    assert!(tip.distance(to) < 1e-3, "{tip}");
    let draws = spec.draws(
        0.5,
        0.0,
        1.0,
        Vec3::ZERO,
        Some(to),
        Quat::IDENTITY,
        6.0,
        1.0,
        COLORS,
    );
    assert_eq!(
        draws[0].look.repeat_scroll[1],
        0.25 * 20.0,
        "its texture repeats by its length"
    );
}

#[test]
fn a_cone_reaches_out_ahead_and_grows_into_its_length() {
    let spec = ShapeSpec::stock("cone").unwrap();
    let ahead = |u| model(&spec, u, None)[0].transform_point3(Vec3::Z).z;
    assert!((ahead(1.0) - 12.0).abs() < 1e-4);
    assert!(ahead(0.0) < 6.0);
}

#[test]
fn shapes_fade_their_own_ways() {
    assert_eq!(fade_at("out", 0.25), 0.75);
    assert_eq!(fade_at("none", 0.9), 1.0);
    assert!((fade_at("pulse", 0.5) - 1.0).abs() < 1e-6);
    assert_eq!(fade_at("hold", 0.5), 1.0);
    assert_eq!(fade_at("hold", 1.0), 0.0);
}

#[test]
fn a_ring_lies_flat_and_a_cone_comes_to_its_point() {
    let (ring, _) = Geometry::Ring { inner: 0.5 }.mesh();
    assert!(ring.iter().all(|c| c.place[1] == 0.0));
    let (cone, _) = Geometry::Cone.mesh();
    assert!(cone.iter().any(|c| c.place == [0.0, 0.0, 0.0]));
    assert_eq!(repeating_layer("energy"), 1);
    assert_eq!(repeating_layer("nope"), 1);
}
