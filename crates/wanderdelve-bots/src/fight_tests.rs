//! fight_test.go's tests: the fight bot picks its mob, stands in its range, uses its abilities in
//! order as they're ready, heals itself, and plays by a rotation.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_protocol::messages::{AttackFromClient, Character, ClientMessage, UseFromClient};
use wanderdelve_rules::combat::Class;

use super::controls::{Controls, RUN_FT};
use super::fight::Fight;
use super::state::{State, distance};
use super::strategies::{Config, Strategy, build};
use super::test_grounds::Level;

/// A class with a melee strike, a ranged bolt with a cast, a costly blast, one it knows later,
/// and a heal.
pub fn fighter() -> Arc<Class> {
    Arc::new(
        serde_json::from_value(json!({"id": "fght0001", "abilities": [
            {"id": "strike", "level": 1, "target": "enemy", "range": "melee"},
            {"id": "bolt", "level": 1, "target": "enemy", "range": 40, "castTime": 1.5},
            {"id": "blast", "level": 1, "target": "enemy", "range": 30, "cost": [{"resource": "mana", "amount": 50}]},
            {"id": "later", "level": 9, "target": "enemy", "range": 30},
            {"id": "mend", "level": 1, "target": "ally", "range": 40, "effects": [{"type": "heal"}]}
        ]}))
        .unwrap(),
    )
}

pub fn character(id: i64, name: &str, at: [f64; 3]) -> Character {
    Character {
        id,
        name: name.into(),
        at,
        ..Character::default()
    }
}

/// A bot at the origin with a goblin 50 ft east, a dead one 10 ft north, a dummy 5 ft south, and
/// a player 3 ft west.
pub fn arena() -> (State, Controls) {
    let mut s = State {
        me: Some(Character {
            level: 1,
            health: 100.0,
            max_health: 100.0,
            ..character(1, "Botty", [0.0; 3])
        }),
        class: Some(fighter()),
        ..State::default()
    };
    for c in [
        character(-1, "Goblin", [50.0, 0.0, 0.0]),
        Character {
            dead: true,
            ..character(-2, "Goblin", [0.0, 0.0, -10.0])
        },
        Character {
            dummy: true,
            ..character(-3, "Dummy", [0.0, 0.0, 5.0])
        },
        character(2, "Arwen", [-3.0, 0.0, 0.0]),
    ] {
        s.others.insert(c.id, c);
    }
    (s, Controls::new())
}

pub fn fight(config: serde_json::Value) -> Fight {
    let config: Config = serde_json::from_value(config).unwrap();
    Fight::new(&config).unwrap()
}

/// What the bot sent that wasn't how it moves.
#[derive(Debug, PartialEq)]
pub enum Act {
    Attack(i64),
    Use(&'static str, i64),
    Other(String),
}

pub fn used(ability: &'static str, target: i64) -> Act {
    Act::Use(ability, target)
}

/// Runs a tick, moves the bot on and reports, and gives the uses and attacks it sent.
pub fn acts(f: &mut Fight, s: &mut State, c: &mut Controls, now: f64) -> Vec<Act> {
    f.tick(s, c, now);
    c.advance(0.1);
    c.report(now);
    c.outbox
        .drain(..)
        .filter_map(|m| match m {
            ClientMessage::Move(_) | ClientMessage::Heartbeat(_) | ClientMessage::FindPath(_) => None,
            ClientMessage::Attack(AttackFromClient { target }) => Some(Act::Attack(target)),
            ClientMessage::Use(UseFromClient { ability, target, .. }) => {
                Some(Act::Use(ability.leak(), target))
            }
            other => Some(Act::Other(format!("{other:?}"))),
        })
        .collect()
}

/// Applies a message the server sent, as of now.
pub fn hear(s: &mut State, now: f64, m: serde_json::Value) {
    s.now = now;
    s.apply(&serde_json::from_value(m).unwrap());
}

#[test]
fn fight_picks_the_nearest_living_mob() {
    let (mut s, mut c) = arena();
    let mut f = fight(json!({}));
    acts(&mut f, &mut s, &mut c, 0.0);
    assert_eq!((f.current, c.forward), (-1, 1));
    assert!((c.yaw - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    // With dummies, the dummy's nearer.
    let mut f = fight(json!({"dummies": true}));
    acts(&mut f, &mut s, &mut c, 0.0);
    assert_eq!(f.current, -3);
    // Named, it fights whoever that is.
    let mut f = fight(json!({"target": "arwen"}));
    acts(&mut f, &mut s, &mut c, 0.0);
    assert_eq!(f.current, 2);
    // Out of notice, it stands still.
    s.others.get_mut(&-1).unwrap().at[0] = 500.0;
    let mut f = fight(json!({}));
    let got = acts(&mut f, &mut s, &mut c, 0.0);
    assert_eq!((f.current, c.forward, got.len()), (0, 0, 0));
}

#[test]
fn fight_stands_in_its_range() {
    let (mut s, mut c) = arena();
    let mut f = fight(json!({}));
    let mut now = 0.0;
    while now == 0.0 || (now < 5.0 && c.forward != 0) {
        acts(&mut f, &mut s, &mut c, now);
        now += 0.1;
    }
    let d = distance(c.at, s.others[&-1].at);
    assert!((4.0..=8.0).contains(&d), "a melee class stopped {d} ft away");
    // With nothing melee, it stands a little inside its shortest reach.
    let mut caster = fight(json!({"abilities": ["bolt", "blast"]}));
    let mut c2 = Controls::new();
    s.others.get_mut(&-1).unwrap().at = [100.0, 0.0, 0.0];
    let mut now = 0.0;
    while now == 0.0 || (now < 8.0 && c2.forward != 0) {
        acts(&mut caster, &mut s, &mut c2, now);
        now += 0.1;
    }
    let d = distance(c2.at, s.others[&-1].at);
    assert!((18.0..=25.0).contains(&d), "a caster stopped {d} ft away");
}

#[test]
fn fight_uses_abilities_in_order_as_theyre_ready() {
    let (mut s, mut c) = arena();
    s.others.get_mut(&-1).unwrap().at = [6.0, 0.0, 0.0];
    let mut f = fight(json!({"abilities": ["blast", "bolt", "strike"]}));
    s.resources.insert("mana".into(), 100.0);
    s.max.insert("mana".into(), 1000.0);
    assert_eq!(
        acts(&mut f, &mut s, &mut c, 0.0),
        [Act::Attack(-1), used("blast", -1)]
    );
    assert!((c.yaw - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    // It waits for the server's answer, then for the global cooldown.
    assert!(acts(&mut f, &mut s, &mut c, 0.1).is_empty(), "before the answer");
    hear(
        &mut s,
        0.2,
        json!({"type": "used", "id": 1, "ability": "blast", "target": -1, "gcd": 1.5}),
    );
    hear(&mut s, 0.2, json!({"type": "attacking", "target": -1}));
    s.resources.insert("mana".into(), 40.0);
    assert!(
        acts(&mut f, &mut s, &mut c, 1.0).is_empty(),
        "on the global cooldown"
    );
    // Short of mana for the blast, it casts the bolt.
    assert_eq!(acts(&mut f, &mut s, &mut c, 1.8), [used("bolt", -1)]);
    hear(
        &mut s,
        1.8,
        json!({"type": "used", "id": 1, "ability": "bolt", "target": -1, "gcd": 1.5, "castTime": 1.5}),
    );
    hear(
        &mut s,
        1.8,
        json!({"type": "cooldown", "ability": "bolt", "seconds": 10}),
    );
    // Casting, it stands still and does nothing else, till the cast's end is inside the
    // server's queue window, when it presses its next.
    assert!(acts(&mut f, &mut s, &mut c, 2.5).is_empty());
    assert_eq!(c.forward, 0);
    assert_eq!(acts(&mut f, &mut s, &mut c, 3.0), [used("strike", -1)]);
    // The bolt's on its cooldown, and the server refuses the strike for a while.
    hear(
        &mut s,
        3.4,
        json!({"type": "refused", "ability": "strike", "why": "not yet"}),
    );
    assert!(
        acts(&mut f, &mut s, &mut c, 3.5).is_empty(),
        "with strike refused"
    );
    assert_eq!(acts(&mut f, &mut s, &mut c, 4.5), [used("strike", -1)]);
}

#[test]
fn fight_never_uses_what_it_doesnt_know() {
    let (mut s, mut c) = arena();
    s.others.get_mut(&-1).unwrap().at = [6.0, 0.0, 0.0];
    let mut f = fight(json!({"abilities": ["later", "mend", "strike"]}));
    assert_eq!(
        acts(&mut f, &mut s, &mut c, 0.0),
        [Act::Attack(-1), used("strike", -1)]
    );
}

#[test]
fn fight_goes_on_to_the_next_mob() {
    let (mut s, mut c) = arena();
    s.others.get_mut(&-1).unwrap().at = [6.0, 0.0, 0.0];
    s.others.insert(-4, character(-4, "Goblin", [60.0, 0.0, 0.0]));
    let mut f = fight(json!({}));
    acts(&mut f, &mut s, &mut c, 0.0);
    hear(&mut s, 1.0, json!({"type": "died", "id": -1}));
    acts(&mut f, &mut s, &mut c, 2.0);
    assert_eq!((f.current, c.forward), (-4, 1), "after the first died");
    // Back from the dead, it's a mob like any other.
    hear(
        &mut s,
        3.0,
        json!({"type": "appear", "character": {"id": -1, "name": "Goblin", "at": [6, 0, 0]}}),
    );
    assert!(f.fights(&s.others[&-1]));
}

#[test]
fn fight_heals_itself_when_low() {
    let (mut s, mut c) = arena();
    let mut f = fight(json!({"heal_below": 0.5}));
    hear(
        &mut s,
        0.0,
        json!({"type": "hit", "from": -1, "on": 1, "effect": "damage", "amount": 70, "health": 30, "maxHealth": 100}),
    );
    assert_eq!(acts(&mut f, &mut s, &mut c, 0.0), [used("mend", 1)]);
    assert_eq!(c.forward, 0);
}

#[test]
fn fight_config() {
    for config in [
        json!({"heal_below": 2.0}),
        json!({"abilities": "bolt"}),
        json!({"abilities": ["bolt", 3.0]}),
        json!({"dummies": "yes"}),
        json!({"notice_feet": -5.0}),
        json!({"start_at": [1.0]}),
        json!({"start_at": [1.0, "2"]}),
        json!({"start_at": "here"}),
        json!({"sloppiness": "drunk"}),
        json!({"role": "bard"}),
        json!({"potion_below": 1.5}),
        json!({"potion": 7}),
        json!({"rotation": "open"}),
    ] {
        let config: Config = serde_json::from_value(config).unwrap();
        assert!(build("fight", &config).is_err(), "{config:?}");
    }
}

/// Level ground that stops the bot going east of x = 10.
struct Wall;

impl wanderdelve_nav::NavGround for Wall {
    fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<wanderdelve_ground::Sample>> {
        Level.at(x, z)
    }
    fn enters(&self, _: [f64; 3], to: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
        Ok((to[0] > 10.0).then(|| "a rock".to_string()))
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<bool> {
        Ok(true)
    }
}

#[test]
fn fight_fights_from_where_its_stopped_in_reach() {
    let (mut s, mut c) = arena();
    c.ground = Some(Arc::new(Wall));
    s.others.get_mut(&-1).unwrap().at = [22.0, 0.0, 0.0];
    let mut f = fight(json!({"abilities": ["strike", "blast"]}));
    let mut all = Vec::new();
    let mut now = 0.0;
    while now < 3.0 {
        all.extend(acts(&mut f, &mut s, &mut c, now));
        now += 0.1;
    }
    assert!(
        c.at[0] <= 10.0 && all.contains(&used("blast", -1)),
        "at {:?}, sent {all:?}",
        c.at
    );
}

/// An ability's minimum range runs between bodies' edges, 9 ft more than between the centers of
/// two of players' size, so inside that the bot goes in to use something else.
#[test]
fn fight_goes_in_when_too_near_for_a_minimum_range() {
    for (from, opens) in [(28.0, false), (36.0, true)] {
        let (mut s, mut c) = arena();
        s.class = Some(Arc::new(
            serde_json::from_value(json!({"id": "fght0002", "abilities": [
                {"id": "charge", "level": 1, "target": "enemy", "range": 75, "minRange": 25},
                {"id": "strike", "level": 1, "target": "enemy", "range": "melee"}
            ]}))
            .unwrap(),
        ));
        s.others.get_mut(&-1).unwrap().at = [from, 0.0, 0.0];
        let mut f = fight(json!({"abilities": ["charge", "strike"]}));
        let mut all = Vec::new();
        let mut now = 0.0;
        while now < 4.0 {
            all.extend(acts(&mut f, &mut s, &mut c, now));
            now += 0.1;
        }
        assert_eq!(all.contains(&used("charge", -1)), opens, "from {from}: {all:?}");
        if !opens {
            assert!(all.contains(&used("strike", -1)), "from {from}: {all:?}");
        }
    }
}

#[test]
fn fight_runs_to_start_at_first() {
    let (mut s, mut c) = arena();
    s.others.get_mut(&-1).unwrap().at = [6.0, 0.0, 0.0];
    let mut f = fight(json!({"start_at": [0.0, 60.0]}));
    let mut now = 0.0;
    while now < 4.0 && !f.arrived {
        assert!(acts(&mut f, &mut s, &mut c, now).is_empty(), "fought on the way");
        now += 0.1;
    }
    assert!(
        f.arrived && distance(c.at, [0.0, 0.0, 60.0]) <= 3.0 + RUN_FT * 0.1 + 0.1,
        "{:?}",
        c.at
    );
    acts(&mut f, &mut s, &mut c, now);
    // There, it fights the goblin it passed.
    assert_eq!(f.current, -1);
    // Moved by the server, as when it dies, it sets off again.
    hear(
        &mut s,
        now,
        json!({"type": "teleport", "continent": "main", "at": [0, 0, 0], "yaw": 0}),
    );
    c.adopt([0.0, 0.0, 0.0], 0.0);
    acts(&mut f, &mut s, &mut c, now + 1.0);
    assert!(!f.arrived && c.forward == 1, "after a teleport it sets off again");
}

/// A bolt it opens with, then a strike: it walks in once it's done opening, and opens again on
/// the next pull.
#[test]
fn fight_walks_in_past_an_opener_its_done_with() {
    let dir = std::env::temp_dir().join(format!("wd-rotations-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rotations.json");
    let file = json!({"class": "fght0001", "rotations": [{"name": "open", "spec": "", "lists": {"main": [{"use": "bolt", "if": "time < 1"}, {"use": "strike"}]}}]});
    std::fs::write(&path, file.to_string()).unwrap();
    let (mut s, mut c) = arena();
    s.built = true;
    s.others.remove(&-3);
    s.others.get_mut(&-1).unwrap().at = [30.0, 0.0, 0.0];
    let mut f = fight(json!({"rotation": "open", "rotations": path.to_str().unwrap()}));
    let mut pull = |s: &mut State, c: &mut Controls, from: f64| {
        let mut all = Vec::new();
        let mut now = from;
        while now < from + 6.0 {
            all.extend(acts(&mut f, s, c, now));
            now += 0.1;
        }
        all
    };
    let all = pull(&mut s, &mut c, 0.0);
    assert!(
        all.contains(&used("bolt", -1)) && all.contains(&used("strike", -1)),
        "{all:?}"
    );
    s.others.get_mut(&-1).unwrap().dead = true;
    s.others
        .insert(-4, character(-4, "Goblin", [c.at[0] + 30.0, 0.0, 0.0]));
    let all = pull(&mut s, &mut c, 10.0);
    assert!(
        all.contains(&used("bolt", -4)) && all.contains(&used("strike", -4)),
        "{all:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_bot_steps_out_of_a_mobs_harmful_area_before_it_fights() {
    let (mut s, mut c) = arena();
    let mut f = fight(json!({}));
    let area = |id: i64, from: i64, harmful: bool, warning: f64| {
        json!({"type": "effectArea", "id": id, "from": from, "ability": "flames", "affects": "enemies",
            "at": [8, 0, 0], "radius": 10, "dir": [1, 0], "lasts": 10, "harmful": harmful, "warning": warning})
    };
    hear(&mut s, 0.0, area(1, -1, false, 0.0));
    hear(&mut s, 0.0, area(2, 1, true, 0.0));
    acts(&mut f, &mut s, &mut c, 0.0);
    assert_eq!(f.current, -1, "no harm to it: it fights");
    hear(&mut s, 0.0, area(3, -1, true, 2.0));
    let (was, _) = (c.at, acts(&mut f, &mut s, &mut c, 0.1));
    let gx = c.goal.as_ref().expect("going somewhere").x;
    assert!(gx < -2.0, "straight out from the middle, to {gx}");
    assert!(c.at[0] < was[0], "on its way");
    // Out of it, it fights again.
    c.at = [-8.0, 0.0, 0.0];
    acts(&mut f, &mut s, &mut c, 0.2);
    assert!(c.goal.as_ref().is_none_or(|g| g.x > -8.0), "back to the goblin");
}

#[test]
fn fight_refused_for_sight_walks_in_by_the_way_till_it_sees() {
    let (mut s, mut c) = arena();
    s.others.get_mut(&-1).unwrap().at = [6.0, 0.0, 0.0];
    let mut f = fight(json!({"abilities": ["strike"]}));
    assert_eq!(
        acts(&mut f, &mut s, &mut c, 0.0),
        [Act::Attack(-1), used("strike", -1)]
    );
    assert_eq!(c.forward, 0, "in reach, it stands");
    hear(
        &mut s,
        0.2,
        json!({"type": "refused", "ability": "strike", "why": "you can't see that"}),
    );
    acts(&mut f, &mut s, &mut c, 0.3);
    assert_eq!(c.forward, 1, "refused for sight, it stood where it was");
    let w = c.walk.as_ref().expect("it walks by the way");
    assert_eq!(w.to, [6.0, 0.0, 0.0]);
    // Once it's heard no more such refusals for a while, it stands and fights again.
    acts(&mut f, &mut s, &mut c, 1.5);
    assert_eq!(c.forward, 0);
}
