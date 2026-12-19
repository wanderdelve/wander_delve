//! The Go server's navmesh_test.go, and navsearch_test.go's searches over a structure's navmesh.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;
use crate::structures::{Structure, place, prepare};

/// The navmesh of a structure given as JSON.
fn nav_structure(structure: &str) -> NavMesh {
    build_nav_mesh(&prepare(&serde_json::from_str::<Structure>(structure).unwrap()))
}

/// The navmesh of a one-floor structure, its floor and walls given as JSON.
fn nav_floor_of(floor: &str) -> NavMesh {
    nav_structure(&format!(r#"{{"id": "test", "floors": [{floor}]}}"#))
}

/// How much floor the pieces cover.
fn nav_area(m: &NavMesh, pieces: &[i32]) -> f64 {
    pieces
        .iter()
        .map(|&i| {
            let c = m.pieces[i as usize].corners;
            crate::navmesh::turn(c[0], c[1], c[2]) / 2.0
        })
        .sum()
}

/// The pieces gathered into the groups that reach each other, those links at least `width` wide
/// joining them.
fn nav_parts(m: &NavMesh, width: f64) -> Vec<Vec<i32>> {
    let mut seen = vec![false; m.pieces.len()];
    let mut out = Vec::new();
    for i in 0..m.pieces.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut part = vec![i as i32];
        let mut n = 0;
        while n < part.len() {
            for l in &m.pieces[part[n] as usize].links {
                if l.width >= width && !seen[l.to as usize] {
                    seen[l.to as usize] = true;
                    part.push(l.to);
                }
            }
            n += 1;
        }
        out.push(part);
    }
    out
}

const NAV_ROOM_WALLS: &str = r#"{"from": [0, 0], "to": [20, 0]}, {"from": [20, 0], "to": [20, 20]},
    {"from": [20, 20], "to": [0, 20]}, {"from": [0, 20], "to": [0, 0]}"#;

/// A walled room's floor is one stretch, but for where its walls stand.
#[test]
fn room() {
    let m = nav_floor_of(&format!(
        r#"{{"id": "f", "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]], "walls": [{NAV_ROOM_WALLS}]}}"#
    ));
    let parts = nav_parts(&m, 0.0);
    assert_eq!(parts.len(), 1, "want one part");
    let half = 1.0 / 2.0; // a plain wall's half
    let (area, want) = (nav_area(&m, &parts[0]), (20.0 - 2.0 * half) * (20.0 - 2.0 * half));
    assert!((area - want).abs() <= 0.1, "want {want:.1} sq ft, got {area:.1}");
    assert!(m.piece_at(10.0, 0.0, 10.0) >= 0, "the room's middle has no piece");
    assert!(m.piece_at(0.0, 0.0, 10.0) < 0, "a wall has a piece");
    assert!(m.piece_at(30.0, 0.0, 10.0) < 0, "outside has a piece");
}

/// Two rooms reach each other through a doorway, and only as wide as it, but not through glass, a
/// window's sill or a wall without an opening.
#[test]
fn doorway() {
    let floor = |opening: &str| {
        nav_floor_of(&format!(
            r#"{{"id": "f", "height": 10, "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
            "walls": [{{"from": [0, 0], "to": [40, 0]}}, {{"from": [40, 0], "to": [40, 20]}},
                {{"from": [40, 20], "to": [0, 20]}}, {{"from": [0, 20], "to": [0, 0]}},
                {{"from": [20, 0], "to": [20, 20], "openings": [{opening}]}}]}}"#
        ))
    };
    let m = floor(r#"{"kind": "door", "along": 10, "width": 6, "height": 8}"#);
    assert_eq!(nav_parts(&m, 0.0).len(), 1, "want one part through the doorway");
    assert!(
        nav_parts(&m, 6.1).len() >= 2,
        "something wider than the doorway gets through it"
    );
    assert_eq!(
        nav_parts(&m, 5.9).len(),
        1,
        "something narrower than the doorway gets stopped"
    );
    for (name, opening) in [
        (
            "glass",
            r#"{"kind": "window", "along": 10, "width": 6, "height": 8, "glass": true}"#,
        ),
        (
            "a sill",
            r#"{"kind": "window", "along": 10, "width": 6, "sill": 3, "height": 4}"#,
        ),
        ("none", ""),
    ] {
        assert_eq!(
            nav_parts(&floor(opening), 0.0).len(),
            2,
            "with {name}, want two parts"
        );
    }
}

/// An L-shaped room is one stretch, and a pillar in a room is walked round.
#[test]
fn shapes() {
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [30, 0], [30, 10], [10, 10], [10, 30], [0, 30]]]}"#,
    );
    let parts = nav_parts(&m, 0.0);
    assert!(
        parts.len() == 1 && (nav_area(&m, &parts[0]) - 500.0).abs() <= 0.1,
        "want one part of 500 sq ft, got {}",
        parts.len()
    );
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]],
        "walls": [{"from": [10, 10], "to": [10, 10], "thickness": 2}]}"#,
    );
    assert!(m.piece_at(10.0, 0.0, 10.0) < 0, "a pillar has a piece");
    assert!(m.piece_at(12.0, 0.0, 10.0) >= 0, "beside a pillar has no piece");
    assert_eq!(nav_parts(&m, 0.0).len(), 1, "a pillar splits the room");
}

/// A curved wall cuts the floor along its curve.
#[test]
fn arc_wall() {
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]],
        "walls": [{"from": [0, 10], "to": [20, 10], "arc": 90}]}"#,
    );
    let mid = PlanEdge::new([0.0, 10.0], [20.0, 10.0], 90.0).point_at(0.5);
    assert!(
        m.piece_at(mid[0], 0.0, mid[1]) < 0,
        "the curved wall's middle has a piece"
    );
    assert!(
        m.piece_at(10.0, 0.0, 10.0) >= 0,
        "the curve's chord, away from the wall, has no piece"
    );
    assert_eq!(
        nav_parts(&m, 0.0).len(),
        2,
        "want the wall to split the floor in two"
    );
}

/// A floor's walls don't cut the floors over or under it.
#[test]
fn floors_apart() {
    let m = nav_structure(
        r#"{"id": "test", "floors": [
        {"id": "g", "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]]},
        {"id": "u", "y": 15, "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]],
            "walls": [{"from": [10, 0], "to": [10, 20]}]}]}"#,
    );
    assert!(
        m.piece_at(10.0, 0.0, 5.0) >= 0,
        "the upper floor's wall cuts the ground floor"
    );
    let i = m.piece_at(10.0, 15.0, 5.0);
    assert!(
        i < 0 || m.pieces[i as usize].floor.top <= 1.0,
        "the upper floor's wall doesn't cut it"
    );
}

/// Floors the same shape, one over the other, each stay one stretch of their own.
#[test]
fn floors_alike() {
    let m = nav_structure(
        r#"{"id": "test", "floors": [
        {"id": "g", "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]]},
        {"id": "u", "y": 15, "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]]}]}"#,
    );
    let parts = nav_parts(&m, 0.0);
    assert_eq!(parts.len(), 2, "want a part a floor");
    for p in &parts {
        let area = nav_area(&m, p);
        assert!(
            (area - 400.0).abs() <= 0.1,
            "want each floor's 400 sq ft, got {area:.1}"
        );
    }
}

/// A floor's holes aren't floor, even holes that touch, which are drawn in a hair to be cut up.
#[test]
fn holes() {
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [20, 0], [20, 20], [0, 20]]],
        "holes": [[[4, 4], [8, 4], [8, 8], [4, 8]], [[8, 8], [12, 8], [12, 12], [8, 12]]]}"#,
    );
    for at in [[6.0, 6.0], [10.0, 10.0]] {
        assert!(m.piece_at(at[0], 0.0, at[1]) < 0, "a hole at {at:?} has a piece");
    }
    let parts = nav_parts(&m, 0.0);
    assert!(
        parts.len() == 1 && (nav_area(&m, &parts[0]) - 368.0).abs() <= 2.0, // less the hair round its edges
        "want one part of 368 sq ft, got {} parts, {:.1} sq ft",
        parts.len(),
        nav_area(&m, &parts[0])
    );
}

/// A ground floor and one 15 ft over it, joined by the connection given.
fn nav_two_floors(connection: &str) -> NavMesh {
    nav_structure(&format!(
        r#"{{"id": "test", "floors": [
        {{"id": "g", "height": 10, "areas": [[[0, 0], [40, 0], [40, 30], [0, 30]]]}},
        {{"id": "u", "y": 15, "height": 10, "areas": [[[0, 0], [40, 0], [40, 30], [0, 30]]]}}],
        "connections": [{connection}]}}"#
    ))
}

/// Stairs join the floors at their foot and head, and the floor under them is cut away where they'd
/// be in the way, but not where they've risen clear.
#[test]
fn stairs() {
    let m = nav_two_floors(
        r#"{"kind": "stairs", "lower": "g", "upper": "u", "foot": [5, 10], "head": [30, 10], "width": 4}"#,
    );
    assert_eq!(nav_parts(&m, 0.0).len(), 1, "want the floors joined");
    assert_ne!(
        nav_parts(&m, 4.1).len(),
        1,
        "something wider than the stairs climbs them"
    );
    let i = m.piece_at(17.5, 7.5, 10.0);
    assert!(
        i >= 0 && m.pieces[i as usize].floor.slope.is_some(),
        "halfway up the stairs isn't on them"
    );
    let i = m.piece_at(10.0, 0.0, 10.0);
    assert!(i < 0, "the floor under the stairs' foot is stood on");
    let i = m.piece_at(28.0, 0.0, 10.0);
    assert!(
        i >= 0 && m.pieces[i as usize].floor.top == 0.0,
        "the floor under the stairs' top end isn't walked"
    );
}

/// A switchback's flights meet on its landing, and a spiral's steps lead each to the next.
#[test]
fn turning_stairs() {
    for (name, connection) in [
        (
            "switchback",
            r#"{"kind": "stairs", "shape": "switchback", "lower": "g", "upper": "u",
            "foot": [5, 10], "head": [10, 10], "landing": [7.5, 30], "width": 4}"#,
        ),
        (
            "spiral",
            r#"{"kind": "stairs", "shape": "spiral", "lower": "g", "upper": "u",
            "centre": [20, 15], "inner": 1, "outer": 6, "start": 0, "sweep": 8}"#,
        ),
    ] {
        assert_eq!(
            nav_parts(&nav_two_floors(connection), 0.0).len(),
            1,
            "want the {name} to join the floors"
        );
    }
}

/// A drop leads down through its hole, but not back up.
#[test]
fn drop() {
    let m = nav_two_floors(
        r#"{"kind": "drop", "floor": "u", "outline": [[18, 13], [22, 13], [22, 17], [18, 17]]}"#,
    );
    let (mut down, mut up) = (false, false);
    for p in &m.pieces {
        for l in &p.links {
            let to = m.pieces[l.to as usize].floor.top;
            down = down || p.floor.top == 15.0 && to == 0.0;
            up = up || p.floor.top == 0.0 && to == 15.0;
        }
    }
    assert!(down && !up, "want a way down and none up: down {down}, up {up}");
    let i = m.piece_at(20.0, 15.0, 15.0);
    assert!(
        i >= 0 && m.pieces[i as usize].floor.top == 0.0,
        "in the drop, the floor under it isn't what's found"
    );
}

/// testbed's dngn0001 as of testbed 613c2d4, the Deep Halls: 640 ft across, three floors, sixteen
/// stairs and ramps.
fn nav_dungeon() -> PreparedStructure {
    let data = std::fs::read(crate::testworld::testdata("dngn0001.json")).unwrap();
    let mut s = serde_json::from_slice::<Structure>(&data).unwrap();
    s.wear(Some(crate::structures::StructureLooks::stock()));
    prepare(&s)
}

/// A dungeon's navmesh is built once, however many ask for it at once, and its ground floor and the
/// one over it are one place to walk.
#[test]
fn dungeon() {
    let p = Arc::new(nav_dungeon());
    let start = Instant::now();
    let meshes: Vec<usize> = std::thread::scope(|s| {
        let asks: Vec<_> = (0..4)
            .map(|_| s.spawn(|| p.mesh() as *const NavMesh as usize))
            .collect();
        asks.into_iter().map(|a| a.join().unwrap()).collect()
    });
    let m = p.mesh();
    eprintln!("built in {:?}: {} pieces", start.elapsed(), m.pieces.len());
    assert!(
        meshes.iter().all(|&a| a == m as *const NavMesh as usize),
        "built twice"
    );
    let (mut biggest, mut tops) = (0.0, Vec::new());
    for part in nav_parts(m, 0.0) {
        let a = nav_area(m, &part);
        if a > biggest {
            biggest = a;
            tops = part
                .iter()
                .map(|&i| &m.pieces[i as usize].floor)
                .filter(|f| f.slope.is_none())
                .map(|f| f.top)
                .collect();
        }
    }
    assert!(
        tops.contains(&0.0) && tops.contains(&15.0),
        "want the ground floor and the one over it joined"
    );
}

/// A placed structure finds the piece under continent feet, wherever it's stood and however turned.
#[test]
fn placed() {
    let s: Structure = serde_json::from_str(
        r#"{"id": "test", "floors": [{"id": "g", "height": 10,
        "areas": [[[0, 0], [40, 0], [40, 30], [0, 30]]]}]}"#,
    )
    .unwrap();
    let ps = place(Arc::new(prepare(&s)), [100.0, 10.0, 50.0], 90.0);
    let (x, z) = ps.world(30.0, 5.0);
    let (lx, lz) = ps.local(x, z);
    assert!(
        (lx - 30.0).abs() <= 1e-9 && (lz - 5.0).abs() <= 1e-9,
        "(30, 5) comes back as ({lx}, {lz})"
    );
    assert!(
        (x - 95.0).abs() <= 1e-9 && (z - 80.0).abs() <= 1e-9,
        "(30, 5) turned a quarter is at ({x}, {z}), want (95, 80)"
    );
    assert!(ps.piece_at([x, 10.0, z]) >= 0, "nothing to stand on inside it");
    assert!(
        ps.piece_at([x, -10.0, z]) < 0,
        "a floor stood on from far under it"
    );
    assert!(
        ps.piece_at([130.0, 10.0, 55.0]) < 0,
        "a floor where its unturned self would be"
    );
}

/// The way through m from (x0, z0) to (x1, z1), both on its ground floor.
fn nav_way(m: &NavMesh, x0: f64, z0: f64, x1: f64, z1: f64, radius: f64) -> crate::Way {
    let (a, b) = (m.piece_at(x0, 0.0, z0), m.piece_at(x1, 0.0, z1));
    assert!(
        a >= 0 && b >= 0,
        "({x0}, {z0}) or ({x1}, {z1}) has nothing to stand on"
    );
    m.way(a, b, [x0, 0.0, z0], [x1, 0.0, z1], radius, None)
}

/// Checks each leg of a way is on the navmesh all along.
fn nav_stays_on(m: &NavMesh, from: [f64; 3], way: &[[f64; 3]]) {
    let mut at = from;
    for &p in way {
        let mut s = 0.0;
        while s <= 1.0 {
            let (x, z) = (at[0] + (p[0] - at[0]) * s, at[2] + (p[2] - at[2]) * s);
            assert!(
                m.piece_at(x, at[1].max(p[1]), z) >= 0,
                "the way {way:?} leaves the floor at ({x:.1}, {z:.1})"
            );
            s += 0.02;
        }
        at = p;
    }
}

/// A way round a corner turns once, the walker's radius off the corner.
#[test]
fn way_round_a_corner() {
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [30, 0], [30, 10], [10, 10], [10, 30], [0, 30]]]}"#,
    );
    let way = nav_way(&m, 25.0, 5.0, 5.0, 25.0, 1.0).unwrap();
    assert!(
        way.len() == 2 && way[1] == [5.0, 0.0, 25.0],
        "want a corner and the end, got {way:?}"
    );
    let gap = (way[0][0] - 10.0).hypot(way[0][2] - 10.0);
    assert!(
        (0.99..=1.01).contains(&gap),
        "turns {gap:.2} ft off the corner, at {:?}",
        way[0]
    );
    nav_stays_on(&m, [25.0, 0.0, 5.0], &way);
    let way = nav_way(&m, 25.0, 5.0, 28.0, 8.0, 1.0).unwrap();
    assert_eq!(way.len(), 1, "a straight way turns: {way:?}");
}

/// A walker goes through the nearer doorway if it fits, round by a wider one if it doesn't, and
/// gives up if it fits neither.
#[test]
fn way_fits_doorways() {
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [40, 0], [40, 40], [0, 40]]],
        "walls": [{"from": [20, 0], "to": [20, 40], "openings": [
            {"kind": "door", "along": 20, "width": 3, "height": 8},
            {"kind": "door", "along": 35, "width": 8, "height": 8}]}]}"#,
    );
    let round = |way: &[[f64; 3]]| way.iter().any(|p| p[2] > 30.0);
    let way = nav_way(&m, 10.0, 20.0, 30.0, 20.0, 0.5);
    assert!(
        way.as_ref().is_some_and(|w| !round(w)),
        "a narrow walker goes round: {way:?}"
    );
    let way = nav_way(&m, 10.0, 20.0, 30.0, 20.0, 2.0).unwrap();
    assert!(round(&way), "a wide walker doesn't go round: {way:?}");
    nav_stays_on(&m, [10.0, 0.0, 20.0], &way);
    let way = nav_way(&m, 10.0, 20.0, 30.0, 20.0, 5.0);
    assert!(
        way.is_none(),
        "a walker too wide for both doors gets through: {way:?}"
    );
}

/// A walker too wide for the gap a wall leaves by the room's edge doesn't go through it, though no
/// edge crosses the gap to say how wide it is.
#[test]
fn way_fits_gaps() {
    let m = nav_floor_of(
        r#"{"id": "f", "height": 10, "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
        "walls": [{"from": [20, 3], "to": [20, 20], "thickness": 0.5}]}"#,
    );
    for p in &m.pieces {
        for l in &p.links {
            assert!(
                l.width >= 4.0,
                "a link {:.1} ft wide says how wide the gap is",
                l.width
            );
        }
    }
    assert!(
        nav_way(&m, 10.0, 10.0, 30.0, 10.0, 1.0).is_some(),
        "a walker that fits the gap doesn't get through"
    );
    let way = nav_way(&m, 10.0, 10.0, 30.0, 10.0, 2.0);
    assert!(way.is_none(), "a walker wider than the gap gets through: {way:?}");
}

/// The most times dungeon_ways times a way before calling it slow.
const NAV_TRIES: usize = 20;

/// Any two places in the Deep Halls that a person-sized walker can reach each other from are found,
/// each well inside a tick. One that takes too long is timed again, and only slow every time is it slow,
/// so a stall from other work on the machine doesn't count against it. Go picks the pairs with math/rand seeded 1041; these
/// come from a small generator of their own, as many and as spread.
#[test]
fn dungeon_ways() {
    let p = nav_dungeon();
    let m = p.mesh();
    let mut reached = Vec::new();
    for part in nav_parts(m, 3.0) {
        if part.len() > reached.len() {
            reached = part;
        }
    }
    let mut seed: u64 = 1041;
    let mut pick = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        reached[((seed >> 33) % reached.len() as u64) as usize]
    };
    let (mut slowest, mut total) = (Duration::ZERO, Duration::ZERO);
    const PAIRS: u32 = 300;
    for _ in 0..PAIRS {
        let (a, b) = (pick(), pick());
        let (from, to) = (m.pieces[a as usize].middle(), m.pieces[b as usize].middle());
        // Unoptimized builds run a few times slower than Go's.
        let most = Duration::from_millis(if cfg!(debug_assertions) { 250 } else { 50 });
        let mut way = None;
        let mut took = Duration::MAX;
        for _ in 0..NAV_TRIES {
            let start = Instant::now();
            way = m.way(a, b, from, to, 1.5, None);
            took = took.min(start.elapsed());
            if took <= most {
                break;
            }
        }
        slowest = slowest.max(took);
        total += took;
        assert!(way.is_some(), "no way from {from:?} to {to:?}");
        assert!(took <= most, "from {from:?} to {to:?} took {took:?}");
    }
    eprintln!("{PAIRS} ways, slowest {slowest:?}, {:?} each", total / PAIRS);
}
