//! The Go server's slabmesh_test.go.

use solidmesh_clipper::clipper6::{IntPoint, point_in_polygon};

use super::*;
use crate::testworld::{fixture_ground, height_at_fixture, near};
use crate::things::{Footprint, in_ring};
use crate::{Error, PLATE_FT, Sample, max_climb};

pub(crate) fn read_slab(text: &str) -> Slab {
    Slab::read(serde_json::from_str(text).unwrap()).unwrap()
}

pub(crate) fn json_of<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap()
}

/// Nothing's buried.
pub(crate) fn none_buried(_: f64, _: f64, _: f64) -> Result<bool> {
    Ok(false)
}

/// The mesh of these slabs, as JSON, over ground at height 0.
fn slab_mesh_of(slabs: &[&str]) -> NavMesh {
    let all: Vec<Slab> = slabs.iter().map(|t| read_slab(t)).collect();
    let refs: Vec<&Slab> = all.iter().collect();
    let mut m = NavMesh::plate();
    add_slab_pieces(&mut m, &refs, &refs, None, &|_, y, _| Ok(y < -0.1)).unwrap();
    m.finish();
    m
}

/// The height of the piece under (x, z) for feet at y, or NaN for none.
fn mesh_height(m: &NavMesh, x: f64, y: f64, z: f64) -> f64 {
    let i = m.piece_at(x, y, z);
    if i < 0 {
        return f64::NAN;
    }
    m.pieces[i as usize].floor.at(x, z)
}

/// Whether the mesh's links lead from one piece to another, for a character, by the links it
/// takes, where `character` is true.
pub(crate) fn mesh_reaches_as(m: &NavMesh, from: i32, to: i32, character: bool) -> bool {
    let mut seen = std::collections::HashSet::from([from]);
    let mut next = vec![from];
    while let Some(p) = next.pop() {
        if p == to {
            return true;
        }
        for l in &m.pieces[p as usize].links {
            if character && l.mob_only {
                continue;
            }
            if seen.insert(l.to) {
                next.push(l.to);
            }
        }
    }
    false
}

pub(crate) fn mesh_reaches(m: &NavMesh, from: i32, to: i32) -> bool {
    mesh_reaches_as(m, from, to, false)
}

#[test]
fn deck() {
    let m = slab_mesh_of(&[
        r#"{"at":[0,3,0],"turn":[0,0,0],"outline":[[0,0],[10,0],[10,20],[0,20]],"holes":[[[4,4],[6,4],[6,6],[4,6]]],"thickness":1}"#,
    ]);
    let h = mesh_height(&m, 2.0, 3.5, 15.0);
    assert!(near(h, 3.0), "the deck's top at {h}, want 3");
    let h = mesh_height(&m, 5.0, 3.5, 5.0);
    assert!(h.is_nan(), "a piece in the deck's hole, at {h}");
    let h = mesh_height(&m, 12.0, 3.5, 5.0);
    assert!(h.is_nan(), "a piece off the deck, at {h}");
    assert!(
        mesh_reaches(&m, m.piece_at(1.0, 3.5, 1.0), m.piece_at(9.0, 3.5, 19.0)),
        "the deck's corners aren't linked"
    );
}

#[test]
fn upright_slabs() {
    // A wall, pitched upright: 10 ft long, 6 high, 1 thick. Its top's a side face.
    let wall = slab_mesh_of(&[
        r#"{"at":[0,6,0],"turn":[0,90,0],"outline":[[0,0],[10,0],[10,6],[0,6]],"thickness":1}"#,
    ]);
    assert!(!wall.pieces.is_empty(), "no pieces on the wall");
    let top = wall
        .pieces
        .iter()
        .fold(f64::NEG_INFINITY, |t, p| t.max(p.floor.top));
    assert!(near(top, 6.0), "the wall's stood on at {top}, want its top, 6");
    // A log on its side: eight faces round, rolled so one's on top.
    let ring: Vec<[f64; 2]> = (0..8)
        .map(|k| {
            let a = (k as f64 + 0.5) * PI / 4.0;
            [2.0 * a.cos(), 2.0 * a.sin()]
        })
        .collect();
    let log = slab_mesh_of(&[&format!(
        r#"{{"at":[0,2,0],"turn":[0,0,90],"outline":{},"thickness":12}}"#,
        json_of(&ring)
    )]);
    assert!(!log.pieces.is_empty(), "no pieces on the log");
    // Its top face and the two beside it, 45° each way, are stood on; no lower ones.
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &log.pieces {
        for c in p.corners {
            let h = p.floor.at(c[0], c[1]);
            low = low.min(h);
            high = high.max(h);
        }
    }
    let (top, side) = (2.0 + 2.0 * (PI / 8.0).cos(), 2.0 + 2.0 * (PI / 8.0).sin());
    assert!(
        (high - top).abs() <= 0.01 && (low - side).abs() <= 0.01,
        "the log's stood on from {low} to {high}, want {side} to {top}"
    );
}

#[test]
fn ramp() {
    let m = slab_mesh_of(&[
        r#"{"at":[0,0,0],"turn":[0,-20,0],"outline":[[0,0],[6,0],[6,20],[0,20]],"thickness":0.5}"#,
    ]);
    let rise = 20f64.to_radians().tan();
    let (low, high) = (
        mesh_height(&m, 3.0, 2.0 * rise + 0.5, 2.0),
        mesh_height(&m, 3.0, 18.0 * rise + 0.5, 18.0),
    );
    assert!(
        near(low, 2.0 * rise) && near(high, 18.0 * rise),
        "the ramp is at {low} and {high}, want {} and {}",
        2.0 * rise,
        18.0 * rise
    );
    // Too steep for a character to stand on, and not for a mob: every piece on its face is marked.
    let steep = slab_mesh_of(&[
        r#"{"at":[0,0,0],"turn":[0,-60,0],"outline":[[0,0],[6,0],[6,20],[0,20]],"thickness":0.5}"#,
    ]);
    let mut faced = 0;
    for p in &steep.pieces {
        if p.corners.iter().any(|c| c[1] < 10.0 - 1e-3) {
            faced += 1;
            assert!(
                p.mob_only,
                "a piece on a 60° slab's face a character stands on, at {:?}",
                p.corners
            );
        }
    }
    assert!(faced > 0, "no piece on a 60° slab's face");
    // Too steep for a mob: only its top end is, a strip 0.5 ft deep.
    let sheer = slab_mesh_of(&[
        r#"{"at":[0,0,0],"turn":[0,-75,0],"outline":[[0,0],[6,0],[6,20],[0,20]],"thickness":0.5}"#,
    ]);
    let top_end = 20.0 * 75f64.to_radians().cos(); // where the face ends, along z
    for p in &sheer.pieces {
        for c in p.corners {
            assert!(c[1] >= top_end - 1e-3, "a piece on a 75° slab's face, at {c:?}");
        }
    }
}

#[test]
fn steps() {
    let deck = r#"{"at":[0,0,0],"turn":[0,0,0],"outline":[[0,0],[20,0],[20,20],[0,20]],"thickness":1}"#;
    // up, down as a mob goes, and as a character does
    for (name, rise, up, down, up_char, down_char) in [
        ("a step", 0.8, true, true, true, true),
        ("a block", 3.0, true, true, false, true),
        ("a high block", 5.0, false, true, false, true),
    ] {
        let block = format!(
            r#"{{"at":[5,{},5],"turn":[0,0,0],"outline":[[0,0],[4,0],[4,4],[0,4]],"thickness":{}}}"#,
            json_of(&rise),
            json_of(&rise)
        );
        let m = slab_mesh_of(&[deck, &block]);
        let h = mesh_height(&m, 7.0, rise + 0.5, 7.0);
        assert!(near(h, rise), "{name}: stood on at {h}, want {rise}");
        let h = mesh_height(&m, 7.0, 0.5, 7.0);
        assert!(
            near(h, rise) || h.is_nan(),
            "{name}: the deck under it is stood on, at {h}"
        );
        let (on, off) = (m.piece_at(7.0, rise + 0.5, 7.0), m.piece_at(2.0, 0.5, 2.0));
        assert_eq!(
            (mesh_reaches(&m, off, on), mesh_reaches(&m, on, off)),
            (up, down),
            "{name}: as a mob goes up and down"
        );
        assert_eq!(
            (
                mesh_reaches_as(&m, off, on, true),
                mesh_reaches_as(&m, on, off, true)
            ),
            (up_char, down_char),
            "{name}: as a character goes up and down"
        );
    }
    // Six feet up there's room under it.
    let m = slab_mesh_of(&[
        deck,
        r#"{"at":[5,7,5],"turn":[0,0,0],"outline":[[0,0],[4,0],[4,4],[0,4]],"thickness":1}"#,
    ]);
    let h = mesh_height(&m, 7.0, 0.5, 7.0);
    assert!(near(h, 0.0), "the deck under a slab 6 ft up is cut, at {h}");
}

#[test]
fn leaves_out_whats_buried() {
    let m = slab_mesh_of(&[
        r#"{"at":[0,-2,0],"turn":[0,0,0],"outline":[[0,0],[10,0],[10,10],[0,10]],"thickness":1}"#,
    ]);
    assert!(m.pieces.is_empty(), "a buried slab has {} pieces", m.pieces.len());
}

/// A deck's pieces leave out what's in a walker's way on it, and a failure to say what is fails the
/// mesh.
#[test]
fn cuts_things() {
    let s =
        read_slab(r#"{"at":[0,3,0],"turn":[0,0,0],"outline":[[0,0],[10,0],[10,20],[0,20]],"thickness":1}"#);
    let asked = std::cell::Cell::new([0.0; 2]);
    let block = |_b: [i64; 4], low: f64, high: f64, _skip: Option<&dyn Fn(&Thing) -> bool>| {
        asked.set([low, high]);
        Ok(vec![nav_path(&[[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]])])
    };
    let mut m = NavMesh::plate();
    add_slab_pieces(&mut m, &[&s], &[], Some(&block), &none_buried).unwrap();
    m.finish();
    assert_eq!(
        asked.get(),
        [3.0, 3.0],
        "asked about floors from {:?}",
        asked.get()
    );
    let h = mesh_height(&m, 5.0, 3.5, 5.0);
    assert!(h.is_nan(), "a piece where a thing stands, at {h}");
    let h = mesh_height(&m, 2.0, 3.5, 15.0);
    assert!(near(h, 3.0), "the deck's top at {h}, want 3");
    let fails = |_: [i64; 4], _: f64, _: f64, _: Option<&dyn Fn(&Thing) -> bool>| -> Result<Paths> {
        Err(Error::new("no"))
    };
    assert!(
        add_slab_pieces(&mut NavMesh::plate(), &[&s], &[], Some(&fails), &none_buried).is_err(),
        "no error"
    );
}

/// A thing's rings hold every place inside says is in it, and none much past its edge.
#[test]
fn thing_rings() {
    let thing = |yaw: f64, footprint: Footprint| Thing {
        x: 5.0,
        z: 5.0,
        yaw,
        footprint,
        ..Default::default()
    };
    // how far from its middle the rings go, at most
    for (name, t, reach) in [
        (
            "a trunk",
            thing(
                0.0,
                Footprint {
                    circle: 2.0,
                    ..Default::default()
                },
            ),
            2.0,
        ),
        (
            "a crate",
            thing(
                1.1,
                Footprint {
                    rect: vec![4.0, 2.0],
                    ..Default::default()
                },
            ),
            2f64.hypot(1.0),
        ),
        (
            "a fence",
            thing(
                0.3,
                Footprint {
                    rect: vec![6.0, 0.2],
                    ..Default::default()
                },
            ),
            3f64.hypot(0.1),
        ),
        (
            "an arch",
            thing(
                2.0,
                Footprint {
                    outlines: vec![vec![[-3.0, -1.0], [3.0, -1.0], [3.0, 1.0], [-3.0, 1.0]]],
                    ..Default::default()
                },
            ),
            3f64.hypot(1.0),
        ),
    ] {
        let rings = t.rings();
        let inside = |x: f64, z: f64| rings.iter().any(|r| in_ring(r, x, z));
        let mut x = 0.0;
        while x <= 10.0 {
            let mut z = 0.0;
            while z <= 10.0 {
                assert!(
                    !t.inside(x, z) || inside(x, z),
                    "{name}: ({x:.1}, {z:.1}) is in it but not its rings"
                );
                assert!(
                    (x - 5.0).hypot(z - 5.0) <= reach + 0.1 || !inside(x, z),
                    "{name}: ({x:.1}, {z:.1}) is in its rings, past its edge"
                );
                z += 0.1;
            }
            x += 0.1;
        }
    }
    let fence = thing(
        0.0,
        Footprint {
            rect: vec![6.0, 0.2],
            ..Default::default()
        },
    )
    .rings();
    assert!(
        in_ring(&fence[0], 5.0, 5.04) && !in_ring(&fence[0], 5.0, 5.06),
        "a fence's ring isn't half its thickness through, as it crosses"
    );
    for f in [
        Footprint {
            open: 3.0,
            ..Default::default()
        },
        Footprint {
            circle: LEEWAY,
            ..Default::default()
        },
    ] {
        let rings = thing(0.0, f.clone()).rings();
        assert!(rings.is_empty(), "{f:?} has rings {rings:?}");
    }
}

/// The things cut out of floors near a tree are its trunk.
#[test]
fn ground_thing_cuts() {
    let g = fixture_ground();
    let b = |x0: f64, z0: f64, x1: f64, z1: f64| nav_box(&[nav_path(&[[x0, z0], [x1, z1]])]);
    let ground = height_at_fixture(189.5, 110.5);
    // round the oak at (189.5, 110.5), about 35 ft round
    let cuts = g
        .thing_cuts(b(160.0, 80.0, 220.0, 140.0), ground, ground, None)
        .unwrap();
    let inside = |x: f64, z: f64| {
        cuts.iter()
            .any(|c| point_in_polygon(IntPoint::new((x * NAV_SCALE) as i64, (z * NAV_SCALE) as i64), c) != 0)
    };
    assert!(
        inside(189.5, 110.5) && !inside(189.5, 135.0),
        "the oak's trunk isn't cut: {cuts:?}"
    );
    // Floors over the oak's top, as a bridge's deck over a gorge it grows in, aren't cut.
    let over = g
        .thing_cuts(
            b(180.0, 100.0, 200.0, 120.0),
            ground + 200.0,
            ground + 200.0,
            None,
        )
        .unwrap();
    assert!(over.is_empty(), "cuts over the oak: {over:?}");
    let far = g
        .thing_cuts(
            b(
                40.0 * PLATE_FT,
                40.0 * PLATE_FT,
                40.0 * PLATE_FT + 10.0,
                40.0 * PLATE_FT + 10.0,
            ),
            0.0,
            0.0,
            None,
        )
        .unwrap();
    assert!(far.is_empty(), "cuts off the land: {far:?}");
}

/// A 60° slab's face is a foothold for a mob, too steep for a character, and a sample over it keeps
/// it apart.
#[test]
fn steep_footholds() {
    let s =
        read_slab(r#"{"at":[0,0,0],"turn":[0,-60,0],"outline":[[0,0],[6,0],[6,20],[0,20]],"thickness":0.5}"#);
    let tops = s.footholds(3.0, 5.0, max_climb());
    assert!(tops.is_empty(), "a character stands on it at {tops:?}");
    let (tops, slopes) = s.foothold_slopes(3.0, 5.0, mob_climb());
    assert!(
        tops.len() == 1 && near(slopes[0], 60f64.to_radians().tan()),
        "a mob stands at {tops:?}, slopes {slopes:?}"
    );
    let sample = Sample {
        ground: 0.0,
        steep_footholds: tops.clone(),
        water: f64::NAN,
        ..Default::default()
    };
    let at = sample.stand(tops[0], 1.0).map(|s| s.at);
    assert_eq!(at, Some(0.0), "a character stands at {at:?}");
    let at = sample.stand_as(tops[0], 1.0, true).map(|s| s.at);
    assert_eq!(at, Some(tops[0]), "a mob stands at {at:?}");
}
