//! Leashes in an instanced Land, on its real ground: a boss chased up a slope, into a pond and
//! through a cave goes home and heals once it stands outside its leash, and not before.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_ground::Ground;
use wanderdelve_nav::horizontal;
use wanderdelve_source::caves::{Cave, Span, Voxels};
use wanderdelve_source::grid::Water;
use wanderdelve_source::testing::{self, FEN};
use wanderdelve_world::{Leash, World};

use crate::harness::{Fight, class_of, frost, goblin, placing};

const BOSS: i64 = -2;

/// Its ground at (x, z): 20 ft, rising east of x 200 one foot in two, with a pond's bed 8 ft down
/// from x 72 to 120 and z 264 to 312.
fn ground_at(x: f64, z: f64) -> f64 {
    if (72.0..=120.0).contains(&x) && (264.0..=312.0).contains(&z) {
        return 8.0;
    }
    20.0 + (x - 200.0).max(0.0) / 2.0
}

/// The pond's top.
const POND_FT: f64 = 16.0;

/// The cave's floor, a room from x 40 to 160 and z 40 to 100, 20 ft high, under the flat ground.
const CAVE_FT: f64 = -20.0;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// The test fen with nothing placed, its ground shaped as `ground_at` has it, its pond filled and
/// its cave dug: kept as long as it's played, with its ground.
struct Fen {
    _dir: Box<dyn std::any::Any>,
    ground: Arc<Ground>,
}

fn fen() -> Fen {
    let mut package = testing::fen_world();
    let land = package.lands.get_mut(FEN).unwrap();
    land.records = Default::default();
    for gz in 0..=50 {
        for gx in 0..=50 {
            let (x, z) = (gx as f64 * 8.0, gz as f64 * 8.0);
            assert!(land.ground.set_height(gx, gz, (ground_at(x, z) * 4.0) as i32));
        }
    }
    let pond = Water {
        kind: 3,
        level: (POND_FT * 4.0) as i32,
        wet: u64::MAX,
    };
    assert!(land.ground.set_water(1, 4, pond));
    let mut v = Voxels::empty([0, 0, 0], [40, CAVE_FT as i32, 40], [160, 0, 100]);
    let (w, d) = v.size();
    for k in 0..d {
        for i in 0..w {
            v.columns[k * w + i] = vec![Span {
                floor: 0,
                height: 5,
                open: false,
            }];
        }
    }
    let cave = Cave {
        decals: Vec::new(),
        regions: Vec::new(),
        voxels: v,
        objects: vec![],
    };
    land.caves.insert("den", cave).unwrap();
    land.records
        .insert("cave-networks", "den", map(json!({"slug": "den"})))
        .unwrap();
    let (dir, _, set) = testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let ground = Ground::of_dungeon(world.source.clone(), &world.dungeons[FEN]).unwrap();
    Fen {
        _dir: Box::new(dir),
        ground: Arc::new(ground),
    }
}

/// A boss placed at `home`, held by `leash`, fighting a player standing at `them` from the start,
/// half its health gone.
fn boss(fen: &Fen, home: [f64; 3], leash: Leash, them: [f64; 3]) -> (Fight, i64) {
    boss_placed(fen, home, them, |p| p.leash = Some(leash))
}

/// The boss, placed at `home` as `place` changes its placing, fighting a player at `them`.
fn boss_placed(
    fen: &Fen,
    home: [f64; 3],
    them: [f64; 3],
    place: impl FnOnce(&mut wanderdelve_world::Placed),
) -> (Fight, i64) {
    let mut f = Fight::new();
    f.cm.state.grounds.insert("main".to_string(), fen.ground.clone());
    let mut p = placing("boss", "gobl0001", home, 1);
    place(&mut p);
    f.cm.add_placed(BOSS, &p, Arc::new(goblin("gobl0001", "Boss", "hostile")), None);
    let id = f.enter(1, Some(class_of(frost())), 1);
    f.teleport(id, "main", them);
    let now = f.now();
    let half = f.cm.get(BOSS).unwrap().health / 2.0;
    f.cm.harm(Some(id), BOSS, half, &mut Default::default(), None, now);
    assert_eq!(f.mind(BOSS).mode, "fight");
    (f, id)
}

/// Where the boss was while it fought, and where it is once it's home and at peace, after up to a
/// minute.
struct Run {
    fought: Vec<[f64; 3]>,
    went: Vec<[f64; 3]>,
}

fn run(f: &mut Fight) -> Run {
    let (mut fought, mut went) = (Vec::new(), Vec::new());
    for _ in 0..1200 {
        f.pass(0.05);
        match f.mind(BOSS).mode.as_str() {
            "fight" => fought.push(f.at(BOSS)),
            "home" => went.push(f.at(BOSS)),
            _ if !went.is_empty() => break,
            _ => {}
        }
    }
    Run { fought, went }
}

/// The boss is home at `home`, at peace, with all its health.
fn healed_at_home(f: &Fight, home: [f64; 3]) {
    let u = f.cm.get(BOSS).unwrap();
    assert_eq!(f.mind(BOSS).mode, "", "it's still {:?}", f.mind(BOSS).mode);
    assert!(
        horizontal(u.body.at, home) < 2.0 && (u.body.at[1] - home[1]).abs() < 1.0,
        "it's at {:?}, not home at {home:?}",
        u.body.at
    );
    assert_eq!(u.health, u.max_health, "it didn't heal");
}

fn square(x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<[f64; 2]> {
    vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
}

#[test]
fn a_boss_chased_up_a_slope_goes_home_at_its_leashs_edge_and_heals() {
    let fen = fen();
    let home = [180.0, 20.0, 200.0];
    let leash = Leash {
        corners: square(140.0, 160.0, 240.0, 240.0),
        heights: None,
    };
    let (mut f, _) = boss(&fen, home, leash, [320.0, ground_at(320.0, 200.0), 200.0]);
    let r = run(&mut f);
    let furthest = r.fought.iter().map(|a| a[0]).fold(0.0, f64::max);
    assert!(
        (236.0..245.0).contains(&furthest),
        "it fought as far as x {furthest}, not up to its leash's edge at 240"
    );
    for at in r.fought.iter().chain(&r.went) {
        let on = ground_at(at[0], at[2]);
        assert!((at[1] - on).abs() < 1.5, "at {at:?} it's off the slope at {on}");
    }
    healed_at_home(&f, home);
}

#[test]
fn a_boss_chased_up_a_slope_goes_home_once_its_feet_are_over_its_leashs_heights() {
    let fen = fen();
    let home = [180.0, 20.0, 200.0];
    let leash = Leash {
        corners: square(140.0, 160.0, 380.0, 240.0),
        heights: Some([15.0, 40.0]),
    };
    let (mut f, _) = boss(&fen, home, leash, [320.0, ground_at(320.0, 200.0), 200.0]);
    let r = run(&mut f);
    let highest = r.fought.iter().map(|a| a[1]).fold(0.0, f64::max);
    assert!(
        (38.0..42.0).contains(&highest),
        "it fought as high as {highest} ft, not up to its leash's top at 40"
    );
    healed_at_home(&f, home);
}

#[test]
fn a_boss_follows_into_a_pond_in_its_leash_and_goes_home_from_out_of_it() {
    let fen = fen();
    let home = [96.0, 20.0, 230.0];
    let pond = Leash {
        corners: square(40.0, 200.0, 160.0, 340.0),
        heights: Some([0.0, 30.0]),
    };
    let them = [96.0, POND_FT, 300.0];
    let (mut f, _) = boss(&fen, home, pond.clone(), them);
    f.pass(8.0);
    assert_eq!(f.mind(BOSS).mode, "fight", "it gave up in its pond");
    let at = f.at(BOSS);
    assert!(
        horizontal(at, them) < 16.0 && at[1] < POND_FT,
        "it's at {at:?}, not swimming beside them"
    );

    // Led out of its leash across the pond, it gives up and goes back round to its home.
    let them = [96.0, ground_at(96.0, 380.0), 380.0];
    let (mut f, _) = boss(&fen, home, pond, them);
    let r = run(&mut f);
    let furthest = r.fought.iter().map(|a| a[2]).fold(0.0, f64::max);
    assert!(
        (330.0..345.0).contains(&furthest),
        "it fought as far as z {furthest}, not up to its leash's edge at 340"
    );
    healed_at_home(&f, home);
}

#[test]
fn a_boss_in_a_cave_goes_home_along_its_floor_and_heals() {
    let fen = fen();
    let home = [60.0, CAVE_FT, 70.0];
    let leash = Leash {
        corners: square(40.0, 40.0, 100.0, 100.0),
        heights: Some([CAVE_FT - 4.0, CAVE_FT + 12.0]),
    };
    let (mut f, _) = boss(&fen, home, leash, [150.0, CAVE_FT, 70.0]);
    let r = run(&mut f);
    let furthest = r.fought.iter().map(|a| a[0]).fold(0.0, f64::max);
    assert!(
        (96.0..105.0).contains(&furthest),
        "it fought as far as x {furthest}, not up to its leash's edge at 100"
    );
    for at in r.fought.iter().chain(&r.went) {
        assert!(
            (at[1] - CAVE_FT).abs() < 1.5,
            "at {at:?} it's off its cave's floor"
        );
    }
    healed_at_home(&f, home);
}

#[test]
fn one_that_chases_anywhere_follows_past_the_usual_distance_till_its_target_leaves() {
    let fen = fen();
    let home = [40.0, 20.0, 20.0];
    let (mut f, id) = boss_placed(&fen, home, [40.0, 20.0, 380.0], |p| p.chases_anywhere = true);
    for _ in 0..600 {
        f.pass(0.05);
    }
    assert_eq!(f.mind(BOSS).mode, "fight", "it gave up");
    let away = horizontal(f.at(BOSS), home);
    assert!(away > 300.0, "it's only {away} ft from home");
    f.teleport(id, "elsewhere", [0.0, 0.0, 0.0]);
    let r = run(&mut f);
    assert!(!r.went.is_empty(), "it never went home");
    healed_at_home(&f, home);
}

#[test]
fn one_that_chases_anywhere_with_a_leash_goes_home_at_its_leashs_edge() {
    let fen = fen();
    let home = [40.0, 20.0, 20.0];
    let (mut f, _) = boss_placed(&fen, home, [40.0, 20.0, 380.0], |p| {
        p.chases_anywhere = true;
        p.leash = Some(Leash {
            corners: square(0.0, 0.0, 80.0, 100.0),
            heights: None,
        });
    });
    let r = run(&mut f);
    let furthest = r.fought.iter().map(|a| a[2]).fold(0.0, f64::max);
    assert!(
        (96.0..105.0).contains(&furthest),
        "it fought as far as z {furthest}, not up to its leash's edge at 100"
    );
    healed_at_home(&f, home);
}
