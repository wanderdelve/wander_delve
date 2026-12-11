//! The ground of the Go server's fixture world (game-server/internal/worlds/testdata/world, written
//! by world.mjs with the client's own code), against what /create finds on it (expected.json).

use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use wanderdelve_ground::{Blocking, EMPTY_FT, Footprint, Ground, TILE_FT, Thing};
use wanderdelve_world::files::Files;

fn testdata() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn ground() -> Ground {
    // The fixture world places the stock objects, standing as their built-in kinds have them.
    wanderdelve_ground::world_files::use_kinds(&wanderdelve_ground::STOCK_KINDS);
    Ground::new(Arc::new(Files::open(&testdata().join("world")).unwrap()), "main")
}

#[derive(Deserialize)]
struct Expected {
    ground: Vec<GroundPoint>,
    mouths: Vec<MouthPoint>,
    footholds: Vec<FootholdPoint>,
    fills: Vec<Fill>,
    stands: Vec<StandPoint>,
    #[serde(rename = "stepFt")]
    step_ft: f64,
    #[serde(rename = "caveFloors")]
    cave_floors: Vec<CaveFloorPoint>,
    #[serde(rename = "bakeQueries")]
    bake_queries: std::collections::HashMap<String, BakeQueries>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaveFloorPoint {
    at: [f64; 2],
    floors: Vec<f64>,
    floor_slopes: Vec<f64>,
    open: bool,
    rock: Vec<RockPoint>,
}

#[derive(Deserialize)]
struct RockPoint {
    y: f64,
    solid: bool,
}

#[derive(Deserialize)]
struct BakeQueries {
    columns: Vec<BakeColumn>,
    clears: Vec<BakeClear>,
}

#[derive(Deserialize)]
struct BakeColumn {
    at: [f64; 2],
    spans: Vec<[Option<f64>; 2]>,
    floors: Vec<BakeFloor>,
}

#[derive(Deserialize)]
struct BakeFloor {
    height: f64,
    slope: f64,
}

#[derive(Deserialize)]
struct BakeClear {
    from: [f64; 3],
    to: [f64; 3],
    clear: bool,
}

#[derive(Deserialize)]
struct Fill {
    tile: [i64; 2],
    things: Vec<FillThing>,
}

#[derive(Deserialize)]
struct FillThing {
    #[serde(rename = "type")]
    kind: String,
    x: f64,
    z: f64,
    yaw: f64,
    footprint: Footprint,
    height: f64,
    y: f64,
}

#[derive(Deserialize)]
struct StandPoint {
    at: [f64; 2],
    feet: f64,
    stands: Option<f64>,
    swimming: bool,
}

#[derive(Deserialize)]
struct FootholdPoint {
    at: [f64; 2],
    footholds: Vec<f64>,
}

#[derive(Deserialize)]
struct GroundPoint {
    at: [f64; 2],
    ground: Option<f64>,
    slope: Option<f64>,
    water: Option<f64>,
}

#[derive(Deserialize)]
struct MouthPoint {
    at: [f64; 2],
    inside: bool,
}

fn expected() -> Expected {
    serde_json::from_str(&std::fs::read_to_string(testdata().join("expected.json")).unwrap()).unwrap()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn ground_matches_create() {
    let g = ground();
    let e = expected();
    assert!(!e.ground.is_empty());
    for p in e.ground {
        let s = g.at(p.at[0], p.at[1]).unwrap();
        let want = p.ground.unwrap_or(EMPTY_FT);
        if let Some(slope) = p.slope {
            assert!(near(s.steep, slope), "{:?}: slope {} want {slope}", p.at, s.steep);
        }
        assert!(
            near(s.ground, want),
            "{:?}: ground {} want {want}",
            p.at,
            s.ground
        );
        match p.water {
            None => assert!(s.water.is_nan(), "{:?}: water {}", p.at, s.water),
            Some(w) => assert_eq!(s.water, w, "{:?}", p.at),
        }
    }
}

#[test]
fn leaves_out_mouths_as_create_does() {
    let g = ground();
    let e = expected();
    assert!(!e.mouths.is_empty());
    for p in e.mouths {
        assert_eq!(g.in_mouth(p.at[0], p.at[1]).unwrap(), p.inside, "{:?}", p.at);
    }
}

#[test]
fn finds_slab_footholds_as_create_does() {
    let g = ground();
    let e = expected();
    assert!(!e.footholds.is_empty());
    for p in e.footholds {
        let mut got = g.at(p.at[0], p.at[1]).unwrap().footholds;
        let mut want = p.footholds;
        got.sort_by(f64::total_cmp);
        want.sort_by(f64::total_cmp);
        assert_eq!(got.len(), want.len(), "{:?}: {got:?} want {want:?}", p.at);
        for (g, w) in got.iter().zip(&want) {
            assert!(near(*g, *w), "{:?}: {got:?} want {want:?}", p.at);
        }
    }
}

/// testdata/world.mjs's heightAt.
fn height_at_fixture(x: f64, z: f64) -> f64 {
    let mut h = 20.0 + 15.0 * (x / 180.0).sin() + 10.0 * (z / 140.0).cos();
    if x > 600.0 {
        h += ((x - 600.0) * 3.0).min(60.0);
    }
    let d = (x - 300.0).hypot(z - 300.0);
    if d < 110.0 {
        h -= 25.0 * (1.0 - d / 110.0);
    }
    (h * 4.0 + 0.5).floor() / 4.0 // as JavaScript rounds
}

#[test]
fn stops_moves_into_slabs() {
    let g = ground();
    let floor = height_at_fixture(100.0, 500.0) + 1.0;
    for (name, from, to, want) in [
        (
            "through the wall",
            [104.0, floor, 502.0],
            [104.0, floor, 496.0],
            Some("a slab"),
        ),
        (
            "through the doorway",
            [112.0, floor, 502.0],
            [112.0, floor, 496.0],
            None,
        ),
        (
            "across the floor",
            [102.0, floor, 502.0],
            [108.0, floor, 508.0],
            None,
        ),
        (
            "out of a wall it's in",
            [104.0, floor, 499.5],
            [104.0, floor, 502.0],
            None,
        ),
    ] {
        assert_eq!(g.enters(from, to).unwrap().as_deref(), want, "{name}");
    }
}

#[test]
fn ground_is_the_same_each_time_and_from_many_threads() {
    let g = Arc::new(ground());
    let first = g.at(300.0, 300.0).unwrap();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let g = g.clone();
            std::thread::spawn(move || g.at(300.0, 300.0).unwrap())
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap().ground, first.ground);
    }
}

#[test]
fn placements_stand_as_in_create() {
    let g = ground();
    let e = expected();
    assert!(!e.fills.is_empty());
    let key =
        |kind: &str, x: f64, z: f64| format!("{kind}@{},{}", (x * 1000.0).round(), (z * 1000.0).round());
    for f in e.fills {
        let got = g.things_in_tile(f.tile[0], f.tile[1]).unwrap();
        assert_eq!(got.len(), f.things.len(), "tile {:?}", f.tile);
        for want in f.things {
            let th = got
                .iter()
                .find(|t| key(&t.kind, t.x, t.z) == key(&want.kind, want.x, want.z))
                .unwrap_or_else(|| panic!("tile {:?}: no {} at {}, {}", f.tile, want.kind, want.x, want.z));
            assert!(
                near(th.yaw, want.yaw)
                    && near(th.footprint.reach(), want.footprint.reach())
                    && near(th.height, want.height),
                "tile {:?}: {} at {}, {} is {th:?}",
                f.tile,
                want.kind,
                want.x,
                want.z
            );
            // Where its footprint reaches past the world's edge, create counts the ground there as
            // 0, and we leave it out, so it stands higher.
            let off_edge = (0..8).any(|k| {
                let a = f64::from(k) * std::f64::consts::PI / 4.0;
                let r = th.footprint.seat_reach();
                g.height_at(th.x + a.cos() * r, th.z + a.sin() * r)
                    .unwrap()
                    .is_none()
            });
            assert!(
                near(th.bottom, want.y) || (off_edge && th.bottom > want.y),
                "tile {:?}: {} stands at {}, want {}",
                f.tile,
                want.kind,
                th.bottom,
                want.y
            );
        }
    }
}

#[test]
fn stands_where_plays_walker_stands() {
    let g = ground();
    let e = expected();
    assert!(!e.stands.is_empty());
    let mut wrong = Vec::new();
    for p in e.stands {
        let got = g.at(p.at[0], p.at[1]).unwrap().stand(p.feet, e.step_ft);
        match (p.stands, got) {
            (None, None) => {}
            (Some(want), Some(s)) if near(s.at, want) && s.swimming == p.swimming => {}
            (want, got) => wrong.push(format!(
                "{:?}, feet {}: stands {got:?}, want {want:?}",
                p.at, p.feet
            )),
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn stands_on_objects() {
    let g = ground();
    let shed = g.height_at(200.0, 600.0).unwrap().unwrap();
    let s = g.at(200.0, 600.0).unwrap();
    assert!(
        s.footholds.iter().any(|y| (y - (shed + 3.0)).abs() < 0.5),
        "footholds over the shed at {shed}: {:?}",
        s.footholds
    );
    let at = s.stand(shed + 3.5, 2.5).expect("stands").at;
    assert!((at - (shed + 3.0)).abs() <= 0.5, "stands at {at}");
}

/// A tree in the fixture away from other things.
fn first_tree(g: &Ground) -> Thing {
    for tz in 0..=2 {
        for tx in 0..=2 {
            let things = g.things_in_tile(tx, tz).unwrap();
            let alone = |th: &Thing| {
                !things.iter().any(|o| {
                    (o.x != th.x || o.z != th.z) && (o.x - th.x).abs() < 14.0 && (o.z - th.z).abs() < 14.0
                })
            };
            if let Some(th) = things.iter().find(|th| th.kind == "built:b09i95cn" && alone(th)) {
                return th.clone();
            }
        }
    }
    panic!("no tree on its own")
}

#[test]
fn stops_moves_into_things() {
    let g = ground();
    let tree = first_tree(&g);
    let y = g.height_at(tree.x, tree.z).unwrap().unwrap();
    let away = tree.footprint.circle + 4.0;
    let shed = g.height_at(200.0, 600.0).unwrap().unwrap();
    let side = tree.z + tree.footprint.circle + 1.0;
    let over = y + tree.height + 1.0;
    for (name, from, to, want) in [
        (
            "through a tree",
            [tree.x - away, y, tree.z],
            [tree.x + away, y, tree.z],
            Some(format!("a {}", tree.kind)),
        ),
        (
            "past a tree",
            [tree.x - away, y, side],
            [tree.x + away, y, side],
            None,
        ),
        (
            "over a tree, on a bridge above its top",
            [tree.x - away, over, tree.z],
            [tree.x + away, over, tree.z],
            None,
        ),
        (
            "through a shed",
            [196.0, shed, 600.0],
            [204.0, shed, 600.0],
            Some("a built:shed0001".into()),
        ),
        (
            "over a shed",
            [196.0, shed + 10.0, 600.0],
            [204.0, shed + 10.0, 600.0],
            None,
        ),
    ] {
        assert_eq!(g.enters(from, to).unwrap(), want, "{name}");
    }
}

/// A tree's low-blocking: its trunk stands in the way only within 6 ft of the ground under it.
#[test]
fn low_blocking_trees() {
    let g = ground();
    let tree = first_tree(&g);
    assert!(
        tree.blocking == Blocking::Low && tree.seated && tree.ceiling >= tree.bottom + 6.0,
        "tree: {:?}, seated {}, ceiling {} over bottom {}",
        tree.blocking,
        tree.seated,
        tree.ceiling,
        tree.bottom
    );
    let across = |y: f64| {
        g.enters([tree.x - 4.0, y, tree.z], [tree.x + 4.0, y, tree.z])
            .unwrap()
    };
    assert_eq!(
        across(tree.bottom),
        Some(format!("a {}", tree.kind)),
        "at its foot"
    );
    assert_eq!(across(tree.ceiling + 1.0), None, "over its ceiling");
}

#[test]
fn finds_cave_floors_and_rock_as_create_does() {
    let g = ground();
    let e = expected();
    assert!(!e.cave_floors.is_empty(), "the fixture has no caves");
    for p in e.cave_floors {
        let s = g.at(p.at[0], p.at[1]).unwrap();
        assert_eq!(
            (s.floors.len(), s.open),
            (p.floors.len(), p.open),
            "{:?}: floors {:?}",
            p.at,
            s.floors
        );
        for k in 0..s.floors.len() {
            assert!(
                near(s.floors[k], p.floors[k]),
                "{:?}: floors {:?}, want {:?}",
                p.at,
                s.floors,
                p.floors
            );
            assert!(
                near(s.floor_slopes[k], p.floor_slopes[k]),
                "{:?}: slopes {:?}",
                p.at,
                s.floor_slopes
            );
        }
        for r in p.rock {
            let got = g.in_cave_rock(p.at[0], r.y, p.at[1], s.ground).unwrap();
            assert_eq!(got, r.solid, "{:?}: in rock at {}", p.at, r.y);
        }
    }
}

#[test]
fn stops_moves_into_cave_rock() {
    let g = ground();
    let rock = Some(wanderdelve_ground::CAVE_ROCK.to_string());
    for (name, from, to, want) in [
        (
            "across the domed cave",
            [545.0, -20.0, 425.0],
            [555.0, -20.0, 435.0],
            None,
        ),
        (
            "out through its wall",
            [550.0, -20.0, 450.0],
            [550.0, -20.0, 470.0],
            rock.clone(),
        ),
        ("down the tunnel", [535.0, 4.7, 325.0], [540.0, -3.8, 350.0], None),
        (
            "in through the mouth",
            [530.0, 17.5, 296.0],
            [531.3, 12.1, 301.7],
            None,
        ),
        (
            "out of rock it's in",
            [550.0, -20.0, 470.0],
            [550.0, -20.0, 450.0],
            None,
        ),
        (
            "over the ground",
            [520.0, 14.0, 460.0],
            [530.0, 14.0, 470.0],
            None,
        ),
        (
            "over a rise the straight line cuts under",
            [132.0, 18.25, 530.0],
            [144.0, 22.75, 530.0],
            None,
        ),
        (
            "down into the ground",
            [520.0, 14.0, 460.0],
            [530.0, 0.0, 470.0],
            rock.clone(),
        ),
    ] {
        assert_eq!(g.enters(from, to).unwrap(), want, "{name}");
    }
}

/// Columns, floors and lines of sight through each bake, as the client's caveBakeIndex.js finds
/// them.
#[test]
fn bakes_answer_as_the_client_does() {
    let g = ground();
    let (mut air, mut blocked) = (0, 0);
    for (net, q) in expected().bake_queries {
        let b = g
            .cave_bake_of(&net)
            .unwrap()
            .unwrap_or_else(|| panic!("{net} has no bake"));
        for c in q.columns {
            let spans = b.column(c.at[0], c.at[1]);
            assert_eq!(spans.len(), c.spans.len(), "{net} at {:?}", c.at);
            for (s, want) in spans.iter().zip(&c.spans) {
                assert!(
                    near(s.floor, want[0].unwrap()),
                    "{net} at {:?}: {s:?} want {want:?}",
                    c.at
                );
                match want[1] {
                    None => assert!(s.ceiling.is_infinite(), "{net} at {:?}: {s:?}", c.at),
                    Some(top) => assert!(near(s.ceiling, top), "{net} at {:?}: {s:?} want {want:?}", c.at),
                }
            }
            air += spans.len();
            let floors = b.floors_at(c.at[0], c.at[1]);
            assert_eq!(floors.len(), c.floors.len(), "{net} at {:?}", c.at);
            for (f, want) in floors.iter().zip(&c.floors) {
                assert!(
                    near(f.height, want.height) && near(f.slope, want.slope),
                    "{net} at {:?}: {f:?}",
                    c.at
                );
            }
        }
        for c in q.clears {
            assert_eq!(
                b.clear(c.from, c.to),
                c.clear,
                "{net} from {:?} to {:?}",
                c.from,
                c.to
            );
            blocked += usize::from(!c.clear);
        }
    }
    assert!(
        air >= 50 && blocked >= 50,
        "only {air} spans and {blocked} blocked lines"
    );
}

#[test]
fn draws_the_cells_a_mouth_reaches_in_pieces_round_its_hole() {
    let g = ground();
    let tile = g.drawn_tile(1, 0).unwrap().unwrap();
    let mouth = tile.mouth.expect("the tunnel's mouth reaches tile 1, 0");
    assert!(!mouth.cells.is_empty());
    assert_eq!(mouth.corners.len() % 3, 0);
    let (x0, z0) = (TILE_FT, 0.0);
    for t in mouth.corners.chunks(3) {
        let (x, z) = (
            x0 + f64::from(t[0][0] + t[1][0] + t[2][0]) / 3.0,
            z0 + f64::from(t[0][2] + t[1][2] + t[2][2]) / 3.0,
        );
        assert!(!g.in_mouth(x, z).unwrap(), "a piece at {x}, {z} is in the mouth");
        let cell = (((z - z0) / 8.0) as usize) * 64 + ((x - x0) / 8.0) as usize;
        assert!(
            mouth.cells.contains(&cell),
            "a piece at {x}, {z} is out of the cells"
        );
        // On the ground there, as walking finds it.
        let y = f64::from(t[0][1] + t[1][1] + t[2][1]) / 3.0;
        assert!(
            (g.height_at(x, z).unwrap().unwrap() - y).abs() < 1e-3,
            "at {x}, {z}"
        );
    }
    assert!(g.drawn_tile(0, 1).unwrap().unwrap().mouth.is_none());
}

/// A tree whose footprint reaches past the world's edge stands on the ground there is, not on the
/// nothing past it.
#[test]
fn trees_on_the_worlds_edge_stand_on_its_ground() {
    let g = ground();
    let tree = g
        .things_in_tile(0, 0)
        .unwrap()
        .into_iter()
        .find(|t| (t.x - 312.5).abs() < 0.1 && (t.z - 4.5).abs() < 0.1)
        .expect("the fixture's tree by the edge");
    let under = g.height_at(tree.x, tree.z).unwrap().unwrap();
    assert!(
        (tree.bottom - under).abs() < 1.0,
        "stands at {} on ground at {under}",
        tree.bottom
    );
}
