//! A boss that summons adds: they come into its fight on its foes, and fight by their own threat.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_world::Creature;

use crate::combat::distance;
use crate::harness::{Fight, class_of, frost, goblin};

const BOSS: i64 = -2;
/// The ids the recorder gives the first mobs made in a fight.
const FIRST_ADDS: [i64; 2] = [-101, -102];

/// The hostile goblin as a boss whose one ability, by priority, calls up `summon`.
fn summoner(summon: Value) -> Creature {
    let mut c = goblin("gobl0001", "Goblin Caller", "hostile");
    c.classification = "boss".into();
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "abilities": [
            {"id": "call", "target": "self", "gcd": 1, "cooldown": 30, "effects": [summon]}
        ]
    })));
    c.tactics.r#type = "priority".into();
    c.tactics.abilities = vec!["call".into()];
    c
}

/// A fight with the boss, an imp creature it can call, and a player with Frost.
fn add_fight(summon: Value) -> (Fight, i64) {
    let mut f = Fight::goblins_alone(0.99, summoner(summon));
    let imp = goblin("imp0001", "Imp", "hostile");
    f.cm.set_creatures(&[Arc::new(imp)]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    (f, p)
}

fn pass(f: &mut Fight, seconds: f64) {
    for _ in 0..(seconds / 0.05) as i64 {
        f.pass(0.05);
    }
}

/// The adds in the fight, alive or dead.
fn adds(f: &Fight) -> Vec<i64> {
    (101..120)
        .map(|n| -n)
        .filter(|&m| {
            f.cm.get(m)
                .is_some_and(|u| u.mob.as_ref().is_some_and(|d| d.add.is_some()))
        })
        .collect()
}

/// Pulls the boss onto the player and lets it call.
fn pull(f: &mut Fight, p: i64) {
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    pass(f, 0.3);
}

#[test]
fn a_bosss_summon_brings_its_creature_into_the_fight_on_its_foes() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "count": 2, "radius": 10}));
    let other = f.enter(2, Some(class_of(frost())), 1);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    f.mind_mut(BOSS).threat.insert(other, 0.0);
    pass(&mut f, 0.3);
    assert_eq!(f.mind(BOSS).target, p);

    assert_eq!(adds(&f), FIRST_ADDS, "two adds came");
    let boss_at = f.at(BOSS);
    let level = f.cm.get(BOSS).unwrap().base.level;
    for m in FIRST_ADDS {
        let u = f.cm.get(m).unwrap();
        assert_eq!(u.body.name, "Imp");
        assert_eq!(u.base.level, level, "an add comes at its summoner's level");
        assert!(
            (distance(u.body.at, boss_at) - 10.0).abs() < 0.5,
            "an add comes 10 ft from its summoner, not {:.1}",
            distance(u.body.at, boss_at)
        );
        let d = u.mob.as_ref().unwrap();
        assert!(d.skip_rewards, "an add gives rewards unless its summon says so");
        assert_eq!(d.home, f.cm.get(BOSS).unwrap().mob.as_ref().unwrap().home);
        let mind = f.mind(m);
        assert_eq!(mind.mode, "fight", "an add came at peace");
        assert_eq!(mind.target, p, "an add goes first for its summoner's target");
        assert!(
            mind.threat.contains_key(&other),
            "an add left out one of its summoner's foes"
        );
    }
    assert!(
        f.cm.state.appeared.iter().any(|&(m, _)| m == FIRST_ADDS[0]),
        "those near weren't shown the add"
    );
    assert_ne!(
        f.at(FIRST_ADDS[0]),
        f.at(FIRST_ADDS[1]),
        "two adds came on top of each other"
    );
}

#[test]
fn an_add_fights_by_its_own_threat() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    let other = f.enter(2, Some(class_of(frost())), 1);
    pull(&mut f, p);
    let add = adds(&f)[0];
    f.mind_mut(add).threat.insert(other, 100.0);
    pass(&mut f, 0.3);
    assert_eq!(f.mind(add).target, other, "the add kept to its summoner's target");
    assert_eq!(f.mind(BOSS).target, p, "the add's threat moved its summoner");
}

#[test]
fn without_a_radius_adds_come_where_their_summoner_stands() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    assert!(distance(f.at(add), f.at(BOSS)) < 0.5);
}

#[test]
fn a_summon_can_let_its_adds_give_rewards() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "skipRewards": false}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    assert!(!f.cm.get(add).unwrap().mob.as_ref().unwrap().skip_rewards);
}

#[test]
fn a_summon_of_a_creature_the_world_lacks_brings_nothing() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "nobody"}));
    pull(&mut f, p);
    assert!(adds(&f).is_empty());
}

#[test]
fn a_player_cant_summon_creatures() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "nobody"}));
    f.add_abilities(
        p,
        json!([{"id": "call", "target": "self", "effects": [{"type": "summon", "creature": "imp0001"}]}]),
    );
    f.use_(p, "call");
    pass(&mut f, 0.3);
    assert!(adds(&f).is_empty());
}
