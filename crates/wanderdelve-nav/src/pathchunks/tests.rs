//! Ported from the Go server's pathchunks_test.go.

use super::*;
use crate::ground::StrideGround;
use crate::pathcoarse::chunks_of;
use crate::pathing::{cell_of, key_of};
use crate::testing::*;

fn cell(at: [f64; 3]) -> PathPlace {
    PathPlace::Cell(key_of(at))
}

/// The component a place is in, or -1 where it's not one of the chunk's.
fn comp(c: &PathChunk, p: &PathPlace) -> i32 {
    c.component(p).unwrap_or(-1)
}

/// The components a component links to, by any mark.
fn links_to(c: &PathChunk, n: i32) -> Vec<u16> {
    c.links(n).iter().map(|l| l.to).collect()
}

/// A wall splits a chunk it crosses in two, unless there's a gap in it in the chunk itself.
#[test]
fn a_wall_splits_a_chunk() {
    let (west, east, north) = ([98.0, 50.0, 2.0], [110.0, 50.0, 2.0], [98.0, 50.0, 30.0]);
    let c = build_chunk(&sealed(), chunk_at(west[0], west[2]));
    let (w, e, n) = (
        comp(&c, &cell(west)),
        comp(&c, &cell(east)),
        comp(&c, &cell(north)),
    );
    assert!(w >= 0 && e >= 0 && n >= 0, "places missing: {w} {e} {n}");
    assert!(w != e && w == n, "west {w}, east {e}, north of west {n}");
    let top = comp(&c, &cell([102.0, 300.0, 2.0]));
    assert!(
        top >= 0 && top != w && top != e,
        "the wall's top is {top}, west {w}, east {e}"
    );
    assert!(
        links_to(&c, top).contains(&(w as u16))
            && links_to(&c, top).contains(&(e as u16))
            && links_to(&c, w).is_empty()
            && links_to(&c, e).is_empty(),
        "links: off the wall's top {top} each way, and not back up from west {w} or east {e}"
    );
    let gap = build_chunk(&gapped(), chunk_at(98.0, 48.0));
    let (w, e) = (
        comp(&gap, &cell([98.0, 50.0, 48.0])),
        comp(&gap, &cell([110.0, 50.0, 48.0])),
    );
    assert!(w >= 0 && w == e, "through the gap, west {w} and east {e}");
}

/// A chunk's exits go from its components to the places round it.
#[test]
fn a_chunks_exits() {
    let c = build_chunk(&sealed(), chunk_at(98.0, 2.0));
    let w = comp(&c, &cell([98.0, 50.0, 2.0]));
    let mut westward = false;
    for e in c.outs() {
        assert_ne!(
            chunk_at(e.at[0], e.at[2]),
            c.key,
            "an exit to {:?}, in the chunk",
            e.at
        );
        assert_eq!(
            c.component(&e.to),
            None,
            "an exit to {:?}, one of the chunk's places",
            e.to
        );
        westward = westward || e.from == w && e.to == cell([94.0, 50.0, 2.0]);
    }
    assert!(westward, "no exit west from the west side");
}

/// A cave's floor and the ground over it are apart, and the cave's floor is the pieces of its mesh.
#[test]
fn a_cave_under_the_ground_is_apart() {
    let g = mesh_world();
    let floor = [550.0, -20.06, 430.0];
    let m = meshes_of(&g);
    let spot = m.spot(floor).expect("no piece on the cave's floor");
    // the chunk the piece is in, by its middle, and the ground over its middle
    let mid = m.g.unwrap().mesh_middle(spot).unwrap();
    let c = build_chunk(&g, chunk_at(mid[0], mid[2]));
    let cave = c.component(&PathPlace::Piece(spot));
    let ground = c.component(&cell(ground_at(
        &g,
        cell_middle(cell_of(mid[0])),
        cell_middle(cell_of(mid[2])),
    )));
    assert!(
        cave.is_some() && ground.is_some() && cave != ground,
        "the cave's floor is {cave:?}, the ground {ground:?}"
    );
    // the cell under the piece's middle, at the floor's level, stands for the piece, so a step from
    // another chunk that lands there finds the cave
    let under = c.component(&cell(mid));
    assert_eq!(under, cave, "the cell under the cave's floor");
}

/// Cells' chunks round down, as Go's floorDiv does.
#[test]
fn floor_div() {
    for (a, want) in [(7, 0), (8, 1), (-1, -1), (-8, -1), (-9, -2)] {
        let k = PathKey {
            x: a,
            ..Default::default()
        };
        assert_eq!(cell_chunk(k).x, want, "{a} / 8");
    }
}

/// The ground outside a structure's entrance is one of the places of the chunk it's in, apart from
/// the ground round it, since only walkers that fit the entrance step there, by links both ways that
/// let them; and the cells the structure covers aren't its places.
#[test]
fn an_entrance_is_a_chunks_place() {
    let g = StrideGround {
        ground: hall_world(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let c = build_chunk(&g, chunk_at(439.0, 448.0));
    let door = c
        .places()
        .filter_map(|(p, _)| match p {
            PathPlace::Door(e) => Some(e),
            _ => None,
        })
        .last()
        .expect("no entrance in the chunk");
    assert_eq!(chunk_at(door.outside[0], door.outside[2]), c.key);
    let ground = c.component(&cell(ground_at(
        &g,
        cell_middle(cell_of(430.0)),
        cell_middle(cell_of(450.0)),
    )));
    let at = comp(&c, &PathPlace::Door(door.clone()));
    let Some(ground) = ground else {
        panic!("no ground west of the entrance")
    };
    assert!(
        at >= 0 && ground != at,
        "outside the entrance is {at}, the ground west of it {ground}"
    );
    let fits = PathWalker {
        stride: 3.0,
        radius: door.width / 2.0,
    };
    let wide = PathWalker {
        stride: 3.0,
        radius: door.width / 2.0 + 0.5,
    };
    for (from, to) in [(ground, at), (at, ground)] {
        let mut lets = false;
        for l in c.links(from) {
            if l.to as i32 == to {
                lets = l.mark.lets(fits);
                assert!(
                    !l.mark.lets(wide),
                    "from {from} to {to} lets a walker wider than the entrance"
                );
            }
        }
        assert!(
            lets,
            "from {from} to {to} doesn't let a walker that fits the entrance"
        );
    }
    for (p, _) in c.places() {
        if let PathPlace::Cell(k) = p {
            let (x, z) = (cell_middle(k.x), cell_middle(k.z));
            assert!(
                !(x > 440.0 && z > 440.0 && x < 480.0 && z < 460.0),
                "a place {k:?} in the hall"
            );
        }
    }
}

/// Each of a chunk's places is in the component it's listed with, and a cell outside the chunk isn't
/// one of its places.
#[test]
fn a_chunks_places() {
    let g = StrideGround {
        ground: hall_world(),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    };
    let c = build_chunk(&g, chunk_at(439.0, 448.0));
    let (mut cells, mut doors) = (0, 0);
    for (p, n) in c.places() {
        match p {
            PathPlace::Cell(_) => cells += 1,
            PathPlace::Door(_) => doors += 1,
            PathPlace::Piece(_) => {}
        }
        assert_eq!(c.component(&p), Some(n), "{p:?} is listed in {n}");
    }
    assert!(
        cells > 0 && doors > 0,
        "places of each kind: {cells} cells, {doors} entrances"
    );
    let outside = PathKey {
        x: c.key.x * PATH_CHUNK_CELLS - 1,
        z: c.key.z * PATH_CHUNK_CELLS,
        ..Default::default()
    };
    assert_eq!(
        c.component(&PathPlace::Cell(outside)),
        None,
        "a cell outside the chunk"
    );
}

/// The components a walker gets to from n by a chunk's links.
fn reached_by(c: &PathChunk, n: i32, w: PathWalker) -> HashSet<i32> {
    let (mut seen, mut open) = (HashSet::from([n]), vec![n]);
    while let Some(at) = open.pop() {
        for l in c.links(at) {
            if l.mark.lets(w) && seen.insert(l.to as i32) {
                open.push(l.to as i32);
            }
        }
    }
    seen
}

/// Across a ditch only a long stride crosses, a chunk's ground on each side is apart, linked by a
/// step marked for long strides only.
#[test]
fn a_ditch_is_crossed_by_a_marked_link() {
    let c = build_chunk(&ditched(), chunk_at(98.0, 0.0));
    let (west, east) = (
        comp(&c, &cell([98.0, 50.0, 2.0])),
        comp(&c, &cell([106.0, 50.0, 2.0])),
    );
    assert!(
        west >= 0 && east >= 0 && west != east,
        "west of the ditch {west}, east {east}"
    );
    let long = PathWalker {
        stride: 10.0,
        radius: 0.0,
    };
    assert!(
        reached_by(&c, west, long).contains(&east),
        "a long stride doesn't get across"
    );
    let short = PathWalker {
        stride: 2.0,
        radius: 0.0,
    };
    assert!(
        !reached_by(&c, west, short).contains(&east),
        "a short stride gets across"
    );
}

/// A mark lets the walkers with a stride over its own and a radius within its width, and a walker
/// bigger than the chunks tell about gets no look over them.
#[test]
fn step_marks() {
    let m = StepMark {
        over: 3,
        wide: wide_mark(1.5),
    };
    for (stride, radius, lets) in [(3.5, 1.5, true), (3.0, 1.0, false), (12.0, 1.6, false)] {
        assert_eq!(
            m.lets(PathWalker { stride, radius }),
            lets,
            "{m:?} lets {stride}, {radius}"
        );
    }
    let any = StepMark {
        over: 0,
        wide: wide_mark(f64::INFINITY),
    };
    assert!(
        any.free()
            && any.lets(PathWalker {
                stride: 12.0,
                radius: 100.0
            })
    );
    assert!(!m.free());
    assert!(
        !StepMark {
            over: 0,
            wide: wide_mark(PATH_RADIUS_MOST - 1.0)
        }
        .free()
    );
    let mut marks = Vec::new();
    add_mark(&mut marks, m);
    add_mark(
        &mut marks,
        StepMark {
            over: 4,
            wide: wide_mark(1.0),
        },
    );
    assert_eq!(marks.len(), 1, "a covered mark was added: {marks:?}");
    add_mark(
        &mut marks,
        StepMark {
            over: 1,
            wide: wide_mark(1.0),
        },
    );
    assert_eq!(marks.len(), 2, "a mark neither covers: {marks:?}");
    let both = StepMark {
        over: 1,
        wide: wide_mark(2.0),
    };
    add_mark(&mut marks, both);
    assert_eq!(marks, vec![both], "a mark covering both");
    let w = hall_world();
    let walker = |stride, radius| StrideGround {
        ground: &w,
        stride,
        radius,
        mob: false,
    };
    assert!(
        chunks_of(&walker(13.0, 1.0)).0.is_none(),
        "chunks for a stride longer than they tell about"
    );
    assert!(
        chunks_of(&walker(3.0, 7.0)).0.is_none(),
        "chunks for a walker wider than they tell about"
    );
    assert!(
        chunks_of(&walker(3.0, 1.5)).0.is_some(),
        "no chunks for a person-sized walker"
    );
}
