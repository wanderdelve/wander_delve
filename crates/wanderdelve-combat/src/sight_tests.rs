//! sight_test.go's tests of walls stopping abilities, swings and effect areas, and the parts of
//! incombat_test.go that need no mob minds.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::json;
use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::HitFromServer;

use crate::effect_areas::EffectShape;
use crate::harness::Fight;
use crate::time::{SECOND, seconds};
use crate::{CANT_SEE, DUMMY_FORGETS, DUMMY_HEALTH, MobPart, Unit, Use};

/// Open ground no one sees across (sight_test.go's wall).
pub(crate) struct Walled;

impl NavGround for Walled {
    fn at(&self, _: f64, _: f64) -> Result<Option<Sample>> {
        Ok(Some(Sample {
            water: f64::NAN,
            ..Sample::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(false)
    }
}

fn wall(f: &mut Fight) {
    f.cm.state.grounds.insert("main".into(), Arc::new(Walled));
}

/// The player and the dummy in melee range, facing it, with a wall between them.
fn behind_wall() -> (Fight, i64) {
    let (mut f, p) = Fight::fighting();
    let u = f.cm.get(p).unwrap();
    let (at, yaw) = (u.body.at, u.body.yaw);
    f.cm.get_mut(-1).unwrap().body.at = [at[0] + 3.0 * yaw.sin(), at[1], at[2] + 3.0 * yaw.cos()];
    wall(&mut f);
    (f, p)
}

#[test]
fn sight_stops_abilities() {
    let (mut f, p) = behind_wall();
    f.add_abilities(
        p,
        json!([{"id": "peek", "name": "Peek", "target": "enemy", "gcd": 0, "range": 1000}]),
    );
    let peek = Use {
        ability: "peek".into(),
        target: -1,
        spot: None,
    };
    let now = f.now();
    assert_eq!(f.cm.check(p, &peek, now).err().as_deref(), Some(CANT_SEE));
    f.cm.state.grounds.clear();
    let now = f.now();
    assert!(f.cm.check(p, &peek, now).is_ok(), "with the wall gone");
}

#[test]
fn sight_stops_a_cast_let_go() {
    let (mut f, p) = Fight::fighting();
    f.add_abilities(
        p,
        json!([{"id": "slowpoke", "name": "Slowpoke", "target": "enemy", "gcd": 0, "castTime": 1, "range": 1000,
            "effects": [{"type": "damage", "affects": "target", "amount": 5}]}]),
    );
    f.use_(p, "slowpoke");
    wall(&mut f);
    let was = f.damage(-1);
    f.pass(1.5);
    assert_eq!(f.damage(-1), was, "it hit through the wall");
    f.refusal(p, CANT_SEE);
}

#[test]
fn sight_stops_swings() {
    let (mut f, p) = behind_wall();
    f.cm.start_attacking(p, -1);
    let was = f.damage(-1);
    f.pass(3.0);
    assert_eq!(f.damage(-1), was, "it swung through the wall");
    f.refusal(p, CANT_SEE);
}

#[test]
fn sight_keeps_effect_areas_out() {
    let (mut f, p) = behind_wall();
    let a = EffectShape {
        center: f.cm.get(p).unwrap().body.at,
        continent: "main".into(),
        affects: "enemies".into(),
        radius: 1000.0,
        ..EffectShape::default()
    };
    assert!(f.cm.in_effect_area(&a).is_empty(), "with the wall up");
    f.cm.state.grounds.clear();
    assert_eq!(f.cm.in_effect_area(&a), [-1], "with the wall down");
}

/// A training dummy keeps you on its table until you have gone DUMMY_FORGETS without hitting it,
/// and sparring with it keeps you there too.
#[test]
fn a_dummy_lets_you_go_once_you_stop_hitting_it() {
    let (mut f, p) = Fight::fighting();
    let now = f.now();
    assert!(!f.cm.in_combat(p, now), "in combat before anything happened");
    f.cm.harm(Some(p), -1, 1.0, &mut HitFromServer::default(), None, now);
    let later = now.add(DUMMY_FORGETS - SECOND);
    assert!(
        f.cm.in_combat(p, later) && f.cm.mob_fighting(-1, later),
        "out of combat before the dummy forgot"
    );
    let later = now.add(DUMMY_FORGETS);
    assert!(
        !f.cm.in_combat(p, later) && !f.cm.mob_fighting(-1, later),
        "still in combat after the dummy forgot"
    );
    let at = f.cm.get(-1).unwrap().body.at;
    let u = f.cm.get_mut(p).unwrap();
    u.fighter.as_mut().unwrap().sparring = true;
    u.body.at = at;
    let minute = now.add(seconds(60.0));
    f.cm.spar(p, minute);
    assert!(f.cm.in_combat(p, minute), "sparring with the dummy isn't combat");
}

/// A mob that hurts you starts you attacking it, if you weren't attacking anything.
#[test]
fn being_hurt_starts_you_attacking_if_you_werent() {
    let (mut f, p) = Fight::fighting();
    let mut goblin = Unit::new(-2, wanderdelve_rules::combat::plain(DUMMY_HEALTH), DUMMY_HEALTH);
    goblin.body.continent = "main".into();
    goblin.body.at = [100.0, 0.0, 110.0];
    goblin.mob = Some(MobPart::default());
    f.cm.insert(goblin);
    f.heard(p, &[]);
    let now = f.now();
    f.cm.harm(Some(-2), p, 1.0, &mut HitFromServer::default(), None, now);
    let got = f.heard(p, &["attacking"]);
    let attacking = f.cm.get(p).unwrap().fighter.as_ref().unwrap().attacking;
    assert!(
        attacking == -2 && got.len() == 1 && got[0]["target"] == -2,
        "attacking {attacking}, told {got:?}"
    );
    f.cm.start_attacking(p, -1);
    f.cm.harm(Some(-2), p, 1.0, &mut HitFromServer::default(), None, now);
    let attacking = f.cm.get(p).unwrap().fighter.as_ref().unwrap().attacking;
    assert_eq!(attacking, -1, "turned from the dummy");
}

/// Open ground with a wall 6.5 ft high across every line of sight, which takes feet as the ground's does.
struct LowWalled;

impl NavGround for LowWalled {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        Walled.at(x, z)
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        use wanderdelve_ground::{SIGHT_CHEST_FT, SIGHT_EYE_FT};
        Ok((from[1] + SIGHT_EYE_FT + to[1] + SIGHT_CHEST_FT) / 2.0 > 6.5)
    }
}

#[test]
fn a_mob_notices_no_one_over_a_wall_higher_than_its_eyes() {
    let (mut f, p) = Fight::goblins(0.99); // the hostile one's -2
    f.cm.state.grounds.insert("main".into(), Arc::new(LowWalled));
    assert_eq!(f.cm.noticed(-2), None);
    f.cm.state.grounds.clear();
    assert_eq!(f.cm.noticed(-2), Some(p), "with the wall gone");
}

/// Open ground with a door across it all, there for those without the flag `open`.
struct Doored;

impl Doored {
    fn shut(flags: &BTreeSet<String>) -> bool {
        !flags.contains("open")
    }
}

impl NavGround for Doored {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        Walled.at(x, z)
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
    fn enters_for(&self, _: [f64; 3], _: [f64; 3], flags: &BTreeSet<String>) -> Result<Option<String>> {
        Ok(Self::shut(flags).then(|| "a door".into()))
    }
    fn sees_for(&self, _: [f64; 3], _: [f64; 3], flags: &BTreeSet<String>) -> Result<bool> {
        Ok(!Self::shut(flags))
    }
}

#[test]
fn a_door_there_for_you_stops_your_sight_and_blinks_but_no_creature() {
    let (mut f, p) = behind_wall();
    f.cm.state.grounds.insert("main".into(), Arc::new(Doored));
    f.add_abilities(
        p,
        json!([
            {"id": "peek", "name": "Peek", "target": "enemy", "gcd": 0, "range": 1000},
            {"id": "blink", "name": "Blink", "target": "self", "gcd": 0,
             "effects": [{"type": "move", "kind": "blink", "distance": 12, "affects": "self"}]}
        ]),
    );
    let of = |ability: &str, target| Use {
        ability: ability.into(),
        target,
        spot: None,
    };
    let was = f.cm.get(p).unwrap().body.at;
    f.cm.use_ability(p, &of("peek", -1));
    f.refusal(p, CANT_SEE);
    f.cm.use_ability(p, &of("blink", 0));
    f.pass(0.05);
    assert_eq!(f.cm.get(p).unwrap().body.at, was, "the door's in the way");
    let there = f.cm.get(-1).unwrap().body.at;
    assert!(f.cm.sees("main", there, was), "nothing hides you from a creature");

    f.cm.set_flag(p, "open", true);
    f.cm.use_ability(p, &of("peek", -1));
    assert!(f.heard(p, &["refused"]).is_empty());
    f.cm.use_ability(p, &of("blink", 0));
    f.pass(0.05);
    let at = f.cm.get(p).unwrap().body.at;
    assert!((at[0] - was[0]).hypot(at[2] - was[2]) > 11.0, "{was:?} to {at:?}");
}
