//! stealth_test.go's tests that need no shade telling: stealth ending on acting, not starting in
//! combat, protection, lingering and reveals, running, and mobs noticing and coming for you.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_protocol::messages::Move;

use crate::StatusKey;
use crate::harness::{Fight, class_of, frost, goblin, placing};
use crate::minds::aggro_radius;
use crate::stealth::{counts_as_stealthed, stealthed};

/// Frost with Hide, a stealth that breaks on nothing of its own, a ward and a linger for it, and
/// abilities to hide, ambush, keep stealth and reveal (stealth_test.go's sneakingWorld).
fn sneaking() -> (Fight, i64) {
    let mut v = frost();
    v["statuses"].as_array_mut().unwrap().extend([
        json!({"id": "hide0001", "name": "Hide", "kind": "buff", "effects": [{"type": "stealth"}]}),
        json!({"id": "ward0001", "name": "Ward", "effects": [{"type": "stealthProtected", "seconds": 3}]}),
        json!({"id": "lngr0001", "name": "Linger", "effects": [{"type": "stealthLinger", "seconds": 3}]}),
    ]);
    v["abilities"].as_array_mut().unwrap().extend([
        json!({"id": "hide", "target": "self", "effects": [{"type": "status", "affects": "self", "status": "hide0001"}]}),
        json!({"id": "ambush", "target": "enemy", "range": 30, "requires": [{"stealthed": true}],
            "effects": [{"type": "damage", "affects": "target", "amount": 1}]}),
        json!({"id": "quiet", "target": "self", "keepsStealth": true, "effects": []}),
        json!({"id": "flare", "target": "none", "effects": [{"type": "reveal", "affects": "enemies", "around": "self", "radius": 200}]}),
    ]);
    let (mut f, p) = Fight::fighting_as(class_of(v));
    f.set_dice(0.99);
    (f, p)
}

fn hidden(f: &Fight, id: i64) -> bool {
    stealthed(f.cm.get(id).unwrap())
}

#[test]
fn stealth_ends_on_acting_but_not_with_keeps_stealth() {
    let (mut f, p) = sneaking();
    f.use_(p, "hide");
    f.pass(2.0);
    f.use_(p, "quiet");
    f.pass(2.0);
    assert!(hidden(&f, p), "an ability that keeps stealth ended it");
    f.use_(p, "nova");
    f.pass(0.1);
    assert!(!hidden(&f, p), "still stealthed after acting");
}

#[test]
fn stealth_cant_start_in_combat_and_counts_for_conditions() {
    let (mut f, p) = sneaking();
    f.cm.add_dummy(-99, "elsewhere", [0.0, 0.0, 0.0]);
    let now = f.now();
    f.cm.get_mut(-99)
        .unwrap()
        .mob
        .as_mut()
        .unwrap()
        .hit_by
        .insert(p, now);
    f.cm.faces(p, -99);
    f.use_(p, "hide");
    f.pass(0.1);
    assert!(!hidden(&f, p), "stealthed in combat");
    f.pass(6.0);
    f.heard(p, &[]);
    f.use_(p, "ambush");
    f.refusal(p, "you need to be stealthed");
}

/// Frost with what every class has, at `level`, and the speed Stealth leaves it.
fn stealth_at_level(level: i64) -> (Fight, i64, f64) {
    let mut class = wanderdelve_rules::combat::Class::clone(&class_of(frost()));
    class.with_builtins();
    let (mut f, _) = Fight::fighting();
    let p = f.enter(2, Some(Arc::new(class)), level);
    f.use_(p, "stealth");
    f.pass(0.1);
    let now = f.now();
    let speed = f.cm.stats_of(p, None, now).movement_speed;
    (f, p, speed)
}

#[test]
fn everyones_stealth_slows_them_less_from_level_30() {
    for (level, speed) in [(1, 60.0), (29, 60.0), (30, 75.0)] {
        let (f, p, got) = stealth_at_level(level);
        assert!(hidden(&f, p), "level {level} didn't stealth");
        assert!((got - speed).abs() < 1e-9, "level {level} moves at {got}%");
    }
}

#[test]
fn using_stealth_again_ends_it_and_so_does_acting() {
    let (mut f, p, _) = stealth_at_level(1);
    f.use_(p, "stealth");
    f.pass(0.1);
    assert!(!hidden(&f, p), "using it again kept it");
    f.pass(7.0);
    f.use_(p, "stealth");
    f.pass(0.1);
    assert!(hidden(&f, p), "it didn't start again after its cooldown");
    f.use_(p, "nova");
    f.pass(0.1);
    assert!(!hidden(&f, p), "acting kept it");
}

/// A goblin that spawns stealthed by its own sneak, 100 ft north of the spawn point, neutral
/// unless `hostile` (stealth_test.go's sneakingWorld).
fn sneaking_goblin(f: &mut Fight, hostile: bool) -> i64 {
    let reaction = if hostile { "hostile" } else { "neutral" };
    let mut c = goblin("gobl0001", "Goblin", reaction);
    c.stealthed = "sneak001".into();
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "statuses": [{"id": "sneak001", "name": "Sneak", "kind": "buff", "effects": [{"type": "stealth"}]}],
    })));
    f.cm.add_placed(
        -2,
        &placing("sneak", "gobl0001", [100.0, 0.0, 200.0], 1),
        Arc::new(c),
        None,
    );
    -2
}

/// sneaking with the goblin in it (stealth_test.go's sneaking).
fn sneaking_with(hostile: bool) -> (Fight, i64, i64) {
    let (mut f, p) = sneaking();
    let goblin = sneaking_goblin(&mut f, hostile);
    (f, p, goblin)
}

#[test]
fn a_stealthed_mob_comes_for_you_unseen_till_it_strikes() {
    let (mut f, p, goblin) = sneaking_with(true);
    f.walk_to(p, 100.0, 150.0); // 50 ft off: near enough for it to notice, too far to spot it
    f.pass(0.1);
    assert_eq!(f.mind(goblin).mode, "fight", "the goblin is {:?}", f.mind(goblin));
    assert!(hidden(&f, goblin), "the goblin left stealth on noticing you");
    f.heard(p, &[]);
    for _ in 0..100 {
        f.pass(0.1);
        if !hidden(&f, goblin) {
            break;
        }
    }
    assert!(!hidden(&f, goblin), "the goblin never left stealth");
    let got = f.heard(p, &["swung"]);
    assert!(
        got.iter().any(|m| m["id"] == goblin),
        "it left stealth without swinging: {got:?}"
    );
}

/// The goblin in plain sight, facing south.
#[allow(clippy::approx_constant)] // the Go tests turn it this far
fn in_plain_sight(f: &mut Fight, goblin: i64) {
    let u = f.cm.get_mut(goblin).unwrap();
    u.statuses.clear();
    u.body.yaw = 3.14159;
    let d = u.mob.as_mut().unwrap();
    let mut c = (**d.creature.as_ref().unwrap()).clone();
    c.stealthed.clear();
    d.creature = Some(Arc::new(c));
}

#[test]
fn a_mob_doesnt_notice_a_stealthed_player_until_it_sees_them() {
    let (mut f, p, goblin) = sneaking_with(true);
    in_plain_sight(&mut f, goblin);
    f.use_(p, "hide");
    f.pass(0.1);
    assert!(hidden(&f, p), "Hide didn't stealth you");
    // The goblin faces south, so walking up to it, you're in front of it.
    f.walk_to(p, 100.0, 150.0); // 50 ft: within its aggro radius, but too far to see through stealth
    f.pass(0.2);
    assert_eq!(
        f.mind(goblin).mode,
        "",
        "it noticed you hidden at 50 ft: {:?}",
        f.mind(goblin)
    );
    f.walk_to(p, 100.0, 175.0);
    f.pass(0.2);
    assert_eq!(f.mind(goblin).mode, "fight", "it didn't notice you at 25 ft");
    assert!(!hidden(&f, p), "still stealthed in combat");
}

/// A mob whose creature sees stealth notices a stealthed player anywhere in its aggro radius, behind
/// it as well, but no further.
#[test]
fn a_stealth_seer_notices_a_stealthed_player_as_if_they_werent() {
    let (mut f, p, goblin) = sneaking_with(true);
    in_plain_sight(&mut f, goblin);
    let d = f.cm.get_mut(goblin).unwrap().mob.as_mut().unwrap();
    let mut c = (**d.creature.as_ref().unwrap()).clone();
    c.sees_stealth = true;
    d.creature = Some(Arc::new(c));
    f.use_(p, "hide");
    f.pass(0.1);
    let radius = aggro_radius(f.cm.get(goblin).unwrap(), f.cm.get(p).unwrap());
    f.walk_to(p, 100.0, 200.0 + radius + 2.0); // behind it, just past its radius
    f.pass(0.2);
    assert_eq!(
        f.mind(goblin).mode,
        "",
        "it noticed you past its {radius:.0} ft radius"
    );
    f.walk_to(p, 100.0, 200.0 + radius - 2.0);
    f.pass(0.2);
    assert_eq!(
        f.mind(goblin).mode,
        "fight",
        "it didn't notice you hidden behind it {:.0} ft off",
        radius - 2.0
    );
}

/// A mob placed to see through stealth does, though its creature doesn't; one placed plainly
/// doesn't.
#[test]
fn a_placement_makes_its_mob_a_stealth_seer() {
    let seer = |sees_stealth: bool| {
        let mut f = Fight::new();
        let placed = wanderdelve_world::Placed {
            sees_stealth,
            ..placing("p1", "gobl0001", [100.0, 50.0, 110.0], 3)
        };
        f.cm.add_placed(
            -2,
            &placed,
            Arc::new(goblin("gobl0001", "Goblin", "hostile")),
            None,
        );
        crate::stealth::sees_stealth(f.cm.get(-2).unwrap())
    };
    assert!(seer(true), "placed to see through stealth, it doesn't");
    assert!(!seer(false), "placed plainly, it sees through stealth");
}

/// A player whose statuses take a share off being noticed is noticed only nearer.
#[test]
fn being_noticed_from_less_far() {
    let (mut f, p, goblin) = sneaking_with(true);
    in_plain_sight(&mut f, goblin);
    let radius = aggro_radius(f.cm.get(goblin).unwrap(), f.cm.get(p).unwrap());
    f.hold_share(p, "noticed", 0.5);
    f.walk_to(p, 100.0, 200.0 - radius * 0.7); // inside its radius, but outside half of it
    f.pass(0.2);
    assert_eq!(
        f.mind(goblin).mode,
        "",
        "it noticed you at {:.0} ft of {radius:.0}, halved",
        radius * 0.7
    );
    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .remove(&StatusKey::new("share-noticed", p));
    f.walk_to(p, 100.0, 200.0 - radius * 0.7 + 0.5);
    f.pass(0.2);
    assert_eq!(
        f.mind(goblin).mode,
        "fight",
        "it didn't notice you once nothing took off its radius"
    );
}

#[test]
fn stealth_protected_linger_and_reveal() {
    let (mut f, p, goblin) = sneaking_with(false);
    f.use_(p, "hide");
    f.pass(2.0);
    f.put_on(p, "ward0001", p);
    f.put_on(p, "lngr0001", p);
    let now = f.now();
    f.cm.unstealth(p, "damage", now);
    assert!(hidden(&f, p), "damage broke protected stealth");
    f.cm.unstealth(p, "reveal", now);
    assert!(
        !hidden(&f, p) && counts_as_stealthed(f.cm.get(p).unwrap(), now),
        "after a reveal, it should only linger"
    );
    f.pass(3.1);
    let now = f.now();
    assert!(
        !counts_as_stealthed(f.cm.get(p).unwrap(), now),
        "it lingered too long"
    );

    // A reveal brings a stealthed mob out.
    assert!(hidden(&f, goblin));
    f.use_(p, "flare");
    f.pass(0.1);
    assert!(!hidden(&f, goblin), "the reveal missed the goblin");
}

/// A player standing or walking is not running; one running is.
#[test]
fn not_running() {
    let (mut f, p) = sneaking();
    for (forward, gait, running) in [(0, "run", false), (1, "run", true), (1, "walk", false)] {
        f.cm.get_mut(p).unwrap().body.mv = Move {
            forward,
            gait: gait.into(),
            ..Move::default()
        };
        let now = f.now();
        let not = f.cm.fighter_state(p, now).iter().any(|s| s == "notRunning");
        assert_eq!(not, !running, "forward {forward}, {gait}");
    }
}
