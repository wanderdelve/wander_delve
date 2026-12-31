use super::figures::{Figure, FigureMesh};
use super::{Bodies, Look};

#[test]
fn a_figures_mesh_is_its_body_with_smooth_normals_and_linear_colors() {
    let body = crate::testing::person(&Look::default());
    let mesh = FigureMesh::of(&body);
    assert_eq!(mesh.vertices.len(), body.positions.len() / 3);
    assert_eq!(mesh.bones, body.bones.len());
    for v in &mesh.vertices {
        let length = (v.normal[0].powi(2) + v.normal[1].powi(2) + v.normal[2].powi(2)).sqrt();
        assert!((length - 1.0).abs() < 1e-3 || length == 0.0, "{v:?}");
    }
    // Linear light is darker than the sRGB it's from.
    let (srgb, linear) = (body.colors[0], mesh.vertices[0].color[0]);
    assert!(linear <= srgb, "{linear} from {srgb}");
    // Corners where faces meet share one normal.
    let top = mesh
        .vertices
        .iter()
        .max_by(|a, b| a.at[1].total_cmp(&b.at[1]))
        .unwrap();
    assert!(top.normal[1] > 0.5, "the top of the head faces up: {top:?}");
    assert_ne!(FigureMesh::of(&body).id, mesh.id, "each mesh its own id");
}

#[test]
fn a_figure_is_placed_and_turned_in_the_world() {
    let identity = glam::Mat4::IDENTITY.to_cols_array();
    let mesh = std::sync::Arc::new(FigureMesh::of(&crate::testing::person(&Look::default())));
    let figure = Figure::placed(mesh, &[identity], [10.0, 2.0, -5.0], std::f32::consts::PI);
    let m = glam::Mat4::from_cols_array(&figure.matrices[0]);
    let p = m.transform_point3(glam::Vec3::new(0.0, 0.0, 1.0));
    assert!((p - glam::Vec3::new(10.0, 2.0, -6.0)).length() < 1e-5, "{p}");
}

#[test]
fn a_corners_normal_is_a_unit_one_where_faces_cancel_out_or_have_no_size() {
    // Two faces back to back, cancelling out, and a face with no size.
    let positions: Vec<f32> = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [2.0, 0.0, 0.0],
        [5.0, 5.0, 5.0],
        [5.0, 5.0, 5.0],
        [5.0, 5.0, 5.0],
    ]
    .concat();
    let normals = super::figures::smooth_normals(&positions);
    for n in &normals {
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-5, "{n:?}");
    }
    assert_eq!(
        normals[0],
        [0.0, 0.0, 1.0],
        "its own face's, not the face behind it"
    );
    assert_eq!(normals[6], [0.0, 1.0, 0.0], "up, for a face with no size");
}

#[test]
fn faces_meeting_gently_shade_as_one_and_sharp_edges_stay_hard() {
    // Two faces along the x axis, folded 30 degrees, and a third at a right angle to the first.
    let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
    let positions: Vec<f32> = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, s, c],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        [0.0, -1.0, 0.0],
    ]
    .concat();
    let normals = super::figures::smooth_normals(&positions);
    let up = |n: [f32; 3]| n[1];
    // At the fold, the two faces share a normal between theirs.
    assert!((normals[0][0] - normals[4][0]).abs() < 1e-5 && (normals[0][2] - normals[4][2]).abs() < 1e-5);
    assert!(up(normals[0]) < 1.0 && up(normals[0]) > 0.9, "{:?}", normals[0]);
    // The face at a right angle keeps its own.
    assert_eq!(normals[6], [-1.0, 0.0, 0.0]);
}

#[test]
fn a_flowing_corner_carries_its_surface_and_where_it_is_on_it() {
    let look = Look::from_value(&serde_json::json!({"body": "tallow"}));
    let body = super::assemble::put_together(&crate::testing::model("tallow"), &look, &Bodies::new());
    let mesh = FigureMesh::of(&body);
    let flowing: Vec<usize> = (0..body.flows.len())
        .filter(|&i| body.flows[i][0] > 0.0)
        .collect();
    assert!(!flowing.is_empty(), "its flesh flows as flame");
    for &i in &flowing {
        let (f, v) = (body.flows[i], mesh.vertices[i]);
        assert_eq!(v.flags[1], 1.0 + f[0], "its surface past glow");
        assert_eq!(v.pattern_at, [f[1], f[2], f[3]]);
        assert_eq!(v.marks, [[0; 4], [f[4].to_bits(), f[5] as u32, 0, 0]]);
    }
    let still = (0..mesh.vertices.len()).find(|i| !flowing.contains(i)).unwrap();
    assert!(mesh.vertices[still].flags[1] <= 1.0, "the rest isn't flowing");
}

#[test]
fn a_figure_placed_at_a_size_grows_about_its_feet() {
    let identity = glam::Mat4::IDENTITY.to_cols_array();
    let mesh = std::sync::Arc::new(FigureMesh::of(&crate::testing::person(&Look::default())));
    let figure = Figure::placed_at(mesh, &[identity], [10.0, 2.0, -5.0], 0.0, 2.0);
    let m = glam::Mat4::from_cols_array(&figure.matrices[0]);
    let p = m.transform_point3(glam::Vec3::new(0.0, 3.0, 0.0));
    assert!((p - glam::Vec3::new(10.0, 8.0, -5.0)).length() < 1e-5, "{p}");
    assert_eq!(figure.foot, [10.0, 2.0, -5.0], "its feet stay put");
}
