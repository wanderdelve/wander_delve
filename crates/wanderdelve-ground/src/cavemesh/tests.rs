//! The Go server's cavemesh_test.go.

use super::*;
use crate::caves::VOXEL_FT;
use crate::navmesh::NAV_TOUCH_FT;
use crate::slabmesh::tests::mesh_reaches;
use crate::testworld::{fixture_ground, near, testdata};

/// The fixture's cave mesh is the bakes' floors at finds, where a body fits over them, and nowhere
/// in the rock.
#[test]
fn stands_where_characters_do() {
    let g = fixture_ground();
    let m = g.cave_mesh(0, 0).unwrap().unwrap();
    let expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(testdata("expected.json")).unwrap()).unwrap();
    let mut checked = 0;
    for p in expected["caveFloors"].as_array().unwrap() {
        let at = [p["at"][0].as_f64().unwrap(), p["at"][1].as_f64().unwrap()];
        if at[0] < 0.0 || at[1] < 0.0 {
            continue; // another plate's
        }
        let air = g.baked_air(at[0], at[1]).unwrap();
        for f in p["floors"].as_array().unwrap() {
            let f = f.as_f64().unwrap();
            // the air over the floor, up to its ceiling or the sky
            let mut room = f64::NEG_INFINITY;
            for a in &air {
                if (a.span.floor - f).abs() < 1e-6 {
                    room = a.span.ceiling - f;
                }
            }
            let i = m.piece_at(at[0], f + 0.5, at[1]);
            // Where the tallest body can't stand, no piece; where it could with a voxel to spare,
            // one, whatever the floor round it does.
            let tall = BODY_HEIGHTS[BODY_HEIGHTS.len() - 1];
            if room < tall {
                assert!(
                    i < 0 || !near(m.pieces[i as usize].floor.at(at[0], at[1]), f),
                    "{at:?}: a piece on a floor {room} ft under its rock"
                );
                continue;
            }
            if room <= tall + VOXEL_FT {
                continue;
            }
            checked += 1;
            // a point by an edge may stand on the piece across it (NAV_TOUCH_FT), whose floor leans
            // a little differently there
            assert!(
                i >= 0 && (m.pieces[i as usize].floor.at(at[0], at[1]) - f).abs() <= NAV_TOUCH_FT,
                "{at:?}: no piece on the floor at {f}"
            );
        }
    }
    assert!(checked >= 5, "only {checked} floors checked");
    let i = m.piece_at(550.0, 0.0, 470.0);
    assert!(i < 0, "a piece in the domed cave's wall");
}

/// The mouth leads down the tunnel into the domed cave, and back.
#[test]
fn links_the_tunnel() {
    let m = fixture_ground().cave_mesh(0, 0).unwrap().unwrap();
    let (mouth, dome) = (m.piece_at(530.0, 13.0, 300.0), m.piece_at(550.0, -19.5, 430.0));
    assert!(
        mouth >= 0 && dome >= 0,
        "no pieces at the mouth ({mouth}) or in the dome ({dome})"
    );
    assert!(
        mesh_reaches(&m, mouth, dome) && mesh_reaches(&m, dome, mouth),
        "the tunnel doesn't link the mouth and the dome both ways"
    );
}

#[test]
fn of_a_plate_with_none() {
    assert!(fixture_ground().cave_mesh(40, 40).unwrap().is_none());
}

/// In the test mine, where the bake's walls lean in, the mesh's pieces stop where the rock comes
/// down, so a body fits over every corner and middle of every one; and its floor triangles partly
/// under low rock are split, not left out whole.
#[test]
fn keeps_out_from_under_low_rock() {
    let g = Ground::new(
        std::sync::Arc::new(wanderdelve_world::files::Files::open(&testdata("cane")).unwrap()),
        "main",
    );
    let m = g
        .cave_mesh(
            (-400.0 / PLATE_FT).floor() as i64,
            (3000.0 / PLATE_FT).floor() as i64,
        )
        .unwrap()
        .expect("no mesh");
    let mut split = 0;
    for p in &m.pieces {
        let c = p.corners;
        let (mx, mz) = (
            (c[0][0] + c[1][0] + c[2][0]) / 3.0,
            (c[0][1] + c[1][1] + c[2][1]) / 3.0,
        );
        for q in [
            [mx, mz],
            inward(c[0], mx, mz),
            inward(c[1], mx, mz),
            inward(c[2], mx, mz),
        ] {
            assert!(
                g.body_fits([q[0], p.floor.at(q[0], q[1]), q[1]]).unwrap(),
                "a piece at {c:?} is under low rock at {q:?}"
            );
        }
        // a corner off the bake's grid of sixteenths was made by a split
        if c.iter()
            .any(|v| (v[0] * 16.0) % 1.0 != 0.0 || (v[1] * 16.0) % 1.0 != 0.0)
        {
            split += 1;
        }
    }
    assert!(split > 0, "no floor triangle was split round low rock");
}
