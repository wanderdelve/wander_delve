//! Ported from the Go server's pathahead_test.go. Its tests of the hub telling the builder where
//! players are, and running it, are the game's (wanderdelve-server).

use std::collections::HashSet;
use std::time::Instant;

use super::*;
use crate::ground::StrideGround;
use crate::pathing::{PATH_FAR_FT, find_path};
use crate::testing::*;

/// The builder builds each chunk within its reach of the places it's told about, once, nearest
/// first.
#[test]
fn chunks_are_built_ahead_round_each_place() {
    let g: Arc<dyn NavGround> = Arc::new(keeping(far_gapped()));
    let a = PathAhead::new(60.0);
    let (here, there) = ([80.0, 50.0, 0.0], [80.0, 50.0, 40.0]);
    a.want(vec![
        PathAround {
            g: g.clone(),
            at: here,
        },
        PathAround {
            g: g.clone(),
            at: there,
        },
        PathAround {
            g: Arc::new(far_gapped()),
            at: here,
        },
    ]);
    let todo = a.missing();
    assert!(!todo.is_empty(), "nothing to build");
    let mut keys = HashSet::new();
    for (i, c) in todo.iter().enumerate() {
        assert!(keys.insert(c.key), "chunk {:?} twice", c.key);
        if i > 0 {
            assert!(c.gap >= todo[i - 1].gap, "chunk {:?} after a nearer one", c.key);
        }
        let want = chunk_gap(c.key, here).min(chunk_gap(c.key, there));
        assert_eq!(c.gap, want, "chunk {:?}'s gap", c.key);
    }
    let mut built = 0;
    a.build_missing(|| {
        built += 1;
        built > 3
    });
    assert_eq!(a.missing().len(), todo.len() - 3, "left after building 3");
    a.build_missing(|| false);
    assert!(a.missing().is_empty(), "left unbuilt");
    let (chunks, _) = chunks_of(&*g);
    let chunks = chunks.unwrap();
    for k in keys {
        assert!(chunks.get(k).is_some(), "chunk {k:?} not kept");
    }
}

/// A search finds the same way whether the chunks round it were built ahead or as it went, and one
/// guided round a far gap finds it once they're built ahead.
#[test]
fn paths_are_the_same_with_chunks_built_ahead() {
    let ahead = |g: Arc<dyn NavGround>, at: [f64; 3], far: f64| {
        let a = PathAhead::new(far);
        a.want(vec![PathAround { g, at }]);
        a.build_missing(|| false);
    };
    let spot = StrideGround {
        ground: hall_world(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let early_world = Arc::new(hall_world());
    let early = StrideGround {
        ground: early_world.clone(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let (from, to) = (ground_at(&spot, 300.0, 450.0), ground_at(&spot, 492.0, 452.0));
    ahead(early_world, from, 120.0);
    let want = find_path(&spot, from, to, 0.0, PATH_FAR_FT);
    let got = find_path(&early, from, to, 0.0, PATH_FAR_FT);
    assert!(
        want.is_some() && got == want,
        "built ahead {got:?}, as it went {want:?}"
    );
    let g: Arc<dyn NavGround> = Arc::new(keeping(far_gapped()));
    let (from, to) = ([80.0, 50.0, 0.0], [130.0, 50.0, 0.0]);
    ahead(g.clone(), from, 200.0);
    let path = find_path(&*g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&to), "round the far gap: {path:?}");
}

/// The running builder builds round the places it's told about, and stops when it's told to.
#[test]
fn the_builder_runs_until_its_stopped() {
    let g: Arc<dyn NavGround> = Arc::new(keeping(far_gapped()));
    let a = Arc::new(PathAhead::new(40.0));
    let runner = {
        let a = a.clone();
        std::thread::spawn(move || a.run())
    };
    a.want(vec![PathAround {
        g: g.clone(),
        at: [80.0, 50.0, 0.0],
    }]);
    a.want(vec![PathAround {
        g: g.clone(),
        at: [80.0, 50.0, 0.0],
    }]); // a second while the first's waiting
    let end = Instant::now() + Duration::from_secs(60);
    while !a.missing().is_empty() {
        assert!(Instant::now() < end, "{} chunks still unbuilt", a.missing().len());
        std::thread::sleep(Duration::from_millis(10));
    }
    a.stop();
    let end = Instant::now() + Duration::from_secs(60);
    while !runner.is_finished() {
        assert!(Instant::now() < end, "still running");
        std::thread::sleep(Duration::from_millis(10));
    }
}
