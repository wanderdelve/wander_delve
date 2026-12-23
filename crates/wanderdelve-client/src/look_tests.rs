use serde_json::{Map, Value, json};

use crate::look::{BodyBase, CHOICES, COLORS, Rule, SLIDERS};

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
