use serde_json::json;

use crate::looks::{AbilityLook, Looks, color};
use crate::timeline::{Event, On, timeline};

fn look(v: serde_json::Value) -> AbilityLook {
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_cast_throws_its_bolt_and_lands_its_visuals_as_it_arrives() {
    let bolt = look(json!({
        "name": "Bolt", "school": "frost", "target": "enemy", "range": 120, "castTime": 2, "speed": 60,
        "effects": [{"type": "damage", "affects": "target"}],
        "visuals": [
            {"effect": "bolt", "when": "launch", "colors": ["#111111", "#222222"]},
            {"effect": "burst", "when": "impact"},
            {"effect": "embers", "when": "flight", "rate": 5}
        ]
    }));
    let line = timeline(&bolt, 30.0);
    let seen: Vec<(f64, String)> = line
        .events
        .iter()
        .filter(|e| !matches!(e.event, Event::Clip { .. }))
        .map(|e| match &e.event {
            Event::Visual { on, visual, .. } => (e.at, format!("{} on {on:?}", visual.effect)),
            Event::Projectile {
                until,
                colors,
                trails,
                ..
            } => {
                assert_eq!(*colors, [color("#111111"), color("#222222")]);
                assert_eq!(trails[0].0.number("rate"), Some(5.0));
                (e.at, format!("projectile till {until}"))
            }
            other => (e.at, format!("{other:?}")),
        })
        .collect();
    assert_eq!(
        seen,
        [
            (2.0, "projectile till 2.5".into()),
            (2.5, "burst on Target".into())
        ]
    );
    assert!(line.duration > 2.5);
}

#[test]
fn a_visual_held_by_the_cast_lasts_the_cast_or_channel() {
    let lasts = |extra: serde_json::Value| {
        let mut v =
            json!({"target": "enemy", "visuals": [{"effect": "motes", "when": "cast", "duration": "cast"}]});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        match &timeline(&look(v), 5.0).events[0].event {
            Event::Visual { duration, .. } => *duration,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(lasts(json!({"castTime": 2.5})), Some(2.5));
    assert_eq!(
        lasts(json!({"castTime": 2, "channel": {"duration": 3}})),
        Some(5.0)
    );
    assert_eq!(lasts(json!({})), Some(0.0));
}

#[test]
fn a_channel_lands_its_impacts_on_each_tick() {
    let drain = look(json!({
        "target": "enemy", "range": 60, "channel": {"duration": 3, "ticks": 3},
        "visuals": [{"effect": "sparks", "when": "impact"}]
    }));
    let ats: Vec<f64> = timeline(&drain, 30.0)
        .events
        .iter()
        .filter(|e| matches!(e.event, Event::Visual { .. }))
        .map(|e| e.at)
        .collect();
    assert_eq!(ats, [1.0, 2.0, 3.0]);
}

#[test]
fn a_melee_swing_leaves_a_trail_and_a_big_one_shakes() {
    let heave =
        look(json!({"target": "enemy", "range": "melee", "animation": "bigAttack", "school": "physical"}));
    let line = timeline(&heave, 5.0);
    assert!(
        matches!(&line.events[0].event, Event::Visual { on: On::Caster, visual, .. } if visual.effect == "ribbon")
    );
    assert!(line.events.iter().any(
        |e| matches!(e.event, Event::Shake { strength } if strength == 0.1) && (e.at - 0.3).abs() < 1e-9
    ));
    // Each kind of swing does as its plain one: a stab trails and doesn't shake, a slam shakes.
    let line = |animation| {
        timeline(
            &look(json!({"target": "enemy", "range": "melee", "animation": animation})),
            5.0,
        )
    };
    let shakes = |animation| {
        line(animation)
            .events
            .iter()
            .any(|e| matches!(e.event, Event::Shake { .. }))
    };
    let trails = |animation| {
        line(animation)
            .events
            .iter()
            .any(|e| matches!(&e.event, Event::Visual { visual, .. } if visual.effect == "ribbon"))
    };
    assert!(trails("stab") && !shakes("stab"));
    assert!(trails("groundSlam") && shakes("groundSlam"));
}

#[test]
fn an_area_effect_marks_what_it_covers_on_the_ground() {
    let quake = look(json!({
        "target": "ground", "range": 90,
        "effects": [{"type": "damage", "affects": "enemies", "around": "ground", "radius": 20}],
        "visuals": [{"effect": "ring", "when": "impact"}]
    }));
    let line = timeline(&quake, 30.0);
    assert!(line.events.iter().any(
        |e| matches!(&e.event, Event::Area { radius, around, .. } if *radius == 20.0 && around == "ground")
    ));
    assert!(
        line.events
            .iter()
            .any(|e| matches!(e.event, Event::Visual { on: On::Ground, .. }))
    );
}

#[test]
fn looks_come_from_the_classes_json() {
    let looks = Looks::of(&[json!({
        "id": "druid",
        "abilities": [{"id": "spark", "visuals": [{"effect": "motes", "when": "impact", "texture": "star"}]}],
        "statuses": [{"id": "roots", "description": "Held fast.", "aura": {"effect": "decal", "duration": "status"}}]
    })]);
    let spark = looks.ability("druid", "spark").unwrap();
    assert_eq!(spark.visuals[0].text("texture"), Some("star"));
    assert_eq!(
        looks
            .status("druid", "roots")
            .unwrap()
            .aura
            .as_ref()
            .unwrap()
            .effect,
        "decal"
    );
    assert!(looks.ability("druid", "nope").is_none());
    assert_eq!(looks.status("druid", "roots").unwrap().description, "Held fast.");
}

#[test]
fn every_stock_ability_reads_its_look() {
    for name in ["druid", "mage", "paladin", "warrior"] {
        let raw = std::fs::read(format!(
            "{}/../../stock/stock-gameplay/records/classes/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let class: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        let looks = Looks::of(std::slice::from_ref(&class));
        for a in class["abilities"].as_array().unwrap() {
            let id = a["id"].as_str().unwrap();
            let look = looks.ability(class["id"].as_str().unwrap(), id);
            assert!(look.is_some(), "{name} {id}");
            timeline(look.unwrap(), 30.0);
        }
    }
}

/// The sounds in `line`, as (when, name, on, looped, held).
fn sounds(line: &crate::timeline::Timeline) -> Vec<(f64, String, On, bool, bool)> {
    line.events
        .iter()
        .filter_map(|e| match &e.event {
            Event::Sound {
                sound,
                on,
                looped,
                held,
                ..
            } => Some((e.at, sound.sound.clone(), *on, *looped, *held)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_cast_sounds_as_it_starts_and_its_hit_as_it_lands() {
    let bolt = look(json!({
        "name": "Bolt", "target": "enemy", "range": 120, "castTime": 2, "speed": 60,
        "sounds": [
            {"sound": "hum", "when": "cast", "volume": 0.3},
            {"sound": "whoosh", "when": "launch", "volume": 0.1, "pitch": 1.1, "pitchVariation": 0.1},
            {"sound": "boom", "when": "impact", "on": "ground", "delay": 0.2},
            {"sound": "secret", "when": "impact", "ifMine": []}
        ]
    }));
    let line = timeline(&bolt, 30.0);
    assert_eq!(
        sounds(&line),
        [
            (0.0, "hum".into(), On::Caster, false, true),
            (2.0, "whoosh".into(), On::Caster, false, false),
            (2.5, "boom".into(), On::Ground, false, false),
        ]
    );
    let whoosh = line.events.iter().find_map(|e| match &e.event {
        Event::Sound { sound, .. } if sound.sound == "whoosh" => Some(sound.clone()),
        _ => None,
    });
    let whoosh = whoosh.unwrap();
    assert_eq!(
        (whoosh.volume, whoosh.pitch, whoosh.pitch_variation),
        (0.1, 1.1, 0.1)
    );
    let delay = line.events.iter().find_map(|e| match &e.event {
        Event::Sound { sound, delay, .. } if sound.sound == "boom" => Some(*delay),
        _ => None,
    });
    assert_eq!(delay, Some(0.2));
}

#[test]
fn a_channel_sounds_each_tick_and_its_loop_once_held_till_it_ends() {
    let drain = look(json!({
        "name": "Drain", "target": "enemy", "range": 60,
        "channel": {"duration": 3, "ticks": 3},
        "sounds": [
            {"sound": "drone", "when": "channel", "loop": true},
            {"sound": "sip", "when": "channel"},
            {"sound": "hit", "when": "impact"}
        ]
    }));
    let seen = sounds(&timeline(&drain, 20.0));
    assert_eq!(seen[0], (0.0, "drone".into(), On::Caster, true, true));
    let sips: Vec<f64> = seen.iter().filter(|s| s.1 == "sip").map(|s| s.0).collect();
    assert_eq!(sips, [1.0, 2.0, 3.0]);
    assert!(seen.iter().filter(|s| s.1 == "sip").all(|s| !s.4));
    assert_eq!(seen.iter().filter(|s| s.1 == "hit").count(), 3);
}

#[test]
fn an_instants_sounds_play_out() {
    let jab = look(json!({
        "name": "Jab", "target": "enemy", "range": "melee",
        "sounds": [{"sound": "whoosh", "when": "cast"}, {"sound": "thud", "when": "impact"}]
    }));
    let seen = sounds(&timeline(&jab, 5.0));
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|s| !s.4));
    assert_eq!(seen[1].2, On::Target);
}

#[test]
fn a_class_plays_its_origins_abilities_under_its_own_name() {
    let looks = Looks::of(&[
        json!({"id": "knight", "abilities": [{"id": "jab", "name": "Jab"}],
        "statuses": [{"id": "guard", "name": "Guard"}]}),
    ])
    .with_origins(&[
        json!({"id": "human", "abilities": [{"id": "sprint", "name": "Sprint"},
        {"id": "jab", "name": "Not the knight's"}], "statuses": [{"id": "rested", "name": "Rested"}]}),
    ]);
    assert_eq!(looks.ability("knight", "sprint").unwrap().name, "Sprint");
    assert_eq!(looks.ability("knight", "jab").unwrap().name, "Jab");
    assert_eq!(looks.status("knight", "rested").unwrap().name, "Rested");
    assert_eq!(looks.status("knight", "guard").unwrap().name, "Guard");
    assert!(looks.ability("knight", "nothing").is_none());
}

#[test]
fn mobs_and_items_abilities_look_as_the_world_says() {
    use wanderdelve_source::testing::{FIXTURE, fixture_set};
    let source = wanderdelve_world::source::Source::package(fixture_set(), FIXTURE).unwrap();
    let looks = Looks::of(&wanderdelve_world::World::caster_jsons_in(&source));
    let bite = looks
        .ability("creatures/stock-gameplay:bear", "stock-gameplay:beast/bite")
        .unwrap();
    assert!(!bite.sounds.is_empty());
    assert!(
        looks
            .ability(
                "items/stock-gameplay:copper-bomb",
                "item:stock-gameplay:copper-bomb"
            )
            .is_some()
    );
}

/// What the body does through `v`: when, as what, and till when for what it holds.
fn acts(v: serde_json::Value) -> Vec<(f64, &'static str, Option<f64>)> {
    let line = timeline(&look(v), 5.0);
    let clips = line.events.iter().filter_map(|e| match e.event {
        Event::Clip { role, until, .. } => Some((e.at, role, until)),
        _ => None,
    });
    clips.collect()
}

#[test]
fn a_body_does_what_each_ability_looks_like() {
    let instant = |v| {
        let acts = acts(v);
        assert!(acts.len() < 2 && acts.iter().all(|a| a.0 == 0.0 && a.2.is_none()));
        acts.first().map(|a| a.1)
    };
    for (animation, role) in [
        ("attack", "attack"),
        ("kick", "kick"),
        ("groundSlam", "groundSlam"),
        ("throw", "shoot"),
        ("castBig", "cast"),
        ("pray", "pray"),
        ("shout", "battleCry"),
        ("breath", "breath"),
    ] {
        assert_eq!(
            instant(json!({"range": 30, "animation": animation})),
            Some(role),
            "{animation}"
        );
    }
    assert_eq!(instant(json!({"range": "melee", "animation": "none"})), None);
    // Left out, it goes by the range and school.
    assert_eq!(instant(json!({"range": "melee"})), Some("attack"));
    assert_eq!(
        instant(json!({"range": 90, "speed": 90, "school": "physical"})),
        Some("shoot")
    );
    assert_eq!(
        instant(json!({"range": 90, "speed": 90, "school": "fire"})),
        Some("cast")
    );
}

#[test]
fn a_cast_or_channel_is_held_till_it_ends_then_let_go() {
    assert_eq!(
        acts(json!({"range": 90, "castTime": 2})),
        [(0.0, "channel", Some(2.0)), (2.0, "cast", None)]
    );
    assert_eq!(
        acts(json!({"range": "melee", "castTime": 2, "animation": "bigAttack"})),
        [(0.0, "windup", Some(2.0)), (2.0, "released", None)]
    );
    assert_eq!(
        acts(json!({"range": 90, "channel": {"duration": 3}})),
        [(0.0, "channel", Some(3.0))]
    );
    // A channelled flurry keeps punching, and a channelled breath breathing.
    assert_eq!(
        acts(json!({"range": "melee", "animation": "punch", "channel": {"duration": 3}})),
        [(0.0, "punch", Some(3.0))]
    );
    assert_eq!(
        acts(json!({"range": 30, "animation": "breath", "channel": {"duration": 3}})),
        [(0.0, "breath", Some(3.0))]
    );
}
