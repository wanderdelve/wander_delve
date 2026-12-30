//! Keeping off harm: a bot that does never steps into lava or a harmful area, and gets out of
//! lava with a dash on the way.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_ground::cave_pools::{Liquid, Wet};
use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;
use wanderdelve_rules::combat::Class;

use super::controls::Controls;
use super::fight_tests::{Act, acts, arena, fight, hear};
use super::harm::knows_escape;
use super::test_grounds::dry;

/// Level ground at 0 ft with a cave's lava a foot deep east of x 10.
struct LavaEast;

impl NavGround for LavaEast {
    fn at(&self, x: f64, _: f64) -> Result<Option<Sample>> {
        let mut s = dry(0.0, 0.0);
        if x > 10.0 {
            s.pools = vec![Wet {
                bottom: 0.0,
                ceiling: 30.0,
                level: 1.0,
                liquid: Liquid::Lava,
                flow: None,
                pool: 0,
                light: Default::default(),
            }];
        }
        Ok(Some(s))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

fn on_lava_ground(at: [f64; 3], keeps_off: bool) -> Controls {
    let mut c = Controls::new();
    c.ground = Some(Arc::new(LavaEast));
    c.keep_off_lava = keeps_off;
    c.adopt(at, 0.0);
    c
}

/// Walks the controls east for a second.
fn walk_east(c: &mut Controls) {
    c.move_toward(c.at[0] + 20.0, c.at[2], 0.5, None);
    for _ in 0..10 {
        c.advance(0.1);
    }
}

#[test]
fn keeping_off_lava_it_stops_at_its_edge_and_walks_on_out_of_it() {
    let mut c = on_lava_ground([5.0, 0.0, 0.0], true);
    walk_east(&mut c);
    assert!(c.at[0] <= 10.0, "stepped into the lava, to {:?}", c.at);

    let mut heedless = on_lava_ground([5.0, 0.0, 0.0], false);
    walk_east(&mut heedless);
    assert!(heedless.at[0] > 10.0, "only one keeping off it stops");

    let mut c = on_lava_ground([12.0, 0.0, 0.0], true);
    c.move_toward(2.0, 0.0, 0.5, None);
    for _ in 0..10 {
        c.advance(0.1);
    }
    assert!(c.at[0] < 10.0, "it walks on out, to {:?}", c.at);
}

#[test]
fn keeping_off_harmful_areas_it_stops_at_their_edge() {
    let (mut s, _) = arena();
    let mut f = fight(json!({"keep_off_harm": true}));
    hear(
        &mut s,
        0.0,
        json!({"type": "effectArea", "id": 1, "from": -1, "ability": "flames", "affects": "enemies",
            "at": [20, 0, 0], "radius": 6, "dir": [1, 0], "lasts": 10, "harmful": true}),
    );
    let mut c = on_lava_ground([0.0, 0.0, -30.0], true);
    f.dodging(&s, &mut c, 0.0);
    assert_eq!(c.keep_off.len(), 1, "it's told the area");
    c.at = [0.0, 0.0, 0.0];
    c.move_toward(30.0, 0.0, 0.5, None);
    for _ in 0..10 {
        c.advance(0.1);
    }
    assert!(c.at[0] < 20.0 - 6.0, "walked into the area, to {:?}", c.at);
}

/// The arena's fighter, who knows a dash.
fn dasher() -> Arc<Class> {
    Arc::new(
        serde_json::from_value(json!({"id": "fght0001", "abilities": [
            {"id": "strike", "level": 1, "target": "enemy", "range": "melee"},
            {"id": "skip", "level": 1, "target": "self",
             "effects": [{"type": "move", "kind": "dash", "affects": "self"}]}
        ]}))
        .unwrap(),
    )
}

#[test]
fn in_lava_it_heads_for_the_nearest_dry_ground_dashing_that_way() {
    let (mut s, _) = arena();
    s.class = Some(dasher());
    assert!(knows_escape(s.class.as_ref().unwrap()));
    let mut f = fight(json!({"keep_off_harm": true}));
    let mut c = on_lava_ground([13.0, 0.0, 0.0], true);
    let got = acts(&mut f, &mut s, &mut c, 0.0);
    assert!(got.contains(&Act::Use("skip", 0)), "dashed out: {got:?}");
    assert!(c.yaw.sin() < -0.9, "facing west, the way out, at {}", c.yaw);
    let gx = c.goal.as_ref().expect("going somewhere").x;
    assert!(gx < 10.0, "to the dry ground, at {gx}");

    let mut heedless = fight(json!({}));
    let mut c = on_lava_ground([13.0, 0.0, 0.0], false);
    let got = acts(&mut heedless, &mut s, &mut c, 0.0);
    assert!(
        !got.contains(&Act::Use("skip", 0)),
        "only one keeping off harm minds lava"
    );
}
