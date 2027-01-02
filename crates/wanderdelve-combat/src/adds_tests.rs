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

/// Lets the player die where it stands.
fn kill(f: &mut Fight, u: i64) {
    f.cm.set_health(u, 0.0);
    let now = f.now();
    f.cm.fall_dead(u, now);
}

/// Kills the boss by a blow from `p`.
fn kill_boss(f: &mut Fight, p: i64) {
    let n = f.cm.get(BOSS).unwrap().health + 1.0;
    let now = f.now();
    f.cm.harm(Some(p), BOSS, n, &mut Default::default(), None, now);
    assert!(f.cm.get(BOSS).unwrap().body.dead, "the boss lived");
}

#[test]
fn adds_go_when_their_summoner_gives_up() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "count": 2}));
    pull(&mut f, p);
    assert_eq!(adds(&f).len(), 2);
    kill(&mut f, p);
    pass(&mut f, 0.3);
    assert_ne!(f.mind(BOSS).mode, "fight", "the boss fought on after the wipe");
    assert!(adds(&f).is_empty(), "adds stayed after their summoner gave up");
    for m in FIRST_ADDS {
        assert!(f.cm.state.vanished.contains(&m), "those near still see add {m}");
    }
}

#[test]
fn adds_fight_on_when_their_summoner_dies_and_go_when_their_foes_are_gone() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    kill_boss(&mut f, p);
    pass(&mut f, 1.0);
    assert_eq!(
        f.mind(add).mode,
        "fight",
        "the add stopped when its summoner died"
    );
    kill(&mut f, p);
    pass(&mut f, 0.3);
    assert!(adds(&f).is_empty(), "an add with no one to fight stayed");
}

#[test]
fn an_add_led_out_of_its_summoners_leash_goes() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    kill_boss(&mut f, p);
    let mut far = f.at(add);
    far[2] += crate::minds::LEASH_FT + 10.0;
    f.cm.place(add, "main", far, 0.0, Default::default());
    pass(&mut f, 0.3);
    assert!(adds(&f).is_empty(), "an add out of its leash stayed");
}

#[test]
fn an_add_with_no_one_left_takes_on_its_summoners_foes_again() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    let late = f.enter(2, Some(class_of(frost())), 1);
    f.mind_mut(BOSS).threat.insert(late, 0.0);
    let now = f.now();
    f.cm.leave_table(add, p, now);
    assert_eq!(
        f.mind(add).mode,
        "fight",
        "the add gave up while its summoner fought on"
    );
    assert!(
        f.mind(add).threat.contains_key(&late),
        "the add missed its summoner's new foe"
    );
    assert!(f.mind(add).threat.contains_key(&p));
}

/// Kills an add by a blow from `p`.
fn kill_add(f: &mut Fight, p: i64, add: i64) {
    let n = f.cm.get(add).unwrap().health + 1.0;
    let now = f.now();
    f.cm.harm(Some(p), add, n, &mut Default::default(), None, now);
    assert!(f.cm.get(add).unwrap().body.dead, "the add lived");
}

/// Who the recorder heard got the kill of a mob.
fn killers(f: &Fight, m: i64) -> Vec<i64> {
    f.cm.state
        .killed
        .iter()
        .find(|(k, _)| *k == m)
        .map(|(_, by)| by.clone())
        .expect("the kill was told")
}

#[test]
fn an_add_gives_no_one_the_kill_and_its_body_soon_goes() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    kill_add(&mut f, p, add);
    assert!(killers(&f, add).is_empty(), "someone got an add's kill");
    pass(&mut f, 1.0);
    assert!(f.cm.get(add).is_some(), "the add's body went at once");
    pass(&mut f, 3.0);
    assert!(f.cm.get(add).is_none(), "the add's body stayed");
    assert!(f.cm.state.vanished.contains(&add));
}

#[test]
fn an_add_worth_its_kill_lies_as_long_as_any_body_and_never_comes_back() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "skipRewards": false}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    kill_add(&mut f, p, add);
    assert_eq!(killers(&f, add), [p]);
    pass(&mut f, 5.0);
    assert!(
        f.cm.get(add).is_some_and(|u| u.body.dead),
        "its body went before it could be looted"
    );
    f.wait(crate::mobs::RESPAWN_SECONDS * 2.0);
    f.tick();
    assert!(f.cm.get(add).is_none(), "the add came back or its body stayed");
}

/// Passes `seconds` with player `p` kept alive, so the fight goes on, giving every add seen.
fn fight_on(f: &mut Fight, p: i64, seconds: f64) -> std::collections::BTreeSet<i64> {
    let most = f.cm.get(p).unwrap().max_health;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..(seconds / 0.05) as i64 {
        f.cm.set_health(p, most);
        f.pass(0.05);
        seen.extend(adds(f));
    }
    assert_eq!(f.mind(BOSS).mode, "fight", "the boss gave up");
    seen
}

/// A fight with the boss calling one imp, and a player whose Newt turns a mob into a newt till
/// damage breaks it.
fn newt_fight() -> (Fight, i64) {
    let class = crate::harness::frost_with(
        json!([{"id": "newt0001", "name": "Newt", "kind": "debuff", "duration": 30,
            "breaksOn": ["damage"], "effects": [{"type": "control", "control": "incapacitate"}]}]),
        json!([{"id": "newt", "target": "enemy", "range": 90,
            "effects": [{"type": "status", "affects": "target", "status": "newt0001"}]}]),
    );
    let mut f = Fight::goblins_alone(0.99, summoner(json!({"type": "summon", "creature": "imp0001"})));
    f.cm.set_creatures(&[Arc::new(goblin("imp0001", "Imp", "hostile"))]);
    let p = f.enter(1, Some(class), 1);
    (f, p)
}

#[test]
fn a_summoner_newted_and_freed_again_and_again_brings_its_add_once() {
    let (mut f, p) = newt_fight();
    pull(&mut f, p);
    let mut seen: std::collections::BTreeSet<i64> = adds(&f).into_iter().collect();
    assert_eq!(seen.len(), 1);
    for _ in 0..3 {
        f.use_on(p, "newt", BOSS);
        seen.extend(fight_on(&mut f, p, 31.0));
    }
    assert_eq!(
        seen.len(),
        1,
        "it brought its add again as it came out of Newt: {seen:?}"
    );
}

#[test]
fn a_summoner_whose_add_dies_brings_no_other_that_fight() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let add = adds(&f)[0];
    kill_add(&mut f, p, add);
    let seen = fight_on(&mut f, p, 65.0);
    assert!(seen.iter().all(|&m| m == add), "it brought another: {seen:?}");
}

#[test]
fn a_summoner_brings_its_add_again_in_its_next_fight() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001"}));
    pull(&mut f, p);
    let now = f.now();
    f.cm.give_up(BOSS, now);
    assert!(f.mind(BOSS).summoned.is_empty(), "giving up forgot nothing");
    pass(&mut f, 0.3);
    assert!(adds(&f).is_empty());
    let mind = &mut f.mind_mut(BOSS);
    mind.mode = String::new();
    pull(&mut f, p);
    assert_eq!(adds(&f).len(), 1, "a new fight brought no add");
}

#[test]
fn a_summon_said_again_brings_its_adds_each_time_its_used() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "again": true}));
    pull(&mut f, p);
    let first = adds(&f);
    assert_eq!(first.len(), 1);
    kill_add(&mut f, p, first[0]);
    let seen = fight_on(&mut f, p, 65.0);
    assert!(
        seen.iter().any(|m| !first.contains(m)),
        "no new wave came: {seen:?}"
    );
}

#[test]
fn a_summon_said_again_waits_for_its_cooldown() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "again": true}));
    pull(&mut f, p);
    assert_eq!(
        fight_on(&mut f, p, 20.0).len(),
        1,
        "it came again before its 30 s cooldown"
    );
    assert_eq!(fight_on(&mut f, p, 15.0).len(), 2, "the second wave didn't come");
}

#[test]
fn a_summon_at_named_spots_brings_one_add_at_each_of_its_summoners_spots() {
    let (mut f, p) =
        add_fight(json!({"type": "summon", "creature": "imp0001", "at": ["east", "west", "gone"]}));
    let spots = [("east", [30.0, 0.0, 0.0]), ("west", [-30.0, 0.0, 0.0])];
    let placing = &mut f.cm.mob_mut(BOSS).unwrap().placing;
    placing.spots = spots.iter().map(|(n, at)| (n.to_string(), *at)).collect();
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    for _ in 0..20 {
        if !adds(&f).is_empty() {
            break;
        }
        f.pass(0.01);
    }
    let came: Vec<[f64; 3]> = adds(&f).iter().map(|&m| f.at(m)).collect();
    assert_eq!(came.len(), 3, "one for each spot named");
    for (_, at) in spots {
        assert!(
            came.iter().any(|c| distance(*c, at) < 1.0),
            "none came at {at:?}: {came:?}"
        );
    }
    let boss_at = f.at(BOSS);
    assert!(
        came.iter().any(|c| distance(*c, boss_at) < 5.0),
        "one at a spot the placement lacks comes where its summoner stands: {came:?}"
    );
}

/// The adds in the fight once its first come, where each stands.
fn first_come(f: &mut Fight, p: i64) -> Vec<[f64; 3]> {
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    for _ in 0..20 {
        if !adds(f).is_empty() {
            break;
        }
        f.pass(0.01);
    }
    adds(f).iter().map(|&m| f.at(m)).collect()
}

/// A summon at a family of spots brings its adds at the placement's members of it, each in turn,
/// and where the placement has none, spreads them round the summoner as with no spots.
#[test]
fn a_summon_at_a_spot_family_picks_among_its_members_or_spreads_them_without() {
    let edge = json!({"type": "summon", "creature": "imp0001", "count": 2, "radius": 10, "at": ["edge"]});
    let (mut f, p) = add_fight(edge.clone());
    let members = [[40.0, 0.0, 0.0], [-40.0, 0.0, 0.0], [0.0, 0.0, 40.0]];
    let placing = &mut f.cm.mob_mut(BOSS).unwrap().placing;
    for (i, at) in members.iter().enumerate() {
        placing.spots.insert(format!("edge-{}", i + 1), *at);
    }
    placing.spots.insert("edgewise".into(), [0.0, 0.0, -40.0]);
    let came = first_come(&mut f, p);
    assert_eq!(came.len(), 2, "its count of them: {came:?}");
    for c in &came {
        assert!(
            members.iter().any(|m| distance(*c, *m) < 3.0),
            "one came off the edge: {c:?}"
        );
    }
    assert!(
        distance(came[0], came[1]) > 1.0,
        "each at a spot of its own: {came:?}"
    );
    let (mut f, p) = add_fight(edge);
    let boss_at = f.at(BOSS);
    let came = first_come(&mut f, p);
    assert_eq!(came.len(), 2);
    for c in came {
        let d = distance(c, boss_at);
        assert!(
            (d - 10.0).abs() < 3.0,
            "spread at its radius with no edge spots: {d}"
        );
    }
}

/// A crystal the boss brings: an object, which stands where it comes and never swings.
fn crystal() -> Creature {
    let mut c = goblin("crys0001", "Crystal", "hostile");
    c.object = true;
    c
}

/// A boss that brings a crystal 20 ft off and channels on it for 10 s, drawing a stack of Drawn
/// each second while it holds.
fn drawer() -> Creature {
    let mut c = goblin("gobl0001", "Goblin Drawer", "hostile");
    c.classification = "boss".into();
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "statuses": [{"id": "drawn", "name": "Drawn", "duration": 60, "stacking": "stack", "maxStacks": 30}],
        "abilities": [
            {"id": "call", "target": "self", "gcd": 1, "cooldown": 300,
             "effects": [{"type": "summon", "creature": "crys0001", "count": 1, "radius": 20}]},
            {"id": "draw", "target": "ally", "range": 60, "gcd": 1, "cooldown": 300,
             "aim": "creature", "aimCreature": "crys0001", "channel": {"duration": 10, "ticks": 10},
             "effects": [{"type": "status", "affects": "self", "status": "drawn"}]}
        ]
    })));
    c.tactics.r#type = "priority".into();
    c.tactics.abilities = vec!["call".into(), "draw".into()];
    c
}

fn drawn(f: &mut Fight) -> i64 {
    f.held(BOSS, "drawn", BOSS).map_or(0, |s| s.stacks)
}

/// An object add stands where it came, never swings, and breaking it stops the channel its
/// boss keeps on it, so the boss draws no more.
#[test]
fn breaking_the_object_a_boss_channels_on_stops_what_it_draws() {
    let mut f = Fight::goblins_alone(0.99, drawer());
    f.cm.set_creatures(&[Arc::new(crystal())]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    pull(&mut f, p);
    let [object] = adds(&f)[..] else {
        panic!("one crystal came: {:?}", adds(&f));
    };
    let came_at = f.at(object);
    pass(&mut f, 4.0);
    assert!(distance(f.at(object), came_at) < 0.01, "the crystal walked");
    assert!(drawn(&mut f) >= 2, "the boss draws on it: {}", drawn(&mut f));
    let n = f.cm.get(object).unwrap().health + 1.0;
    let now = f.now();
    f.cm.harm(Some(p), object, n, &mut Default::default(), None, now);
    assert!(f.cm.get(object).is_none_or(|u| u.body.dead), "the crystal broke");
    let was = drawn(&mut f);
    pass(&mut f, 4.0);
    assert_eq!(drawn(&mut f), was, "it kept drawing from a broken crystal");
}

#[test]
fn a_summon_with_a_health_share_brings_its_adds_hurt() {
    let (mut f, p) =
        add_fight(json!({"type": "summon", "creature": "imp0001", "count": 1, "radius": 10, "health": 40}));
    pull(&mut f, p);
    let u = f.cm.get(FIRST_ADDS[0]).unwrap();
    assert!(
        (u.health - 0.4 * u.max_health).abs() < 1.0,
        "it came at {} of {}",
        u.health,
        u.max_health
    );
}

#[test]
fn an_add_a_summon_brings_for_a_while_goes_when_its_time_is_up() {
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "lasts": 5}));
    pull(&mut f, p);
    assert_eq!(adds(&f).len(), 1);
    pass(&mut f, 4.0);
    assert_eq!(adds(&f).len(), 1, "the add went early");
    pass(&mut f, 1.5);
    assert!(adds(&f).is_empty(), "the add outlasted its summon");
    assert_eq!(f.mind(BOSS).mode, "fight", "its summoner stopped fighting");
}

#[test]
fn an_object_a_boss_brings_goes_when_the_boss_dies_though_its_other_adds_fight_on() {
    let mut f = Fight::goblins_alone(0.99, summoner(json!({"type": "summon", "creature": "imp0001"})));
    let mut crystal = goblin("crys0001", "Crystal", "hostile");
    crystal.object = true;
    let imp = goblin("imp0001", "Imp", "hostile");
    f.cm.set_creatures(&[Arc::new(imp), Arc::new(crystal)]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    pull(&mut f, p);
    let imp = adds(&f)[0];
    let now = f.now();
    let e: wanderdelve_rules::combat::Effect =
        serde_json::from_value(json!({"type": "summon", "creature": "crys0001"})).unwrap();
    f.cm.summon_adds(BOSS, &e, now);
    let crystal = *adds(&f).iter().find(|&&m| m != imp).expect("the crystal came");
    kill_boss(&mut f, p);
    pass(&mut f, 0.5);
    assert!(f.cm.get(crystal).is_none(), "the crystal outlived its boss");
    assert_eq!(
        f.mind(imp).mode,
        "fight",
        "the imp stopped when its summoner died"
    );
}

#[test]
fn a_mobs_fight_time_counts_from_its_pull_so_a_late_ability_waits() {
    let mut boss = summoner(json!({"type": "summon", "creature": "imp0001"}));
    boss.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "abilities": [
            {"id": "call", "target": "self", "gcd": 1, "cooldown": 30,
             "requires": [{"since": "combatStart", "above": 5}],
             "effects": [{"type": "summon", "creature": "imp0001"}]}
        ]
    })));
    let mut f = Fight::goblins_alone(0.99, boss);
    f.cm.set_creatures(&[Arc::new(goblin("imp0001", "Imp", "hostile"))]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    pull(&mut f, p);
    pass(&mut f, 3.0);
    assert!(adds(&f).is_empty(), "the late call came at the pull");
    pass(&mut f, 3.0);
    assert_eq!(adds(&f).len(), 1, "the late call never came");
}

#[test]
fn a_bosss_add_classed_boss_follows_its_health_scale_and_one_classed_normal_doesnt() {
    use crate::creature_health;
    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "count": 1, "radius": 10}));
    let mut partner = goblin("imp0001", "Imp Lord", "hostile");
    partner.classification = "boss".into();
    f.cm.set_creatures(&[Arc::new(partner.clone())]);
    pull(&mut f, p);
    let u = f.cm.get(FIRST_ADDS[0]).unwrap();
    let level = u.base.level;
    assert_eq!(u.max_health, creature_health(&partner, level, 1), "the boss add");
    assert!(
        u.max_health > wanderdelve_rules::combat::mob_health(level) * 6.0,
        "the boss add at {level} wasn't scaled up: {}",
        u.max_health
    );

    let (mut f, p) = add_fight(json!({"type": "summon", "creature": "imp0001", "count": 1, "radius": 10}));
    pull(&mut f, p);
    let u = f.cm.get(FIRST_ADDS[0]).unwrap();
    assert_eq!(
        u.max_health,
        wanderdelve_rules::combat::mob_health(u.base.level),
        "the normal add"
    );
}

#[test]
fn a_summon_sized_as_a_share_of_a_bosss_health_follows_its_scale() {
    use crate::creature_health;
    use wanderdelve_rules::combat::mob_health;
    let mut c = summoner(json!({"type": "summon", "unit": "shade"}));
    let mut kit = (**c.kit.as_ref().unwrap()).clone();
    kit.units = serde_json::from_value(
        json!([{"id": "shade", "name": "Shade", "look": {"body": "wolf"}, "power": {"health": 0.25}}]),
    )
    .unwrap();
    c.kit = Some(Arc::new(kit));
    let mut f = Fight::goblins_alone(0.99, c.clone());
    let p = f.enter(1, Some(class_of(frost())), 1);
    pull(&mut f, p);
    let boss = f.cm.get(BOSS).unwrap();
    let level = boss.base.level;
    assert_eq!(boss.max_health, creature_health(&c, level, 1));
    let shade = f.cm.summons_of(BOSS, &[]);
    assert_eq!(shade.len(), 1, "the shade came");
    let shade = f.cm.get(shade[0]).unwrap();
    assert_eq!(
        shade.max_health,
        (boss.max_health * 0.25).round(),
        "the shade's share"
    );
    assert!(
        shade.max_health > (mob_health(level) * 6.0 * 0.25).round(),
        "the shade at {level} wasn't scaled up with its boss: {}",
        shade.max_health
    );
}
