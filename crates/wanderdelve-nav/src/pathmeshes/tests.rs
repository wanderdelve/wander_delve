//! Ported from the Go server's pathmeshes_test.go.

use std::collections::HashSet;

use serde_json::json;
use wanderdelve_ground::{Error, Ground, MeshEntry, MeshPiece, MeshStep, Result, Sample};

use super::*;
use crate::ground::{Keeper, KeptGround, StrideGround, StructureGround};
use crate::pathing::{PATH_FAR_FT, find_path, same_level};
use crate::testing::*;

fn stride<G: NavGround>(ground: G, stride: f64, radius: f64, mob: bool) -> StrideGround<G> {
    StrideGround {
        ground,
        stride,
        radius,
        mob,
    }
}

#[test]
fn a_path_gets_onto_a_deck_by_slabs() {
    let g = mesh_world();
    for from in [ground_at(&g, 90.0, 511.0), ground_at(&g, 115.0, 470.0)] {
        let path = find_path(&g, from, DECK_TOP, 0.0, PATH_FAR_FT).unwrap_or_default();
        assert_eq!(path.last(), Some(&DECK_TOP), "from {from:?}, got {path:?}");
        walkable(&g, from, &path);
    }
}

#[test]
fn a_path_steps_off_a_deck() {
    let g = mesh_world();
    let to = ground_at(&g, 115.0, 470.0);
    let path = find_path(&g, DECK_TOP, to, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&to), "got {path:?}");
    walkable(&g, DECK_TOP, &path);
}

#[test]
fn a_path_goes_down_a_cave() {
    let g = mesh_world();
    let (from, to) = ([530.0, 9.46, 300.0], [550.0, -20.06, 430.0]);
    let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&to), "got {path:?}");
    walkable(&g, from, &path);
}

#[test]
fn path_meshes_of_ground() {
    let g = mesh_world();
    let kept = KeptGround {
        ground: &g.ground,
        aquatic: false,
    };
    assert!(meshes_of(&kept).g.is_some(), "no meshes under kept ground");
    let gapped = gapped();
    let none = meshes_of(&gapped);
    assert!(none.g.is_none(), "meshes on ground without any");
    assert_eq!(none.spot(DECK_TOP), None, "a spot with no meshes");
    let m = meshes_of(&g);
    assert_eq!(
        m.spot([115.0, 21.0, 515.0]),
        None,
        "on the deck from over a foot above it"
    );
    assert_eq!(m.spot([60.0, 19.0, 470.0]), None, "on a piece off the deck");
    assert!(m.key(DECK_TOP).piece != 0, "the deck's top isn't a piece");
    assert_eq!(m.key(DECK_TOP), m.key(DECK_TOP));
}

fn node(at: [f64; 3], from: Option<usize>, across: Option<[[f64; 3]; 2]>) -> PathNode {
    PathNode {
        at,
        from,
        across,
        ..Default::default()
    }
}

/// A trail's run of pieces is pulled round the end of the stretch it bends round, to where the run
/// ends, or on to the end of the way where that's on its last piece.
#[test]
fn path_meshes_trail() {
    let nodes = vec![
        node([0.0, 0.0, 10.0], None, None),
        node(
            [10.0, 0.0, 1.0],
            Some(0),
            Some([[10.0, 0.0, 0.0], [10.0, 0.0, 2.0]]),
        ),
        node(
            [20.0, 0.0, 10.0],
            Some(1),
            Some([[20.0, 0.0, 0.0], [20.0, 0.0, 20.0]]),
        ),
        node([30.0, 0.0, 10.0], Some(2), None),
    ];
    let (wide, off) = (2, 3);
    let corner = [10.0, 0.0, 2.0 - PATH_MESH_INSET_FT];
    let got = trail(&nodes, off, None);
    assert!(
        same_way(&got, &[corner, nodes[wide].at, nodes[off].at]),
        "off the pieces, got {got:?}"
    );
    let to = [25.0, 0.0, 10.0];
    let got = trail(&nodes, wide, Some(to));
    assert!(same_way(&got, &[corner, to]), "on to the end, got {got:?}");
    let got = trail(&nodes, off, Some(to));
    assert!(
        same_way(&got, &[corner, nodes[wide].at, nodes[off].at, to]),
        "on to the end off the pieces, got {got:?}"
    );
}

/// The cane world's ground, a mine's tunnels copied from a world built in /create and resampled to 4
/// ft voxels, winding and dropping through rock from its mouth at (-326, 353, 3330), as a
/// person-sized mob walks it.
pub(crate) fn mine_world() -> StrideGround<TestWorld> {
    stride(testdata_world("cane", |_| {}), 3.0, 1.5, true)
}

/// A random number generator that's the same each time (splitmix64), for spots to try.
struct Rand(u64);

impl Rand {
    fn float(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// n places on the mine's floors, the same each time, and the pieces they're on.
pub(crate) fn mine_spots(g: &StrideGround<TestWorld>, n: usize) -> (Vec<[f64; 3]>, Vec<MeshSpot>) {
    let w = &g.ground.ground;
    let mut r = Rand(12);
    let (mut spots, mut pieces) = (Vec::new(), Vec::new());
    while spots.len() < n {
        let (x, y, z) = (
            -510.0 + r.float() * 310.0,
            270.0 + r.float() * 80.0,
            2920.0 + r.float() * 420.0,
        );
        let Some(s) = w.mesh_at(x, y, z).unwrap() else {
            continue;
        };
        let floor = w.mesh_floor(s, x, z).unwrap();
        let at = w.at(x, z).unwrap();
        if (crate::moves::standing_on(&g.ground, &at, floor) - floor).abs() > 1e-6 {
            continue; // just past a piece's edge, which it holds, but off the floor someone stands on
        }
        spots.push([x, floor, z]);
        pieces.push(s);
    }
    (spots, pieces)
}

/// The pieces the mesh's links lead to from a piece, one way, as some only go down.
fn mesh_reach(g: &Ground, from: MeshSpot) -> HashSet<MeshSpot> {
    let (mut seen, mut todo) = (HashSet::from([from]), vec![from]);
    while let Some(at) = todo.pop() {
        for s in g.mesh_steps(at).unwrap() {
            if !s.off && seen.insert(s.to) {
                todo.push(s.to);
            }
        }
    }
    seen
}

/// Between places on a mine's floors, a search finds a way wherever the mesh leads, within a mob's
/// reach, and it's a way to walk.
#[test]
fn paths_through_a_mine() {
    let g = mine_world();
    let (spots, pieces) = mine_spots(&g, 16);
    let mut ways = 0;
    for (i, &from) in spots.iter().enumerate() {
        let reach = mesh_reach(&g.ground.ground, pieces[i]);
        for (j, &to) in spots.iter().enumerate() {
            if i == j || !reach.contains(&pieces[j]) || horizontal(from, to) > PATH_FAR_FT {
                continue;
            }
            let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
            assert_eq!(path.last(), Some(&to), "no way from {from:?} to {to:?}");
            walkable(&g, from, &path);
            ways += 1;
        }
    }
    assert!(ways >= 50, "only {ways} ways");
}

/// A walker steps down a riser in the mine's floor, 3.6 ft as baked, though the straight line down it
/// cuts the ledge's rock: it walks on to the edge and drops.
#[test]
fn a_walk_steps_down_a_cave_riser() {
    let g = mine_world();
    let ledge = [-349.96202857523406, 284.0, 2949.698243988674];
    let below = [-347.6251799265792, 280.39525375851315, 2949.630167533012];
    assert!(
        g.ground.ground.enters(ledge, below).unwrap().is_some(),
        "the line down the riser doesn't cut its rock, so this checks nothing"
    );
    let (end, ok, _) = walk_line(&g, ledge, below);
    assert!(ok, "stopped at {end:?}");
    assert!(!walk_line(&g, below, ledge).1, "up the riser");
}

/// Mesh ground that can't say where its pieces' open edges are.
struct EntriesFail<'a>(&'a Ground);

impl NavGround for EntriesFail<'_> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        NavGround::at(self.0, x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        NavGround::enters(self.0, a, b)
    }
    fn sees(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        NavGround::sees(self.0, a, b)
    }
    fn keeper(&self) -> Option<&dyn Keeper> {
        Some(self.0)
    }
    fn meshes(&self) -> Option<&dyn MeshGround> {
        Some(self)
    }
    fn structures(&self) -> Option<&dyn StructureGround> {
        Some(self.0)
    }
}

impl MeshGround for EntriesFail<'_> {
    fn mesh_at(&self, x: f64, y: f64, z: f64) -> Result<Option<MeshSpot>> {
        self.0.mesh_at(x, y, z)
    }
    fn mesh_floor(&self, s: MeshSpot, x: f64, z: f64) -> Result<f64> {
        self.0.mesh_floor(s, x, z)
    }
    fn mesh_steps(&self, s: MeshSpot) -> Result<Vec<MeshStep>> {
        self.0.mesh_steps(s)
    }
    fn mesh_entries(&self, _: f64, _: f64, _: f64, _: f64, _: f64) -> Result<Vec<MeshEntry>> {
        Err(Error::new("no"))
    }
    fn mesh_pieces(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>> {
        self.0.mesh_pieces(x0, z0, x1, z1)
    }
    fn mesh_pieces_over(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>> {
        self.0.mesh_pieces_over(x0, z0, x1, z1)
    }
    fn mesh_middle(&self, s: MeshSpot) -> Result<[f64; 3]> {
        self.0.mesh_middle(s)
    }
}

/// From a cell by the side of the ramp onto the deck, a search steps onto it, or onto nothing where
/// it can't say where the edges are.
#[test]
fn path_meshes_onto() {
    let g = mesh_world();
    let at = ground_at(&g, 132.0, 500.0);
    let by = Here {
        key: PathKey::default(),
        at,
        first: true,
    };
    let mut onto = Vec::new();
    meshes_of(&g).onto(by, &mut |k, _, _, _, _| onto.push(k));
    assert!(onto.first().is_some_and(|k| k.piece != 0), "onto {onto:?}");
    let mut onto = Vec::new();
    let failing = EntriesFail(&g.ground.ground);
    meshes_of(&failing).onto(by, &mut |k, _, _, _, _| onto.push(k));
    assert!(onto.is_empty(), "onto {onto:?}, without its edges");
    assert!(
        same_level(&g, 0.0, [-9000.0, 0.0, 9000.0]),
        "off the land isn't on any level"
    );
}

/// The plate world with a hall standing 6 ft over its ground at (300, 460), 40 ft east by 20 south,
/// split down the middle at x 320 by a wall with a door at its north end, its only door out on its
/// east side onto a deck, from which a ramp goes down east to the ground; and the hall's floor.
fn raised_hall_world() -> (StrideGround<TestWorld>, f64) {
    let top = ground_at(&mesh_world(), 300.0, 460.0)[1] + 6.0;
    const HALL: &str = r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
        "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
        "walls": [
            {"from": [0, 0], "to": [40, 0]},
            {"from": [40, 20], "to": [0, 20]},
            {"from": [0, 20], "to": [0, 0]},
            {"from": [40, 0], "to": [40, 20], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
            {"from": [20, 0], "to": [20, 20], "openings": [{"kind": "door", "along": 3, "width": 4, "height": 8}]}]}]}"#;
    let w = plate_world_with(|files| {
        edit_placed(files, |placed| {
            placed["structures"] = json!([{"id": "strc0001", "structure": "stru0001",
                "at": [300, top, 460], "turn": 0, "tiles": [[0, 0]]}]);
            let square = |w: f64| json!([[0, 0], [w, 0], [w, 15], [0, 15]]);
            let slabs = placed["slabs"].as_array_mut().unwrap();
            slabs.push(json!({"id": "slab0101", "at": [340, top, 465], "turn": [0, 0, 0], "outline": square(15.0), "thickness": 1, "surface": "floorboards"}));
            slabs.push(json!({"id": "slab0102", "at": [355, top, 465], "turn": [0, 0, -20], "outline": square(20.0), "thickness": 1, "surface": "stone"}));
        });
        files.insert("structures/stru0001.json".into(), HALL.as_bytes().to_vec());
    });
    (stride(w, 3.0, 1.5, false), top)
}

/// A search goes up a ramp onto a deck, into the hall the deck meets, and round its inner wall, and
/// back out the same way.
#[test]
fn a_path_goes_from_a_deck_into_a_structure() {
    let (g, top) = raised_hall_world();
    let (ground, west) = (ground_at(&g, 390.0, 472.0), [305.0, top, 476.0]);
    for (from, to) in [(ground, west), (west, ground)] {
        let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
        assert!(
            path.len() >= 2 && path.last() == Some(&to),
            "from {from:?} to {to:?}, got {path:?}"
        );
        walkable(&g, from, &path);
    }
}

/// The mesh world with a deck 6 ft over the ground at (340, 465) to (355, 480), and a ramp down from
/// its east edge at 60°, too steep for a character and not for a mob.
fn steep_deck_world() -> (TestWorld, f64) {
    let top = ground_at(&mesh_world(), 350.0, 472.0)[1] + 6.0;
    let w = plate_world_with(|files| {
        edit_placed(files, |placed| {
            let square = |w: f64| json!([[0, 0], [w, 0], [w, 15], [0, 15]]);
            let slabs = placed["slabs"].as_array_mut().unwrap();
            slabs.push(json!({"id": "slab0101", "at": [340, top, 465], "turn": [0, 0, 0], "outline": square(15.0), "thickness": 1, "surface": "floorboards"}));
            slabs.push(json!({"id": "slab0102", "at": [355, top, 465], "turn": [0, 0, -60], "outline": square(9.0), "thickness": 1, "surface": "stone"}));
        });
    });
    (w, top)
}

/// A mob's search goes up a ramp too steep for a character onto a deck, over the mesh's pieces and
/// links marked for mobs only, and a character's finds no way.
#[test]
fn only_a_mob_paths_up_a_steep_ramp() {
    let (g, top) = steep_deck_world();
    let (ground, deck) = (ground_at(&g, 375.0, 472.0), [345.0, top, 472.0]);
    let character = stride(&g, 3.0, 1.5, false);
    let path = find_path(&character, ground, deck, 0.0, PATH_FAR_FT);
    assert_eq!(path, None, "a character went");
    let mob = stride(&g, 3.0, 1.5, true);
    let path = find_path(&mob, ground, deck, 0.0, PATH_FAR_FT).unwrap_or_default();
    assert_eq!(path.last(), Some(&deck), "a mob went {path:?}");
    walkable(&mob, ground, &path);
}

/// From the deck, a mob's search goes on down the steep ramp's pieces, and a character's doesn't:
/// the mesh's steps onto them are marked for mobs only.
#[test]
fn a_character_skips_mob_only_steps() {
    let (g, top) = steep_deck_world();
    let deck = [354.0, top, 472.0];
    let pushed = |mob: bool| {
        let walker = stride(&g, 3.0, 1.5, mob);
        let m = meshes_of(&walker);
        let here = Here {
            key: m.key(deck),
            at: deck,
            first: true,
        };
        assert!(here.key.piece != 0, "not on the deck's mesh at {deck:?}");
        let mut pieces = 0;
        m.from(here, deck, PATH_FAR_FT, &mut |k, _, _, _, _| {
            if k.piece > 0 {
                pieces += 1;
            }
        });
        pieces
    };
    let (all, character) = (pushed(true), pushed(false));
    assert!(
        character < all,
        "a character goes on to {character} pieces, a mob {all}"
    );
}

/// The mine with blocks 4 ft across on a stretch of its floor flat for 16 ft east of `at`: one 3 ft
/// tall at `at`, one 6 ft tall against its east side, and a third 6 ft tall on its own 10 ft further
/// east; and `at`, as it found it, or None where the mine has no such stretch.
fn mine_blocks_world() -> Option<(TestWorld, [f64; 3])> {
    let plain = mine_world();
    let (spots, _) = mine_spots(&plain, 200);
    let at = spots.into_iter().find(|s| {
        let mut dx = -3.0;
        while dx <= 16.0 {
            let sample = plain.ground.ground.at(s[0] + dx, s[2]).unwrap();
            if !sample.floors.iter().any(|f| (f - s[1]).abs() < 0.4) {
                return false;
            }
            dx += 0.5;
        }
        true
    })?;
    let block = |kind: &str, x: f64| Object {
        y: Some(at[1]),
        ..Object::new(kind, x, at[2])
    };
    // the mine's network is at the continent's origin
    let objects = cave_objects(&[
        block("built:low00001", at[0] + 2.0),
        block("built:high0001", at[0] + 6.0),
        block("built:high0001", at[0] + 16.0),
    ]);
    let w = testdata_world("cane", |files| {
        files.insert(
            "places/continents/main/caves/cane.objects".into(),
            objects.into_bytes(),
        );
        add_kinds(
            files,
            &[
                ("built:low00001", block_kind(3.0)),
                ("built:high0001", block_kind(6.0)),
            ],
        );
    });
    Some((w, at))
}

/// In a cave, an object's faces join the plate's mesh as on the ground, over the cave's floor: a block
/// too high to step onto from the floor but by a lower one beside it, and not one on its own; and the
/// floor's pieces stop where the blocks stand.
#[test]
fn cave_objects_join_the_mesh() {
    let Some((w, at)) = mine_blocks_world() else {
        println!("no stretch of the mine's floor flat enough");
        return;
    };
    let g = &w.ground;
    let top = |x: f64| top_at(&w, x, at[2])[1];
    let on_mesh = |x: f64| {
        let y = top(x);
        let Ok(Some(s)) = g.mesh_at(x, y, at[2]) else {
            return false;
        };
        g.mesh_floor(s, x, at[2]).is_ok_and(|f| (f - y).abs() < 0.01)
    };
    assert!(on_mesh(at[0] + 6.0), "the high block's top isn't in the mesh");
    assert!(!on_mesh(at[0] + 16.0), "the lone block's top is in the mesh");
    assert!(
        !on_mesh(at[0] + 2.0),
        "the low block's top, a step up, is in the mesh"
    );
    let floor_on_mesh = |x: f64| {
        let Ok(Some(s)) = g.mesh_at(x, at[1], at[2]) else {
            return false;
        };
        g.mesh_floor(s, x, at[2]).is_ok_and(|f| (f - at[1]).abs() < 0.5)
    };
    for x in [at[0] + 2.0, at[0] + 6.0, at[0] + 16.0] {
        assert!(
            !floor_on_mesh(x),
            "the floor under the block at {x} is in the mesh"
        );
    }
    assert!(
        floor_on_mesh(at[0] + 11.0),
        "the floor between the blocks isn't in the mesh"
    );
}
