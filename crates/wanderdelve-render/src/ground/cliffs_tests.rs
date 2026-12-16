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
    let faces = cliff_faces(&bordered(&heights, |_, _| None), &[], x0, z0).unwrap();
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
    assert!(cliff_faces(&bordered(&heights, |_, _| None), &[], 0.0, 0.0).is_none());
}

#[test]
fn each_corner_knows_its_triangles_cell_and_which_of_its_edges_its_on() {
    let expected = expected();
    let heights: Vec<f32> = serde_json::from_value(expected["heights"].clone()).unwrap();
    let faces = cliff_faces(&bordered(&heights, |_, _| None), &[], 0.0, 0.0).unwrap();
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

#[test]
fn a_mouths_pieces_take_its_cells_from_the_broken_faces() {
    use crate::ground::cliffs::{MOUTH_CELL, NOT_BROKEN, with_mouth};
    use wanderdelve_ground::MouthPieces;
    let mouth = MouthPieces {
        cells: vec![65],
        corners: vec![[8.0, 1.0, 8.0], [12.0, 1.0, 8.0], [8.0, 2.0, 12.0]],
    };
    assert!(with_mouth(None, None, 0.0, 0.0).is_none());
    let faces = with_mouth(None, Some(&mouth), 512.0, 256.0).unwrap();
    assert_eq!(faces.cells, vec![65]);
    assert_eq!(faces.reach[65], MOUTH_CELL);
    assert_eq!(faces.reach[64], NOT_BROKEN);
    assert_eq!(faces.corners.len(), 3);
    let v = faces.corners[1];
    assert_eq!(v.at(), [524.0, 1.0, 264.0]);
    assert_eq!(v.push, [0.0; 3]);
    assert_eq!(v.cell, (1 | 1 << 6) << 4, "cell 1, 1, on none of its edges");
    assert!(v.normal[1] > 0.0, "faces up: {:?}", v.normal);
}

#[test]
fn only_a_mouth_open_across_its_tiles_edge_keeps_no_ground_along_it() {
    use crate::ground::cliffs::{MOUTH_CELL, OPEN_EDGE_CELL, with_mouth};
    use wanderdelve_ground::MouthPieces;
    // The pieces along a cell's north edge, from x to x + 4.
    let piece = |x: f32| [[x, 1.0, 0.0], [x + 4.0, 1.0, 0.0], [x, 1.0, 4.0]];
    let marked = |cell: usize, corners: Vec<[f32; 3]>| {
        let mouth = MouthPieces {
            cells: vec![cell],
            corners,
        };
        with_mouth(None, Some(&mouth), 0.0, 0.0).unwrap().reach[cell]
    };
    assert_eq!(
        marked(1, [piece(8.0), piece(12.0)].concat()),
        MOUTH_CELL,
        "ground all along it"
    );
    assert_eq!(
        marked(1, piece(8.0).to_vec()),
        OPEN_EDGE_CELL,
        "open half way along it"
    );
    assert_eq!(marked(1, vec![]), OPEN_EDGE_CELL, "all open");
    assert_eq!(marked(63 * 64 + 5, vec![]), OPEN_EDGE_CELL, "the south edge");
    assert_eq!(marked(65, vec![]), MOUTH_CELL, "on no edge");
}

#[test]
fn broken_faces_meet_a_mouths_pieces_where_they_are() {
    use crate::ground::cliffs::with_mouth;
    use std::collections::HashSet;
    use wanderdelve_ground::mouths::{cut, pieces};
    // A hillside rising 2.5 ft a foot, about 68 degrees, uneven so its cells split unalike, with
    // cells 30 to 31 each way a mouth's, none of their pieces left out.
    let high = |i: usize, j: usize| (i * 20 + (i * 7 + j * 5) % 4) as f64;
    let heights: Vec<f32> = (0..65 * 65).map(|k| high(k % 65, k / 65) as f32).collect();
    let cells = HashSet::from([30 * 64 + 30, 30 * 64 + 31, 31 * 64 + 30, 31 * 64 + 31]);
    let (_, rim) = cut(&[], 0, 0, &HashSet::new());
    let mouth = pieces(&cells, &HashSet::new(), &rim, high).unwrap();
    let faces = cliff_faces(&bordered(&heights, |_, _| None), &mouth.cells, 0.0, 0.0).unwrap();
    let cell = |c: &crate::ground::cliffs::CliffVertex| ((c.cell >> 4 & 63), (c.cell >> 10 & 63));
    assert!(
        faces
            .corners
            .iter()
            .all(|c| !cells.contains(&((cell(c).1 * 64 + cell(c).0) as i64)))
    );
    // The points along the mouth's cells' edges, to the bit, from each side.
    let on_edge = |x: f32, z: f32| {
        let within = |v: f32| (240.0..=256.0).contains(&v);
        let end = |v: f32| v == 240.0 || v == 256.0;
        (end(x) && within(z)) || (end(z) && within(x))
    };
    let key = |[x, y, z]: [f32; 3]| [x, y, z].map(f32::to_bits);
    let beside: HashSet<_> = (faces.corners.iter())
        .filter(|c| on_edge(c.local[0], c.local[1]))
        .map(|c| key(c.at()))
        .collect();
    let own: HashSet<_> = (mouth.corners.iter())
        .filter(|c| on_edge(c[0], c[2]))
        .map(|c| key(*c))
        .collect();
    assert_eq!(own.len(), 16);
    assert_eq!(beside, own);
    // And the faces are still broken away from it.
    assert!(faces.corners.iter().any(|c| c.push != [0.0; 3]));
    let all = with_mouth(Some(faces), Some(&mouth), 0.0, 0.0).unwrap();
    assert!(cells.iter().all(|c| all.cells.contains(&(*c as usize))));
}
