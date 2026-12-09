//! recovering_test.go's tests that need no move reports: health coming back out of combat, and a
//! status's sit pose.

use std::sync::Arc;

use serde_json::json;

use crate::harness::{Fight, class_of, frost};
use crate::{Held, STANDING_REGEN, StatusKey};

#[test]
fn standing_out_of_combat_heals_slowly() {
    let (mut f, p) = Fight::fighting();
    let most = f.cm.get(p).unwrap().max_health;
    f.cm.get_mut(p).unwrap().health = most / 2.0;
    f.heard(p, &[]);
    f.pass(10.01);
    let (got, want) = (f.health(p) - most / 2.0, most * STANDING_REGEN * 10.0);
    assert!(
        (got - want).abs() <= most * STANDING_REGEN * 1.5,
        "healed {got} in 10 s, want about {want}"
    );
    assert!(
        !f.heard(p, &["health"]).is_empty(),
        "the player wasn't told its health"
    );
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
    let was = f.health(p);
    f.pass(3.0);
    assert_eq!(f.health(p), was, "healed in combat");
}

#[test]
fn a_status_with_a_sit_pose_sits_you_down_for_others() {
    let (mut f, p) = Fight::fighting();
    let o = f.enter(2, Some(class_of(frost())), 1);
    f.tick();
    f.heard(o, &[]);
    let kneel =
        serde_json::from_value(json!({"id": "kneel", "name": "Kneel", "kind": "debuff", "pose": "sit"}))
            .unwrap();
    let now = f.now();
    let held = Held::new(Arc::new(kneel), "frst0001", None, now);
    f.cm.add_status(p, StatusKey::new("kneel", 2), held, now);
    f.tick();
    let got = f.heard(o, &["moved"]);
    assert!(got.len() == 1 && got[0]["move"]["sit"] == true, "moved = {got:?}");
    f.cm.take_off(p, &StatusKey::new("kneel", 2));
    f.tick();
    let got = f.heard(o, &["moved"]);
    assert!(
        got.len() == 1 && got[0]["move"].get("sit").is_none_or(|s| s == false),
        "moved after = {got:?}"
    );
}
