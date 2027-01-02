//! effectAreas_test.go's tests of effect areas and auras.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::effect_areas::EffectShape;
use crate::facts::reach_of;
use crate::harness::{Fight, frost_with};

/// A fight with an ability that puts an effect area down, a status to keep, and the dummy at the
/// player's feet (effectAreas_test.go's effectAreaFight).
fn effect_area_fight(mut e: Value) -> (Fight, i64) {
    e["type"] = json!("effectArea");
    if e.get("affects").is_none() {
        e["affects"] = json!("enemies");
    }
    let (mut f, p) = Fight::fighting_as(frost_with(
        json!([{"id": "inside", "name": "Inside", "kind": "debuff", "duration": 1}]),
        json!([{"id": "lay", "name": "Lay", "target": "self", "gcd": 0, "effects": [e]}]),
    ));
    let at = f.cm.get(p).unwrap().body.at;
    f.cm.get_mut(-1).unwrap().body.at = at;
    (f, p)
}

fn ouch_every(n: f64) -> Value {
    json!({"type": "damage", "affects": "self", "amount": n})
}

#[test]
fn effect_area_ticks_then_ends() {
    let (mut f, p) =
        effect_area_fight(json!({"radius": 10, "lasts": 3, "every": 1, "effect": ouch_every(5.0)}));
    let was = f.damage(-1);
    f.heard(p, &[]);
    f.use_(p, "lay");
    f.pass(0.05);
    let got = f.heard(p, &["effectArea"]);
    assert!(
        got.len() == 1
            && got[0]["radius"] == 10.0
            && got[0]["lasts"] == 3.0
            && got[0]["affects"] == "enemies",
        "effect area = {got:?}"
    );
    f.pass(2.1);
    assert_eq!(f.damage(-1) - was, 10.0, "in 2 s");
    f.pass(3.0);
    let got = f.damage(-1) - was;
    assert!(got <= 15.0, "dealt {got}, more than its 3 ticks");
    assert!(f.cm.areas.is_empty(), "it stayed");
    assert_eq!(f.heard(p, &["effectAreaGone"]).len(), 1);
}

#[test]
fn effect_area_keeps_a_status_on_those_inside() {
    let (mut f, p) = effect_area_fight(json!({"radius": 10, "lasts": 5, "status": "inside"}));
    f.use_(p, "lay");
    f.pass(0.1);
    assert!(f.holds(-1, "inside", p), "no status");
    f.pass(2.0); // past its own 1 s
    assert!(f.holds(-1, "inside", p), "it ran out while still inside");
    f.cm.get_mut(-1).unwrap().body.at[0] += 50.0;
    f.pass(0.1);
    assert!(!f.holds(-1, "inside", p), "it stayed after leaving");
    f.cm.get_mut(-1).unwrap().body.at[0] -= 50.0;
    f.pass(0.1);
    assert!(f.holds(-1, "inside", p), "not back on coming back");
    f.pass(4.0);
    assert!(!f.holds(-1, "inside", p), "it outlasted the effect area");
}

#[test]
fn effect_area_on_enter_lands_once() {
    let (mut f, p) = effect_area_fight(json!({"radius": 10, "lasts": 5, "onEnter": ouch_every(7.0)}));
    let was = f.damage(-1);
    f.use_(p, "lay");
    f.pass(1.0);
    assert_eq!(f.damage(-1) - was, 7.0);
}

#[test]
fn effect_area_limit_ends_the_oldest() {
    let (mut f, p) = effect_area_fight(json!({"radius": 10, "lasts": 50, "limit": 2}));
    for _ in 0..3 {
        f.use_(p, "lay");
        f.pass(0.05);
    }
    assert_eq!(f.cm.areas.len(), 2);
}

#[test]
fn effect_area_copies_only_stack_if_they_overlap() {
    for overlaps in [false, true] {
        let (mut f, p) = effect_area_fight(
            json!({"radius": 10, "lasts": 50, "every": 1, "effect": ouch_every(5.0), "overlaps": overlaps}),
        );
        f.use_(p, "lay");
        f.pass(0.05);
        f.use_(p, "lay");
        f.pass(0.05);
        let was = f.damage(-1);
        f.pass(1.2);
        let want = if overlaps { 10.0 } else { 5.0 };
        assert_eq!(f.damage(-1) - was, want, "overlaps {overlaps}");
    }
}

#[test]
fn line_only_covers_its_strip() {
    let (mut f, p) =
        effect_area_fight(json!({"radius": 30, "width": 4, "line": true, "lasts": 50, "status": "inside"}));
    f.cm.get_mut(p).unwrap().body.yaw = 0.0;
    let start = f.cm.get(p).unwrap().body.at;
    f.use_(p, "lay");
    f.pass(0.05);
    let body = reach_of(f.cm.get(-1)); // it's inside while any part of its body is
    for (dx, dz, want) in [
        (0.0, 20.0, true),
        (1.5, 20.0, true),
        (2.0 + body - 0.5, 20.0, true),
        (2.0 + body + 0.5, 20.0, false),
        (0.0, 30.0 + body - 0.5, true),
        (0.0, 30.0 + body + 0.5, false),
        (0.0, -body - 0.5, false),
    ] {
        f.cm.get_mut(-1).unwrap().body.at = [start[0] + dx, start[1], start[2] + dz];
        f.pass(0.1);
        assert_eq!(f.holds(-1, "inside", p), want, "at {dx}, {dz}");
    }
}

#[test]
fn leaving_ends_your_effect_areas() {
    let (mut f, p) = effect_area_fight(json!({"radius": 10, "lasts": 50}));
    f.use_(p, "lay");
    f.pass(0.05);
    f.cm.remove(p);
    f.pass(0.1);
    assert!(f.cm.areas.is_empty(), "it stayed");
}

#[test]
fn aura_keeps_a_status_on_those_near() {
    let class = frost_with(
        json!([
            {"id": "glow", "name": "Glow", "kind": "buff", "duration": 5,
             "effects": [{"type": "aura", "radius": 30, "affects": "allies", "status": "warm"}]},
            {"id": "warm", "name": "Warm", "kind": "buff"}
        ]),
        json!([{"id": "shine", "name": "Shine", "target": "self", "gcd": 0,
            "effects": [{"type": "status", "affects": "self", "status": "glow"}]}]),
    );
    let (mut f, p) = Fight::fighting_as(class.clone());
    let other = f.enter(2, Some(class), 1);
    f.tick();
    f.use_(p, "shine");
    let at = f.cm.get(p).unwrap().body.at;
    f.cm.get_mut(other).unwrap().body.at = at;
    f.pass(0.1);
    assert!(
        f.holds(p, "warm", p) && f.holds(other, "warm", p),
        "it didn't reach them both"
    );
    f.cm.get_mut(other).unwrap().body.at[0] += 40.0;
    f.pass(0.1);
    assert!(!f.holds(other, "warm", p), "it stayed on someone who left");
    assert!(f.holds(p, "warm", p), "the holder lost it");
    f.cm.get_mut(other).unwrap().body.at = at;
    f.pass(0.1);
    f.pass(5.0);
    assert!(
        !f.holds(p, "warm", p) && !f.holds(other, "warm", p),
        "it outlasted the aura"
    );
}

#[test]
fn aura_effect_lands_each_every() {
    let class = frost_with(
        json!([{"id": "burns", "name": "Burns", "kind": "buff",
            "effects": [{"type": "aura", "radius": 30, "affects": "enemies", "every": 1, "effect": ouch_every(3.0)}]}]),
        json!([{"id": "flare", "name": "Flare", "target": "self", "gcd": 0,
            "effects": [{"type": "status", "affects": "self", "status": "burns"}]}]),
    );
    let (mut f, p) = Fight::fighting_as(class.clone());
    f.enter(2, Some(class), 1);
    f.tick();
    let at = f.cm.get(p).unwrap().body.at;
    f.cm.get_mut(-1).unwrap().body.at = at;
    let was = f.damage(-1);
    f.use_(p, "flare");
    f.pass(2.2);
    assert_eq!(f.damage(-1) - was, 6.0);
}

#[test]
fn an_effect_area_reaches_any_part_of_a_body() {
    let ring = EffectShape {
        radius: 10.0,
        ..EffectShape::default()
    };
    for (at, body, want) in [
        (13.0, 4.5, true),
        (13.0, 2.0, false),
        (10.0, 0.0, true),
        (25.0, 10.0, false),
        (19.0, 10.0, true),
    ] {
        assert_eq!(
            ring.reaches([at, 0.0, 0.0], body).1,
            want,
            "a ring of 10 ft, a body of {body} ft at {at} ft"
        );
    }
    let strip = EffectShape {
        radius: 20.0,
        line: true,
        width: 4.0,
        dir: [1.0, 0.0],
        ..EffectShape::default()
    };
    for (at, want) in [
        ([23.0, 0.0, 0.0], true),
        ([26.0, 0.0, 0.0], false),
        ([10.0, 0.0, 5.0], true),
        ([10.0, 0.0, 7.0], false),
        ([-3.0, 0.0, 0.0], true),
    ] {
        assert_eq!(
            strip.reaches(at, 4.5).1,
            want,
            "a 20 ft strip, a body of 4.5 ft at {at:?}"
        );
    }
}

#[test]
fn an_effect_area_is_harmful_where_it_hurts_unless_it_says() {
    let harmful = |e: Value| {
        let (mut f, p) = effect_area_fight(e);
        f.heard(p, &[]);
        f.use_(p, "lay");
        f.pass(0.05);
        let got = f.heard(p, &["effectArea"]);
        got[0]["harmful"] == true
    };
    assert!(
        harmful(json!({"radius": 10, "lasts": 3, "every": 1, "effect": ouch_every(5.0)})),
        "damage"
    );
    assert!(
        harmful(json!({"radius": 10, "lasts": 3, "status": "inside"})),
        "a debuff kept"
    );
    assert!(
        !harmful(
            json!({"radius": 10, "lasts": 3, "every": 1, "effect": {"type": "heal", "affects": "self", "amount": 5}})
        ),
        "a heal"
    );
    assert!(
        !harmful(json!({"radius": 10, "lasts": 3, "harmful": false, "every": 1, "effect": ouch_every(5.0)})),
        "said not"
    );
    assert!(
        harmful(
            json!({"radius": 10, "lasts": 3, "harmful": true, "every": 1, "effect": {"type": "heal", "affects": "self", "amount": 5}})
        ),
        "said so"
    );
}

#[test]
fn an_effect_area_covers_only_what_its_form_reaches() {
    let hits = |e: Value, up: f64, across: f64| {
        let (mut f, p) = effect_area_fight(e);
        f.cm.get_mut(-1).unwrap().body.at[1] += up;
        f.cm.get_mut(-1).unwrap().body.at[0] += across;
        let was = f.damage(-1);
        f.use_(p, "lay");
        f.pass(1.1);
        f.damage(-1) > was
    };
    let area = |form: &str, height: f64| json!({"radius": 10, "width": 4, "lasts": 3, "every": 1, "form": form, "height": height, "effect": ouch_every(5.0)});
    assert!(hits(area("circle", 0.0), 8.0, 0.0), "a circle reaches 10 ft up");
    assert!(!hits(area("circle", 0.0), 12.0, 0.0), "but not the floor over it");
    assert!(!hits(area("circle", 2.0), 4.0, 0.0), "nor past its height");
    assert!(hits(area("sphere", 0.0), 6.0, 6.0), "a sphere round its middle");
    assert!(!hits(area("sphere", 0.0), 9.5, 9.5), "but not past its round");
    assert!(
        !hits(area("tube", 0.0), 3.0, 0.0),
        "a tube's only its width thick"
    );
}

#[test]
fn an_effect_area_tells_its_colour_look_and_form() {
    let (mut f, p) = effect_area_fight(
        json!({"radius": 10, "lasts": 3, "form": "sphere", "areaColor": "#3366ff", "areaLook": "sparks"}),
    );
    f.heard(p, &[]);
    f.use_(p, "lay");
    f.pass(0.05);
    let got = f.heard(p, &["effectArea"]);
    assert_eq!(
        (got[0]["color"].as_str(), got[0]["look"].as_str()),
        (Some("#3366ff"), Some("sparks"))
    );
    assert_eq!(got[0]["form"], "sphere");
}

#[test]
fn an_effect_area_with_a_warning_does_nothing_till_it_lands() {
    let (mut f, p) = effect_area_fight(
        json!({"radius": 10, "lasts": 2, "warning": 1.5, "every": 0.5, "status": "inside", "effect": ouch_every(5.0)}),
    );
    let was = f.damage(-1);
    f.heard(p, &[]);
    f.use_(p, "lay");
    f.pass(0.05);
    let got = f.heard(p, &["effectArea"]);
    assert!((got[0]["warning"].as_f64().unwrap() - 1.5).abs() < 0.1, "{got:?}");
    assert!(
        (got[0]["lasts"].as_f64().unwrap() - 3.5).abs() < 0.1,
        "its warning and its lasting"
    );
    f.pass(1.3);
    assert_eq!(f.damage(-1), was, "nothing while it warns");
    assert!(!f.holds(-1, "inside", p));
    f.pass(0.8);
    assert!(f.damage(-1) > was, "it landed");
    assert!(f.holds(-1, "inside", p));
}

/// Where the fight's one effect area is now, and its radius.
fn the_area(f: &Fight) -> ([f64; 3], f64) {
    let z = f.cm.areas.values().next().expect("an effect area");
    let crate::effect_areas::Center::Fixed { at, .. } = z.center else {
        panic!("it isn't on the ground")
    };
    (at, z.radius)
}

#[test]
fn an_effect_area_goes_along_its_path_and_grows() {
    let (mut f, p) = effect_area_fight(
        json!({"radius": 4, "lasts": 4, "path": [[10, 0], [10, 10]], "speed": 5, "grows": [0.5, 2]}),
    );
    let (start, _) = {
        f.use_(p, "lay");
        f.pass(0.05);
        the_area(&f)
    };
    let yaw = f.cm.get(p).unwrap().body.yaw;
    let (dir, right) = ([yaw.sin(), yaw.cos()], [-yaw.cos(), yaw.sin()]);
    f.pass(1.0);
    let (at, radius) = the_area(&f);
    let along = (at[0] - start[0]) * dir[0] + (at[2] - start[2]) * dir[1];
    assert!((along - 5.0).abs() < 0.6, "{along} ft along in 1 s");
    assert!(radius > 2.0 && radius < 4.0, "growing from 2: {radius}");
    f.pass(2.0);
    let (at, radius) = the_area(&f);
    let across = (at[0] - start[0]) * right[0] + (at[2] - start[2]) * right[1];
    assert!((across - 5.0).abs() < 0.6, "round the corner, {across} ft across");
    assert!(radius > 5.0, "{radius}");
    let told = f.heard(p, &["effectArea"]);
    assert!(told.len() >= 8, "told of a few times a second: {}", told.len());
}

#[test]
fn an_effect_area_grows_by_its_curve() {
    // Its radius a quarter and halfway through its 4 s life, growing from 2 to 8 ft.
    let sizes = |growth: &str| {
        let (mut f, p) =
            effect_area_fight(json!({"radius": 4, "lasts": 4, "grows": [0.5, 2], "growth": growth}));
        f.use_(p, "lay");
        f.pass(1.0);
        let quarter = the_area(&f).1;
        f.pass(1.0);
        (quarter, the_area(&f).1)
    };
    let (even, even_half) = sizes("");
    assert!(
        (even - 3.5).abs() < 0.3 && (even_half - 5.0).abs() < 0.3,
        "{even} {even_half}"
    );
    let (slow, _) = sizes("easeIn");
    assert!(slow < even - 0.5, "easing in, it starts slow: {slow}");
    let (fast, _) = sizes("easeOut");
    assert!(fast > even + 0.5, "easing out, it starts fast: {fast}");
    let (_, pulse_half) = sizes("pulse");
    assert!(
        pulse_half > 7.5,
        "a pulse is at its biggest halfway: {pulse_half}"
    );
}

#[test]
fn effect_areas_with_offsets_land_side_by_side_and_sweep_on_together() {
    let wave = |across: f64| {
        json!({"type": "effectArea", "affects": "enemies", "radius": 4, "lasts": 4, "from": [6, across],
            "path": [[20, 0]], "speed": 5})
    };
    let (mut f, p) = Fight::fighting_as(frost_with(
        json!([]),
        json!([{"id": "lay", "name": "Lay", "target": "self", "gcd": 0, "effects": [wave(-12.0), wave(12.0)]}]),
    ));
    let at = f.cm.get(p).unwrap().body.at;
    let yaw = f.cm.get(p).unwrap().body.yaw;
    let (dir, right) = ([yaw.sin(), yaw.cos()], [-yaw.cos(), yaw.sin()]);
    // How far along and across from where it was used each area is now, by its across.
    let areas = |f: &Fight| -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> =
            f.cm.areas
                .values()
                .map(|z| {
                    let crate::effect_areas::Center::Fixed { at: c, .. } = z.center else {
                        panic!("it isn't on the ground")
                    };
                    let (dx, dz) = (c[0] - at[0], c[2] - at[2]);
                    (dx * dir[0] + dz * dir[1], dx * right[0] + dz * right[1])
                })
                .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    };
    f.use_(p, "lay");
    f.pass(0.05);
    let landed = areas(&f);
    assert_eq!(landed.len(), 2);
    for ((along, across), want) in landed.iter().zip([-12.0, 12.0]) {
        assert!(
            (along - 6.0).abs() < 0.6 && (across - want).abs() < 0.01,
            "landed at {along}, {across}"
        );
    }
    f.pass(1.0);
    for (along, across) in areas(&f) {
        assert!((along - 11.0).abs() < 0.6, "{along} ft along after 1 s, from 6");
        assert!((across.abs() - 12.0).abs() < 0.01, "kept its gap: {across}");
    }
}

#[test]
fn an_effect_area_can_chase_its_target_and_be_outrun() {
    let e = json!({"type": "effectArea", "affects": "enemies", "radius": 3, "lasts": 6, "chases": true, "speed": 4});
    let (mut f, p) = Fight::fighting_as(frost_with(
        json!([]),
        json!([{"id": "lay", "name": "Lay", "target": "enemy", "range": 40, "gcd": 0, "effects": [e]}]),
    ));
    let at = f.cm.get(p).unwrap().body.at;
    f.cm.get_mut(-1).unwrap().body.at = [at[0] + 20.0, at[1], at[2]];
    f.use_on(p, "lay", -1);
    f.pass(1.05);
    let (was, _) = the_area(&f);
    f.pass(1.0);
    let (now, _) = the_area(&f);
    assert!(
        (now[0] - was[0] - 4.0).abs() < 0.6,
        "4 ft nearer: {was:?} to {now:?}"
    );
}

#[test]
fn mobs_keep_out_of_an_area_they_avoid_and_walk_out_of_it() {
    let lay = |avoid: bool| {
        let (mut f, p) = effect_area_fight(
            json!({"radius": 6, "lasts": 30, "mobsAvoid": avoid, "every": 1, "effect": ouch_every(1.0)}),
        );
        f.use_(p, "lay");
        f.pass(0.05);
        let (middle, _) = the_area(&f);
        (f, middle)
    };
    let gap = |f: &Fight, m: i64, middle: [f64; 3]| (f.at(m)[0] - middle[0]).hypot(f.at(m)[2] - middle[2]);
    let (mut f, middle) = lay(true);
    f.walker(-2, [middle[0] + 15.0, middle[1], middle[2]]);
    f.walk_for(-2, middle, 10.0, 0.0, "run", 60);
    let kept = gap(&f, -2, middle);
    assert!(
        kept > 6.0 && kept < 12.0,
        "it waits at the edge, its body out of it, {kept} ft out"
    );
    f.walker(-3, [middle[0] + 2.0, middle[1], middle[2]]);
    f.walk_for(-3, middle, 10.0, 0.0, "run", 20);
    assert!(
        gap(&f, -3, middle) > 6.0,
        "it walked out: {} ft",
        gap(&f, -3, middle)
    );
    let (mut f, middle) = lay(false);
    f.walker(-2, [middle[0] + 15.0, middle[1], middle[2]]);
    f.walk_for(-2, middle, 10.0, 0.0, "run", 60);
    assert!(gap(&f, -2, middle) < 1.0, "it pays one it doesn't avoid no heed");
}

/// Flat ground at a height with a wall standing across x = `wall` that nothing sees through.
struct Walled(f64, f64);

impl wanderdelve_nav::NavGround for Walled {
    fn at(&self, _: f64, _: f64) -> wanderdelve_ground::Result<Option<wanderdelve_ground::Sample>> {
        Ok(Some(wanderdelve_nav::testing::sample(self.0, f64::NAN)))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> wanderdelve_ground::Result<bool> {
        Ok((from[0] - self.1) * (to[0] - self.1) > 0.0)
    }
}

#[test]
fn an_effect_area_that_needs_sight_misses_those_hidden_from_its_middle() {
    let hits = |sight: bool| {
        let (mut f, p) = effect_area_fight(
            json!({"radius": 12, "lasts": 3, "every": 1, "sight": sight, "effect": ouch_every(5.0)}),
        );
        let at = f.cm.get(p).unwrap().body.at;
        f.cm.state
            .grounds
            .insert("main".into(), Arc::new(Walled(at[1], at[0] + 4.0)));
        f.cm.get_mut(-1).unwrap().body.at = [at[0] + 8.0, at[1], at[2]];
        let was = f.damage(-1);
        f.use_(p, "lay");
        f.pass(1.1);
        f.damage(-1) > was
    };
    assert!(hits(false), "it needn't see by default");
    assert!(!hits(true), "behind the wall from its middle");
}

#[test]
fn an_area_turned_round_faces_and_lands_behind() {
    let (mut f, p) = Fight::fighting_as(frost_with(
        json!([]),
        json!([{"id": "tail", "name": "Tail", "target": "self", "gcd": 0,
            "effects": [{"type": "effectArea", "affects": "enemies", "form": "cone", "cone": 90, "radius": 20,
                "lasts": 4, "from": [5, 0], "turn": 180}]}]),
    ));
    let at = f.cm.get(p).unwrap().body.at;
    let yaw = f.cm.get(p).unwrap().body.yaw;
    f.use_(p, "tail");
    f.pass(0.05);
    let z = f.cm.areas.values().next().expect("an area");
    let crate::effect_areas::Center::Fixed { at: c, .. } = z.center else {
        panic!("it isn't on the ground")
    };
    let along = (c[0] - at[0]) * yaw.sin() + (c[2] - at[2]) * yaw.cos();
    assert!((along + 5.0).abs() < 0.6, "it landed {along} ft along");
    assert!(
        (z.dir[0] + yaw.sin()).abs() < 1e-9 && (z.dir[1] + yaw.cos()).abs() < 1e-9,
        "it faces {:?}",
        z.dir
    );
}
