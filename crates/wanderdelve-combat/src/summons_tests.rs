//! summons_test.go's tests of summons, pets and their orders, and spirits_test.go's of spirits.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_protocol::messages::{Move, PetFromClient};
use wanderdelve_rules::combat::{Amount, Class, HitContext};

use crate::combat::distance;
use crate::fighter::Entering;
use crate::harness::{Fight, class_of, frost, goblin, placing};
use crate::summons::{KeptSummon, OBEYING_AREA_TAKEN, SUMMON_FOLLOW_FT};
use crate::unit::Casting;

const MEAN: i64 = -2;
const P: i64 = 1;

/// Frost with a wolf, which obeys and stays, and imps, which last a while, to call
/// (summons_test.go's summoningWorld). With `spirit`, the wolf's a spirit (spirits_test.go's).
pub fn summoning_class(spirit: bool) -> Value {
    let mut v = frost();
    v["units"] = json!([
        {"id": "wolf", "name": "Wolf", "look": {"body": "wolf"}, "abilities": ["bite"], "autocast": ["bite"], "spirit": spirit},
        {"id": "imp", "name": "Imp", "look": {"body": "goblin"}}
    ]);
    v["abilities"].as_array_mut().unwrap().extend(
        json!([
            {"id": "callWolf", "target": "none", "requires": [{"not": {"unitsOut": ["wolf"]}}],
             "effects": [{"type": "summon", "unit": "wolf", "obeys": true}]},
            {"id": "freshWolf", "target": "none", "effects": [{"type": "summon", "unit": "wolf", "obeys": true}]},
            {"id": "callImps", "target": "none", "effects": [{"type": "summon", "unit": "imp", "count": 2, "lasts": 5}]},
            {"id": "bite", "target": "enemy", "range": "melee", "cooldown": 6, "cost": [{"resource": "mana", "amount": 1e6}],
             "effects": [{"type": "damage", "affects": "target", "amount": 3}]},
            {"id": "sic", "target": "enemy", "range": 40, "gcd": 0,
             "effects": [{"type": "command", "ability": "lunge", "units": ["wolf"]}]},
            {"id": "lunge", "target": "enemy", "range": "melee", "effects": [{"type": "damage", "affects": "target", "amount": 20}]},
            {"id": "pack", "target": "enemy", "range": 40, "gcd": 0,
             "effects": [{"type": "damage", "affects": "target", "source": "summons", "amount": 4}]},
            {"id": "release", "target": "none", "gcd": 0,
             "effects": [{"type": "consume", "affects": "summons", "units": ["imp"], "count": 1}]},
            {"id": "howl", "target": "none", "gcd": 0, "requires": [{"unitsOut": ["wolf"]}]},
            {"id": "swarm", "target": "enemy", "range": 40, "gcd": 0,
             "effects": [{"type": "damage", "affects": "target", "amount": 1, "perCount": {"unitsOut": ["imp"], "add": 10}}]},
            {"id": "wolfcry", "target": "none", "gcd": 0,
             "effects": [{"type": "status", "affects": "allies", "around": "summon", "radius": 5, "status": "fed"}]},
            {"id": "nearwolf", "target": "ally", "gcd": 0,
             "effects": [{"type": "status", "affects": "target", "status": "fed", "when": [{"nearUnits": ["wolf"], "within": 10}]}]}
        ])
        .as_array()
        .unwrap()
        .iter()
        .cloned(),
    );
    v["statuses"].as_array_mut().unwrap().extend(
        json!([
            {"id": "lead", "name": "Pack Leader", "effects": [
                {"type": "stat", "stat": "damageDone", "multiply": 2, "source": "summons"},
                {"type": "trigger", "on": "dealDamage", "source": "summons", "units": ["wolf"],
                 "effect": {"type": "status", "affects": "self", "status": "fed"}}]},
            {"id": "fed", "name": "Fed", "duration": 10}
        ])
        .as_array()
        .unwrap()
        .iter()
        .cloned(),
    );
    v
}

/// A player calling with the summoning class, among the dummy and the goblins, far from the
/// goblins, its dice coming up 0.99: nothing's avoided (summons_test.go's summoner).
fn summoner_as(spirit: bool) -> Fight {
    let mut f = Fight::new();
    f.set_dice(0.99);
    f.cm.add_dummy(-1, "main", [100.0, 0.0, 120.0]);
    f.cm.add_placed(
        MEAN,
        &placing("mean", "gobl0001", [100.0, 0.0, 140.0], 1),
        Arc::new(goblin("gobl0001", "Goblin", "hostile")),
        None,
    );
    f.cm.add_placed(
        -3,
        &placing("calm", "gobl0002", [100.0, 0.0, 60.0], 1),
        Arc::new(goblin("gobl0002", "Calm Goblin", "neutral")),
        None,
    );
    enter(&mut f, spirit, Vec::new());
    put(&mut f, P, [300.0, 0.0, 300.0]);
    f
}

fn summoner() -> Fight {
    summoner_as(false)
}

/// The player comes in with the summoning class, and the summons it kept.
fn enter(f: &mut Fight, spirit: bool, summons: Vec<KeptSummon>) {
    f.cm.state.players.insert(P, "main".to_string());
    f.cm.add_player(&Entering {
        id: P,
        name: "C1".into(),
        continent: "main".into(),
        at: [100.0, 0.0, 100.0],
        mv: Move {
            gait: "run".into(),
            ..Move::default()
        },
        look: json!({}),
        class: Some(class_of(summoning_class(spirit))),
        level: 1,
        summons,
        ..Entering::default()
    });
}

/// The player leaves, its summons going with it, and gives what's kept of them (leaving.go).
fn gone(f: &mut Fight) -> Vec<KeptSummon> {
    let u = f.cm.remove(P).expect("the player");
    f.cm.state.players.remove(&P);
    u.fighter.expect("a fighter").away
}

fn put(f: &mut Fight, id: i64, at: [f64; 3]) {
    f.cm.get_mut(id).unwrap().body.at = at;
}

fn summons(f: &Fight, units: &[&str]) -> Vec<i64> {
    let units: Vec<String> = units.iter().map(|u| u.to_string()).collect();
    f.cm.summons_of(P, &units)
}

/// Calls the wolf and gives it.
fn call_wolf(f: &mut Fight) -> i64 {
    f.use_(P, "callWolf");
    f.pass(0.1);
    summons(f, &["wolf"])[0]
}

fn summon_part(f: &mut Fight, m: i64) -> &mut crate::Summoned {
    f.cm.get_mut(m)
        .unwrap()
        .mob
        .as_mut()
        .unwrap()
        .summon
        .as_mut()
        .unwrap()
}

fn pet(f: &mut Fight, order: Value) {
    let m: PetFromClient = serde_json::from_value(order).unwrap();
    let now = f.now();
    f.cm.pet_order(P, &m, now);
}

fn harm(f: &mut Fight, from: i64, on: i64, n: f64) {
    let now = f.now();
    f.cm.harm(Some(from), on, n, &mut Default::default(), None, now);
}

#[test]
fn a_summon_comes_beside_its_summoner_and_one_that_stays_is_replaced() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    assert_eq!(summons(&f, &["wolf"]).len(), 1);
    let w = f.cm.get(wolf).unwrap();
    let d = w.mob.as_ref().unwrap();
    assert!(
        wolf < -3 && d.reaction == "friendly" && !w.foe(),
        "the wolf is {wolf}, {}",
        d.reaction
    );
    let gap = distance(w.body.at, f.at(P));
    assert!(gap <= SUMMON_FOLLOW_FT + 1.0, "it came {gap} ft away");
    let want = f.cm.get(P).unwrap().max_health * 0.7;
    assert!(
        (w.max_health - want).abs() <= 1.0,
        "its health is {}, not about {want}",
        w.max_health
    );
    assert!(f.cm.state.appeared.iter().any(|a| a.0 == wolf), "it wasn't shown");
    f.pass(1.6);
    f.heard(P, &[]);
    f.use_(P, "callWolf");
    f.refusal(P, "you already have Wolf out");
    f.use_(P, "freshWolf");
    f.pass(0.1);
    let again = summons(&f, &["wolf"]);
    assert!(
        again.len() == 1 && again[0] != wolf,
        "calling it again left {again:?}"
    );
}

#[test]
fn a_summon_follows_its_summoner() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    put(&mut f, P, [340.0, 0.0, 300.0]);
    f.pass(4.0);
    let gap = distance(f.at(wolf), f.at(P));
    assert!(gap <= SUMMON_FOLLOW_FT + 1.0, "it's {gap} ft behind");
    put(&mut f, P, [900.0, 0.0, 300.0]);
    f.pass(0.1);
    let gap = distance(f.at(wolf), f.at(P));
    assert!(
        gap <= SUMMON_FOLLOW_FT + 1.0,
        "left far behind, it's still {gap} ft off"
    );
}

#[test]
fn a_summons_abilities_are_its_own() {
    let mut f = summoner();
    f.use_(P, "bite");
    f.refusal(P, "you don't know that");
}

#[test]
fn a_summon_defends_its_summoner_and_the_mob_fights_it() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    put(&mut f, P, [100.0, 0.0, 100.0]);
    put(&mut f, wolf, [100.0, 0.0, 95.0]);
    f.pass(0.1);
    assert_eq!(f.mind(MEAN).mode, "fight", "the goblin is {:?}", f.mind(MEAN));
    f.pass(3.0);
    assert_eq!(
        f.mind(wolf).target,
        MEAN,
        "the wolf fights {}",
        f.mind(wolf).target
    );
    let m = f.cm.get(MEAN).unwrap();
    assert!(m.health < m.max_health, "the wolf didn't hurt the goblin");
    let bit = f
        .heard(P, &["used"])
        .iter()
        .any(|m| m["id"] == wolf && m["ability"] == "bite");
    assert!(bit, "it didn't bite, which it uses on its own at no cost");
    assert!(
        f.mind(MEAN).threat.contains_key(&wolf),
        "the goblin's threat = {:?}",
        f.mind(MEAN).threat
    );
}

#[test]
fn a_passive_summon_only_fights_what_its_told() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    summon_part(&mut f, wolf).stance = "passive".into();
    put(&mut f, P, [100.0, 0.0, 100.0]);
    put(&mut f, wolf, [100.0, 0.0, 95.0]);
    f.pass(3.0);
    assert_eq!(f.mind(wolf).target, 0, "a passive wolf fights");
    summon_part(&mut f, wolf).attack = MEAN;
    f.pass(3.0);
    let m = f.cm.get(MEAN).unwrap();
    assert!(
        f.mind(wolf).target == MEAN && m.health < m.max_health,
        "told to attack, it fights {}",
        f.mind(wolf).target
    );
}

#[test]
fn timed_summons_go_when_their_time_is_up() {
    let mut f = summoner();
    f.use_(P, "callImps");
    f.pass(0.1);
    assert_eq!(summons(&f, &["imp"]).len(), 2);
    f.pass(5.0);
    assert!(summons(&f, &[]).is_empty(), "imps still out");
    assert!(
        f.cm.state.vanished.len() >= 2,
        "vanished {:?}",
        f.cm.state.vanished
    );
}

#[test]
fn a_dead_summon_lies_a_moment_then_goes() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    let n = f.health(wolf) + 1.0;
    harm(&mut f, MEAN, wolf, n);
    assert!(f.cm.get(wolf).unwrap().body.dead, "the wolf didn't die");
    assert!(!f.heard(P, &["died"]).is_empty(), "no one heard it die");
    f.pass(3.1);
    assert!(f.cm.get(wolf).is_none(), "its body's still there");
}

#[test]
fn a_summon_goes_when_its_summoner_dies() {
    let mut f = summoner();
    call_wolf(&mut f);
    let n = f.health(P) + 1.0;
    harm(&mut f, MEAN, P, n);
    f.pass(0.1);
    assert!(summons(&f, &[]).is_empty(), "summons still out");
}

#[test]
fn players_cant_attack_their_summons_and_their_areas_miss_them() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    f.cm.attack(P, wolf);
    assert_eq!(
        f.cm.get(P).unwrap().fighter.as_ref().unwrap().attacking,
        0,
        "it auto-attacks its wolf"
    );
    f.pass(1.6);
    f.use_(P, "nova");
    f.pass(0.1);
    let w = f.cm.get(wolf).unwrap();
    assert_eq!(w.health, w.max_health, "its nova hit its wolf");
}

#[test]
fn an_obeying_summon_takes_a_tenth_of_area_damage() {
    let mut f = summoner();
    f.use_(P, "callWolf");
    f.pass(1.6);
    f.use_(P, "callImps");
    f.pass(0.1);
    let area = HitContext {
        kinds: vec!["effectArea".into()],
        ..HitContext::default()
    };
    let (wolf, imp) = (summons(&f, &["wolf"])[0], summons(&f, &["imp"])[0]);
    let now = f.now();
    assert_eq!(
        f.cm.stats_of(wolf, Some(&area), now).damage_taken,
        OBEYING_AREA_TAKEN
    );
    assert_eq!(f.cm.stats_of(imp, Some(&area), now).damage_taken, 1.0);
}

/// The player with its passive wolf beside it near the hostile goblin, which is fighting it
/// (summons_test.go's fightingBeside).
fn fighting_beside() -> (Fight, i64) {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    summon_part(&mut f, wolf).stance = "passive".into();
    put(&mut f, P, [100.0, 0.0, 125.0]);
    put(&mut f, wolf, [100.0, 0.0, 130.0]);
    f.pass(1.5);
    (f, wolf)
}

#[test]
fn a_command_has_the_summon_use_an_ability_on_your_target() {
    let (mut f, wolf) = fighting_beside();
    let before = f.health(MEAN);
    f.use_on(P, "sic", MEAN);
    f.pass(2.0);
    assert_eq!(
        f.mind(wolf).target,
        MEAN,
        "told to lunge, the wolf fights {}",
        f.mind(wolf).target
    );
    let lunged = f
        .heard(P, &["hit"])
        .iter()
        .any(|m| m["from"] == wolf && m["ability"] == "lunge");
    assert!(
        lunged && f.health(MEAN) <= before - 20.0,
        "the goblin went from {before} to {}",
        f.health(MEAN)
    );
}

#[test]
fn summons_can_do_an_effect_in_your_place() {
    let (mut f, wolf) = fighting_beside();
    f.heard(P, &[]);
    f.use_on(P, "pack", MEAN);
    f.pass(0.1);
    let from: Vec<Value> = f
        .heard(P, &["hit"])
        .into_iter()
        .filter(|m| m["ability"] == "pack")
        .map(|m| m["from"].clone())
        .collect();
    assert!(
        from.contains(&json!(wolf)) && !from.contains(&json!(P)),
        "pack's hits came from {from:?}"
    );
}

#[test]
fn consuming_summons_dismisses_them() {
    let mut f = summoner();
    f.use_(P, "callImps");
    f.pass(0.1);
    f.use_(P, "release");
    f.pass(0.1);
    assert_eq!(summons(&f, &["imp"]).len(), 1, "imps left after releasing one");
}

#[test]
fn units_out_counts_and_conditions() {
    let mut f = summoner();
    f.use_(P, "howl");
    f.refusal(P, "you need Wolf out");
    f.use_(P, "callImps");
    f.pass(0.1);
    let swarm = Arc::new(
        f.cm.get(P)
            .unwrap()
            .class()
            .unwrap()
            .ability("swarm")
            .unwrap()
            .clone(),
    );
    let e = swarm.effects[0].clone();
    let key = f.cm.keep_cast(Casting::new(swarm, MEAN, None));
    let now = f.now();
    let got = f.cm.amount_for(P, key, &e, MEAN, 1, now);
    assert_eq!(got.min, 21.0, "with two imps out, swarm does {}", got.min);
}

#[test]
fn a_summoners_statuses_can_be_for_its_summons() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    f.put_on(P, "lead", P);
    let now = f.now();
    assert_eq!(f.cm.stats_of(P, None, now).damage_done, 1.0);
    assert_eq!(f.cm.stats_of(wolf, None, now).damage_done, 2.0);
    let ctx = || HitContext {
        schools: vec!["physical".into()],
        ..HitContext::default()
    };
    let one = Amount {
        min: 1.0,
        max: 1.0,
        ..Amount::default()
    };
    f.cm.strike(wolf, MEAN, one.clone(), ctx(), &mut Default::default(), now);
    assert!(
        f.holds(P, "fed", P),
        "the wolf's hit didn't set off its summoner's trigger"
    );
    f.cm.get_mut(P)
        .unwrap()
        .statuses
        .remove(&crate::StatusKey::new("fed", P));
    f.cm.strike(P, MEAN, one, ctx(), &mut Default::default(), now);
    assert!(
        !f.holds(P, "fed", P),
        "the summoner's own hit set off a trigger for its summons"
    );
}

#[test]
fn pet_orders_and_the_pet_bar() {
    let (mut f, wolf) = fighting_beside();
    let got = f.heard(P, &["pets"]);
    let pets = got.last().expect("a pets message")["pets"].clone();
    assert!(
        pets.as_array().unwrap().len() == 1 && pets[0]["id"] == wolf,
        "pets = {pets}"
    );
    pet(&mut f, json!({"order": "attack", "target": MEAN}));
    f.pass(2.0);
    assert_eq!(
        f.mind(wolf).target,
        MEAN,
        "told to attack, it fights {}",
        f.mind(wolf).target
    );
    pet(&mut f, json!({"order": "stay"}));
    f.pass(0.1);
    let s = summon_part(&mut f, wolf).clone();
    assert!(s.order == "stay" && s.attack == 0, "told to stay, it's {s:?}");
    pet(
        &mut f,
        json!({"order": "autocast", "ability": "bite", "on": false}),
    );
    assert!(
        !summon_part(&mut f, wolf).autocast["bite"],
        "bite still autocasts"
    );
    let got = f.heard(P, &["pets"]);
    assert_eq!(got.last().unwrap()["pets"][0]["autocast"], json!([]));
    pet(&mut f, json!({"order": "stance", "stance": "defensive"}));
    assert_eq!(summon_part(&mut f, wolf).stance, "defensive");
    f.heard(P, &[]);
    pet(&mut f, json!({"order": "use", "ability": "jab"}));
    f.refusal(P, "your pet doesn't know that");
    pet(&mut f, json!({"order": "attack", "target": P}));
    assert!(!f.heard(P, &["refused"]).is_empty(), "it set its wolf on itself");
    pet(&mut f, json!({"order": "dismiss"}));
    assert!(summons(&f, &[]).is_empty(), "out after dismissing");
    let got = f.heard(P, &["pets"]);
    assert_eq!(got.last().unwrap()["pets"], json!([]));
    pet(&mut f, json!({"order": "follow"}));
    f.refusal(P, "you have no pet");
}

#[test]
fn others_see_whose_a_summon_is() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    assert!(
        f.cm.state.appeared.contains(&(wolf, P)),
        "shown {:?}",
        f.cm.state.appeared
    );
}

#[test]
fn a_summon_that_stays_leaves_and_comes_back_with_its_summoner() {
    let mut f = summoner();
    f.use_(P, "callWolf");
    f.pass(1.6);
    f.use_(P, "callImps");
    f.pass(0.1);
    let wolf = summons(&f, &["wolf"])[0];
    let half = f.cm.get(wolf).unwrap().max_health / 2.0;
    f.cm.get_mut(wolf).unwrap().health = half;
    summon_part(&mut f, wolf).stance = "passive".into();
    let kept = gone(&mut f);
    assert_eq!(f.cm.mob_ids().len(), 3, "mobs left after it left");
    enter(&mut f, false, kept);
    f.pass(0.1);
    let out = summons(&f, &[]);
    assert!(
        out.len() == 1 && f.cm.summoned(out[0]).unwrap().def.id == "wolf",
        "{} summons back",
        out.len()
    );
    let back = f.cm.get(out[0]).unwrap();
    let share = back.health / back.max_health;
    let s = f.cm.summoned(out[0]).unwrap();
    assert!(
        (0.45..=0.55).contains(&share) && s.stance == "passive" && s.obeys && s.autocast["bite"],
        "it came back with {share} of its health, {s:?}"
    );
}

#[test]
fn summons_are_saved_with_whats_kept() {
    let mut f = summoner();
    call_wolf(&mut f);
    let kept = gone(&mut f);
    let saved = serde_json::to_value(&kept).unwrap();
    assert_eq!(
        saved,
        json!([{"unit": "wolf", "ability": "callWolf", "obeys": true, "health": 1.0, "stance": "assist", "autocast": ["bite"]}])
    );
    let restored: Vec<KeptSummon> = serde_json::from_value(saved).unwrap();
    f.wait(900.0);
    enter(&mut f, false, restored);
    f.pass(0.1);
    assert_eq!(summons(&f, &["wolf"]).len(), 1, "wolves back after a restart");
}

#[test]
fn a_summon_that_stays_is_gone_while_its_summoner_is_dead() {
    let mut f = summoner();
    call_wolf(&mut f);
    let n = f.health(P) + 1.0;
    harm(&mut f, MEAN, P, n);
    f.pass(0.1);
    assert!(summons(&f, &[]).is_empty(), "summons out while it's dead");
    f.cm.release_for(P);
    let body = f.cm.death(P).unwrap().corpse.clone().expect("a body");
    f.cm.teleport(P, &body.continent, body.at);
    f.cm.resurrect_for(P, false);
    f.pass(0.1);
    assert_eq!(summons(&f, &["wolf"]).len(), 1, "wolves back once it lives");
}

#[test]
fn a_dead_summon_stays_dead() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    let n = f.health(wolf) + 1.0;
    harm(&mut f, MEAN, wolf, n);
    let kept = gone(&mut f);
    enter(&mut f, false, kept);
    f.pass(0.1);
    assert!(summons(&f, &[]).is_empty(), "summons came back");
}

/// An area around "summon" centers on the summoner's summon, and nearUnits asks how near it the
/// target is: away from the wolf, neither reaches its summoner.
#[test]
fn areas_and_conditions_can_center_on_a_summon() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    for near in [false, true] {
        let mut at = f.at(P);
        if !near {
            at[0] += 60.0;
        }
        put(&mut f, wolf, at);
        f.cm.get_mut(P)
            .unwrap()
            .statuses
            .remove(&crate::StatusKey::new("fed", P));
        f.use_(P, "wolfcry");
        f.pass(0.05);
        assert_eq!(f.holds(P, "fed", P), near, "around the wolf, near it {near}");
        f.cm.get_mut(P)
            .unwrap()
            .statuses
            .remove(&crate::StatusKey::new("fed", P));
        f.use_on(P, "nearwolf", P);
        f.pass(0.05);
        assert_eq!(
            f.holds(P, "fed", P),
            near,
            "asking for the wolf near, near it {near}"
        );
    }
}

#[test]
fn a_summons_kill_is_its_summoners() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    let now = f.now();
    f.cm.add_threat(MEAN, Some(wolf), 1.0, now);
    let n = f.health(MEAN) + 1.0;
    harm(&mut f, wolf, MEAN, n);
    let killed = f.cm.state.killed.clone();
    assert!(
        killed.iter().any(|(m, by)| *m == MEAN && by == &vec![P]),
        "killed = {killed:?}"
    );
}

/// A summon's body holds nothing, whoever had a part in its death (loot.go's dropLoot).
#[test]
fn a_summons_body_holds_no_loot() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    let groups = [crate::xp::KillGroup {
        players: vec![P],
        ..crate::xp::KillGroup::default()
    }];
    f.cm.drop_loot(wolf, &groups);
    assert!(
        f.cm.bag_of(&crate::loot::Holder::Body(wolf), P).is_none(),
        "the wolf's body holds loot"
    );
}

/// A player that leaves takes its summons with it, keeping those that stay.
#[test]
fn a_player_that_leaves_takes_its_summons() {
    let mut f = summoner();
    let wolf = call_wolf(&mut f);
    let u = f.cm.remove(P).expect("the player");
    assert!(f.cm.get(wolf).is_none(), "its wolf stayed behind");
    let away = u.fighter.expect("a fighter").away;
    assert!(away.len() == 1 && away[0].unit == "wolf", "kept {away:?}");
}

// spirits_test.go

#[test]
fn a_spirits_threat_goes_on_its_summoner_whom_the_mob_fights() {
    let mut f = summoner_as(true);
    let wolf = call_wolf(&mut f);
    assert!(
        crate::summons::is_spirit(f.cm.get(wolf).unwrap()),
        "the wolf isn't a spirit"
    );
    put(&mut f, P, [100.0, 0.0, 100.0]);
    put(&mut f, wolf, [100.0, 0.0, 95.0]);
    f.pass(3.1);
    assert!(
        f.health(MEAN) < f.cm.get(MEAN).unwrap().max_health,
        "the wolf didn't hurt the goblin"
    );
    let mind = f.mind(MEAN);
    assert!(
        !mind.threat.contains_key(&wolf),
        "the spirit's on the goblin's table: {:?}",
        mind.threat
    );
    assert!(
        mind.threat.get(&P).is_some_and(|&t| t > 0.0) && mind.target == P,
        "the goblin fights {} with threat {:?}, not the summoner",
        mind.target,
        mind.threat
    );
}

#[test]
fn a_spirit_cant_die() {
    let mut f = summoner_as(true);
    let wolf = call_wolf(&mut f);
    let n = f.cm.get(wolf).unwrap().max_health * 10.0;
    harm(&mut f, MEAN, wolf, n);
    f.pass(4.0);
    let w = f.cm.get(wolf).unwrap();
    assert!(
        w.health == 1.0 && !w.body.dead && summons(&f, &["wolf"]).len() == 1,
        "the spirit has {} health, dead {}",
        w.health,
        w.body.dead
    );
}

/// The druid's stock class, as the game reads it.
fn druid() -> Arc<Class> {
    let stock = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../stock/stock-gameplay/records/classes"
    );
    Arc::new(crate::sim::read_class(format!("{stock}/druid.json")).expect("the druid"))
}

/// A hurt Druid's Wisp mends it in a fight, by enough to see: a twenty-fifth of the Druid's health
/// every 6 s (druid_test.go).
#[test]
fn the_wisp_mends_a_hurt_druid_visibly() {
    let mut f = summoner();
    f.cm.remove(P);
    f.cm.add_player(&Entering {
        id: P,
        name: "C1".into(),
        continent: "main".into(),
        at: [300.0, 0.0, 300.0],
        mv: Move {
            gait: "run".into(),
            ..Move::default()
        },
        look: json!({}),
        class: Some(druid()),
        level: 1,
        ..Entering::default()
    });
    f.pass(0.1);
    f.use_on(P, "callwisp", 0);
    f.pass(0.5);
    let wisps = summons(&f, &["uwisp000"]);
    assert_eq!(wisps.len(), 1, "wisps out");
    let most = f.cm.get(P).unwrap().max_health;
    f.cm.get_mut(P).unwrap().health = most / 2.0;
    // Beside a goblin, which fights it: the Wisp mends in a fight.
    put(&mut f, P, [100.0, 0.0, 100.0]);
    put(&mut f, wisps[0], [100.0, 0.0, 95.0]);
    f.heard(P, &[]);
    f.pass(6.5);
    let mut heals = Vec::new();
    for m in f.heard(P, &["hit"]) {
        if m["effect"] == "heal" && m["from"] == wisps[0] {
            assert_eq!(m["on"], P, "the Wisp healed someone else");
            heals.push(m["amount"].as_f64().unwrap());
        }
    }
    assert!(
        !heals.is_empty() && heals[0] >= 0.04 * most,
        "the Wisp healed {heals:?}, want at least {} of the Druid's {most}",
        0.04 * most
    );
}
