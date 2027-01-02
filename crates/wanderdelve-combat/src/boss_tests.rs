//! A classic boss fought start to finish: pulled, using its abilities by priority, going into a
//! frenzy under a share of its health, back to full and ready after a wipe, and dropping its loot
//! when it dies.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_rules::items::{Item, Library};
use wanderdelve_world::{Loot, LootItem};

use crate::harness::{Fight, class_of, frost, goblin};
use crate::loot::Holder;

const BOSS: i64 = -2;

/// The hostile goblin as a boss: a strike on an 8 s cooldown, and a frenzy it can use only under
/// 30% health and not frenzied already, first by priority. It drops a sword.
fn boss_fight() -> (Fight, i64) {
    let mut c = goblin("gobl0001", "Goblin King", "hostile");
    c.classification = "boss".into();
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "abilities": [
            {"id": "strike", "target": "enemy", "gcd": 1, "range": 200, "cooldown": 8,
             "effects": [{"type": "damage", "affects": "target", "amount": 1}]},
            {"id": "frenzy", "target": "self", "gcd": 1,
             "requires": [{"health": "self", "below": 30}, {"not": {"status": "frenzied", "on": "self"}}],
             "effects": [{"type": "status", "affects": "self", "status": "frenzied"}]}
        ],
        "statuses": [{"id": "frenzied", "name": "Frenzied", "kind": "buff", "duration": 0,
            "effects": [{"type": "stat", "stat": "damageDone", "multiply": 1.3}]}]
    })));
    c.tactics.r#type = "priority".into();
    c.tactics.abilities = vec!["frenzy".into(), "strike".into()];
    c.loot = Some(Loot {
        items: vec![LootItem {
            item: "stock-gameplay:trainee-sword".into(),
            chance: 1.0,
        }],
        ..Loot::default()
    });
    let mut f = Fight::goblins_alone(0.99, c);
    let mut lib = Library::default();
    lib.add_others(vec![Item {
        id: "stock-gameplay:trainee-sword".into(),
        name: "Trainee Sword".into(),
        quality: "common".into(),
        ..Item::default()
    }]);
    f.cm.set_items(Arc::new(lib));
    let p = f.enter(1, Some(class_of(frost())), 1);
    (f, p)
}

fn pass(f: &mut Fight, seconds: f64) {
    for _ in 0..(seconds / 0.05) as i64 {
        f.pass(0.05);
    }
}

/// What the boss was heard using since last asked, in order.
fn used(f: &mut Fight, p: i64) -> Vec<String> {
    f.heard(p, &["used"])
        .iter()
        .filter(|u| u["id"] == BOSS)
        .map(|u| u["ability"].as_str().unwrap().to_string())
        .collect()
}

fn frenzied(f: &Fight) -> bool {
    f.cm.get(BOSS)
        .unwrap()
        .statuses
        .keys()
        .any(|k| k.id == "frenzied")
}

fn hurt_to(f: &mut Fight, p: i64, share: f64) {
    let boss = f.cm.get(BOSS).unwrap();
    let n = boss.health - share * boss.max_health;
    let now = f.now();
    f.cm.harm(Some(p), BOSS, n, &mut Default::default(), None, now);
}

#[test]
fn a_boss_is_pulled_frenzies_low_resets_on_a_wipe_and_drops_its_loot() {
    let (mut f, p) = boss_fight();
    let now = f.now();
    f.cm.draw_in(BOSS, p, now);
    used(&mut f, p);
    pass(&mut f, 0.3);
    assert_eq!(
        used(&mut f, p),
        ["strike"],
        "pulled, it strikes and doesn't frenzy"
    );

    hurt_to(&mut f, p, 0.5);
    pass(&mut f, 1.5);
    assert!(!frenzied(&f), "frenzied at half health");
    hurt_to(&mut f, p, 0.25);
    pass(&mut f, 1.5);
    assert_eq!(used(&mut f, p), ["frenzy"], "under 30% it frenzies, once");
    assert!(frenzied(&f));
    pass(&mut f, 3.0);
    assert!(!used(&mut f, p).contains(&"frenzy".to_string()), "frenzied again");

    // The wipe: it goes home, back to full and calm, its frenzy gone and its strike ready.
    f.cm.set_health(p, 0.0);
    let now = f.now();
    f.cm.fall_dead(p, now);
    assert!(f.cm.dead(p), "the wipe killed no one");
    pass(&mut f, 3.0);
    let boss = f.cm.get(BOSS).unwrap();
    assert_eq!(boss.health, boss.max_health, "not back to full after the wipe");
    assert!(!frenzied(&f), "still frenzied after the wipe");
    assert!(
        boss.fighter.as_ref().unwrap().cooldowns.is_empty(),
        "cooldowns kept after the wipe"
    );

    // Pulled again by another who comes near, it strikes at once, and dies with its loot.
    let q = f.enter(2, Some(class_of(frost())), 1);
    pass(&mut f, 0.3);
    assert_eq!(f.mind(BOSS).mode, "fight", "it didn't notice the next one");
    assert_eq!(used(&mut f, q), ["strike"], "its strike was still cooling down");
    let now = f.now();
    f.cm.harm(Some(q), BOSS, 1e6, &mut Default::default(), None, now);
    assert!(f.cm.get(BOSS).unwrap().body.dead);
    let bag =
        f.cm.bag_of(&Holder::Body(BOSS), q)
            .cloned()
            .expect("a body to loot");
    assert!(
        bag.items
            .iter()
            .flatten()
            .any(|i| i.item == "stock-gameplay:trainee-sword"),
        "{:?}",
        bag.items
    );
}

#[test]
fn bosses_and_elites_grow_with_the_group_theyre_built_for() {
    use crate::{class_damage, class_health};
    let of = |classification: &str| {
        let mut c = goblin("gobl0001", "Goblin", "hostile");
        c.classification = classification.into();
        c
    };
    let (boss, elite) = (of("boss"), of("elite"));
    for (size, want) in [
        (1, (6.0, 1.5)),
        (3, (8.0, 2.0)),
        (5, (10.0, 2.5)),
        (7, (14.0, 2.5)),
    ] {
        assert_eq!(
            (class_health(&boss, size), class_damage(&boss, size)),
            want,
            "a boss for {size}"
        );
    }
    for (size, want) in [(1, (1.25, 1.25)), (5, (9.0, 5.0)), (7, (12.0, 5.0))] {
        assert_eq!(
            (class_health(&elite, size), class_damage(&elite, size)),
            want,
            "an elite for {size}"
        );
    }
}

#[test]
fn a_boss_uses_an_ability_only_when_built_for_a_group_its_bounds_hold() {
    for (built, strikes) in [(1, false), (3, true)] {
        let (mut f, p) = boss_fight();
        let d = f.cm.get_mut(BOSS).unwrap().mob.as_mut().unwrap();
        let mut c = (**d.creature.as_ref().unwrap()).clone();
        c.abilities = vec![serde_json::from_value(json!({"id": "strike", "groupSizes": [3, null]})).unwrap()];
        d.creature = Some(Arc::new(c));
        d.built = built;
        let now = f.now();
        f.cm.draw_in(BOSS, p, now);
        used(&mut f, p);
        pass(&mut f, 0.3);
        assert_eq!(
            used(&mut f, p).contains(&"strike".to_string()),
            strikes,
            "built for {built}"
        );
    }
}

#[test]
fn a_bosss_health_holds_its_fight_length_at_every_level_and_an_elites_follows_the_base_line() {
    use crate::creature_health;
    use wanderdelve_rules::combat::mob_health;
    let of = |classification: &str| {
        let mut c = goblin("gobl0001", "Goblin", "hostile");
        c.classification = classification.into();
        c
    };
    let (boss, elite, normal) = (of("boss"), of("elite"), of(""));
    for (level, scale) in [
        (1, 1.437),
        (5, 1.437),
        (10, 1.437),
        (35, 1.0),
        (60, 0.886),
        (70, 0.847),
    ] {
        let want = mob_health(level) * 6.0 * scale;
        let got = creature_health(&boss, level, 1);
        assert!(
            (got - want).abs() <= want * 0.001 + 1.0,
            "a boss at {level}: {got}, not {want}"
        );
        assert_eq!(
            creature_health(&elite, level, 1),
            (mob_health(level) * 1.25).round(),
            "an elite at {level}"
        );
        assert_eq!(
            creature_health(&normal, level, 1),
            mob_health(level),
            "a normal mob at {level}"
        );
    }
    assert_eq!(
        creature_health(&boss, 35, 1),
        mob_health(35) * 6.0,
        "a boss at 35 moved"
    );
}
