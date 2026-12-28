//! xp_test.go's tests of kill experience, levels and rested experience, sharing_test.go's of a
//! party sharing a kill's experience, and mobs_test.go's of a yielding mob counted as a kill.

use serde_json::Value;

use crate::harness::{Fight, class_of, frost, goblin};
use crate::time::{SECOND, Time};

const MEAN: i64 = -2;
const CALM: i64 = -3;

/// xpFight: a player in a fight with the hostile level 1 goblin, the dice coming up 0.99, which
/// it can kill again and again with kill.
fn xp_fight(level: i64) -> (Fight, i64) {
    let mut f = Fight::goblins_alone(0.99, goblin("gobl0001", "Goblin", "hostile"));
    let p = f.enter(1, Some(class_of(frost())), level);
    f.pass(0.1);
    (f, p)
}

/// kill: brings the goblin back if it's dead, on p's table, and has p kill it.
fn kill(f: &mut Fight, p: i64) {
    let now = f.now();
    if f.cm.get(MEAN).unwrap().body.dead {
        f.cm.come_back(MEAN);
        f.cm.add_threat(MEAN, Some(p), 1.0, now);
    }
    f.cm.harm(Some(p), MEAN, 1e6, &mut Default::default(), None, now);
}

fn xp_of(f: &Fight, p: i64) -> i64 {
    f.cm.get(p).unwrap().progress.xp
}

fn level_of(f: &Fight, p: i64) -> i64 {
    f.cm.get(p).unwrap().fighter.as_ref().unwrap().level
}

#[test]
fn kills_give_experience_and_levels() {
    let (mut f, p) = xp_fight(1);
    f.heard(p, &[]);
    kill(&mut f, p);
    let got = f.heard(p, &["xp"]);
    assert!(
        got.len() == 1 && got[0]["xp"] == 25 && got[0]["next"] == 400 && got[0]["gained"] == 25,
        "xp = {got:?}"
    );
    f.cm.get_mut(p).unwrap().progress.xp = 385;
    kill(&mut f, p);
    assert!(
        level_of(&f, p) == 2 && xp_of(&f, p) == 10 && f.cm.get(p).unwrap().body.level == 2,
        "after 410 at level 1: level {}, xp {}",
        level_of(&f, p),
        xp_of(&f, p)
    );
    let got = f.heard(p, &["level"]);
    assert!(got.len() == 1 && got[0]["level"] == 2, "level = {got:?}");
    let saved = &f.cm.state.progress[&p];
    assert!(saved.level == 2 && saved.xp == 10, "saved {saved:?}");
}

#[test]
fn a_mob_killed_with_one_hit_is_still_your_kill() {
    let (mut f, p) = Fight::goblins(0.5);
    f.heard(p, &[]);
    let now = f.now();
    f.cm.harm(Some(p), CALM, 1e6, &mut Default::default(), None, now); // neutral, so it's fought no one
    assert!(f.cm.get(CALM).unwrap().body.dead, "it didn't die");
    let got = f.heard(p, &["xp"]);
    assert_eq!(got.len(), 1, "xp for a one-hit kill = {got:?}");
}

#[test]
fn rested_experience_doubles_kills() {
    let (mut f, p) = xp_fight(1);
    f.cm.get_mut(p).unwrap().progress.rested = 20.0;
    f.heard(p, &[]);
    kill(&mut f, p);
    let got = f.heard(p, &["xp"]);
    let progress = &f.cm.get(p).unwrap().progress;
    assert!(
        got.len() == 1
            && got[0]["gained"] == 45
            && got[0]["bonus"] == 20
            && progress.rested == 0.0
            && progress.xp == 45,
        "xp = {got:?}, rested {}",
        progress.rested
    );
}

#[test]
fn rested_experience_builds_while_away() {
    let (mut f, p) = xp_fight(1);
    let away = Time::unix(1_767_225_600, 0); // 2026-01-01
    f.cm.start_progress(p, 0, 10.0, Some(away), false, away.add(16 * 3600 * SECOND));
    // A quarter of a twentieth of 400 for each 8 hours away from a rest area.
    let rested = f.cm.get(p).unwrap().progress.rested;
    assert_eq!(rested, 20.0, "rested = {rested}");
}

#[test]
fn rested_experience_builds_while_resting() {
    let (mut f, p) = xp_fight(1);
    let now = f.now();
    f.cm.start_progress(p, 0, 0.0, None, false, now);
    f.cm.state.resting.insert(p);
    f.heard(p, &[]);
    // A twentieth of 400 for each 8 hours resting: 20 in 8 hours, a point in 24 minutes.
    f.cm.rest(p, now.add(24 * 60 * SECOND));
    let got = f.heard(p, &["xp"]);
    let rested = f.cm.get(p).unwrap().progress.rested;
    assert!(
        (rested - 1.0).abs() < 1e-9 && got.len() == 1 && got[0]["rested"] == 1,
        "rested {rested}, heard {got:?}"
    );
}

#[test]
fn no_experience_past_the_cap() {
    // A character entered past the cap enters at it (the server's), and gets nothing there.
    let (mut f, p) = xp_fight(wanderdelve_rules::combat::MAX_LEVEL);
    kill(&mut f, p);
    assert_eq!(xp_of(&f, p), 0, "xp at the cap");
    let (mut f, p) = {
        let mut f = Fight::goblins_alone(0.99, goblin("gobl0001", "Goblin", "hostile"));
        f.cm.state.level_cap = Some(2);
        let p = f.enter(1, Some(class_of(frost())), 1);
        f.pass(0.1);
        (f, p)
    };
    f.cm.gain_xp(p, 10_000, 0);
    assert!(
        level_of(&f, p) == 2 && xp_of(&f, p) == 0,
        "past a world's cap of 2: level {}, xp {}",
        level_of(&f, p),
        xp_of(&f, p)
    );
}

/// sharers: n players, C1 to Cn, each a level 1 frost mage beside the goblin, and the first n-1
/// in a party.
fn sharers(n: i64) -> (Fight, Vec<i64>) {
    let (mut f, p) = xp_fight(1);
    let mut ps = vec![p];
    for i in 2..=n {
        ps.push(f.enter(i, Some(class_of(frost())), 1));
    }
    let at = f.at(MEAN);
    for &q in &ps {
        f.cm.get_mut(q).unwrap().body.at = at;
    }
    f.cm.state.parties = vec![ps[..(n - 1) as usize].to_vec()];
    for &q in &ps {
        f.heard(q, &[]);
    }
    (f, ps)
}

fn gained(f: &mut Fight, p: i64) -> Vec<f64> {
    f.heard(p, &["xp"])
        .iter()
        .map(|m: &Value| m["gained"].as_f64().unwrap_or(0.0))
        .collect()
}

#[test]
fn a_party_splits_a_kills_experience_with_its_bonus() {
    let (mut f, ps) = sharers(3);
    kill(&mut f, ps[0]);
    // 25 for a level 1 goblin at level 1, times 1.08 for two, split evenly.
    for (i, want) in [vec![14.0], vec![14.0], vec![]].into_iter().enumerate() {
        assert_eq!(gained(&mut f, ps[i]), want, "C{}", i + 1);
    }
}

#[test]
fn party_members_far_off_dont_share() {
    let (mut f, ps) = sharers(3);
    f.cm.get_mut(ps[1]).unwrap().body.at[0] += crate::xp::SHARE_FT + 1.0;
    kill(&mut f, ps[0]);
    assert_eq!(
        (gained(&mut f, ps[0]), gained(&mut f, ps[1])),
        (vec![25.0], vec![])
    );
}

#[test]
fn the_bonus_grows_with_the_party() {
    let (mut f, ps) = sharers(6);
    kill(&mut f, ps[0]);
    // 25 times 1.4 for five, split five ways.
    assert_eq!(
        (gained(&mut f, ps[0]), gained(&mut f, ps[4])),
        (vec![7.0], vec![7.0])
    );
}

/// mobs_test.go's: a person who yields gives up at the blow that would kill it: it kneels,
/// counted as a kill, and comes back standing. That it leaves no body to skin is the server's.
#[test]
fn a_yielding_mob_kneels_counted_as_a_kill() {
    let mut f = Fight::new();
    f.set_dice(0.5);
    let creature = wanderdelve_world::Creature {
        yields: true,
        skinnable: true,
        ..goblin("gobl0001", "Goblin", "neutral")
    };
    let placed = wanderdelve_world::Placed {
        respawn: 30.0,
        ..crate::harness::placing("p1", "gobl0001", [100.0, 50.0, 110.0], 3)
    };
    f.cm.add_placed(MEAN, &placed, std::sync::Arc::new(creature), None);
    let p = f.enter(1, Some(class_of(frost())), 1);
    f.heard(p, &[]);
    let now = f.now();
    f.cm.harm(Some(p), MEAN, 1000.0, &mut Default::default(), None, now);
    let u = f.cm.get(MEAN).unwrap();
    let yielded = u.mob.as_ref().unwrap().yielded;
    assert!(
        u.body.dead && yielded && xp_of(&f, p) != 0,
        "dead {}, yielded {yielded}, xp {}",
        u.body.dead,
        xp_of(&f, p)
    );
    let died = f.heard(p, &["died"]);
    assert!(died.len() == 1 && died[0]["yielded"] == true, "died = {died:?}");
    f.pass(31.0);
    let back = f.cm.get(MEAN).unwrap();
    assert!(
        !back.body.dead && !back.mob.as_ref().unwrap().yielded,
        "came back as {:?}",
        back.body
    );
}

/// A placement that classes its creature an elite gives an elite's health and is worth an elite's
/// experience, though its creature is a normal one; and one that makes it a solo pull gives it
/// twice that health and half again its size, but not a boss.
#[test]
fn a_placement_classes_its_creature() {
    let kill = |classification: &str, solo_pull: bool| {
        let mut f = Fight::new();
        f.set_dice(0.5);
        let placed = wanderdelve_world::Placed {
            classification: classification.into(),
            solo_pull,
            ..crate::harness::placing("p1", "gobl0001", [100.0, 50.0, 110.0], 3)
        };
        let creature = goblin("gobl0001", "Goblin", "hostile");
        f.cm.add_placed(-2, &placed, std::sync::Arc::new(creature), None);
        let health = f.cm.get(-2).unwrap().max_health;
        let p = f.enter(1, Some(class_of(frost())), 3);
        let now = f.now();
        f.cm.harm(Some(p), -2, 1e6, &mut Default::default(), None, now);
        let c =
            f.cm.get(-2)
                .unwrap()
                .mob
                .as_ref()
                .unwrap()
                .creature
                .clone()
                .unwrap();
        (
            health,
            xp_of(&f, p),
            c.classification.clone(),
            c.look["scale"].as_f64(),
        )
    };
    let (normal, elite, field) = (kill("", false), kill("elite", false), kill("elite", true));
    assert_eq!(
        elite.0,
        (normal.0 * 1.25).round(),
        "an elite's health, built for one"
    );
    assert_eq!(elite.1, normal.1 * 2, "an elite's experience");
    assert_eq!((normal.2.as_str(), elite.2.as_str()), ("", "elite"));
    assert_eq!(field.0, (normal.0 * 2.5).round(), "a field elite's health");
    assert_eq!(
        (elite.3, field.3),
        (None, Some(1.5)),
        "a solo pull is half again as big"
    );
    let boss = (kill("boss", false), kill("boss", true));
    assert_eq!(boss.0.0, boss.1.0, "a boss is never a solo pull");
}
