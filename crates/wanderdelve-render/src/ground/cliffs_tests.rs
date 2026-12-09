use serde_json::Value;

use crate::ground::cliffs::{cliff_faces, cliff_push};
use crate::ground::loader::bordered;

fn expected() -> Value {
    serde_json::from_str(include_str!("../../../../testdata/cliffs/expected.json")).unwrap()
}

#[test]
fn pushes_are_the_old_clients() {
    for want in expected()["pushes"].as_array().unwrap() {
        let [x, y, z, push]: [f64; 4] = serde_json::from_value(want.clone()).unwrap();
        assert!((cliff_push(x, y, z) - push).abs() < 1e-9, "at {x}, {y}, {z}");
    }
}

#[test]
fn a_walls_broken_faces_are_the_old_clients() {
    let expected = expected();
    let heights: Vec<f32> = serde_json::from_value(expected["heights"].clone()).unwrap();
    let [x0, z0]: [f64; 2] = serde_json::from_value(expected["origin"].clone()).unwrap();
    let faces = cliff_faces(&bordered(&heights, |_, _| None), x0, z0).unwrap();
    let cells: Vec<usize> = serde_json::from_value(expected["cells"].clone()).unwrap();
    assert_eq!(faces.cells, cells);
    assert_eq!(faces.corners.len() as u64, expected["corners"].as_u64().unwrap());
    for (key, field) in [("positions", 0), ("normals", 1)] {
        for want in expected[key].as_array().unwrap() {
            let k = want[0].as_u64().unwrap() as usize;
            let v: [f32; 3] = serde_json::from_value(want[1].clone()).unwrap();
            let corner = &faces.corners[k];
            let got = if field == 0 { corner.at() } else { corner.normal };
            for m in 0..3 {
                assert!((got[m] - v[m]).abs() < 1e-3, "{key} {k}: {got:?} vs {v:?}");
            }
        }
    }
}

#[test]
fn flat_ground_has_no_broken_faces() {
    let heights: Vec<f32> = (0..65 * 65).map(|k| (k % 65) as f32).collect();
    assert!(cliff_faces(&bordered(&heights, |_, _| None), 0.0, 0.0).is_none());
}

#[test]
fn each_corner_knows_its_triangles_cell_and_which_of_its_edges_its_on() {
    let expected = expected();
    let heights: Vec<f32> = serde_json::from_value(expected["heights"].clone()).unwrap();
    let faces = cliff_faces(&bordered(&heights, |_, _| None), 0.0, 0.0).unwrap();
    let cell = |c: &crate::ground::cliffs::CliffVertex| c.cell >> 4;
    for triangle in faces.corners.chunks(3) {
        assert!(triangle.iter().all(|c| cell(c) == cell(&triangle[0])));
        let (a, b) = ((cell(&triangle[0]) & 63) as f32, (cell(&triangle[0]) >> 6) as f32);
        for c in triangle {
            let (x, z) = (c.local[0] / 8.0, c.local[1] / 8.0);
            assert_eq!(c.cell & 1 != 0, x == a, "west {c:?}");
            assert_eq!(c.cell & 2 != 0, x == a + 1.0, "east {c:?}");
            assert_eq!(c.cell & 4 != 0, z == b, "north {c:?}");
            assert_eq!(c.cell & 8 != 0, z == b + 1.0, "south {c:?}");
        }
        let reach = faces.reach[(b * 64.0 + a) as usize];
        assert!(reach[1] >= 4.0 * 2f32.sqrt(), "{reach:?}");
    }
}
