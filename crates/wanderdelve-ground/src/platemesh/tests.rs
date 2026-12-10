//! The Go server's platemesh_test.go.

use std::sync::Arc;

use super::*;
use crate::navmesh::NavLink;
use crate::slabmesh::tests::{json_of, none_buried, read_slab};
use crate::testworld::{fixture_ground, near};

#[test]
fn keeps_caves_and_slabs() {
    let g = fixture_ground();
    let first = g.plate_mesh(0, 0).unwrap().unwrap();
    let again = g.plate_mesh(0, 0).unwrap().unwrap();
    assert!(Arc::ptr_eq(&first, &again), "the plate's mesh is built again");
    for (name, at, floor) in [
        ("the deck", [115.0, 20.0, 515.0], 19.75),
        ("the cave's mouth", [530.0, 11.0, 300.0], 9.46),
    ] {
        let s = g
            .mesh_at(at[0], at[1], at[2])
            .unwrap()
            .unwrap_or_else(|| panic!("{name}: no piece"));
        let h = g.mesh_floor(s, at[0], at[2]).unwrap();
        assert!((h - floor).abs() <= 0.5, "{name}: a piece at {h}, want {floor}");
        assert!(
            g.mesh_holds(s, at[0], at[2]).unwrap(),
            "{name}: the piece found isn't there"
        );
    }
    assert!(
        g.mesh_at(40.0 * PLATE_FT, 0.0, 40.0 * PLATE_FT)
            .unwrap()
            .is_none(),
        "a piece on a plate with nothing"
    );
    assert!(
        g.plate_mesh(40, 40).unwrap().is_none(),
        "a mesh for a plate with nothing"
    );
}

#[test]
fn ground_buried() {
    let g = fixture_ground();
    for (name, at, buried) in [
        ("under the deck's ground", [115.0, 10.0, 515.0], true),
        ("on it", [115.0, 18.25, 515.0], false),
        ("in the cave's dome", [550.0, -19.0, 430.0], false),
        ("off the land", [-9000.0, -50.0, 9000.0], false),
    ] {
        assert_eq!(g.buried(at[0], at[1], at[2]).unwrap(), buried, "{name}");
    }
}

#[test]
fn steps_off_and_along() {
    let g = fixture_ground();
    // the deck's half by the tilted slab, which meets it along z 500 to 520
    let s = g.mesh_at(115.0, 20.0, 515.0).unwrap().unwrap();
    let steps = g.mesh_steps(s).unwrap();
    let (mut onto, mut off) = (Vec::new(), Vec::new());
    for st in &steps {
        let mid = [(st.right[0] + st.left[0]) / 2.0, (st.right[2] + st.left[2]) / 2.0];
        assert!(
            near(mid[0], st.at[0]) && near(mid[1], st.at[2]),
            "a step at {:?} across {:?} to {:?}",
            st.at,
            st.right,
            st.left
        );
        let floor = g.mesh_floor(s, st.right[0], st.right[2]).unwrap();
        assert!(
            near(st.right[1], floor) && near(st.left[1], floor),
            "a step across {:?} to {:?}, off a floor at {floor}",
            st.right,
            st.left
        );
        if st.off {
            let d = (st.past[0] - st.at[0]).hypot(st.past[2] - st.at[2]);
            assert!(
                near(d, NAV_DROP_FT) && near(st.past[1], st.at[1]),
                "an off step from {:?} to {:?}",
                st.at,
                st.past
            );
            off.push(st.at);
            continue;
        }
        assert_eq!(st.to.plate, s.plate, "a step into another plate");
        onto.push(st.at);
    }
    let has = |list: &[[f64; 3]], at: [f64; 3]| list.iter().any(|p| near(p[0], at[0]) && near(p[2], at[2]));
    assert!(
        has(&onto, [130.0, 0.0, 510.0]),
        "no step onto the tilted slab, in {onto:?}"
    );
    assert!(
        has(&off, [130.0, 0.0, 525.0]) && has(&off, [115.0, 0.0, 530.0]),
        "no step off past the slab or the deck's far edge, in {off:?}"
    );
}

/// An empty world's ground, to keep meshes on by hand.
fn bare_ground() -> (tempfile::TempDir, Ground) {
    crate::testworld::ground_of(&std::collections::BTreeMap::from([(
        "world.json".to_string(),
        br#"{"version":2,"continents":[{"key":"main"}]}"#.to_vec(),
    )]))
}

/// Decks either side of plate (0, 0)'s east seam are crossed within a climb, and stepped off past
/// it.
#[test]
fn steps_across_seams() {
    let deck = |x0: f64, x1: f64, y: f64| {
        let s = read_slab(&format!(
            r#"{{"at":[{},{},1000],"turn":[0,0,0],"outline":[[0,0],[{},0],[{},20],[0,20]],"thickness":1}}"#,
            json_of(&x0),
            json_of(&y),
            json_of(&(x1 - x0)),
            json_of(&(x1 - x0))
        ));
        let mut m = NavMesh::plate();
        add_slab_pieces(&mut m, &[&s], &[], None, &none_buried).unwrap();
        m.finish();
        Arc::new(m)
    };
    // whether a mob crosses, and a character
    for (name, y, across_want, character_want) in [
        ("a half-foot step", 5.5, true, true),
        ("a 3 ft one", 8.0, true, false),
        ("a 5 ft one", 10.0, false, false),
    ] {
        let (_dir, g) = bare_ground();
        g.meshes
            .get(&(0, 0), || Ok(Some(deck(PLATE_FT - 10.0, PLATE_FT, 5.0))))
            .unwrap();
        g.meshes
            .get(&(1, 0), || Ok(Some(deck(PLATE_FT, PLATE_FT + 10.0, y))))
            .unwrap();
        for from in [[PLATE_FT - 1.0, 5.0, 1010.0], [PLATE_FT + 1.0, y, 1010.0]] {
            let s = g
                .mesh_at(from[0], from[1], from[2])
                .unwrap()
                .unwrap_or_else(|| panic!("{name}: no piece at {from:?}"));
            let (mut across, mut character, mut off) = (false, false, false);
            for st in g.mesh_steps(s).unwrap() {
                if near(st.at[0], PLATE_FT) {
                    across = across || !st.off && st.to.plate != s.plate;
                    character = character || !st.off && st.to.plate != s.plate && st.character_walkable;
                    off = off || st.off;
                }
            }
            assert!(
                across == across_want && character == character_want && off != across,
                "{name}, from {from:?}: across {across}, a character {character}, off {off}"
            );
        }
    }
}

#[test]
fn open_along() {
    let link = |right: [f64; 2], left: [f64; 2]| NavLink {
        right,
        left,
        ..Default::default()
    };
    let p = NavPiece {
        corners: [[0.0, 0.0], [10.0, 0.0], [0.0, 0.1]],
        links: vec![
            link([1.0, 0.0], [3.0, 0.0]),
            link([4.0, 0.0], [2.0, 0.0]), // overlapping the first, the other way round
            link([6.0, 0.0], [10.0, 0.0]),
        ],
        ..Default::default()
    };
    let got = p.open_along(0);
    assert_eq!(
        got,
        vec![[[0.0, 0.0], [1.0, 0.0]], [[4.0, 0.0], [6.0, 0.0]]],
        "open along the edge, want 0 to 1 and 4 to 6"
    );
    assert!(p.open_along(2).is_empty(), "open along an edge 0.1 ft long");
}

#[test]
fn spots_of_no_mesh() {
    let (_dir, g) = bare_ground();
    g.meshes.get(&(0, 0), || Ok(None)).unwrap();
    let s = MeshSpot {
        plate: [0, 0],
        piece: 0,
    };
    let h = g.mesh_floor(s, 1.0, 1.0).unwrap();
    assert!(h.is_nan(), "a floor at {h}");
    assert!(!g.mesh_holds(s, 1.0, 1.0).unwrap(), "held");
    let steps = g.mesh_steps(s).unwrap();
    assert!(steps.is_empty(), "steps {steps:?}");
}

/// The places to step onto a piece by its open edges near a spot are just inside them, a step
/// apart, with the way in.
#[test]
fn entries() {
    let g = fixture_ground();
    let entries = g.mesh_entries(115.0, 498.0, 4.0, 1.0, 0.25).unwrap(); // south of the deck
    let mut on_deck = 0;
    for e in &entries {
        assert!(
            (e.at[0] - 115.0).hypot(e.at[2] - 498.0) <= 4.0,
            "{:?} is more than 4 ft off",
            e.at
        );
        assert!(
            g.mesh_holds(e.to, e.at[0], e.at[2]).unwrap(),
            "{:?} isn't on its piece",
            e.at
        );
        assert!(
            !g.mesh_holds(e.to, e.at[0] - e.inward[0], e.at[2] - e.inward[1])
                .unwrap(),
            "a foot back out of {:?} is on its piece still",
            e.at
        );
        if near(e.at[1], 19.75) {
            on_deck += 1;
            assert_eq!(e.inward, [0.0, 1.0], "onto the deck's south edge");
        }
    }
    assert!(
        on_deck >= 7,
        "{on_deck} places onto the deck's south edge, want a foot apart across 8 ft"
    );
    // the deck's middle, the side its ramp joins, and nowhere
    for at in [[115.0, 515.0], [131.0, 515.0], [40.0 * PLATE_FT, 40.0 * PLATE_FT]] {
        let got = g.mesh_entries(at[0], at[1], 4.0, 1.0, 0.25).unwrap();
        assert!(got.is_empty(), "at {at:?}, entries {got:?}");
    }
}

/// Boxes side by side over the deck have each of its pieces in just one of them, the one its middle
/// is in, and the middle on its floor.
#[test]
fn pieces() {
    let g = fixture_ground();
    let mut seen = HashSet::new();
    let mut deck = 0;
    let mut x = 64.0;
    while x < 160.0 {
        let mut z = 480.0;
        while z < 560.0 {
            for p in g.mesh_pieces(x, z, x + 32.0, z + 32.0).unwrap() {
                assert!(seen.insert(p.spot), "{:?} is in two boxes", p.spot);
                let m = p.middle;
                assert!(
                    m[0] >= x && m[0] < x + 32.0 && m[2] >= z && m[2] < z + 32.0,
                    "{:?}'s middle {m:?} isn't in the box at ({x}, {z})",
                    p.spot
                );
                assert!(
                    g.mesh_holds(p.spot, m[0], m[2]).unwrap(),
                    "{:?}'s middle isn't on it",
                    p.spot
                );
                let h = g.mesh_floor(p.spot, m[0], m[2]).unwrap();
                assert!(
                    near(h, m[1]),
                    "{:?}'s middle is at {}, its floor at {h}",
                    p.spot,
                    m[1]
                );
                assert_eq!(g.mesh_middle(p.spot).unwrap(), m, "{:?}'s middle", p.spot);
                let over = g
                    .mesh_pieces_over(m[0] - 0.1, m[2] - 0.1, m[0] + 0.1, m[2] + 0.1)
                    .unwrap();
                assert!(
                    over.contains(&p),
                    "{:?} isn't among the pieces over its middle",
                    p.spot
                );
                if near(m[1], 19.75) {
                    deck += 1;
                }
            }
            z += 32.0;
        }
        x += 32.0;
    }
    assert!(deck > 0, "none of the deck's pieces");
    let got = g
        .mesh_pieces(
            40.0 * PLATE_FT,
            40.0 * PLATE_FT,
            40.0 * PLATE_FT + 32.0,
            40.0 * PLATE_FT + 32.0,
        )
        .unwrap();
    assert!(got.is_empty(), "pieces {got:?} on a plate with nothing");
    let mid = g
        .mesh_middle(MeshSpot {
            plate: [40, 40],
            piece: 0,
        })
        .unwrap();
    assert_eq!(mid, [0.0; 3], "a middle on a plate with nothing");
}

#[test]
fn plate_meshes_are_kept_on_disk_and_read_back() {
    use crate::derived::{Cache, PLATE_MESH};
    let dir = tempfile::tempdir().unwrap();
    let key = crate::derived::set_key(["a", "b"]);
    let g = fixture_ground();
    g.keep_derived(Cache::new(dir.path()), key.clone());
    let made = g.plate_mesh(0, 0).unwrap().unwrap();
    assert!(g.plate_mesh(40, 40).unwrap().is_none());
    let cache = Cache::new(dir.path());
    let kept: Option<NavMesh> = cache.get(&key, PLATE_MESH, "main_0_0").unwrap();
    assert_eq!(kept.unwrap().pieces.len(), made.pieces.len());
    assert!(matches!(
        cache.get::<Option<NavMesh>>(&key, PLATE_MESH, "main_40_40"),
        Some(None)
    ));

    // Another ground with the same key reads it rather than building it: what's kept is what it gets.
    cache
        .put(&key, PLATE_MESH, "main_0_0", &Some(NavMesh::plate()))
        .unwrap();
    let again = fixture_ground();
    again.keep_derived(Cache::new(dir.path()), key);
    assert!(again.plate_mesh(0, 0).unwrap().unwrap().pieces.is_empty());
}

/// The fixture's plate mesh, hashed with its cells in order, and the PLATE_MESH version it was made
/// at. When how plate meshes are made changes, this changes: bump PLATE_MESH's version, so meshes
/// kept on disk by the old way aren't read, and record the new hash here.
const PLATE_MESH_MADE: (u32, &str) = (
    1,
    "be41619bf1795f784e025a04aadc360f16b03f22f093dccdbe313fd6eeda4dcb",
);

#[test]
fn a_change_to_plate_meshes_bumps_their_version() {
    use sha2::{Digest, Sha256};
    let mesh = fixture_ground().plate_mesh(0, 0).unwrap().unwrap();
    let mut cells: Vec<_> = mesh.cells.iter().collect();
    cells.sort();
    let canonical = postcard::to_stdvec(&(
        &mesh.pieces,
        &cells,
        &mesh.doors,
        mesh.rooms,
        mesh.climb,
        mesh.fall,
    ))
    .unwrap();
    let hash: String = Sha256::digest(&canonical)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let (version, recorded) = PLATE_MESH_MADE;
    assert!(
        version != crate::derived::PLATE_MESH.version || hash == recorded,
        "plate meshes are made differently now ({hash}): bump derived::PLATE_MESH's version, and \
         set PLATE_MESH_MADE to it and this hash"
    );
    assert_eq!(
        version,
        crate::derived::PLATE_MESH.version,
        "PLATE_MESH_MADE records an old version"
    );
}
