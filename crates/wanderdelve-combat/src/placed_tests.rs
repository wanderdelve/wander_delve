//! mobs_test.go's tests of placing mobs: their levels, health, look, armor and resists, and where
//! they stand. Its tests of dying and coming back wait for death, and of being seen for the
//! server.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_rules::combat::{HitContext, mob_ability_scale};
use wanderdelve_world::{Creature, Levels, Placed, Spot};

use crate::harness::Fight;
use crate::placed::{leaning, mob_base, mob_gear};
use crate::time::Time;
use crate::{Unit, radius_of, stride_of};

/// The goblin mob_test.go's mobWorld places: half a normal mob's health.
fn goblin() -> Creature {
    Creature {
        id: "gobl0001".into(),
        name: "Goblin".into(),
        look: json!({"body": "goblin"}),
        health: 0.5,
        ..Creature::default()
    }
}

fn placing(id: &str, continent: &str, at: [f64; 3], levels: [i64; 2]) -> Placed {
    Placed {
        id: id.into(),
        creature: "gobl0001".into(),
        continent: continent.into(),
        at: Spot(at),
        levels: Some(Levels(levels)),
        ..Placed::default()
    }
}

/// A placed creature with a name of its own goes by it, in place of its creature's.
#[test]
fn a_placed_creature_goes_by_its_own_name() {
    let mut f = Fight::new();
    let named = Placed {
        name: "Snaggle".into(),
        ..placing("p1", "main", [100.0, 50.0, 110.0], [3, 3])
    };
    f.cm.add_placed(-2, &named, Arc::new(goblin()), None);
    assert_eq!(f.cm.get(-2).unwrap().body.name, "Snaggle");
}

#[test]
fn placed_creatures_stand_in_the_world() {
    let mut f = Fight::new();
    f.set_dice(0.5);
    let c = Arc::new(goblin());
    let mut p1 = placing("p1", "main", [100.0, 50.0, 110.0], [3, 3]);
    p1.yaw = 90.0;
    f.cm.add_placed(-2, &p1, c.clone(), None);
    f.cm.add_placed(-3, &placing("p2", "far", [40.0, 0.0, 40.0], [2, 4]), c, None);
    let g = f.cm.get(-2).unwrap();
    assert_eq!(g.body.name, "Goblin");
    assert_eq!(g.body.level, 3);
    assert!(
        g.health == 36.0 && g.max_health == 36.0,
        "health {} of {}",
        g.health,
        g.max_health
    );
    let m = g.mob.as_ref().unwrap();
    assert!(!m.training && m.look["body"] == "goblin" && m.reaction == "hostile");
    assert!(
        g.body.at[0] == 100.0 && g.body.at[2] == 110.0,
        "at {:?}",
        g.body.at
    );
    assert!(
        (g.body.yaw - std::f64::consts::FRAC_PI_2).abs() <= 1e-9,
        "yaw {}",
        g.body.yaw
    );
    let far = f.cm.get(-3).unwrap();
    assert!(
        far.body.level == 3 && far.body.continent == "far",
        "the far goblin = {:?}",
        far.body
    );
}

#[test]
fn a_placement_sets_its_own_levels_or_takes_those_its_creature_suggests() {
    let mut c = goblin();
    c.levels = Some(Levels([5, 8]));
    let c = Arc::new(c);
    for (roll, want) in [(0.0, [1, 7, 58, 5]), (0.99, [2, 30, 58, 8])] {
        let mut f = Fight::new();
        f.set_dice(roll);
        let mut got = Vec::new();
        for (i, (id, levels)) in [
            ("low", Some([1, 2])),
            ("across", Some([7, 30])),
            ("high", Some([58, 58])),
            ("unset", None),
        ]
        .into_iter()
        .enumerate()
        {
            let mid = -2 - i as i64;
            let mut p = placing(id, "main", [100.0, 0.0, 110.0], [1, 1]);
            p.levels = levels.map(Levels);
            f.cm.add_placed(mid, &p, c.clone(), None);
            got.push(f.cm.get(mid).unwrap().body.level);
        }
        assert_eq!(got, want, "rolling {roll}");
    }
    // With no levels on either, it's level 1.
    let mut f = Fight::new();
    let mut p = placing("bare", "main", [100.0, 0.0, 110.0], [1, 1]);
    p.levels = None;
    f.cm.add_placed(-9, &p, Arc::new(goblin()), None);
    assert_eq!(f.cm.get(-9).unwrap().body.level, 1);
}

#[test]
fn creatures_resist_their_schools() {
    let c = Creature {
        resists: [("fire".to_string(), 50.0), ("frost".to_string(), -25.0)].into(),
        ..Creature::default()
    };
    let mut f = Fight::new();
    let mut u = Unit::new(-1, mob_base(100.0, 10), 100.0);
    u.gear = mob_gear(&c, 10);
    f.cm.insert(u);
    let taken = |school: &str| {
        let ctx = HitContext {
            schools: vec![school.to_string()],
            ..HitContext::default()
        };
        f.cm.stats_of(-1, Some(&ctx), Time::ZERO).damage_taken
    };
    let (fire, frost, physical) = (taken("fire"), taken("frost"), taken("physical"));
    assert!(
        fire == 0.5 && frost == 1.25 && physical == 1.0,
        "fire {fire}, frost {frost}, physical {physical}"
    );
    assert_eq!(f.cm.stats_of(-1, None, Time::ZERO).damage_taken, 1.0);
}

#[test]
fn mob_heals_grow_as_their_hits_do() {
    for level in [1, 10, 40] {
        let base = mob_base(100.0, level);
        assert!(
            base.healing_done == mob_ability_scale(level) && base.healing_done == base.damage_done,
            "level {level} heals {} and hurts {}",
            base.healing_done,
            base.damage_done
        );
    }
}

#[test]
fn a_placed_npcs_lean_goes_in_its_look() {
    let got = leaning(&json!({"hair": ["bun", "bald"]}), "feminine");
    assert_eq!(got.to_string(), r#"{"hair":["bun","bald"],"lean":"feminine"}"#);
    assert_eq!(leaning(&json!({"a": 1}), "").to_string(), r#"{"a":1}"#);
}

#[test]
fn the_fixtures_mobs_stand_on_the_ground() {
    use wanderdelve_source::testing;
    let w = wanderdelve_world::World::read_package(testing::fixture_set(), testing::FIXTURE).unwrap();
    let ground: Arc<dyn wanderdelve_nav::NavGround> =
        Arc::new(wanderdelve_ground::Ground::of(w.source.clone(), "main"));
    let mut f = Fight::new();
    f.cm.state.grounds.insert("main".into(), ground.clone());
    let mut names = std::collections::BTreeMap::new();
    for (i, p) in w.placed.iter().enumerate() {
        let id = -1 - i as i64;
        f.cm.add_placed(id, p, w.creature_of(p).unwrap().clone(), None);
        let m = f.cm.get(id).unwrap();
        *names.entry(m.body.name.clone()).or_insert(0) += 1;
        let s = ground.at(m.body.at[0], m.body.at[2]).unwrap().unwrap();
        assert!(
            m.body.at[1] == s.ground && m.body.at[1] != 0.0,
            "{} at {:?}, ground {}",
            m.body.name,
            m.body.at,
            s.ground
        );
    }
    assert!(names["Goblin"] == 3 && names["Wolf"] == 1, "mobs = {names:?}");
}

#[test]
fn a_mobs_stride_and_width_follow_its_body() {
    let mut f = Fight::new();
    let tyrant = Arc::new(Creature {
        look: json!({"body": "tyrant"}),
        reach: 14.5,
        ..Creature::default()
    });
    f.cm.add_placed(-2, &placing("t", "main", [0.0, 0.0, 0.0], [1, 1]), tyrant, None);
    f.cm.add_placed(
        -3,
        &placing("g", "main", [0.0, 0.0, 0.0], [1, 1]),
        Arc::new(goblin()),
        None,
    );
    let (t, g) = (f.cm.get(-2).unwrap(), f.cm.get(-3).unwrap());
    assert!((stride_of(t) - 14.5 * 2.0 / 3.0).abs() < 1e-9 && (radius_of(t) - 14.5 / 3.0).abs() < 1e-9);
    assert_eq!(
        stride_of(g),
        wanderdelve_ground::MOB_GAP_FT,
        "a small one strides the least a mob does"
    );
}

/// A solo pull comes back as big and as tough as it first stood, not twice again each time.
#[test]
fn a_solo_pull_comes_back_the_same() {
    let mut f = Fight::new();
    f.set_dice(0.5);
    let solo = Placed {
        solo_pull: true,
        ..placing("p1", "main", [100.0, 50.0, 110.0], [3, 3])
    };
    f.cm.add_placed(-2, &solo, Arc::new(goblin()), None);
    let first = f.cm.get(-2).unwrap();
    let (health, look) = (first.max_health, first.mob.as_ref().unwrap().look.clone());
    f.cm.come_back(-2);
    f.cm.come_back(-2);
    let again = f.cm.get(-2).unwrap();
    assert_eq!(again.max_health, health);
    assert_eq!(again.mob.as_ref().unwrap().look, look);
}

#[test]
fn a_mobs_heal_by_a_share_of_health_comes_to_that_share_at_any_level() {
    for level in [10, 60] {
        let mut f = Fight::new();
        f.cm.add_placed(
            -2,
            &placing("m", "main", [100.0, 0.0, 110.0], [level, level]),
            Arc::new(goblin()),
            None,
        );
        let most = f.cm.get(-2).unwrap().max_health;
        let share = wanderdelve_rules::combat::Amount {
            max_health: 0.1,
            ..Default::default()
        };
        let now = f.now();
        let (healed, _) = f.cm.roll_heal(-2, -2, &share, &HitContext::default(), now);
        assert!(
            (healed - 0.1 * most).abs() < 1.0,
            "level {level}: healed {healed} of {most}, not a tenth"
        );
        let flat = wanderdelve_rules::combat::Amount {
            min: 10.0,
            max: 10.0,
            ..Default::default()
        };
        let (grown, _) = f.cm.roll_heal(-2, -2, &flat, &HitContext::default(), now);
        assert!(
            (grown - 10.0 * mob_ability_scale(level)).abs() < 0.01,
            "level {level}: a flat heal of 10 came to {grown}, not grown with its level"
        );
    }
}
