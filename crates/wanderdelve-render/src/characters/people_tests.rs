use serde_json::{Value, json};

use super::export::{Choice, armor_choices, choices};
use super::people::{Origin, people_with};
use super::source::METERS;
use crate::testing::sample_bodies;

/// The JSON of a `.glb`, read by the glTF crate as a check.
fn json_of(glb: &[u8]) -> Value {
    gltf::Gltf::from_slice(glb).expect("a glTF file the glTF crate reads");
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + length]).unwrap()
}

/// A few options: long hair, pointed ears, a plate chest in each style, and a mail coif.
fn some() -> Vec<Choice> {
    let picked = [
        ("hair", "long"),
        ("ears", "pointed"),
        ("armor:chest", "plate"),
        ("armor:chest", "plate-tattered"),
        ("armor:chest", "plate-savage"),
        ("armor:head", "chain"),
    ];
    choices()
        .into_iter()
        .chain(armor_choices(&["tattered", "savage"]))
        .filter(|c| picked.contains(&(c.key.as_str(), c.value.as_str())))
        .collect()
}

#[test]
fn a_persons_files_are_a_body_for_each_type_and_a_piece_for_each_slot_and_type() {
    let elf = Origin {
        id: "elf".into(),
        name: "Elf".into(),
        look: json!({"height": [5.8, 6.6], "build": [0.2, 0.4], "ears": "pointed"}),
    };
    let written = people_with(&sample_bodies(), None, &[elf], &some());
    let paths: Vec<&str> = written.iter().map(|w| w.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "bodies/broad",
            "pieces/broad/head-chain",
            "pieces/broad/chest-plate",
            "bodies/even",
            "pieces/even/head-chain",
            "pieces/even/chest-plate",
            "bodies/curved",
            "pieces/curved/head-chain",
            "pieces/curved/chest-plate",
        ]
    );
    for w in &written {
        // The game's own words for its body types are nowhere in them.
        let text = format!("{} {}", json_of(&w.glb), w.meta).to_lowercase();
        for word in ["male", "andro"] {
            assert!(!text.contains(word), "{} says {word}", w.path);
        }
    }
    let body = &written[0];
    let body_json = json_of(&body.glb);
    let meshes: Vec<&str> = body_json["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert!(
        meshes.contains(&"chest") && meshes.contains(&"ears|ears=pointed"),
        "{meshes:?}"
    );
    assert!(
        !meshes.iter().any(|m| m.contains("armor")),
        "a body wears no armor: {meshes:?}"
    );
    assert_eq!(body.meta["kind"], "body");
    let preset = &body.meta["origins"]["elf"];
    assert_eq!(preset["name"], "Elf");
    let tall = preset["look"]["height"][1].as_f64().unwrap();
    assert!(
        (tall - 6.6 * f64::from(METERS)).abs() < 1e-6,
        "heights in meters: {tall}"
    );
    assert_eq!(preset["look"]["ears"], "pointed");

    let chest = &written[2];
    let meshes: Vec<String> = json_of(&chest.glb)["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        meshes,
        [
            "chest-plate",
            "chest-plate|style=tattered",
            "chest-plate|style=savage"
        ]
    );
    assert_eq!(chest.meta["replaces"], json!(["chest"]));
    assert_eq!(chest.meta["body"], "broad");
    let styles: Vec<&str> = chest.meta["game"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["value"].as_str().unwrap())
        .collect();
    assert_eq!(styles, ["tattered", "savage"]);
    let coif = &written[1];
    assert!(
        coif.meta["covers"].as_array().unwrap().contains(&json!("hair")),
        "a coif covers the hair: {}",
        coif.meta["covers"]
    );
    // A piece shares its body's skeleton and sliders, but not its clips.
    let (b, p) = (json_of(&body.glb), json_of(&chest.glb));
    assert_eq!(b["skins"][0]["joints"], p["skins"][0]["joints"]);
    assert_eq!(body.meta["game"]["sliders"], chest.meta["game"]["sliders"]);
    assert!(p.get("animations").is_none());
}

#[test]
fn a_weapons_file_is_its_fine_style_with_the_others_as_options_and_where_it_rides_in_meters() {
    let written = super::people::weapons(&sample_bodies());
    let of = |kind: &str| written.iter().find(|w| w.path == format!("weapons/{kind}"));
    assert!(of("none").is_none());
    let sword = of("sword").expect("a sword");
    let doc = json_of(&sword.glb);
    let nodes: Vec<&str> = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap())
        .collect();
    for name in ["weapon", "sword", "sword|style=crude", "sword|style=savage"] {
        assert!(nodes.contains(&name), "{name} in {nodes:?}");
    }
    let scene: Vec<&str> = doc["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| nodes[i.as_u64().unwrap() as usize])
        .collect();
    assert_eq!(scene, ["weapon", "sword"]);
    let options = sword.meta["game"]["options"].as_array().unwrap();
    assert_eq!(options.len(), 2);
    assert_eq!(options[0]["hides"], json!(["sword"]));
    assert_eq!(sword.meta["hands"], json!(["main", "off"]));
    let feet = super::weapons::items(&super::look::Look::from_value(
        &json!({"weapon": "sword", "offhand": "none"}),
    ))[0]
        .in_hand
        .at;
    let meters = sword.meta["game"]["places"]["main"]["inHand"]["at"]
        .as_array()
        .unwrap();
    for i in 0..3 {
        assert!((meters[i].as_f64().unwrap() - feet[i] * f64::from(METERS)).abs() < 1e-9);
    }
    assert_eq!(of("greatsword").unwrap().meta["hands"], json!(["main"]));
    assert_eq!(of("shield").unwrap().meta["hands"], json!(["off"]));
    // Its plain coloration is in a plain look's gear colors, the paint its primary color.
    let colors = super::look::Look::default().colors;
    let hex_of = |n: &str| colors.iter().find(|(k, _)| k == n).unwrap().1.clone();
    let shield = json_of(&of("shield").unwrap().glb);
    for (doc, area, color) in [
        (&doc, "steel", "steel"),
        (&doc, "wood", "wood"),
        (&shield, "paint", "primary"),
    ] {
        let mat = doc["materials"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == area);
        let base = &mat.unwrap_or_else(|| panic!("{area}"))["pbrMetallicRoughness"]["baseColorFactor"];
        // The material is the color at the area's top tone, so it's the color's hue.
        let want = super::math::hex(&hex_of(color));
        let srgb: Vec<f64> = (0..3)
            .map(|i| base[i].as_f64().unwrap())
            .map(|l| {
                if l <= 0.003_130_8 {
                    l * 12.92
                } else {
                    1.055 * l.powf(1.0 / 2.4) - 0.055
                }
            })
            .collect();
        let tone = srgb[0] / want[0];
        assert!(tone > 0.3, "{area}: {base} vs {want:?}");
        for i in 0..3 {
            assert!(
                (srgb[i] / want[i] - tone).abs() < 0.02,
                "{area}: {base} vs {want:?}"
            );
        }
    }
}
