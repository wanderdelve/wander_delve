//! mobMinds_test.go's tests of mobs noticing, chasing, swinging, leashing, wandering and waiting,
//! with ccmoves_test.go's of held and slowed mobs, incombat_test.go's of being in combat with a
//! goblin, and reach_test.go's of a mob swinging from its own reach.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_rules::combat::{MELEE_FT, MELEE_GAP_FT, PLAYER_REACH, plain};

use crate::combat::distance;
use crate::harness::Fight;
use crate::minds::{AGGRO_MOST_FT, aggro_radius, creature_aggro};
use crate::time::seconds;
use crate::{Creature, Fighter, Mind, MobPart, Unit};
use wanderdelve_world::Leash;

const MEAN: i64 = -2;
const CALM: i64 = -3;

/// Has a mob's creature be another, as the Go tests change the one it points at.
fn change_creature(f: &mut Fight, m: i64, change: impl FnOnce(&mut Creature)) {
    let d = f.cm.get_mut(m).unwrap().mob.as_mut().unwrap();
    let mut c = (**d.creature.as_ref().unwrap()).clone();
    change(&mut c);
    d.creature = Some(Arc::new(c));
}

#[test]
fn a_hostile_mob_notices_chases_and_swings() {
    let (mut f, p) = Fight::goblins(0.99); // nothing's avoided
    f.pass(0.1);
    let mind = f.mind(MEAN);
    assert!(
        mind.mode == "fight" && mind.target == p,
        "the hostile goblin is {mind:?}"
    );
    assert_eq!(f.mind(CALM).mode, "", "the neutral goblin is {:?}", f.mind(CALM));
    let got = f.heard(p, &["moved"]);
    assert!(!got.is_empty() && got[0]["id"] == MEAN, "moves heard = {got:?}");
    f.pass(2.0);
    let gap = distance(f.at(MEAN), f.at(p));
    assert!(gap <= MELEE_FT, "it's {gap} ft away after chasing");
    f.pass(2.1);
    let you = f.cm.get(p).unwrap();
    assert!(you.health < you.max_health, "it hasn't hit you");
    let swings = f.heard(p, &["swung"]);
    assert!(
        !swings.is_empty() && swings[0]["id"] == MEAN && swings[0]["target"] == p,
        "swings = {swings:?}"
    );

    // Led too far, it gives up, can't be targeted on its way home, and heals there.
    f.cm.get_mut(MEAN).unwrap().health = 3.0;
    f.teleport(p, "main", [100.0, 0.0, 400.0]);
    f.cm.get_mut(MEAN).unwrap().body.at = [100.0, 0.0, 300.0];
    f.pass(0.1);
    let now = f.now();
    assert!(
        f.mind(MEAN).mode == "home" && f.cm.untargetable(MEAN, now),
        "led away, it's {:?}",
        f.mind(MEAN)
    );
    f.pass(10.0);
    let m = f.cm.get(MEAN).unwrap();
    let home = m.mob.as_ref().unwrap().home;
    assert!(
        f.mind(MEAN).mode.is_empty() && m.body.at == home && m.health == m.max_health,
        "home, it's {:?} at {:?} with {} health",
        f.mind(MEAN),
        m.body.at,
        m.health
    );
}

/// Passes the time till the goblin swings, and gives your health as it does.
fn till_it_swings(f: &mut Fight, p: i64) -> f64 {
    f.heard(p, &[]);
    for _ in 0..100 {
        f.pass(0.05);
        if !f.heard(p, &["swung"]).is_empty() {
            return f.health(p);
        }
    }
    panic!("it never swung");
}

#[test]
fn a_mobs_swing_lands_a_moment_after_it_starts_unless_its_dead_by_then() {
    let (mut f, p) = Fight::goblins(0.99); // nothing's avoided
    let was = till_it_swings(&mut f, p);
    assert_eq!(was, f.cm.get(p).unwrap().max_health, "it hit as it swung");
    f.pass(0.2);
    assert_eq!(f.health(p), was, "it hit early");
    f.pass(0.15);
    assert!(f.health(p) < was, "it never hit");

    let was = till_it_swings(&mut f, p);
    let now = f.now();
    f.cm.harm(Some(p), MEAN, 1e6, &mut Default::default(), None, now);
    f.pass(0.5);
    assert!(f.health(p) >= was, "a dead goblin hit");
}

#[test]
fn a_neutral_mob_fights_only_once_hit() {
    let (mut f, p) = Fight::goblins(0.5);
    f.mind_mut(MEAN).mode = "home".into(); // the hostile one's out of the way
    let now = f.now();
    f.cm.harm(Some(p), CALM, 1.0, &mut Default::default(), None, now);
    f.pass(0.1);
    let mind = f.mind(CALM);
    assert!(
        mind.mode == "fight" && mind.target == p,
        "hit, the neutral goblin is {mind:?}"
    );
}

#[test]
fn a_mob_at_peace_wanders() {
    let (mut f, _) = Fight::goblins(0.5);
    let far = 20.0;
    f.cm.get_mut(CALM).unwrap().mob.as_mut().unwrap().placing.wander = Some(far);
    f.pass(20.0);
    let home = f.cm.get(CALM).unwrap().mob.as_ref().unwrap().home;
    let gap = wanderdelve_nav::horizontal(f.at(CALM), home);
    assert!(
        (1.0..=far).contains(&gap),
        "after wandering it's {gap} ft from home"
    );
}

#[test]
fn an_npc_stands_still_unless_its_placing_says_it_wanders() {
    let (mut f, _) = Fight::goblins(0.5);
    let mob = f.cm.get_mut(CALM).unwrap().mob.as_mut().unwrap();
    let kind = mob.creature.as_deref().unwrap().clone();
    mob.creature = Some(Arc::new(Creature { npc: true, ..kind }));
    mob.placing.wander = None;
    f.pass(20.0);
    let home = f.cm.get(CALM).unwrap().mob.as_ref().unwrap().home;
    let gap = wanderdelve_nav::horizontal(f.at(CALM), home);
    assert!(gap < 0.01, "with no wander, the NPC strayed {gap} ft from home");

    f.cm.get_mut(CALM).unwrap().mob.as_mut().unwrap().placing.wander = Some(20.0);
    f.pass(20.0);
    let gap = wanderdelve_nav::horizontal(f.at(CALM), home);
    assert!(gap >= 1.0, "told to wander, the NPC stayed {gap} ft from home");
}

/// A mob of a level, of a creature with an aggro radius, against a player of a level.
fn aggro_against(radius: f64, level: i64, theirs: i64) -> f64 {
    let mut m = Unit::new(-2, plain(100.0), 100.0);
    m.base.level = level;
    m.mob = Some(MobPart {
        creature: Some(Arc::new(Creature {
            aggro_radius: radius,
            ..Creature::default()
        })),
        ..MobPart::default()
    });
    let mut u = Unit::new(1, plain(100.0), 100.0);
    u.fighter = Some(Fighter {
        level: theirs,
        ..Fighter::default()
    });
    aggro_radius(&m, &u)
}

#[test]
fn aggro_grows_and_shrinks_with_the_level_gap() {
    for (level, want) in [(10, 40.0), (5, 60.0), (15, 20.0), (40, 10.0), (1, 76.0)] {
        let got = aggro_against(40.0, 10, level);
        assert!(
            (got - want).abs() <= 1e-9,
            "against level {level}: {got}, want {want}"
        );
    }
}

#[test]
fn aggro_goes_no_further_than_200_ft() {
    assert_eq!(aggro_against(150.0, 20, 20), 150.0, "at its level");
    assert_eq!(aggro_against(150.0, 20, 10), AGGRO_MOST_FT, "10 levels under it");
    let c = Creature {
        aggro_radius: 500.0,
        ..Creature::default()
    };
    assert_eq!(creature_aggro(&c), AGGRO_MOST_FT, "a creature that says 500");
}

#[test]
fn a_mob_with_no_one_near_waits() {
    let (mut f, p) = Fight::goblins(0.5);
    f.cm.get_mut(CALM).unwrap().mob.as_mut().unwrap().placing.wander = Some(20.0);
    f.teleport(p, "main", [5000.0, 0.0, 5000.0]);
    f.pass(20.0);
    let home = f.cm.get(CALM).unwrap().mob.as_ref().unwrap().home;
    assert_eq!(f.at(CALM), home, "it wandered with no one near");
}

/// A mob's swings come further apart as its attack speed drops, as a player's do.
#[test]
fn a_slowed_mob_swings_less_often() {
    let swings = |status: Option<Value>| {
        let (mut f, p) = Fight::goblins(0.99); // nothing's avoided
        f.pass(2.5);
        if let Some(status) = status {
            f.put_on_for(MEAN, p, status);
        }
        f.heard(p, &["swung"]);
        f.pass(12.0);
        // not the player's, which it swings back with
        f.heard(p, &["swung"]).iter().filter(|m| m["id"] == MEAN).count()
    };
    let free = swings(None);
    let slowed = swings(Some(
        json!({"id": "drag", "effects": [{"type": "stat", "stat": "attackSpeed", "multiply": 0.5}]}),
    ));
    assert!(
        free >= 5 && slowed <= free / 2 + 1,
        "it swung {free} times free and {slowed} slowed to half"
    );
}

#[test]
fn held_mobs_dont_move_and_slowed_ones_go_slower() {
    type Case = (&'static str, Option<Value>, fn(f64) -> bool);
    let cases: [Case; 5] = [
        ("free", None, |ft| ft > 15.0),
        (
            "rooted",
            Some(json!({"id": "root", "effects": [{"type": "control", "control": "root"}]})),
            |ft| ft == 0.0,
        ),
        (
            "stunned",
            Some(json!({"id": "stun", "effects": [{"type": "control", "control": "stun"}]})),
            |ft| ft == 0.0,
        ),
        (
            "feared",
            Some(json!({"id": "fear", "effects": [{"type": "control", "control": "fear"}]})),
            |ft| ft == 0.0,
        ),
        (
            "slowed",
            Some(
                json!({"id": "slow", "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]}),
            ),
            |ft| ft > 5.0 && ft < 15.0,
        ),
    ];
    for (name, status, moved) in cases {
        let (mut f, p) = Fight::goblins(0.5);
        f.pass(0.1);
        assert_eq!(f.mind(MEAN).mode, "fight", "{name}: it's {:?}", f.mind(MEAN));
        if let Some(status) = status {
            f.put_on_for(MEAN, p, status);
        }
        let from = f.at(MEAN);
        f.pass(1.0);
        let ft = distance(from, f.at(MEAN));
        assert!(moved(ft), "{name}: moved {ft:.1} ft in a second");
        // Others see it go, and step, at the pace it goes.
        let pace = f.cm.get(MEAN).unwrap().body.mv.pace;
        match name {
            "slowed" => assert!((pace - 0.5).abs() < 0.01, "{name}: pace {pace}"),
            "free" => assert_eq!(pace, 0.0, "{name}: the usual pace is left out"),
            _ => {}
        }
    }
}

/// A slow that asks for a normal mob takes a normal one, and not an elite.
#[test]
fn a_slow_can_spare_elites() {
    for (kind, want) in [("", 50.0), ("elite", 100.0)] {
        let (mut f, p) = Fight::goblins(0.5);
        change_creature(&mut f, MEAN, |c| c.classification = kind.into());
        f.pass(0.1);
        f.put_on_for(
            MEAN,
            p,
            json!({"id": "brambled", "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5,
                "when": [{"classification": ["normal"], "on": "self"}]}]}),
        );
        let now = f.now();
        let got = f.cm.stats_of(MEAN, None, now).movement_speed;
        assert_eq!(got, want, "a {kind:?} goblin moves at {got}");
    }
}

#[test]
fn a_mob_swings_from_its_own_reach() {
    let mut f = Fight::new();
    let mut big = Unit::new(-9, plain(100.0), 100.0);
    big.reach = 10.0;
    big.mob = Some(MobPart {
        creature: Some(Arc::new(Creature::default())),
        ..MobPart::default()
    });
    f.cm.insert(big);
    f.cm.insert(Unit::new(9, plain(100.0), 100.0));
    let (got, want) = (f.cm.reach_to(-9, 9), 10.0 + PLAYER_REACH + MELEE_GAP_FT);
    assert_eq!(got, want, "a big mob swings from {got}");
}

/// A player beside the training dummy and a goblin, the goblin back at peace after seeing it
/// come in (incombat_test.go's inTheFightingWorld).
fn in_the_fighting_world() -> (Fight, i64) {
    let (mut f, p) = Fight::goblins(0.5);
    f.pass(0.05);
    let now = f.now();
    f.cm.drop_threat(p, now);
    *f.mind_mut(MEAN) = Mind::default();
    assert!(!f.cm.in_combat(p, now), "in combat before anything happened");
    (f, p)
}

/// You're in combat while a mob has you on its table, however long since anyone hit, and out the
/// moment the last one dies.
#[test]
fn youre_in_combat_until_the_last_mob_fighting_you_dies() {
    let (mut f, p) = in_the_fighting_world();
    let now = f.now();
    f.cm.harm(Some(p), MEAN, 1.0, &mut Default::default(), None, now);
    assert!(
        f.cm.in_combat(p, now.add(seconds(60.0))),
        "out of combat a minute on, with the goblin still fighting"
    );
    let health = f.cm.get(MEAN).unwrap().health;
    f.cm.harm(Some(p), MEAN, health + 1.0, &mut Default::default(), None, now);
    assert!(!f.cm.in_combat(p, now), "still in combat once the goblin died");
}

#[test]
fn youre_out_of_combat_the_moment_a_mob_gives_up() {
    let (mut f, p) = in_the_fighting_world();
    let now = f.now();
    f.cm.harm(Some(MEAN), p, 1.0, &mut Default::default(), None, now);
    assert!(
        f.cm.in_combat(p, now) && f.mind(MEAN).mode == "fight",
        "hurt by the goblin, in combat {}, and it's {:?}",
        f.cm.in_combat(p, now),
        f.mind(MEAN).mode
    );
    f.cm.give_up(MEAN, now);
    assert!(!f.cm.in_combat(p, now), "still in combat once the goblin gave up");
}

#[test]
fn a_miss_puts_you_in_combat() {
    let (mut f, p) = in_the_fighting_world();
    let now = f.now();
    f.cm.draw_in(MEAN, p, now);
    assert!(f.cm.in_combat(p, now), "not in combat after attacking the goblin");
}

#[test]
fn a_mob_hit_by_a_bolt_from_range_comes_to_fight() {
    let (mut f, p) = Fight::goblins(0.99);
    f.teleport(p, "main", [100.0, 0.0, 32.0]); // 28 ft from the calm goblin
    f.pass(0.1);
    f.use_on(p, "bolt", CALM);
    f.pass(4.0);
    let goblin = f.cm.get(CALM).unwrap();
    assert!(goblin.health < goblin.max_health, "the bolt landed");
    let mind = f.mind(CALM);
    assert!(
        mind.mode == "fight" && mind.target == p,
        "hit from range, it's {mind:?}"
    );
}

#[test]
fn a_fighting_mob_finds_its_way_even_when_wanderers_have_used_the_ticks_searches() {
    use crate::minds::PATH_SEARCHES_PER_TICK;
    let (mut f, p) = Fight::goblins(0.99);
    f.teleport(p, "main", [100.0, 0.0, 32.0]);
    f.pass(0.1);
    let dt = crate::time::secs(crate::COMBAT_TICK);
    let to = f.at(p);

    // At peace, it waits its turn.
    f.mind_mut(CALM).path = None;
    f.cm.searches = PATH_SEARCHES_PER_TICK;
    let now = f.now();
    f.cm.walk(CALM, to, 10.0, 5.0, "walk", dt, now);
    assert!(f.mind(CALM).path.is_none(), "a wanderer waits for a search");

    // Fighting, it doesn't.
    let now = f.now();
    f.cm.harm(Some(p), CALM, 1.0, &mut Default::default(), None, now);
    assert_eq!(f.mind(CALM).mode, "fight");
    f.mind_mut(CALM).path = None;
    f.cm.searches = PATH_SEARCHES_PER_TICK;
    let from = f.at(CALM);
    f.cm.walk(CALM, to, 10.0, 5.0, "run", dt, now);
    assert!(f.mind(CALM).path.is_some(), "it found a way");
    assert!(distance(f.at(CALM), to) < distance(from, to), "and set off");
}

/// A fighting goblin standing at `at`, held to a 40 ft square round its home with heights given,
/// after a tick: whether it's still fighting.
fn leashed_goblin_at(at: [f64; 3], heights: Option<[f64; 2]>) -> bool {
    let (mut f, p) = in_the_fighting_world();
    f.cm.get_mut(MEAN).unwrap().mob.as_mut().unwrap().placing.leash = Some(Leash {
        corners: vec![[80.0, 120.0], [120.0, 120.0], [120.0, 160.0], [80.0, 160.0]],
        heights,
    });
    f.teleport(p, "main", [100.0, 0.0, 400.0]); // far out of the room, and 260 ft from home
    let now = f.now();
    f.cm.draw_in(MEAN, p, now);
    let mv = f.cm.get(MEAN).unwrap().body.mv.clone();
    f.cm.place(MEAN, "main", at, 0.0, mv);
    f.pass(0.1);
    f.mind(MEAN).mode == "fight"
}

#[test]
fn a_mob_with_a_leash_gives_up_only_when_it_stands_outside_it() {
    assert!(
        leashed_goblin_at([100.0, 0.0, 155.0], None),
        "gave up inside its leash, though its target is far outside"
    );
    assert!(
        !leashed_goblin_at([100.0, 0.0, 170.0], None),
        "fought on outside its leash"
    );
    assert!(
        leashed_goblin_at([100.0, 2.0, 155.0], Some([0.0, 10.0])),
        "gave up within its heights"
    );
    assert!(
        !leashed_goblin_at([100.0, 20.0, 155.0], Some([0.0, 10.0])),
        "fought on above its heights"
    );
}

/// The calm goblin as an archer, shooting from 90 ft, fighting the player 28 ft off, and whether
/// it's come nearer them after a few seconds, with a wall between them or with none.
fn archer_closes_in(walled: bool) -> bool {
    let (mut f, p) = Fight::goblins(0.99);
    change_creature(&mut f, CALM, |c| c.attack.range.feet = 90.0);
    f.teleport(p, "main", [100.0, 0.0, 32.0]);
    f.pass(0.1);
    let now = f.now();
    f.cm.harm(Some(p), CALM, 1.0, &mut Default::default(), None, now);
    if walled {
        f.cm.state
            .grounds
            .insert("main".into(), Arc::new(crate::sight_tests::Walled));
    }
    let from = distance(f.at(CALM), f.at(p));
    f.pass(3.0);
    assert_eq!(f.mind(CALM).mode, "fight");
    distance(f.at(CALM), f.at(p)) < from - 5.0
}

#[test]
fn an_archer_comes_round_what_hides_its_target_and_stands_off_while_it_sees_them() {
    assert!(archer_closes_in(true), "it waited where it can't see them");
    assert!(
        !archer_closes_in(false),
        "it came in though it could shoot from there"
    );
}
