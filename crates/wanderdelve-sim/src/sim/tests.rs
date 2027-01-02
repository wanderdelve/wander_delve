use std::path::Path;
use std::sync::Arc;

use wanderdelve_world::World;

use super::*;

/// The test world, read once for all the tests, as configs naming it share it.
pub(super) fn fixture() -> Arc<World> {
    config::load_once(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/world")).expect("the test world")
}

pub(super) fn boar() -> Setup {
    Setup {
        class: "adventur".into(),
        creature: "stock-gameplay:boar".into(),
        ..Setup::new(fixture())
    }
}

#[test]
fn a_bot_kills_a_creature() {
    let r = once(&boar(), 1).expect("a run");
    assert!(r.won && !r.died && !r.timed_out, "{r:?}");
    assert!(r.time_to_kill > 0.0 && r.damage_dealt >= 40.0, "{r:?}");
    assert!(r.damage_taken > 0.0 && r.health_lost > 0.0, "{r:?}");
    assert!(r.spent.get("energy").is_some_and(|e| *e > 0.0), "{r:?}");
    assert_eq!(r.kills, 1);
    assert_eq!(r.pulls, 1);
}

#[test]
fn a_seed_repeats() {
    let s = boar();
    let a = many(&s, 8, 1).expect("runs");
    let b = many(&s, 8, 1).expect("runs");
    assert_eq!(a, b);
    assert!(
        a.iter().any(|r| r.time_to_kill != a[0].time_to_kill),
        "every seed fought the same"
    );
}

#[test]
fn bad_setups_are_refused() {
    let mut s = boar();
    s.class = "nope".into();
    assert!(once(&s, 1).is_err(), "no error for an unknown class");
    let mut s = boar();
    s.creature = "nope".into();
    assert!(many(&s, 2, 1).is_err(), "no error for an unknown creature");
    let mut s = boar();
    s.distance = 300.0;
    assert!(once(&s, 1).is_err(), "no error for a start past the edge");
    let mut s = boar();
    s.layout = Some(Layout {
        kind: "heap".into(),
        count: 2,
        spacing: 5.0,
        ..Layout::default()
    });
    assert!(once(&s, 1).is_err(), "no error for an unknown layout");
}

#[test]
fn spreads() {
    let s = spread_of(&[5.0, 1.0, 4.0, 2.0, 3.0], false);
    assert_eq!((s.median, s.worst), (3.0, 5.0));
    assert!((s.p10 - 1.4).abs() < 1e-9 && (s.p90 - 4.6).abs() < 1e-9, "{s:?}");
    assert_eq!(spread_of(&[5.0, 1.0], true).worst, 1.0);
    assert_eq!(spread_of(&[], false), Spread::default());
    let sum = summarize(&[
        Run {
            won: true,
            time_to_kill: 4.0,
            spent: [("energy".to_string(), 10.0)].into(),
            ..Run::default()
        },
        Run {
            died: true,
            time_to_kill: 9.0,
            ..Run::default()
        },
        Run {
            timed_out: true,
            ..Run::default()
        },
    ]);
    assert_eq!((sum.wins, sum.deaths, sum.timed_out), (1, 1, 1));
    assert_eq!(sum.time_to_kill.median, 4.0);
    assert_eq!(sum.spent["energy"].median, 10.0);
}

#[test]
fn a_setup_can_make_its_creatures_elite() {
    let plain = boar();
    let mut elite = boar();
    elite.classification = "elite".into();
    let a = once(&plain, 1).expect("a run");
    let b = once(&elite, 1).expect("a run");
    assert!(
        b.damage_taken > a.damage_taken * 1.2,
        "an elite boar did {:.0} damage, a plain one {:.0}",
        b.damage_taken,
        a.damage_taken
    );
    let boar = plain.world.creature("stock-gameplay:boar").expect("a boar");
    assert_ne!(boar.classification, "elite", "the world's own boar changed");
}

#[test]
fn several_units_of_one_creature_can_all_be_elite() {
    let mut s = boar();
    s.classification = "elite".into();
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 2,
        spacing: 10.0,
        ..Layout::default()
    });
    let (w, _) = s.world().expect("a world");
    assert_eq!(w.placed.len(), 2);
    assert_eq!(
        w.creature("stock-gameplay:boar").expect("a boar").classification,
        "elite"
    );
}

#[test]
fn a_units_spots_go_to_its_placement_from_the_middle() {
    let mut s = boar();
    s.units = vec![Unit {
        at: [4.0, 0.0],
        spots: [("perch".to_string(), [10.0, 60.0, -20.0])].into(),
        ..Unit::default()
    }];
    let (w, _) = s.world().expect("a world");
    assert_eq!(
        w.placed[0].spots.get("perch"),
        Some(&[MIDDLE[0] + 10.0, MIDDLE[1] + 60.0, MIDDLE[2] - 20.0])
    );
}

#[test]
fn layouts_place_rows_camps_and_routes() {
    let mut s = boar();
    let layout = |kind: &str, pack: i64| {
        Some(Layout {
            kind: kind.into(),
            count: 3,
            spacing: 20.0,
            pack,
            ..Layout::default()
        })
    };
    s.layout = layout("row", 0);
    let row = s.units().expect("a row");
    assert_eq!(
        row.iter().map(|u| u.at).collect::<Vec<_>>(),
        [[0.0, 0.0], [0.0, 20.0], [0.0, 40.0]]
    );
    s.layout = layout("camp", 0);
    let camp = s.units().expect("a camp");
    assert!(camp.iter().all(|u| (u.at[0].hypot(u.at[1]) - 20.0).abs() < 1e-9));
    s.layout = layout("route", 2);
    let route = s.units().expect("a route");
    assert_eq!(route.len(), 6);
    assert_eq!(route[4].pack, "simpull3");
}

#[test]
fn a_run_counts_each_kill_of_a_row() {
    let mut s = boar();
    s.layout = Some(Layout {
        kind: "row".into(),
        count: 2,
        spacing: 30.0,
        ..Layout::default()
    });
    let r = once(&s, 2).expect("a run");
    assert!(r.won, "{r:?}");
    assert_eq!((r.kills, r.pulls, r.kill_times.len()), (2, 2, 2));
    assert_eq!(r.killed_at.len(), 2);
    assert!(r.fighting > 0.0 && r.kills_per_minute > 0.0, "{r:?}");
}

#[test]
fn extra_stats_go_on_the_first_piece_and_the_weapon() {
    let gear = vec![
        Item {
            slot: "chest".into(),
            ..Item::default()
        },
        Item {
            slot: "mainHand".into(),
            weapon_type: "sword".into(),
            speed: 2.0,
            damage: Some([10.0, 20.0]),
            ..Item::default()
        },
    ];
    let extra = [
        ("primary".to_string(), 5.0),
        ("critRating".to_string(), 3.0),
        (WEAPON_DAMAGE.to_string(), 2.0),
    ]
    .into();
    let out = with_extra(&gear, &extra, "strength");
    assert_eq!(out[0].stats.get("strength"), Some(&5.0));
    assert_eq!(out[0].stats.get("critRating"), Some(&3.0));
    assert_eq!(out[1].damage, Some([14.0, 24.0]));
    assert!(gear[0].stats.is_empty(), "the gear given changed");
}

#[test]
fn a_group_tallies_each_member_and_the_tanks_threat() {
    let mut s = boar();
    s.role = "tank".into();
    s.group = vec![Member {
        role: "damage".into(),
        ..Member::default()
    }];
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 2,
        spacing: 6.0,
        packed: true,
        ..Layout::default()
    });
    let r = once(&s, 3).expect("a run");
    assert_eq!(r.members.len(), 2);
    assert_eq!(
        (r.members[0].role.as_str(), r.members[1].name.as_str()),
        ("tank", "Simbot2")
    );
    assert!(r.members.iter().all(|m| m.damage_dealt > 0.0), "{:?}", r.members);
    assert!(r.threat.sampled, "{:?}", r.threat);
    assert!(!r.tank_health.is_empty() && !r.tank_unhealed.is_empty(), "{r:?}");
    let sum = summarize(&[r]);
    assert_eq!(sum.members.len(), 2);
    assert_eq!(sum.threat_runs, 1);
}

#[test]
fn damage_gear_raises_only_the_damage_dealers() {
    let mut s = boar();
    s.role = "tank".into();
    s.group = vec![Member::default()];
    let out = s.with_damage_gear(5);
    assert_eq!(out.typical.levels, 0);
    assert_eq!(out.group[0].typical.as_ref().map(|t| t.levels), Some(5));
}

#[test]
fn a_config_reads_its_world_beside_it() {
    let c: Config = serde_json::from_str(
        r#"{"world": "world", "class": "adventur", "creature": "stock-gameplay:boar", "creatureLevel": 2,
            "layout": {"kind": "row", "count": 2, "spacing": 10}}"#,
    )
    .expect("a config");
    let s = c
        .setup(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata"))
        .expect("a setup");
    assert!(Arc::ptr_eq(&s.world, &fixture()));
    assert_eq!((s.level, s.creature_level), (1, 2));
    assert!(Config::default().setup(Path::new(".")).is_err());
}

#[test]
fn a_config_can_fight_alone_with_the_solo_buffs() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
    let read = |text: &str| {
        let c: Config = serde_json::from_str(text).expect("a config");
        c.setup(&dir).expect("a setup").alone
    };
    let base = r#""world": "world", "class": "adventur", "creature": "stock-gameplay:boar""#;
    assert!(read(&format!("{{{base}, \"alone\": true}}")));
    assert!(!read(&format!("{{{base}}}")));
}

#[test]
fn weights_price_each_stat_against_the_primary() {
    let mut s = boar();
    (s.level, s.creature_level) = (10, 10);
    let w = weigh(&s, 30, 1, 0.0).expect("weights");
    assert!(w.measure == "dps" && w.base > 0.0 && w.runs == 30, "{w:?}");
    assert_eq!(w.stats.len(), WEIGHTED_STATS.len());
    for x in &w.stats {
        assert!(x.added > 0.0 && x.error > 0.0 && !x.per_point.is_nan(), "{x:?}");
        match x.stat.as_str() {
            "primary" => assert!(x.per_point > 0.0 && x.relative == 1.0, "{x:?}"),
            "hasteRating" => assert!(
                x.spent.get("energy").is_some_and(|e| *e > 0.0),
                "haste should spend energy faster, {x:?}"
            ),
            _ => {}
        }
    }
}

#[test]
fn haste_is_worth_more_to_a_class_whose_own_resource_it_speeds() {
    // The boar's fighter, its energy made points that refill as fast.
    let with = |factor: f64| {
        let dir = tempfile::tempdir().unwrap();
        let mut world =
            wanderdelve_source::Package::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/world"))
                .unwrap();
        let class = world.records.get_mut("classes", "adventur").unwrap();
        class["resources"][0] = serde_json::json!({
            "key": "energy", "name": "Energy", "kind": "points", "color": "#f0d040",
            "max": 100, "regen": 10, "hasteFactor": factor,
        });
        world.write(dir.path()).unwrap();
        let mut s = boar();
        s.world = config::load_once(dir.path()).unwrap();
        (s.level, s.creature_level) = (10, 10);
        let w = weigh(&s, 12, 1, 0.0).expect("weights");
        let haste = w.stats.iter().find(|x| x.stat == "hasteRating").unwrap();
        haste.spent.get("energy").copied().unwrap_or(0.0)
    };
    let (none, all) = (with(0.0), with(1.0));
    assert!(all > none, "haste spends {all} more with it, {none} without");
}

#[test]
fn a_healers_weights_are_its_healing() {
    let mut s = boar();
    (s.level, s.creature_level) = (10, 10);
    (s.role, s.specialization) = ("healer".into(), "kind".into());
    s.distance = 30.0;
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 3,
        spacing: 8.0,
        packed: true,
        ..Layout::default()
    });
    s.group = vec![Member {
        role: "tank".into(),
        specialization: "tough".into(),
        ..Member::default()
    }];
    let w = weigh(&s, 6, 1, 0.0).expect("weights");
    assert!(w.measure == "hps" && w.base > 0.0, "{w:?}");
}
