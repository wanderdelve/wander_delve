use serde_json::json;
use wanderdelve_ground::Slab;

use super::mesh::{SlabVertex, edge_planes, slab_mesh};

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
    assert_eq!(size_of::<SlabVertex>() % 4, 0);
}

#[test]
fn a_slabs_corners_point_at_their_spots_on_their_faces_in_the_light_atlas() {
    use crate::lighting::atlas::face_key;
    // 24 by 16 ft, 2 ft thick: 4 by 3 spots on the top and underside.
    let slab = Slab::read(json!({
        "at": [0, 5, 0], "turn": [0, 0, 0], "thickness": 2,
        "outline": [[0, 0], [24, 0], [24, 16], [0, 16]]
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
    // The outline's sides, a ring: how far round, and how far down.
    let sides: Vec<&SlabVertex> = out.iter().filter(|v| v.normal[1].abs() < 0.5).collect();
    assert!(sides.iter().all(|v| v.light == key(2)));
    assert!(
        sides.iter().any(|v| v.spot[1] == 1.0),
        "2 ft thick: two rows of spots"
    );
    let mut plain = Vec::new();
    slab_mesh(&slab, 3, 2.0, None, &mut plain);
    assert!(plain.iter().all(|v| v.light == 0), "no key, no light");
}

/// A triangle's corners at `at`, all facing `normal`.
fn tri(at: [[f32; 3]; 3], normal: [f32; 3]) -> Vec<SlabVertex> {
    at.iter()
        .map(|&at| SlabVertex {
            at,
            normal,
            ..Default::default()
        })
        .collect()
}

#[test]
fn a_wall_built_in_pieces_is_edged_as_one_plane_and_its_sides_lit_from_above() {
    // A wall 10 ft long and 8 high facing +z, in two pieces either side of x = 4.
    let out = [0.0, 0.0, 1.0];
    let mut corners = [
        tri([[0., 0., 0.], [4., 0., 0.], [4., 8., 0.]], out),
        tri([[4., 0., 0.], [10., 0., 0.], [10., 8., 0.]], out),
        // A floor, and a curved piece lit smooth.
        tri([[0., 0., 0.], [2., 0., 0.], [0., 0., -2.]], [0.0, 1.0, 0.0]),
        tri([[0., 0., 5.], [1., 0., 5.], [0., 1., 5.]], out),
    ]
    .concat();
    corners[11].normal = [0.0, 0.6, 0.8];
    edge_planes(&mut corners);
    // The corner at x = 4, its foot: 4 from the wall's left end, 6 from its right, at its foot.
    let mid = corners[1];
    assert_eq!(mid.edge_on, 1.0);
    let [a, b, c, d] = mid.edge;
    assert!(
        (a + b - 10.0).abs() < 1e-4 && (a.min(b) - 4.0).abs() < 1e-4,
        "{:?}",
        mid.edge
    );
    assert_eq!([c, d], [0.0, 8.0]);
    // The floor is edged as a top, the smooth piece not at all.
    assert_eq!(corners[6].edge_on, 0.5);
    assert!(corners[9..].iter().all(|c| c.edge_on == 0.0));
}
