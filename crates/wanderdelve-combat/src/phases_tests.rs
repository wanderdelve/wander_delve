//! A boss with phases: each starts in order by its health, time or adds, lasts its least before
//! the next, has its own tactics and an ability it starts with, and it all starts over when the
//! fight does; intermissions break in and go back.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_world::Creature;

use crate::combat::distance;
use crate::harness::{Fight, class_of, frost, goblin, placing};

const BOSS: i64 = -2;

/// A harmless ability of the boss's own, which marks that it was used by its cooldown.
fn marker(id: &str) -> Value {
    json!({"id": id, "target": "self", "gcd": 0, "cooldown": 300,
        "effects": [{"type": "heal", "affects": "self", "amount": 1}]})
}

/// The hostile goblin as a boss with `phases` and `intermissions`, knowing the markers swing, roar
/// and bolt, and call, which brings two imps.
fn boss(phases: Value, intermissions: Value) -> Creature {
    let mut c: Creature = serde_json::from_value(json!({
        "id": "gobl0001", "name": "Goblin Chief", "look": {"body": "goblin"}, "reaction": "hostile",
        "classification": "boss", "abilities": ["swing"],
        "tactics": {"type": "priority", "abilities": ["swing"]},
        "phases": phases, "intermissions": intermissions,
    }))
    .unwrap();
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "abilities": [marker("swing"), marker("roar"), marker("bolt"),
            {"id": "call", "target": "self", "gcd": 0, "cooldown": 300,
             "effects": [{"type": "summon", "creature": "imp0001", "count": 2, "radius": 10}]}]
    })));
    c
}

/// A fight with the boss pulled onto a player who won't die.
fn pulled(c: Creature) -> (Fight, i64) {
    pulled_with(c, json!({}))
}

/// pulled, with the boss's placement having `spots`.
fn pulled_with(c: Creature, spots: Value) -> (Fight, i64) {
    let mut f = Fight::new();
    f.set_dice(0.99);
    let mut at = placing("mean", &c.id, [100.0, 0.0, 140.0], 1);
    at.spots = serde_json::from_value(spots).unwrap();
    f.cm.add_placed(BOSS, &at, Arc::new(c), None);
    f.cm.set_creatures(&[Arc::new(goblin("imp0001", "Imp", "hostile"))]);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let u = f.cm.get_mut(p).unwrap();
    (u.base.max_health, u.max_health, u.health) = (1e9, 1e9, 1e9);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    pass(&mut f, 0.2);
    (f, p)
}

fn pass(f: &mut Fight, seconds: f64) {
    for _ in 0..(seconds / 0.05).round() as i64 {
        f.pass(0.05);
    }
}

fn phase(f: &Fight) -> usize {
    f.mind(BOSS).phasing.phase
}

fn used(f: &Fight, id: &str) -> bool {
    f.cm.get(BOSS)
        .and_then(|u| u.fighter.as_ref())
        .is_some_and(|fi| fi.cooldowns.contains_key(id))
}

/// Takes the boss's health down to `share` of its most.
fn down_to(f: &mut Fight, p: i64, share: f64) {
    let u = f.cm.get(BOSS).unwrap();
    let n = u.health - share * u.max_health;
    let now = f.now();
    f.cm.harm(Some(p), BOSS, n, &mut Default::default(), None, now);
}

#[test]
fn health_phases_go_in_order_each_lasting_its_least_with_its_own_tactics_and_start() {
    let (mut f, p) = pulled(boss(
        json!([
            {"name": "Angry", "starts": {"healthBelow": 66}, "enter": "roar",
             "tactics": {"type": "priority", "abilities": ["bolt"]}},
            {"name": "Desperate", "starts": {"healthBelow": 33}, "minSeconds": 2}
        ]),
        json!([]),
    ));
    assert_eq!(phase(&f), 0);
    assert!(
        used(&f, "swing") && !used(&f, "bolt"),
        "it starts with its own tactics"
    );
    down_to(&mut f, p, 0.2);
    pass(&mut f, 0.2);
    assert_eq!(phase(&f), 1, "one blow past both shares starts the first phase");
    assert!(used(&f, "roar"), "it roars as the phase starts");
    assert!(used(&f, "bolt"), "the phase's tactics replace its own");
    pass(&mut f, 3.0);
    assert_eq!(phase(&f), 1, "a phase lasts 4 s before the next");
    pass(&mut f, 1.2);
    assert_eq!(phase(&f), 2, "then the next starts");
    let c =
        f.cm.get(BOSS)
            .unwrap()
            .mob
            .as_ref()
            .unwrap()
            .creature
            .clone()
            .unwrap();
    assert_eq!(
        f.mind(BOSS).phasing.tactics(&c).abilities,
        ["bolt"],
        "a phase with no tactics keeps what it had"
    );
}

#[test]
fn a_phase_starts_by_time_or_its_adds_dying_and_all_start_over_when_the_fight_does() {
    let (mut f, p) = pulled(boss(
        json!([
            {"starts": {"fightSeconds": 3}, "enter": "call"},
            {"starts": {"addsDead": true}}
        ]),
        json!([]),
    ));
    pass(&mut f, 2.0);
    assert_eq!(phase(&f), 0);
    pass(&mut f, 1.5);
    assert_eq!(phase(&f), 1, "three seconds in");
    let adds: Vec<i64> = (101..110)
        .map(|n| -n)
        .filter(|&m| f.cm.get(m).is_some())
        .collect();
    assert_eq!(adds.len(), 2, "it called its adds as it started");
    pass(&mut f, 5.0);
    assert_eq!(phase(&f), 1, "its adds still live");
    for m in adds {
        let n = f.health(m);
        let now = f.now();
        f.cm.harm(Some(p), m, n, &mut Default::default(), None, now);
    }
    pass(&mut f, 0.2);
    assert_eq!(phase(&f), 2, "its adds are dead");

    let now = f.now();
    f.cm.give_up(BOSS, now);
    assert_eq!(phase(&f), 0, "a fight that resets starts its phases over");
}

#[test]
fn a_boss_with_a_track_tells_those_near_as_its_fight_starts_moves_on_and_ends() {
    let mut chief = boss(json!([{"starts": {"healthBelow": 50}}]), json!([]));
    chief.boss_track = Some("stock-audio:black-knight".into());
    let (mut f, p) = pulled(chief.clone());
    let told = |f: &mut Fight| -> Vec<(i64, String)> {
        let heard = f.heard(p, &["bossFight"]);
        assert!(
            heard
                .iter()
                .all(|m| m["track"] == "stock-audio:black-knight" && m["id"] == BOSS)
        );
        heard
            .iter()
            .map(|m| {
                (
                    m["phase"].as_i64().unwrap(),
                    m["end"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    assert_eq!(told(&mut f), [(0, String::new())], "as it starts");
    down_to(&mut f, p, 0.4);
    pass(&mut f, 0.2);
    assert_eq!(told(&mut f), [(1, String::new())], "into its next phase");
    let now = f.now();
    f.cm.give_up(BOSS, now);
    assert_eq!(told(&mut f), [(1, "wiped".to_string())]);
    pass(&mut f, 10.0);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    pass(&mut f, 0.2);
    assert_eq!(told(&mut f), [(0, String::new())], "over again");
    down_to(&mut f, p, 0.0);
    pass(&mut f, 0.2);
    let end = told(&mut f);
    assert_eq!(end.last().map(|(_, e)| e.as_str()), Some("won"), "{end:?}");

    let (mut quiet, p) = pulled(boss(json!([]), json!([])));
    assert!(
        quiet.heard(p, &["bossFight"]).is_empty(),
        "no track, nothing told"
    );
}

#[test]
fn an_intermission_breaks_in_goes_back_and_comes_again() {
    let (mut f, _p) = pulled(boss(
        json!([{"starts": {"fightSeconds": 60}}]),
        json!([{"starts": {"fightSeconds": 2}, "ends": {"phaseSeconds": 4}, "every": 5,
                "enter": "roar", "tactics": {"type": "priority", "abilities": ["bolt"]}}]),
    ));
    let interlude = |f: &Fight| f.mind(BOSS).phasing.interlude;
    pass(&mut f, 1.5);
    assert_eq!(interlude(&f), None);
    pass(&mut f, 1.0);
    assert_eq!(interlude(&f), Some(0), "two seconds in");
    assert!(used(&f, "roar") && used(&f, "bolt"));
    pass(&mut f, 3.0);
    assert_eq!(interlude(&f), Some(0));
    pass(&mut f, 1.2);
    assert_eq!(interlude(&f), None, "it ends four seconds on");
    assert_eq!(phase(&f), 0, "back in the phase it broke into");
    pass(&mut f, 4.0);
    assert_eq!(interlude(&f), None);
    pass(&mut f, 1.2);
    assert_eq!(
        interlude(&f),
        Some(0),
        "five seconds after it ended, it comes again"
    );
}

#[test]
fn an_intermission_uses_its_leave_ability_as_it_ends() {
    let (mut f, _p) = pulled(boss(
        json!([{"starts": {"fightSeconds": 60}}]),
        json!([{"starts": {"fightSeconds": 1}, "ends": {"phaseSeconds": 3}, "leave": "roar",
                "tactics": {"type": "priority", "abilities": ["bolt"]}}]),
    ));
    pass(&mut f, 2.0);
    assert!(f.mind(BOSS).phasing.interlude.is_some() && !used(&f, "roar"));
    pass(&mut f, 4.0);
    assert!(f.mind(BOSS).phasing.interlude.is_none());
    assert!(used(&f, "roar"), "it roars as it comes back");
}

#[test]
fn an_away_phase_takes_the_boss_to_its_spot_out_of_reach_till_it_ends() {
    let (mut f, p) = pulled_with(
        boss(
            json!([]),
            json!([{"starts": {"fightSeconds": 1}, "ends": {"phaseSeconds": 6}, "spot": "pool", "away": true,
                    "tactics": {"type": "priority", "abilities": ["bolt"]}}]),
        ),
        json!({"pool": [100, 0, 170]}),
    );
    pass(&mut f, 1.2);
    let now = f.now();
    assert!(
        f.cm.out_of_reach(BOSS, now),
        "it's away as the intermission starts"
    );
    pass(&mut f, 3.0);
    assert!(
        distance(f.at(BOSS), [100.0, 0.0, 170.0]) < 1.0,
        "it went to its spot"
    );
    assert!(
        used(&f, "bolt"),
        "it fights from there with its intermission's tactics"
    );
    let before = f.health(BOSS);
    let now = f.now();
    f.cm.harm(Some(p), BOSS, 50.0, &mut Default::default(), None, now);
    assert_eq!(f.health(BOSS), before, "nothing hurts it there");
    assert!(f.cm.untargetable(BOSS, now), "nothing targets it there");
    let snare: wanderdelve_rules::combat::Status =
        serde_json::from_value(json!({"id": "snar0001", "kind": "debuff"})).unwrap();
    assert!(
        f.cm.immune_to_status(BOSS, &snare, p, now),
        "nothing puts a status on it there"
    );
    let area = crate::effect_areas::EffectShape {
        center: [100.0, 0.0, 170.0],
        continent: "main".into(),
        affects: "enemies".into(),
        radius: 30.0,
        from: p,
        ..Default::default()
    };
    assert!(
        !f.cm.in_effect_area(&area).contains(&BOSS),
        "no area reaches it there"
    );
    pass(&mut f, 3.2);
    let now = f.now();
    assert!(
        !f.cm.out_of_reach(BOSS, now),
        "back in reach as the intermission ends"
    );
    assert_eq!(f.mind(BOSS).phasing.spot, None, "and free to leave its spot");
    f.cm.harm(Some(p), BOSS, 50.0, &mut Default::default(), None, now);
    assert!(f.health(BOSS) < before);
}

#[test]
fn a_phase_makes_it_untouchable_a_moment_and_a_spot_its_placement_lacks_is_passed_over() {
    let (mut f, p) = pulled(boss(
        json!([{"starts": {"fightSeconds": 1}, "untouchable": 2, "spot": "roof"}]),
        json!([]),
    ));
    let start = f.at(BOSS);
    pass(&mut f, 1.2);
    let now = f.now();
    assert!(f.cm.out_of_reach(BOSS, now), "untouchable as the phase starts");
    let before = f.health(BOSS);
    f.cm.harm(Some(p), BOSS, 50.0, &mut Default::default(), None, now);
    assert_eq!(f.health(BOSS), before);
    pass(&mut f, 2.0);
    let now = f.now();
    assert!(!f.cm.out_of_reach(BOSS, now), "only for its two seconds");
    assert_eq!(f.mind(BOSS).phasing.spot, None, "it has no roof to go to");
    assert!(distance(f.at(BOSS), start) < 30.0);
}

#[test]
fn a_phase_starting_turns_on_a_switch_that_waits_for_it() {
    let (mut f, p) = pulled(boss(
        json!([{"name": "burn", "starts": {"healthBelow": 50}}]),
        json!([]),
    ));
    f.cm.mob_mut(BOSS).unwrap().placing.group = "boss".into();
    let defs = json!([{"id": "burned", "when": {"phase": {"group": "boss", "phase": "burn"}}}]);
    f.cm.add_switches("main", &serde_json::from_value::<Vec<_>>(defs).unwrap(), &[]);
    pass(&mut f, 1.0);
    assert!(!f.cm.switch_on("main", "burned"));
    down_to(&mut f, p, 0.4);
    pass(&mut f, 0.5);
    assert_eq!(phase(&f), 1);
    assert!(f.cm.switch_on("main", "burned"));
}

/// The boss fighting at random, with a layer from level 20 that brings bolt and a phase that
/// roars as it starts.
fn layered_boss() -> Creature {
    let mut c = boss(json!([]), json!([]));
    c.tactics = Default::default();
    c.layers = serde_json::from_value(json!([{"name": "bolts", "minLevel": 20, "abilities": ["bolt"],
        "phases": [{"name": "Roaring", "starts": {"healthBelow": 50}, "enter": "roar"}]}]))
    .unwrap();
    c
}

/// pulled, with the boss placed at `level`.
fn pulled_at(c: Creature, level: i64) -> (Fight, i64) {
    let mut f = Fight::new();
    f.set_dice(0.5);
    let at = placing("mean", &c.id, [100.0, 0.0, 140.0], level);
    f.cm.add_placed(BOSS, &at, Arc::new(c), None);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let u = f.cm.get_mut(p).unwrap();
    (u.base.max_health, u.max_health, u.health) = (1e9, 1e9, 1e9);
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    (f, p)
}

/// A layer's abilities and phases are the boss's only at the levels the layer's on for: under
/// them it never uses them, even at random.
#[test]
fn a_layer_off_at_the_bosss_level_is_never_used() {
    let (mut f, p) = pulled_at(layered_boss(), 10);
    pass(&mut f, 6.0);
    down_to(&mut f, p, 0.4);
    pass(&mut f, 6.0);
    assert!(used(&f, "swing"), "it fights with its own");
    assert!(
        !used(&f, "bolt") && !used(&f, "roar"),
        "but not with a layer that's off"
    );
    assert_eq!(phase(&f), 0, "nor with its phase");
    let (mut f, p) = pulled_at(layered_boss(), 20);
    pass(&mut f, 6.0);
    assert!(
        used(&f, "bolt"),
        "on at its level, the layer's ability is its own"
    );
    down_to(&mut f, p, 0.4);
    pass(&mut f, 0.5);
    assert!(phase(&f) == 1 && used(&f, "roar"), "and so is its phase");
}

/// An ability in a boss's kit only because another it has casts it is never picked on its own,
/// even at random.
#[test]
fn an_ability_only_cast_by_another_is_never_picked_at_random() {
    let mut c = boss(json!([]), json!([]));
    c.tactics = Default::default();
    c.cast_only = vec!["bolt".into()];
    let (mut f, _) = pulled_at(c, 10);
    pass(&mut f, 12.0);
    assert!(used(&f, "swing"), "it fights with its own");
    assert!(!used(&f, "bolt"), "but not with what only another casts");
}

/// A phase at a family of spots goes to the member farthest from whoever the boss fights, and
/// with none on its placement it stays where it is.
#[test]
fn a_phase_at_a_spot_family_goes_to_the_member_farthest_from_its_foe() {
    let far = json!([{"name": "Retreat", "starts": {"healthBelow": 60}, "spot": "far"}]);
    let spots = json!({"far-1": [100.0, 0.0, 150.0], "far-2": [100.0, 0.0, 100.0]});
    let (mut f, p) = pulled_with(boss(far.clone(), json!([])), spots);
    down_to(&mut f, p, 0.5);
    pass(&mut f, 0.2);
    assert_eq!(phase(&f), 1);
    let player = f.at(p);
    let went = f.mind(BOSS).phasing.spot.expect("a spot");
    let other = if went == [100.0, 0.0, 150.0] {
        [100.0, 0.0, 100.0]
    } else {
        [100.0, 0.0, 150.0]
    };
    assert!(
        distance(went, player) > distance(other, player),
        "it took the nearer: {went:?}"
    );
    let (mut f, p) = pulled(boss(far, json!([])));
    down_to(&mut f, p, 0.5);
    pass(&mut f, 0.2);
    assert!(
        phase(&f) == 1 && f.mind(BOSS).phasing.spot.is_none(),
        "with none it stays"
    );
}
