//! Ported from the Go server's pathcoarse_test.go.

use super::*;
use crate::ground::StrideGround;
use crate::pathing::{PATH_FAR_FT, find_path};
use crate::testing::*;

/// A search gives up by the chunks' components where a wall seals the way, and goes on where there's
/// a gap in it; and gets off the wall's top, but not up onto it.
#[test]
fn a_coarse_look_gives_up_behind_a_wall() {
    let (west, east) = ([40.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    let g = keeping(sealed());
    assert!(
        !coarse_look(&g, west, east, 0.0, PATH_FAR_FT, usize::MAX),
        "a way past the sealed wall"
    );
    assert_eq!(
        find_path(&g, west, east, 0.0, PATH_FAR_FT),
        None,
        "a path past the sealed wall"
    );
    let top = [102.0, 300.0, 0.0];
    assert!(
        coarse_look(&g, top, east, 0.0, PATH_FAR_FT, usize::MAX),
        "not off the wall's top"
    );
    assert!(
        !coarse_look(&g, west, top, 0.0, PATH_FAR_FT, usize::MAX),
        "up onto the wall's top"
    );
    let gap = keeping(gapped());
    assert!(
        coarse_look(&gap, west, east, 0.0, PATH_FAR_FT, usize::MAX),
        "no way through the gap"
    );
}

/// A coarse look that has to build more chunks than it may, or meets ground that keeps nothing,
/// can't tell, and lets the search go on.
#[test]
fn a_coarse_look_that_cant_tell() {
    let (west, east) = ([80.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    assert!(
        coarse_look(&keeping(sealed()), west, east, 0.0, PATH_FAR_FT, 4),
        "gave up having built too few chunks to tell"
    );
    assert!(
        coarse_reaches(&sealed(), west, east, 0.0, PATH_FAR_FT),
        "gave up on ground that keeps nothing"
    );
    assert!(
        coarse_reaches(&keeping(sealed()), west, [90.0, 50.0, 10.0], 0.0, PATH_FAR_FT),
        "gave up near at hand"
    );
}

/// A search into a structure, or out of one, is left to the ways through it.
#[test]
fn a_coarse_look_leaves_structures_be() {
    let g = StrideGround {
        ground: hall_world(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let from = ground_at(&g, 400.0, 452.0);
    assert!(
        coarse_look(&g, from, [450.0, 18.25, 450.0], 0.0, PATH_FAR_FT, usize::MAX),
        "gave up on the way into the hall"
    );
}

/// A search down a cave to its floor, or back up, is one the chunks' components let go on.
#[test]
fn a_coarse_look_over_meshes() {
    let g = mesh_world();
    let (mouth, floor) = ([530.0, 9.46, 300.0], [550.0, -20.06, 430.0]);
    assert!(
        coarse_look(&g, mouth, floor, 0.0, PATH_FAR_FT, usize::MAX)
            && coarse_look(&g, floor, mouth, 0.0, PATH_FAR_FT, usize::MAX),
        "no way between the cave's mouth and its floor"
    );
}
