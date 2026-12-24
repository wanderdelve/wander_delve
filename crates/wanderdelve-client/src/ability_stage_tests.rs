use serde_json::{Value, json};

use crate::ability_stage::{
    AbilityStage, CASTER, FARTHEST_FT, LOOP_REST_S, NEAREST_FT, Replays, SETTLE_S, TARGET, distance,
};
use crate::looks::AbilityLook;

fn look(v: Value) -> AbilityLook {
    serde::Deserialize::deserialize(v).unwrap()
}

#[test]
fn the_two_stand_at_its_range_kept_in_view() {
    assert_eq!(
        distance(&look(json!({"range": "melee"}))),
        crate::timeline::MELEE_FT
    );
    assert_eq!(distance(&look(json!({"range": 25}))), 25.0);
    assert_eq!(distance(&look(json!({"range": 120}))), FARTHEST_FT);
    assert_eq!(distance(&look(json!({"range": 2}))), NEAREST_FT);
    assert_eq!(distance(&look(json!({}))), 20.0);
}

#[test]
fn it_plays_at_once_then_again_once_a_change_settles() {
    let mut r = Replays::default();
    let a = json!({"id": "bolt"});
    assert!(r.due(&a, 0.0, false), "the first it sees plays at once");
    assert!(!r.due(&a, 0.1, true));
    let b = json!({"id": "bolt", "castTime": 1});
    assert!(!r.due(&b, 1.0, true), "a change waits to settle");
    let c = json!({"id": "bolt", "castTime": 2});
    assert!(!r.due(&c, 1.2, true), "another change starts the wait again");
    assert!(!r.due(&c, 1.2 + SETTLE_S - 0.05, true));
    assert!(r.due(&c, 1.2 + SETTLE_S, true));
    assert!(!r.due(&c, 5.0, false), "nothing more once it's played");
    assert!(!r.waiting());
}

#[test]
fn play_plays_it_and_a_loop_plays_again_after_a_rest() {
    let mut r = Replays::default();
    let a = json!({"id": "bolt"});
    r.due(&a, 0.0, false);
    r.ask();
    assert!(r.due(&a, 0.5, true), "Play plays it now");
    r.looping = true;
    assert!(!r.due(&a, 1.0, true), "not while it's still showing");
    assert!(!r.due(&a, 2.0, false), "its rest starts as it's over");
    assert!(!r.due(&a, 2.0 + LOOP_REST_S - 0.05, false));
    assert!(r.due(&a, 2.0 + LOOP_REST_S, false));
    assert!(r.waiting());
}

fn bolt() -> Value {
    json!({
        "id": "bolt",
        "name": "Bolt",
        "target": "enemy",
        "range": 30,
        "speed": 60,
        "castTime": 1.0,
        "animation": "cast",
        "visuals": [
            {"effect": "glow", "when": "cast", "colors": ["#8f7fff", "#e4e0ff"]},
            {"effect": "motes", "when": "flight"},
            {"effect": "burst", "when": "impact"}
        ],
        "sounds": [{"sound": "whoosh", "when": "launch"}, {"sound": "thud", "when": "impact"}]
    })
}

/// Plays `ability` on a stage for `seconds`, a frame at a time, giving the sounds it started.
fn played(stage: &mut AbilityStage, ability: &Value, seconds: f64) -> Vec<String> {
    let mut heard = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        stage.step(ability, &json!({}), &[], 1.0 / 60.0);
        heard.extend(stage.stage.heard.drain(..).map(|h| h.sound.sound));
    }
    heard
}

#[test]
fn the_caster_casts_it_at_the_dummy_with_its_sounds_and_visuals() {
    let mut stage = AbilityStage::default();
    let ability = bolt();
    stage.step(&ability, &json!({}), &[], 1.0 / 60.0);
    let caster = stage.scene.unit(CASTER).unwrap().at;
    let target = stage.scene.unit(TARGET).unwrap().at;
    assert_eq!((caster[0] - target[0]).abs(), 30.0, "they stand at its range");
    assert!(stage.scene.unit(TARGET).unwrap().dummy);
    assert!(stage.stage.act(CASTER, stage.clock).is_some(), "the caster casts");
    assert!(
        !stage.stage.shapes.lock().unwrap().is_empty(),
        "its cast glow shows"
    );
    let heard = played(&mut stage, &ability, 2.0);
    assert_eq!(heard, ["whoosh", "thud"]);
    assert!(stage.problem.is_none());
}

#[test]
fn it_plays_again_once_changed() {
    let mut stage = AbilityStage::default();
    let mut ability = bolt();
    assert_eq!(played(&mut stage, &ability, 3.0), ["whoosh", "thud"]);
    ability["sounds"][0]["sound"] = json!("crack");
    assert_eq!(played(&mut stage, &ability, 3.0), ["crack", "thud"]);
}

#[test]
fn one_on_the_ground_lands_at_the_dummys_feet_and_one_on_itself_on_the_caster() {
    let mut stage = AbilityStage::default();
    let mut ability = bolt();
    ability["target"] = json!("ground");
    ability["speed"] = json!(0);
    ability["visuals"] = json!([{"effect": "decal", "when": "impact", "on": "ground", "radius": 10}]);
    played(&mut stage, &ability, 1.2);
    assert!(
        !stage.stage.shapes.lock().unwrap().is_empty(),
        "its decal lies on the lawn"
    );

    let mut stage = AbilityStage::default();
    ability["target"] = json!("self");
    played(&mut stage, &ability, 0.1);
    assert!(stage.problem.is_none());
}

#[test]
fn one_that_doesnt_read_says_why_and_plays_nothing() {
    let mut stage = AbilityStage::default();
    played(&mut stage, &json!({"id": "bolt", "castTime": "soon"}), 0.5);
    assert!(
        stage
            .problem
            .as_deref()
            .unwrap()
            .starts_with("It can't be played yet")
    );
    assert!(!stage.stage.busy());
}

#[test]
fn the_camera_frames_both_from_the_side() {
    let stage = AbilityStage::default();
    let camera = stage.camera(1.6);
    assert!(
        camera.at.z < 0.0 && camera.at.x.abs() < 0.01,
        "it looks along z at the line"
    );
    assert!(camera.at.y > 3.0, "it looks down a little");
}

/// Pictures of the stage as an ability plays, in `pictures_dir`: its `ability_json` in STAGE_ABILITY (a bolt
/// if unset), cast by one looking as STAGE_LOOK has it, at the seconds in STAGE_AT, with bodies from the packages in DELVE_PACKAGES.
#[test]
#[ignore = "needs a GPU and packages; run by hand to look the stage over"]
fn pictures_of_an_ability_playing() {
    use wanderdelve_render::{Gpu, Offscreen, Renderer, sky::Sky};
    let set = crate::packages::set(std::path::Path::new(
        &std::env::var("DELVE_PACKAGES").expect("DELVE_PACKAGES names the packages"),
    ));
    let ability: Value = std::env::var("STAGE_ABILITY")
        .map(|path| serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
        .unwrap_or_else(|_| bolt());
    let name = ability["id"].as_str().unwrap_or("ability").to_string();
    let dir = crate::testing::pictures_dir();
    let gpu = Gpu::headless().unwrap();
    let mut stage = AbilityStage::default();
    let caster: Value = std::env::var("STAGE_LOOK")
        .map(|path| serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
        .unwrap_or_else(|_| json!({"body": "human"}));
    let mut t = 0.0;
    let times: Vec<f64> = std::env::var("STAGE_AT").map_or(vec![0.3, 0.9, 1.4, 1.8], |s| {
        s.split(',').map(|t| t.trim().parse().unwrap()).collect()
    });
    for shot_at in times {
        while t < shot_at {
            stage.step(&ability, &caster, &[], 1.0 / 30.0);
            stage.pose(&set, 1.0 / 30.0);
            t += 1.0 / 30.0;
        }
        let camera = stage.camera(1.6);
        let mut renderer = Renderer::new(&gpu);
        renderer.sky = Sky::day();
        renderer.ground = Some(stage.lawn.clone());
        renderer.particles = Some(stage.stage.particles.clone());
        renderer.shapes = Some(stage.stage.shapes.clone());
        renderer.figures = Some(stage.figures.clone());
        renderer.settle(&gpu, &camera);
        let shot = Offscreen::new(&gpu, 640, 400);
        renderer.draw(&gpu, &camera, &shot.view(), (640, 400));
        shot.read(&gpu)
            .save(dir.join(format!("stage-{name}-{shot_at}.png")))
            .unwrap();
    }
}
