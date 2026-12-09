use wanderdelve_protocol::messages::{Cost, UsedFromServer};

use super::super::tests::boar;
use super::super::threat::ThreatTally;
use super::super::{Layout, Threat, Unit, many, once, summarize};
use super::*;

/// Three stock adventurers, each with its role, against a pack of boars.
fn party() -> Setup {
    let mut s = boar();
    (s.level, s.creature_level, s.distance) = (10, 10, 30.0);
    (s.specialization, s.role) = ("tough".into(), "tank".into());
    s.group = vec![
        Member {
            role: "healer".into(),
            specialization: "kind".into(),
            ..Member::default()
        },
        Member {
            role: "damage".into(),
            specialization: "mean".into(),
            ..Member::default()
        },
    ];
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 3,
        spacing: 10.0,
        packed: true,
        ..Layout::default()
    });
    s
}

#[test]
fn a_group_plays_its_roles() {
    let sum = summarize(&many(&party(), 4, 1).expect("runs"));
    assert_eq!((sum.wins, sum.members.len()), (4, 3), "{sum:?}");
    let (tank, healer, damage) = (&sum.members[0], &sum.members[1], &sum.members[2]);
    assert_eq!(tank.role, "tank");
    assert!(tank.health_lost > damage.health_lost, "{:?}", sum.members);
    assert!(healer.healing > 0.0 && healer.damage_dealt == 0.0, "{healer:?}");
    assert!(damage.damage_dealt > 0.0, "{damage:?}");
    assert!(
        (0.0..1.0).contains(&healer.lowest_mana),
        "the healer's lowest energy = {}",
        healer.lowest_mana
    );
}

#[test]
fn a_group_run_keeps_how_the_pull_went() {
    let mut s = party();
    s.targeting = "focus".into();
    let r = once(&s, 3).expect("a run");
    assert!(r.won && r.killed_at.len() == 3, "{r:?}");
    // Focused, they die in the order they were placed, each after the last.
    assert_eq!(r.kill_order, [0, 1, 2]);
    assert!(r.killed_at.windows(2).all(|w| w[1] >= w[0]), "{:?}", r.killed_at);
    let n = r.tank_health.len();
    let last = r.killed_at[2] as usize;
    assert!(
        n >= last && n <= last + 2,
        "the tank's health {:?} over {} s",
        r.tank_health,
        r.killed_at[2]
    );
    assert!(r.tank_health[0] > 0.0 && r.tank_health[0] <= 1.0);
    // Three on the tank at first, then two, then one: it would last longer as each dies.
    let u = &r.tank_unhealed;
    assert!(u.len() == 3 && u[0] > 0.0 && u[2] > u[0], "unhealed {u:?}");
}

#[test]
fn a_group_run_repeats_on_its_seed() {
    assert_eq!(once(&party(), 5), once(&party(), 5));
}

#[test]
fn bots_pick_targets_as_theyre_told() {
    let mut s = boar();
    (s.level, s.distance) = (6, 30.0);
    s.group = vec![Member::default(), Member::default()];
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 3,
        spacing: 12.0,
        ..Layout::default()
    });
    for way in ["focus", "nearest", "attacker", "lowest"] {
        s.targeting = way.into();
        let r = once(&s, 1).expect(way);
        assert!(r.won && r.kills == 3 && r.members.len() == 3, "{way}: {r:?}");
    }
    s.targeting = "random".into();
    assert!(once(&s, 1).is_err(), "took an unknown targeting");
}

#[test]
fn crowd_control_keeps_a_marked_unit_out_of_the_fight() {
    let mut s = boar();
    (s.class, s.level, s.creature_level, s.distance) = ("archer01".into(), 6, 6, 25.0);
    s.bot = serde_json::from_str(r#"{"cc": true, "abilities": ["shot0arc"]}"#).expect("a config");
    s.group = vec![Member {
        class: "adventur".into(),
        ..Member::default()
    }];
    s.units = vec![
        Unit {
            pack: "p".into(),
            ..Unit::default()
        },
        Unit {
            at: [8.0, 0.0],
            pack: "p".into(),
            cc: true,
            ..Unit::default()
        },
    ];
    s.limit = 120.0;
    let taken = |no_cc: bool| {
        let mut at = s.clone();
        at.no_cc = no_cc;
        summarize(&many(&at, 6, 1).expect("runs")).damage_taken.median
    };
    let (with, without) = (taken(false), taken(true));
    assert!(
        with < without,
        "took {with} with crowd control, {without} without"
    );
}

#[test]
fn members_are_named_as_the_setup_says() {
    let mut s = boar();
    s.name = "tank".into();
    s.group = vec![
        Member {
            name: "healer".into(),
            ..Member::default()
        },
        Member::default(),
    ];
    let got = s.members().expect("members");
    let names: Vec<&str> = got.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["tank", "healer", "Simbot3"]);
    assert_eq!(boar().members().expect("members")[0].name, "Simbot");
}

#[test]
fn spikes_slide_a_5s_window_over_damage_taken() {
    let hits = [(0.0, 10.0), (1.0, 10.0), (2.0, 30.0), (8.0, 10.0)];
    let starts = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let s = spikes(&hits, &starts, 100.0);
    // The windows from 0 to 7 hold 50, 40, 30, 0, then 10 from the hit at 8 on.
    assert_eq!(s.worst, 0.5);
    let want = (0.5 + 0.4 + 0.3 + 0.0 + 0.1 + 0.1 + 0.1 + 0.1) / 8.0;
    assert!((s.mean - want).abs() < 1e-9, "mean = {}", s.mean);
    assert_eq!(s.p95, 0.5);
    assert_eq!(spikes(&hits, &[], 100.0), Spikes::default());
    assert_eq!(spikes(&hits, &starts, 0.0), Spikes::default());
}

#[test]
fn a_tanks_spikes_are_reported() {
    let sum = summarize(&many(&party(), 3, 1).expect("runs"));
    let tank = &sum.members[0];
    assert!(
        sum.worst_5s.median > 0.0 && sum.mean_in_5s.median > 0.0,
        "{sum:?}"
    );
    assert!(sum.worst_5s.median >= sum.p95_in_5s.median, "{sum:?}");
    assert!(tank.worst_5s > 0.0 && tank.spikiness >= 1.0, "{tank:?}");
}

#[test]
fn spent_counts_costs_as_a_share_of_the_pool() {
    let mut t = Tally::new(&Member::default(), 1);
    t.pools.insert("mana".into(), 1000.0);
    let cost = |resource: &str, amount: f64, percent: f64| Cost {
        resource: resource.into(),
        amount,
        percent,
        ..Cost::default()
    };
    let used = |id: i64, cost: Vec<Cost>| {
        ServerMessage::Used(UsedFromServer {
            id,
            cost,
            ..UsedFromServer::default()
        })
    };
    t.heard(
        &used(1, vec![cost("mana", 0.0, 4.0), cost("rage", 10.0, 0.0)]),
        0.0,
    );
    t.heard(&used(2, vec![cost("mana", 99.0, 0.0)]), 0.0);
    assert_eq!(
        t.member.spent,
        [("mana".to_string(), 40.0), ("rage".to_string(), 10.0)].into()
    );
}

fn mob(id: i64, threat: &[(i64, f64)]) -> SimUnit {
    SimUnit {
        id,
        fighting: true,
        threat: threat.iter().copied().collect(),
        ..SimUnit::default()
    }
}

#[test]
fn threat_leads_are_sampled_on_the_main_target() {
    // A tank (1), a healer (2) and a damage dealer (3), engaged at 0.
    let (tanks, dealers) = ([1], [3]);
    let mut tt = ThreatTally::default();
    let other = mob(-2, &[(1, 50.0), (3, 10.0)]);
    tt.sample(
        &tanks,
        &dealers,
        Some(0.0),
        &[other.clone(), mob(-1, &[(1, 300.0), (3, 100.0)])],
        1.0,
    );
    // Past the opening.
    tt.sample(
        &tanks,
        &dealers,
        Some(0.0),
        &[other, mob(-1, &[(1, 300.0), (3, 200.0)])],
        10.0,
    );
    let mut out = Threat::default();
    tt.finish(&mut out);
    assert!(out.sampled && (out.main_lead - 1.25).abs() < 1e-9, "{out:?}");
    assert_eq!((out.main_narrowest, out.opening), (0.5, 2.0));
    // The other mob: 50 against 100, then 50 against 200.
    assert!(out.has_others && (out.others - 0.375).abs() < 1e-9, "{out:?}");
}

#[test]
fn threat_needs_a_tank_and_a_damage_dealer() {
    let mut tt = ThreatTally::default();
    tt.sample(&[1], &[], Some(0.0), &[mob(-1, &[(1, 5.0)])], 1.0);
    let mut out = Threat::default();
    tt.finish(&mut out);
    assert!(!out.sampled, "no damage dealer, but {out:?}");
    let mut tt = ThreatTally::default();
    // Nothing from the dealer yet.
    tt.sample(&[1], &[3], Some(0.0), &[mob(-1, &[(1, 5.0)])], 1.0);
    tt.finish(&mut out);
    assert!(!out.sampled, "no dealer threat yet, but {out:?}");
}

#[test]
fn damage_dealers_can_be_geared_up() {
    let mut s = party();
    s.typical.levels = 2;
    let up = s.with_damage_gear(15);
    assert_eq!(up.typical.levels, 2);
    assert!(up.group[0].typical.is_none());
    assert_eq!(up.group[1].typical.as_ref().map(|t| t.levels), Some(17));
    assert!(s.group[1].typical.is_none(), "the setup given changed");
    s.role = String::new();
    assert_eq!(
        s.with_damage_gear(-10).typical.levels,
        -8,
        "a config's own character with no role is a damage dealer"
    );
}

#[test]
fn a_groups_threat_is_summed() {
    let sum = summarize(&many(&party(), 3, 1).expect("runs"));
    assert_eq!(sum.threat_runs, 3);
    assert!(sum.main_lead.median > sum.main_narrowest.median, "{sum:?}");
}

#[test]
fn a_bot_clears_several_units_one_at_a_time() {
    let mut s = boar();
    s.layout = Some(Layout {
        kind: "row".into(),
        count: 3,
        spacing: 40.0,
        ..Layout::default()
    });
    s.bot = serde_json::from_str(r#"{"rest_below": 0.5}"#).expect("a config");
    s.limit = 600.0;
    let r = once(&s, 1).expect("a run");
    assert!(r.won && r.kills == 3 && r.kill_times.len() == 3, "{r:?}");
    assert!(
        r.kills_per_minute > 0.0 && r.walking > 0.0 && r.fighting > 0.0,
        "{r:?}"
    );
    let sum = summarize(std::slice::from_ref(&r));
    assert!(
        sum.kills.median == 3.0 && sum.walking > 0.0 && sum.kill_time.median > 0.0,
        "{sum:?}"
    );
}

#[test]
fn layouts_place_units() {
    let mut s = boar();
    s.layout = Some(Layout {
        kind: "camp".into(),
        count: 4,
        spacing: 30.0,
        ..Layout::default()
    });
    let units = s.units().expect("units");
    assert_eq!(units.len(), 4);
    assert!(units.iter().all(|u| (u.at[0].hypot(u.at[1]) - 30.0).abs() < 1e-9));
    for l in [
        Layout {
            kind: "row".into(),
            ..Layout::default()
        },
        Layout {
            kind: "ring".into(),
            count: 2,
            spacing: 5.0,
            ..Layout::default()
        },
    ] {
        s.layout = Some(l.clone());
        assert!(s.units().is_err(), "took {l:?}");
    }
    s.layout = None;
    s.units = vec![Unit {
        at: [500.0, 0.0],
        ..Unit::default()
    }];
    assert!(once(&s, 1).is_err(), "placed one past the edge");
    s.units = vec![Unit {
        creature: "nope".into(),
        ..Unit::default()
    }];
    assert!(once(&s, 1).is_err(), "placed an unknown creature");
}

#[test]
fn a_pack_is_pulled_together() {
    // 80 ft round the middle, each stands well past the others' aggro and the start's.
    let fights = |packed: bool| {
        let mut s = boar();
        (s.level, s.limit, s.distance) = (8, 600.0, 30.0);
        s.layout = Some(Layout {
            kind: "camp".into(),
            count: 3,
            spacing: 80.0,
            packed,
            ..Layout::default()
        });
        let sum = summarize(&many(&s, 4, 1).expect("runs"));
        assert!(packed || sum.wins == 4, "{sum:?}");
        sum.health_lost.median
    };
    let (apart, packed) = (fights(false), fights(true));
    assert!(
        packed > apart * 1.5,
        "lost {packed:.2} of its health to a pack, {apart:.2} to three apart"
    );
}

#[test]
fn a_route_of_pulls() {
    let mut s = party();
    (s.arena, s.limit) = (500.0, 1200.0);
    s.layout = Some(Layout {
        kind: "route".into(),
        count: 3,
        spacing: 120.0,
        pack: 2,
        ..Layout::default()
    });
    let rest: BotConfig = serde_json::from_str(r#"{"rest_below": 0.6}"#).expect("a config");
    for m in &mut s.group {
        m.bot = rest.clone();
    }
    s.bot = rest;
    let r = once(&s, 1).expect("a run");
    assert!(r.won && r.pulls == 3 && r.kills == 6, "{r:?}");
    assert!(r.pulls_per_hour > 0.0 && r.walking > 0.0, "{r:?}");
    let units = s.units().expect("units");
    assert_eq!(units.len(), 6);
    assert_eq!(
        (units[0].pack.as_str(), units[5].pack.as_str()),
        ("simpull1", "simpull3")
    );
    assert!(units[5].at[1] >= 230.0);
    let sum = summarize(std::slice::from_ref(&r));
    assert!(
        sum.pulls.median == 3.0 && sum.pulls_per_hour.median > 0.0,
        "{sum:?}"
    );
}
