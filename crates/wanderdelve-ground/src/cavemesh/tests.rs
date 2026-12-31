//! The Go server's cavemesh_test.go.

use super::*;
use crate::caves::VOXEL_FT;
use crate::navmesh::NAV_TOUCH_FT;
use crate::slabmesh::tests::mesh_reaches;
use crate::testworld::{fixture_ground, near};

/// The fixture's cave mesh is the bakes' floors, where a body fits over them, and nowhere
/// in the rock.
#[test]
fn stands_where_characters_do() {
    let g = fixture_ground();
    let m = g.cave_mesh(0, 0).unwrap().unwrap();
    let mut checked = 0;
    // down the tunnel, in the domed cave and the small ones, and off them
    let points = [
        [530.0, 300.0],
        [531.3, 301.7],
        [535.0, 325.0],
        [540.0, 350.0],
        [545.5, 377.3],
        [550.0, 430.0],
        [553.1, 427.9],
        [565.0, 430.0],
        [566.2, 431.5],
        [575.0, 445.0],
        [520.0, 460.0],
        [60.0, 60.0],
        [310.0, 60.0],
        [300.0, 60.0],
        [500.0, 200.0],
    ];
    for at in points {
        let air = g.baked_air(at[0], at[1]).unwrap();
        for f in air.iter().map(|a| a.span.floor) {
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
    let set = wanderdelve_source::testing::fixture_set();
    let source = wanderdelve_world::source::Source::package(set, "test-mine").unwrap();
    let g = Ground::of(std::sync::Arc::new(source), "main");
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

#[test]
fn a_point_is_in_rock_under_the_ground_outside_a_caves_air() {
    let g = fixture_ground();
    let (x, z) = (540.0, 350.0);
    let air = g.baked_air(x, z).unwrap();
    let span = air.first().expect("the fixture's tunnel").span;
    let ground = g.height_at(x, z).unwrap().unwrap();
    let middle = (span.floor + span.ceiling) / 2.0;
    assert!(!g.in_rock(x, middle, z).unwrap(), "in the tunnel's air");
    assert!(g.in_rock(x, span.floor, z).unwrap(), "level with its floor");
    assert!(g.in_rock(x, span.floor - 10.0, z).unwrap(), "under its floor");
    assert!(!g.in_rock(x, ground + 5.0, z).unwrap(), "over the ground");
    let (x, z) = (60.0, 60.0);
    let ground = g.height_at(x, z).unwrap().unwrap();
    assert!(
        g.in_rock(x, ground - 5.0, z).unwrap(),
        "under the ground, with no cave"
    );
}
