//! The solo buffs: the two that stand in for the roles a specialization hasn't, in a dungeon for
//! one only.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_rules::combat::{Build, Class};

use crate::harness::Fight;

/// A class with a tank, a healer and a damage specialization, and what every class has.
fn three_roles() -> Arc<Class> {
    let mut c: Class = serde_json::from_value(json!({
        "id": "trio0001", "name": "Trio", "primaryStats": ["strength"],
        "specializations": [
            {"id": "wall", "name": "Wall", "role": "tank"},
            {"id": "balm", "name": "Balm", "role": "healer"},
            {"id": "edge", "name": "Edge", "role": "damage"}
        ]
    }))
    .expect("a class");
    c.with_builtins();
    Arc::new(c)
}

fn solo_held(f: &Fight, p: i64) -> Vec<String> {
    let mut held: Vec<String> =
        f.cm.get(p)
            .unwrap()
            .statuses
            .keys()
            .filter(|k| k.id.starts_with("solo"))
            .map(|k| k.id.clone())
            .collect();
    held.sort();
    held
}

fn as_spec(f: &mut Fight, p: i64, spec: &str) {
    let now = f.now();
    let build = Build {
        specialization: spec.into(),
        ..Default::default()
    };
    f.cm.apply_build(p, &build, now);
    f.cm.show_solo(p, now);
}

#[test]
fn in_a_dungeon_for_one_you_get_the_two_buffs_for_the_roles_your_spec_hasnt() {
    let mut f = Fight::new();
    let p = f.enter(1, Some(three_roles()), 10);
    as_spec(&mut f, p, "wall");
    assert!(
        solo_held(&f, p).is_empty(),
        "solo buffs outside a dungeon for one"
    );
    f.cm.state.solo.insert(p);
    for (spec, want) in [
        ("wall", ["soloDamage", "soloHealing"]),
        ("balm", ["soloDamage", "soloToughness"]),
        ("edge", ["soloHealing", "soloToughness"]),
    ] {
        as_spec(&mut f, p, spec);
        assert_eq!(solo_held(&f, p), want, "as {spec}");
    }
    f.cm.state.solo.remove(&p);
    let now = f.now();
    f.cm.show_solo(p, now);
    assert!(solo_held(&f, p).is_empty(), "kept them on leaving");
}

#[test]
fn the_solo_buffs_toughen_and_are_never_kept() {
    let mut f = Fight::new();
    let p = f.enter(1, Some(three_roles()), 10);
    let most = f.cm.get(p).unwrap().max_health;
    f.cm.state.solo.insert(p);
    as_spec(&mut f, p, "edge");
    f.tick();
    let now = f.now();
    let toughened = f.cm.stats_of(p, None, now);
    assert!(f.cm.get(p).unwrap().max_health > most, "no more health");
    assert!(
        toughened.damage_taken < 1.0,
        "takes as much damage: {}",
        toughened.damage_taken
    );
    let kept = f.cm.keeping(p, now).unwrap();
    assert!(
        kept.statuses.iter().all(|(id, _)| !id.starts_with("solo")),
        "kept {:?}",
        kept.statuses.iter().map(|(id, _)| id).collect::<Vec<_>>()
    );
}

#[test]
fn lone_blade_grows_from_a_tenth_more_damage_at_10_to_two_fifths_at_60() {
    for (level, want) in [(10, 1.1), (20, 1.2), (60, 1.4)] {
        let mut f = Fight::new();
        let p = f.enter(1, Some(three_roles()), level);
        f.cm.state.solo.insert(p);
        as_spec(&mut f, p, "wall");
        let now = f.now();
        let done = f.cm.stats_of(p, None, now).damage_done;
        assert!((done - want).abs() < 1e-9, "at {level}: {done}");
    }
}
