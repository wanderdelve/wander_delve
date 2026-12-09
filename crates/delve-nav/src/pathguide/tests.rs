//! Ported from the Go server's pathguide_test.go.

use std::sync::Arc;

use super::*;
use crate::moves::hypot;
use crate::pathahead::{PathAhead, PathAround};
use crate::pathchunks::places_of;
use crate::pathing::{PATH_FAR_FT, find_path};
use crate::pathmeshes::meshes_of;
use crate::testing::*;

/// What a guide has left from `at`, by its key on g's meshes.
fn left_from(gd: &PathGuide, g: &dyn NavGround, at: [f64; 3]) -> f64 {
    let (m, d) = (meshes_of(g), doors_of(g));
    gd.left(&places_of(&m, &d), m.key(at), at)
}

/// A search round to a gap too far along a wall to find by its own steps finds it, guided by the
/// chunks' components, once they're built ahead.
#[test]
fn a_guided_search_goes_round_to_a_far_gap() {
    let (from, to) = ([80.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    assert_eq!(
        find_path(&far_gapped(), from, to, 0.0, PATH_FAR_FT),
        None,
        "found a way unguided"
    );
    let g: Arc<dyn NavGround> = Arc::new(keeping(far_gapped()));
    assert_eq!(
        find_path(&*g, from, to, 0.0, PATH_FAR_FT),
        None,
        "found a way before its chunks were built, which searches don't build"
    );
    let a = PathAhead::new(PATH_FAR_FT);
    a.want(vec![PathAround {
        g: g.clone(),
        at: from,
    }]);
    a.build_missing(|| false);
    let path = find_path(&*g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&to), "got {path:?}");
    walkable(&far_gapped(), from, &path);
    assert!(
        path.iter().any(|p| p[2] >= 146.0 && p[2] <= 166.0),
        "it didn't go through the gap: {path:?}"
    );
}

/// A guide's least left is round by the gap's chunk from the wall's west side, at least the straight
/// lines up to it and back down, and the straight line to the goal on its east side and where it
/// doesn't know the place. There's none for ground with no chunks, or chunks it can't build.
#[test]
fn a_guides_left() {
    let (from, to) = ([80.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    let g = keeping(far_gapped());
    let gd = coarse_guide(&g, from, to, 0.0, PATH_FAR_FT, usize::MAX).expect("no guide");
    let west = left_from(&gd, &g, from);
    assert!(
        west >= hypot(18.0, 128.0) + hypot(28.0, 128.0) - PATH_CELL_FT,
        "{west} left from the west side, not round by the gap"
    );
    let east = [140.0, 50.0, 20.0];
    assert_eq!(
        left_from(&gd, &g, east),
        horizontal(east, to),
        "left from the east side"
    );
    let away = [-500.0, 50.0, 0.0];
    assert_eq!(
        left_from(&gd, &g, away),
        horizontal(away, to),
        "left from somewhere it doesn't know"
    );
    let top = [102.0, 300.0, 20.0]; // a place it knows, but can't get to
    assert_eq!(
        left_from(&gd, &g, top),
        horizontal(top, to),
        "left from the wall's top"
    );
    assert!(
        coarse_guide(&far_gapped(), from, to, 0.0, PATH_FAR_FT, usize::MAX).is_none(),
        "a guide without chunks"
    );
    for most in 0..40 {
        let fresh = keeping(far_gapped());
        assert!(
            coarse_guide(&fresh, from, to, 0.0, PATH_FAR_FT, most).is_none(),
            "a guide from building {most} chunks"
        );
    }
}

/// Off a ledge, a guide knows the ground under it from the ledge's top, by the step down it can't
/// take back, and the ground round the ledge's foot from up its ramp; and the ledge's top from the
/// ground, round by the ramp.
#[test]
fn a_guide_off_a_ledge() {
    let (ledge, foot, away) = ([120.0, 80.0, 60.0], [98.0, 50.0, 60.0], [60.0, 50.0, 60.0]);
    let g = keeping(ramped());
    let down = coarse_guide(&g, ledge, foot, 0.0, PATH_FAR_FT, usize::MAX).expect("no guide down");
    assert_eq!(
        left_from(&down, &g, ledge),
        horizontal(ledge, foot),
        "left off the ledge"
    );
    let up = coarse_guide(&g, away, ledge, 0.0, PATH_FAR_FT, usize::MAX).expect("no guide up");
    let got = left_from(&up, &g, away);
    assert!(
        got >= 60.0 + 50.0,
        "{got} left up to the ledge from the west, not round by its ramp"
    );
}

/// A guide whose search stops short of its goals has nothing left from where it starts.
#[test]
fn a_guide_that_stops_short() {
    let g = mesh_world();
    let (mouth, floor) = ([530.0, 9.46, 300.0], [550.0, -20.06, 430.0]);
    let gd = coarse_guide(&g, mouth, floor, 0.0, 12.0, usize::MAX).expect("no guide");
    let got = left_from(&gd, &g, mouth);
    assert!(got.is_infinite(), "{got} left, past where the search went");
}

/// Down a cave, a guide knows the way from its mouth to its floor, by the pieces of its mesh.
#[test]
fn a_guide_down_a_cave() {
    let g = mesh_world();
    let (mouth, floor) = ([530.0, 9.46, 300.0], [550.0, -20.06, 430.0]);
    let gd = coarse_guide(&g, mouth, floor, 0.0, PATH_FAR_FT, usize::MAX).expect("no guide");
    let got = left_from(&gd, &g, mouth);
    assert!(
        !got.is_infinite() && got >= horizontal(mouth, floor),
        "{got} left down the cave"
    );
}
