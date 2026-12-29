use glam::Vec3;
use serde_json::json;
use wanderdelve_protocol::messages::{
    Channel, Character, ServerMessage, SnapshotFromServer, StatusGoneFromServer, StatusOnFromServer,
    UsedFromServer, WelcomeFromServer,
};

use crate::looks::Looks;
use crate::scene::Scene;
use crate::stage::{CHEST_FT, Stage};

fn at(id: i64, x: f64) -> Character {
    Character {
        id,
        at: [x, 0.0, 0.0],
        ..Default::default()
    }
}

/// You at the origin, and a foe 30 ft east.
fn scene() -> Scene {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: at(1, 0.0),
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![at(1, 0.0), at(2, 30.0)],
    }));
    scene
}

fn looks() -> Looks {
    Looks::of(&[json!({
        "id": "mage",
        "statuses": [
            {"id": "warded", "aura": {"effect": "shield", "duration": "status", "colors": ["#ff0000", "#ffffff"]}},
            {"id": "burning", "aura": {"effect": "embers", "duration": "status"}},
            {"id": "struck", "aura": {"effect": "burst"}}
        ],
        "abilities": [
            {"id": "bolt", "target": "enemy", "school": "fire", "range": 90, "speed": 60,
             "visuals": [
                {"effect": "embers", "when": "flight"},
                {"effect": "sparks", "when": "impact", "count": 10},
                {"effect": "burst", "when": "impact"}
             ]},
            {"id": "quake", "target": "ground", "school": "nature", "range": 90,
             "effects": [{"type": "damage", "affects": "enemies", "around": "ground", "radius": 10}],
             "visuals": [{"effect": "decal", "when": "impact"}]},
            {"id": "focus", "target": "enemy", "school": "arcane", "range": 90,
             "visuals": [
                {"effect": "motes", "when": "cast", "duration": "cast"},
                {"effect": "glow", "when": "cast", "duration": "cast"}
             ]},
            {"id": "jab", "target": "enemy", "range": "melee", "animation": "bigAttack", "clipSpeed": 1.5},
            {"id": "tap", "target": "enemy", "range": "melee"},
            {"id": "pyre", "target": "self", "range": 0,
             "visuals": [{"effect": "embers", "when": "area", "on": "ground"}]}
        ]
    })])
}

fn used(ability: &str, cast_time: f64) -> UsedFromServer {
    UsedFromServer {
        id: 1,
        class: "mage".into(),
        ability: ability.into(),
        target: 2,
        cast_time,
        ..Default::default()
    }
}

/// The particles born since `from`, and where they started.
fn born(stage: &Stage, from: f32) -> Vec<Vec3> {
    let field = stage.particles.lock().unwrap();
    field
        .ring()
        .iter()
        .filter(|p| p.birth >= from)
        .map(|p| Vec3::from(p.origin))
        .collect()
}

#[test]
fn a_thrown_bolt_trails_embers_to_its_target_and_sparks_as_it_lands() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.advance(10.0);
    stage.used(&used("bolt", 0.0), &looks(), &scene);
    // Half way: the trail's over the middle of the way.
    scene.advance(10.25);
    stage.frame(&scene);
    let trail = born(&stage, 10.2);
    assert!(!trail.is_empty());
    assert!(
        trail
            .iter()
            .all(|p| (p.x - 15.0).abs() < 3.0 && (p.y - CHEST_FT).abs() < 3.0),
        "{trail:?}"
    );
    // Arrived: its sparks are on the target's chest.
    scene.advance(10.55);
    stage.frame(&scene);
    let sparks: Vec<Vec3> = born(&stage, 10.55).into_iter().filter(|p| p.x == 30.0).collect();
    assert_eq!(sparks.len(), 10);
    assert_eq!(sparks[0].y, CHEST_FT);
    scene.advance(20.0);
    stage.frame(&scene);
    assert!(!stage.busy(), "all played out");
}

#[test]
fn what_a_cast_holds_lasts_the_cast_and_fades_if_it_is_cut_short() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.advance(1.0);
    stage.used(&used("focus", 2.0), &looks(), &scene);
    scene.advance(1.0);
    stage.frame(&scene);
    scene.advance(1.5);
    stage.frame(&scene);
    let first = born(&stage, 0.0).len();
    assert!(first > 5, "motes at the cast's rate, {first}");
    stage.stopped(1, 1.5);
    let field = stage.particles.lock().unwrap();
    assert!(
        field
            .ring()
            .iter()
            .filter(|p| p.birth > 0.0)
            .all(|p| p.look[3] <= 1.5)
    );
    drop(field);
    scene.advance(1.9);
    stage.frame(&scene);
    assert_eq!(born(&stage, 0.0).len(), first, "no more after it's cut");
    assert!(!stage.busy());
}

#[test]
fn a_cast_pushed_back_holds_its_visuals_till_it_lets_go() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.advance(1.0);
    stage.used(&used("focus", 2.0), &looks(), &scene);
    scene.advance(1.5);
    stage.frame(&scene);
    stage.pushed(1, 0.5, 1.5);
    scene.advance(3.3);
    stage.frame(&scene);
    assert!(
        !born(&stage, 3.05).is_empty(),
        "the motes stopped at the cast's first end"
    );
    scene.advance(3.7);
    stage.frame(&scene);
    scene.advance(4.0);
    stage.frame(&scene);
    assert!(
        born(&stage, 3.75).is_empty(),
        "the motes went on past the pushed end"
    );
}

#[test]
fn an_unknown_ability_plays_nothing() {
    let scene = scene();
    let mut stage = Stage::default();
    stage.used(&used("nope", 0.0), &looks(), &scene);
    stage.used(
        &UsedFromServer {
            channel: Some(Channel {
                duration: 3.0,
                ticks: 3,
                ..Default::default()
            }),
            ..used("nope", 0.0)
        },
        &looks(),
        &scene,
    );
    assert!(!stage.busy());
}

/// Where each shape shown now stands.
fn shown(stage: &Stage) -> Vec<Vec3> {
    stage
        .shapes
        .lock()
        .unwrap()
        .iter()
        .map(|s| glam::Mat4::from_cols_array_2d(&s.look.model).w_axis.truncate())
        .collect()
}

#[test]
fn a_thrown_bolt_flies_as_a_shape_and_bursts_on_its_target() {
    let mut scene = scene();
    let mut stage = Stage::default();
    stage.used(&used("bolt", 0.0), &looks(), &scene);
    scene.advance(0.25);
    stage.frame(&scene);
    let flying = shown(&stage);
    assert_eq!(flying.len(), 2, "the bolt's two layers");
    assert!(
        flying
            .iter()
            .all(|p| (p.x - 15.0).abs() < 0.5 && (p.y - CHEST_FT).abs() < 0.01),
        "{flying:?}"
    );
    scene.advance(0.6);
    stage.frame(&scene);
    let landed = shown(&stage);
    assert_eq!(landed.len(), 2, "the burst's, the bolt gone");
    assert!(
        landed.iter().all(|p| p.x == 30.0 && p.y == 3.0),
        "half a body up, {landed:?}"
    );
    scene.advance(5.0);
    stage.frame(&scene);
    assert!(shown(&stage).is_empty());
}

#[test]
fn a_held_shape_goes_when_its_cast_is_cut_short() {
    let mut scene = scene();
    let mut stage = Stage::default();
    stage.used(&used("focus", 2.0), &looks(), &scene);
    scene.advance(1.0);
    stage.frame(&scene);
    assert_eq!(shown(&stage).len(), 2, "the glow round the caster");
    stage.stopped(1, 1.0);
    stage.frame(&scene);
    assert!(shown(&stage).is_empty());
}

#[test]
fn a_ground_ability_lays_its_decal_and_marks_its_area_over_the_ground() {
    let mut scene = scene();
    let mut stage = Stage::default();
    stage.height = Some(Box::new(|x, _z| Some(x * 0.1)));
    stage.used(
        &UsedFromServer {
            spot: Some([20.0, 2.0, 5.0]),
            target: 0,
            ..used("quake", 0.0)
        },
        &looks(),
        &scene,
    );
    stage.frame(&scene);
    let shapes = stage.shapes.lock().unwrap().clone();
    let draped: Vec<_> = shapes
        .iter()
        .filter_map(|s| match &s.geometry {
            wanderdelve_render::shapes::Geometry::Mesh(m) => Some((m.clone(), s.look)),
            _ => None,
        })
        .collect();
    assert_eq!(draped.len(), 4, "the decal's three layers and the area");
    let (area, look) = draped.iter().find(|(_, l)| l.misc[2] == 1.0).unwrap();
    assert_eq!(look.color[3], 0.35);
    // Over the slope the height gives, round the spot.
    let place = glam::Mat4::from_cols_array_2d(&look.model).w_axis.truncate();
    assert_eq!(place, Vec3::new(20.0, 2.0, 5.0));
    assert!(
        area.corners.iter().any(|c| c.place[1] != 0.2),
        "it follows the ground"
    );
    scene.advance(1.0);
    stage.frame(&scene);
    let left = stage.shapes.lock().unwrap().len();
    assert_eq!(left, 3, "the area's gone, the decal stays");
    scene.advance(3.0);
    stage.frame(&scene);
    assert!(!stage.busy());
}

fn on(status: &str) -> StatusOnFromServer {
    StatusOnFromServer {
        id: 2,
        status: status.into(),
        from: 1,
        class: "mage".into(),
        stacks: 1,
        ..Default::default()
    }
}

#[test]
fn a_status_long_aura_lasts_while_the_status_does_then_fades() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.hear(&ServerMessage::StatusOn(on("warded")));
    scene.hear(&ServerMessage::StatusOn(on("burning")));
    stage.auras(&scene, &looks());
    stage.frame(&scene);
    // Coming in, then whole, long past the shield's own length.
    let opacity = |stage: &Stage| stage.shapes.lock().unwrap().first().map(|s| s.look.color[3]);
    assert_eq!(opacity(&stage), Some(0.0));
    for t in [0.1, 5.0, 10.0] {
        scene.advance(t);
        stage.auras(&scene, &looks());
        stage.frame(&scene);
    }
    assert_eq!(opacity(&stage), Some(1.0), "the shield's own red, whole");
    assert_eq!(stage.shapes.lock().unwrap()[0].look.color[0], 1.0);
    let embers = born(&stage, 0.0).len();
    assert!(embers > 250, "embers on at their rate, {embers}");
    // Seen once, even as the status is heard again.
    scene.hear(&ServerMessage::StatusOn(on("warded")));
    stage.auras(&scene, &looks());
    stage.frame(&scene);
    assert_eq!(stage.shapes.lock().unwrap().len(), 2);
    scene.hear(&ServerMessage::StatusGone(StatusGoneFromServer {
        id: 2,
        status: "warded".into(),
        from: 1,
    }));
    scene.hear(&ServerMessage::StatusGone(StatusGoneFromServer {
        id: 2,
        status: "burning".into(),
        from: 1,
    }));
    stage.auras(&scene, &looks());
    scene.advance(10.15);
    stage.frame(&scene);
    let fading = opacity(&stage).unwrap();
    assert!(fading > 0.0 && fading < 1.0, "{fading}");
    let field = stage.particles.lock().unwrap();
    assert!(
        field
            .ring()
            .iter()
            .filter(|p| p.birth > 0.0)
            .all(|p| p.look[3] <= 10.15)
    );
    drop(field);
    scene.advance(10.5);
    stage.frame(&scene);
    assert!(!stage.busy());
}

#[test]
fn an_aura_that_is_not_status_long_plays_once_as_the_status_lands() {
    let mut scene = scene();
    let mut stage = Stage::default();
    stage.status_on(2, "mage", "struck", &looks(), &scene);
    stage.status_on(2, "mage", "warded", &looks(), &scene);
    stage.frame(&scene);
    let at: Vec<Vec3> = stage
        .shapes
        .lock()
        .unwrap()
        .iter()
        .map(|s| glam::Mat4::from_cols_array_2d(&s.look.model).w_axis.truncate())
        .collect();
    assert_eq!(
        at,
        [Vec3::new(30.0, 3.0, 0.0); 2],
        "the burst on whom it landed, the shield left to auras"
    );
    scene.advance(1.0);
    stage.frame(&scene);
    assert!(!stage.busy());
}

fn sounding() -> Looks {
    Looks::of(&[json!({
        "id": "mage",
        "abilities": [
            {"id": "bolt", "target": "enemy", "range": 90, "castTime": 2,
             "sounds": [
                {"sound": "hum", "when": "cast", "loop": true, "volume": 0.4},
                {"sound": "boom", "when": "impact", "volume": 0.6}
             ]}
        ]
    })])
}

#[test]
fn an_abilitys_sounds_come_from_who_and_where_at_half_their_volume() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.advance(10.0);
    stage.used(&used("bolt", 2.0), &sounding(), &scene);
    stage.frame(&scene);
    let hum = stage.heard.remove(0);
    assert!(stage.heard.is_empty());
    assert_eq!(hum.sound.sound, "hum");
    assert!((hum.sound.volume - 0.4 * crate::stage::ABILITY_GAIN).abs() < 1e-9);
    assert_eq!(hum.at, [0.0, 0.0, 0.0]);
    assert!(hum.mine && hum.looped && hum.held_by.is_some());
    // The cast ends: what it held fades, and the hit sounds from the foe.
    scene.advance(12.0);
    stage.frame(&scene);
    assert_eq!(stage.hushed, [hum.held_by.unwrap()]);
    let boom = &stage.heard[0];
    assert_eq!(boom.sound.sound, "boom");
    assert_eq!(boom.at, [30.0, 0.0, 0.0]);
    assert!(boom.held_by.is_none());
}

#[test]
fn a_cast_cut_short_hushes_what_it_held() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.advance(10.0);
    stage.used(&used("bolt", 2.0), &sounding(), &scene);
    stage.frame(&scene);
    let held = stage.heard[0].held_by.unwrap();
    stage.stopped(1, 10.5);
    assert_eq!(stage.hushed, [held]);
    stage.hushed.clear();
    stage.heard.clear();
    scene.advance(13.0);
    stage.frame(&scene);
    assert!(stage.hushed.is_empty() && stage.heard.is_empty());
}

#[test]
fn sounds_on_conditions_are_judged_as_the_ability_is_used() {
    let looks = Looks::of(&[json!({
        "id": "mage",
        "abilities": [
            {"id": "bolt", "target": "enemy", "range": 90,
             "sounds": [
                {"sound": "mine", "when": "cast", "ifMine": []},
                {"sound": "theirs", "when": "cast", "ifNotMine": []},
                {"sound": "marked", "when": "cast", "if": [{"status": "mark", "on": "target"}]}
             ]}
        ]
    })]);
    let mut scene = scene();
    scene.hear(&ServerMessage::StatusOn(StatusOnFromServer {
        id: 2,
        status: "mark".into(),
        from: 1,
        class: "mage".into(),
        stacks: 1,
        lasts: 10.0,
    }));
    let mut stage = Stage::default();
    stage.used(&used("bolt", 0.0), &looks, &scene);
    stage.frame(&scene);
    let names: Vec<&str> = stage.heard.iter().map(|h| h.sound.sound.as_str()).collect();
    assert_eq!(names, ["mine", "marked"]);
    // The foe's own use, heard by you.
    stage.heard.clear();
    stage.used(
        &UsedFromServer {
            id: 2,
            target: 1,
            ..used("bolt", 0.0)
        },
        &looks,
        &scene,
    );
    stage.frame(&scene);
    let names: Vec<&str> = stage.heard.iter().map(|h| h.sound.sound.as_str()).collect();
    assert_eq!(names, ["theirs"]);
}

#[test]
fn a_plain_swing_whooshes_and_leaves_a_trail() {
    let mut scene = scene();
    let mut stage = Stage::default();
    scene.advance(5.0);
    stage.swung(2, 1, &scene, "whoosh");
    stage.frame(&scene);
    let whoosh = &stage.heard[0];
    assert_eq!(whoosh.sound.sound, "whoosh");
    assert_eq!(whoosh.at, [30.0, 0.0, 0.0]);
    assert!(!whoosh.mine);
    assert!(stage.busy());
}

/// What you're doing `t` seconds in: as what, how far into its clip, and which go.
fn doing(stage: &mut Stage, scene: &mut Scene, t: f64) -> Option<(&'static str, f64, u64)> {
    scene.advance(t);
    stage.frame(scene);
    stage
        .act(1, t)
        .map(|a| (a.role, (a.since * 1000.0).round() / 1000.0, a.go))
}

#[test]
fn a_cast_is_held_then_let_go_and_drops_if_cut_short() {
    let (mut scene, looks) = (scene(), looks());
    let mut stage = Stage::default();
    stage.used(&used("bolt", 2.0), &looks, &scene);
    let held = doing(&mut stage, &mut scene, 1.5).unwrap();
    assert_eq!((held.0, held.1), ("channel", 1.5));
    // Something quick used meanwhile doesn't break it.
    stage.used(&used("tap", 0.0), &looks, &scene);
    assert_eq!(doing(&mut stage, &mut scene, 1.6), Some(("channel", 1.6, held.2)));
    let let_go = doing(&mut stage, &mut scene, 2.1).unwrap();
    assert_eq!((let_go.0, let_go.1), ("cast", 0.1));
    // Once let go it isn't cut short, but a cast still held is.
    stage.stopped(1, 2.1);
    assert_eq!(doing(&mut stage, &mut scene, 2.2).unwrap().0, "cast");
    stage.used(&used("bolt", 2.0), &looks, &scene);
    assert_eq!(doing(&mut stage, &mut scene, 2.3).unwrap().0, "channel");
    stage.stopped(1, 2.3);
    assert_eq!(doing(&mut stage, &mut scene, 2.4), None);
    // The server says how it looks, where a talent changes it.
    let shouted = UsedFromServer {
        animation: "shout".into(),
        ..used("bolt", 0.0)
    };
    stage.used(&shouted, &looks, &scene);
    assert_eq!(doing(&mut stage, &mut scene, 2.5).unwrap().0, "battleCry");
}

#[test]
fn a_swing_starts_over_each_time_and_waits_for_an_abilitys_to_land() {
    let (mut scene, looks) = (scene(), looks());
    let mut stage = Stage::default();
    stage.swung(1, 2, &scene, "whoosh");
    let first = doing(&mut stage, &mut scene, 0.1).unwrap();
    assert_eq!((first.0, first.1), ("attack", 0.1));
    stage.swung(1, 2, &scene, "whoosh");
    let second = doing(&mut stage, &mut scene, 0.2).unwrap();
    assert_eq!((second.0, second.1), ("attack", 0.1));
    assert_ne!(first.2, second.2);
    // An ability's goes at once. Played faster, it starts later, and lands 0.3 s in all the same.
    stage.used(&used("jab", 0.0), &looks, &scene);
    assert_eq!(doing(&mut stage, &mut scene, 0.25).unwrap().1, 0.0);
    stage.swung(1, 2, &scene, "whoosh");
    let jab = doing(&mut stage, &mut scene, 0.5).unwrap();
    assert_eq!((jab.0, jab.1), ("bigAttack", 0.3));
    stage.swung(1, 2, &scene, "whoosh");
    assert_eq!(doing(&mut stage, &mut scene, 0.6).unwrap().0, "attack");
    // Long over, it's forgotten.
    assert_eq!(doing(&mut stage, &mut scene, 30.0), None);
}

#[test]
fn an_effect_areas_area_visuals_play_over_it_once_it_lands() {
    let mut scene = scene();
    let mut stage = Stage::default();
    stage.used(&used("pyre", 0.0), &looks(), &scene);
    let area = wanderdelve_protocol::messages::EffectAreaFromServer {
        id: 7,
        from: 1,
        ability: "pyre".into(),
        at: [10.0, 0.0, 4.0],
        radius: 6.0,
        lasts: 6.0,
        warning: 1.0,
        ..Default::default()
    };
    stage.area(&area, &looks(), scene.now());
    stage.area(&area, &looks(), scene.now()); // told of again as it moves
    stage.frame(&scene);
    assert!(born(&stage, 0.0).is_empty(), "nothing while it warns");
    scene.advance(1.2);
    stage.frame(&scene);
    scene.advance(2.0);
    stage.frame(&scene);
    let started = born(&stage, 0.0);
    assert!(!started.is_empty(), "embers once it's landed");
    assert!(
        started
            .iter()
            .all(|p| (p.x - 10.0).abs() < 8.0 && (p.z - 4.0).abs() < 8.0),
        "over it: {started:?}"
    );
}
