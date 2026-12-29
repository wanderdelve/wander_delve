use serde_json::{Map, Value, json};

use crate::person_look::{BodyBase, CHOICES, COLORS, OTHER_EYE, Rule, SLIDERS, set_other_eye};

fn origin_look(json: &str) -> Map<String, Value> {
    let origin: Value = serde_json::from_str(json).unwrap();
    origin["look"].as_object().cloned().unwrap_or_default()
}

fn human() -> BodyBase {
    BodyBase::of(&origin_look(include_str!(
        "../../../stock/stock-gameplay/records/origins/human.json"
    )))
}

/// Everything a choice can be.
fn every(key: &str) -> &'static [&'static str] {
    CHOICES.iter().find(|(k, _, _)| *k == key).unwrap().2
}

fn elf() -> BodyBase {
    BodyBase::of(&origin_look(include_str!(
        "../../../stock/stock-gameplay/records/origins/elf.json"
    )))
}

#[test]
fn an_origins_look_narrows_the_person_base() {
    let human = human();
    assert_eq!(human.slider("height"), Some((5.33, 6.42)));
    assert_eq!(human.slider("build"), Some((0.0, 1.0)));
    // A person's arms are pinned, so there's no slider for them.
    assert_eq!(human.slider("arms"), None);
    assert_eq!(human.rule("arms"), Some(&Rule::Pinned(json!(0.5))));
    assert_eq!(human.choice("hair", every("hair")).unwrap().len(), 6);
    assert_eq!(
        human.choice("bodyType", every("bodyType")).unwrap(),
        ["male", "andro", "female"]
    );
    assert_eq!(human.part("ears"), None);

    let elf = elf();
    assert_eq!(elf.slider("height"), Some((5.4, 7.0)));
    // An elf's list keeps only the styles a body draws.
    assert_eq!(
        elf.choice("hair", every("hair")).unwrap(),
        ["short", "bun", "ponytail", "bob", "long"]
    );
    // An elf has no beard to choose.
    assert_eq!(elf.choice("beard", every("beard")), None);
    assert!(elf.part("ears").unwrap().contains(&"leaf"));
}

#[test]
fn a_look_is_brought_inside_its_body() {
    let elf = elf();
    let look = json!({
        "height": 9.0,
        "hair": "bald",
        "beard": "full",
        "arms": 0.9,
        "jewelry": ["crown"],
        "colors": {"skin": "#fbe8d8"},
    });
    let within = elf.within(look.as_object().unwrap());
    assert_eq!(within["height"], json!(7.0));
    assert_eq!(within["hair"], json!("short"));
    assert_eq!(within["beard"], json!("none"));
    assert_eq!(within["arms"], json!(0.5));
    assert_eq!(within["ears"], json!("tipped"));
    assert!(within.get("jewelry").is_none());
    assert_eq!(within["colors"]["skin"], json!("#fbe8d8"));
}

#[test]
fn random_looks_stay_inside_their_body() {
    let mut rng = fastrand::Rng::with_seed(7);
    for base in [human(), elf()] {
        for _ in 0..200 {
            let look = base.random(&mut rng);
            assert_eq!(base.within(&look), look);
            if look["bodyType"] == json!("female") {
                assert_eq!(look.get("beard").unwrap_or(&json!("none")), &json!("none"));
            }
            for (key, _) in SLIDERS {
                if let Some((low, high)) = base.slider(key) {
                    let v = look[key].as_f64().unwrap();
                    assert!((low..=high).contains(&v), "{key} {v}");
                }
            }
            for (part, _, palette) in COLORS {
                if base.palette(part, palette).is_some() {
                    assert!(look["colors"][part].is_string(), "{part}");
                }
            }
        }
    }
}

#[test]
fn a_plain_look_is_the_middle_of_its_body() {
    let look = human().plain();
    assert_eq!(look["height"], json!(5.88));
    assert_eq!(look["hair"], json!("bald"));
    assert_eq!(look["nose"], json!("human"));
}

#[test]
fn an_other_eye_is_kept_only_while_it_differs() {
    let mut colors = json!({"eyes": "#3a5a7a"}).as_object().cloned().unwrap();
    set_other_eye(&mut colors, "#6b4a2a");
    assert_eq!(colors[OTHER_EYE], "#6b4a2a");
    set_other_eye(&mut colors, "#3A5A7A");
    assert!(colors.get(OTHER_EYE).is_none(), "matched again");
}

#[test]
fn an_other_eye_keeps_to_the_eyes_rule() {
    let base = BodyBase::of(
        &json!({"colors": {"eyes": ["#3a5a7a", "#6b4a2a"]}})
            .as_object()
            .cloned()
            .unwrap(),
    );
    let look = |other: &str| {
        let look = json!({"colors": {"eyes": "#3a5a7a", "otherEye": other}});
        base.within(look.as_object().unwrap())["colors"].clone()
    };
    assert_eq!(look("#6b4a2a")[OTHER_EYE], "#6b4a2a");
    // One the rule doesn't list becomes its first, the same as the eyes, so it goes.
    assert!(look("#ff00ff").get(OTHER_EYE).is_none());
    // Looks don't get one unless it's picked.
    assert!(human().plain()["colors"].get(OTHER_EYE).is_none());
}

#[test]
fn random_eyes_are_natural_and_the_stranger_colors_are_offered() {
    let eyes = COLORS.iter().find(|(part, _, _)| *part == "eyes").unwrap().2;
    assert!(eyes.len() > 10, "a row of stranger colors after the natural ones");
    let mut rng = fastrand::Rng::with_seed(7);
    for _ in 0..200 {
        let look = human().random(&mut rng);
        let picked = look["colors"]["eyes"].as_str().unwrap();
        assert!(eyes[..10].contains(&picked), "{picked}");
    }
}

#[test]
fn a_person_has_no_slider_their_body_does_not_draw() {
    let shown: Vec<&str> = SLIDERS
        .iter()
        .map(|(key, _)| *key)
        .filter(|key| human().slider(key).is_some())
        .collect();
    assert!(!shown.contains(&"rear"), "{shown:?}");
    assert!(shown.contains(&"hips"));
}
