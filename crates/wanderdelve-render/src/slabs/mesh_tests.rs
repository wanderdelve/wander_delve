use serde_json::json;
use wanderdelve_ground::Slab;

use super::mesh::{SlabVertex, slab_mesh};

fn mesh(slab: serde_json::Value) -> Vec<SlabVertex> {
    let slab = Slab::read(slab).unwrap();
    let mut out = Vec::new();
    slab_mesh(&slab, 3, 2.0, None, &mut out);
    out
}

/// Each triangle's corners' normals face the way its winding does, counter-clockwise from outside.
fn wound_out(mesh: &[SlabVertex]) {
    for t in mesh.chunks(3) {
        let p = |i: usize| t[i].at.map(f64::from);
        let u = [0, 1, 2].map(|k| p(1)[k] - p(0)[k]);
        let w = [0, 1, 2].map(|k| p(2)[k] - p(0)[k]);
        let c = [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ];
        let n = t[0].normal.map(f64::from);
        assert!(c[0] * n[0] + c[1] * n[1] + c[2] * n[2] > 0.0, "{t:?}");
    }
}

#[test]
fn a_square_slab_is_a_box_wound_outward() {
    let m = mesh(
        json!({"at": [100, 20, 500], "turn": [0, 0, 0], "outline": [[0, 0], [30, 0], [30, 30], [0, 30]], "thickness": 1.5}),
    );
    // Two triangles a face, top, bottom and four sides.
    assert_eq!(m.len(), 12 * 3);
    wound_out(&m);
    assert!(m.iter().all(|v| v.layer == 3));
    let tops: Vec<_> = m.iter().filter(|v| v.normal[1] > 0.99).collect();
    assert_eq!(tops.len(), 6);
    assert!(tops.iter().all(|v| v.at[1] == 20.0));
    assert!(m.iter().filter(|v| v.normal[1] < -0.99).all(|v| v.at[1] == 18.5));
    // Its picture's copies by its outline, over 2 ft each.
    let far = tops
        .iter()
        .find(|v| v.at[0] == 130.0 && v.at[2] == 530.0)
        .unwrap();
    assert_eq!(far.uv, [15.0, 15.0]);
    // Round the sides, along and down.
    let side = m
        .iter()
        .find(|v| v.normal[2] < -0.99 && v.at[1] == 18.5 && v.at[0] == 130.0)
        .unwrap();
    assert_eq!(side.uv, [15.0, -0.75]);
}

#[test]
fn a_hole_is_left_out_and_lined() {
    let m = mesh(
        json!({"at": [0, 0, 0], "turn": [0, 0, 0], "outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "holes": [[[4, 4], [6, 4], [6, 6], [4, 6]]], "thickness": 1}),
    );
    wound_out(&m);
    // Its top covers the square less the hole.
    let area: f64 = m
        .chunks(3)
        .filter(|t| t[0].normal[1] > 0.99)
        .map(|t| {
            let (a, b, c) = (t[0].at, t[1].at, t[2].at);
            (f64::from((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2.0).abs()
        })
        .sum();
    assert!((area - 96.0).abs() < 1e-6, "{area}");
    // The hole's sides face into it.
    let lining: Vec<_> = m
        .iter()
        .filter(|v| v.at[0] == 4.0 && v.normal[0].abs() > 0.99)
        .collect();
    assert!(
        !lining.is_empty() && lining.iter().all(|v| v.normal[0] > 0.0),
        "{lining:?}"
    );
}

#[test]
fn a_tilted_slab_faces_its_way() {
    let m = mesh(
        json!({"at": [0, 0, 0], "turn": [0, 0, 20], "outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "thickness": 1}),
    );
    wound_out(&m);
    let up = m.iter().map(|v| v.normal[1]).fold(f32::MIN, f32::max);
    assert!((up - 20f32.to_radians().cos()).abs() < 1e-5, "{up}");
}

#[test]
fn its_corners_are_laid_out_as_the_pass_reads_them() {
    use std::mem::{offset_of, size_of};
    // The pass reads them packed: a position, a layer, a normal and a place across the picture.
    assert_eq!(offset_of!(SlabVertex, layer), 12);
    assert_eq!(offset_of!(SlabVertex, normal), 16);
    assert_eq!(offset_of!(SlabVertex, uv), 28);
    assert_eq!(size_of::<SlabVertex>() % 16, 0);
}

#[test]
fn a_slabs_corners_point_at_their_spots_on_their_faces_in_the_light_atlas() {
    use crate::lighting::atlas::face_key;
    // 24 by 16 ft, 2 ft thick, with a hole: 4 by 3 spots on the top and underside.
    let slab = Slab::read(json!({
        "at": [0, 5, 0], "turn": [0, 0, 0], "thickness": 2,
        "outline": [[0, 0], [24, 0], [24, 16], [0, 16]],
        "holes": [[[4, 4], [8, 4], [8, 8], [4, 8]]]
    }))
    .unwrap();
    let mut out = Vec::new();
    slab_mesh(&slab, 3, 2.0, Some(((1, 2), 7)), &mut out);
    let key = |id| face_key((1, 2), 7, id);
    let top: Vec<&SlabVertex> = out.iter().filter(|v| v.normal[1] > 0.5).collect();
    let bottom: Vec<&SlabVertex> = out.iter().filter(|v| v.normal[1] < -0.5).collect();
    assert!(top.iter().all(|v| v.light == key(0)) && bottom.iter().all(|v| v.light == key(1)));
    let corner = |at: [f32; 3]| top.iter().find(|v| v.at == at).unwrap().spot;
    assert_eq!(corner([0.0, 5.0, 0.0]), [0.0, 0.0]);
    assert_eq!(corner([24.0, 5.0, 16.0]), [3.0, 2.0]);
    assert_eq!(corner([8.0, 5.0, 4.0]), [1.0, 0.5]);
    // The outline's sides and the hole's, each a ring: how far round, and how far down.
    let sides: Vec<&SlabVertex> = out.iter().filter(|v| v.normal[1].abs() < 0.5).collect();
    assert!(sides.iter().all(|v| v.light == key(2) || v.light == key(3)));
    assert!(sides.iter().any(|v| v.light == key(3)));
    assert!(
        sides.iter().any(|v| v.spot[1] == 1.0),
        "2 ft thick: two rows of spots"
    );
    let mut plain = Vec::new();
    slab_mesh(&slab, 3, 2.0, None, &mut plain);
    assert!(plain.iter().all(|v| v.light == 0), "no key, no light");
}
