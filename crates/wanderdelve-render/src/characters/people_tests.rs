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
    assert_eq!(tall, 2.0117, "heights in meters, to a tenth of a millimeter");
    assert_eq!(body.meta["game"]["heights"], json!([0.762, 2.286]));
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
    let feet = super::weapon_builder::items(&super::look::Look::from_value(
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

#[test]
fn a_persons_files_read_back_into_a_package_model_put_together_as_their_model_does() {
    let picked = [
        ("hair", "long"),
        ("ears", "pointed"),
        ("jewelry", "crown"),
        ("armor:chest", "plate"),
        ("armor:legs", "cloth"),
        ("armor:legs", "cloth-tattered"),
        ("armor:hands", "chain"),
        ("armor:hands", "chain-savage"),
        ("armor:head", "chain"),
    ];
    let some: Vec<Choice> = choices()
        .into_iter()
        .chain(armor_choices(&["tattered", "savage"]))
        .filter(|c| picked.contains(&(c.key.as_str(), c.value.as_str())))
        .collect();
    let bodies = sample_bodies();
    let root = tempfile::tempdir().unwrap();
    let mut written = super::people::weapons(&bodies);
    let mut made = Vec::new();
    for (name, body_type) in [("broad", "male"), ("curved", "female")] {
        let model = super::export::export_person(body_type, &some, None);
        written.extend(super::people::person_files(
            &bodies,
            &model,
            name,
            &Default::default(),
        ));
        made.push((body_type, model));
    }
    super::people::write_these(written, root.path()).unwrap();
    let models = super::import::people(root.path()).unwrap();
    let ids: Vec<&str> = models.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["person-broad", "person-curved"]);
    for ((_, imported), (body_type, model)) in models.iter().zip(&made) {
        assert_eq!(imported.extras["person"], *body_type);
        for (sliders, head) in [
            (json!({}), false),
            (json!({"build": 0.2, "legs": 0.9, "height": 6.6}), true),
        ] {
            let mut raw = json!({"body": "humanoid", "bodyType": body_type, "hair": "long", "ears": "pointed",
                "jewelry": ["crown"], "colors": {"skin": "#c08060", "primary": "#8080c0"},
                "armor": {"chest": {"type": "plate", "colors": ["#808080", "#404040"]},
                          "legs": {"type": "cloth", "style": "tattered", "colors": ["#a08060", "#404040"]},
                          "hands": {"type": "chain", "style": "savage", "colors": ["#808080", "#404040"]}}});
            if head {
                raw["armor"]["head"] = json!({"type": "chain", "colors": ["#808080", "#404040"]});
            }
            for (k, v) in sliders.as_object().unwrap() {
                raw[k] = v.clone();
            }
            let look = super::look::Look::from_value(&raw);
            let got = super::assemble::put_together(imported, &look, &bodies);
            let want = super::assemble::put_together(model, &look, &bodies);
            // Each part's faces, where their corners are, their colors and mail, in order, by the
            // part's name: a file groups a part's faces by material.
            let by_part = |m: &super::body::BodyMesh| {
                let mut out: std::collections::BTreeMap<String, Vec<Vec<i64>>> = Default::default();
                for f in 0..m.parts.len() / 3 {
                    let c = f * 3;
                    let face = m.positions[c * 3..c * 3 + 9]
                        .iter()
                        .chain(&m.colors[c * 3..c * 3 + 9])
                        .chain(&m.mail[c..c + 3]);
                    let face = face.map(|v| (v * 1e3).round() as i64).collect();
                    out.entry(m.part_names[m.parts[c] as usize].clone())
                        .or_default()
                        .push(face);
                }
                out.values_mut().for_each(|faces| faces.sort());
                out
            };
            let (got, want) = (by_part(&got), by_part(&want));
            assert_eq!(
                got.keys().collect::<Vec<_>>(),
                want.keys().collect::<Vec<_>>(),
                "{body_type} {sliders}"
            );
            for (name, faces) in &want {
                let got_faces = &got[name];
                assert_eq!(got_faces.len(), faces.len(), "{body_type} {sliders} {name}");
                let off = got_faces
                    .iter()
                    .zip(faces)
                    .flat_map(|(a, b)| a.iter().zip(b).map(|(x, y)| (x - y).abs()))
                    .max();
                assert!(
                    off.unwrap_or(0) <= 2,
                    "{body_type} {sliders} {name}: off by {off:?} thousandths"
                );
            }
        }
    }
    let weapons = super::import::weapons(root.path()).unwrap();
    let sword = &weapons.iter().find(|(id, _)| id == "sword-crude").unwrap().1;
    let colors = super::weapons::weapon_mesh_colors(&super::look::Look::default());
    let got = super::weapons::from_model(sword, colors);
    let want = super::weapons::from_model(&super::export::export_weapon("sword", "crude").unwrap(), colors);
    // Its faces, in order: a file groups faces by material.
    let faces = |(at, rgb): &(Vec<f64>, Vec<f64>)| {
        let mut out: Vec<Vec<i64>> = (0..at.len() / 9)
            .map(|f| {
                at[f * 9..f * 9 + 9]
                    .iter()
                    .chain(&rgb[f * 9..f * 9 + 9])
                    .map(|v| (v * 1e3).round() as i64)
                    .collect()
            })
            .collect();
        out.sort();
        out
    };
    let (got, want) = (faces(&got), faces(&want));
    assert_eq!(got.len(), want.len());
    let off = got
        .iter()
        .zip(&want)
        .flat_map(|(a, b)| a.iter().zip(b).map(|(x, y)| (x - y).abs()))
        .max();
    assert!(off.unwrap() <= 2, "off by {off:?} thousandths");
    assert_eq!(
        weapons.iter().filter(|(id, _)| id.starts_with("sword-")).count(),
        3
    );
}

#[test]
fn what_a_body_wears_together_is_its_trappings_bare_hands_each_loadouts_armor_and_its_eyes() {
    use super::bodies::{Bodies, BodyDef};
    let mut bodies = Bodies::new();
    let body = |v: Value| BodyDef::from_value(&v);
    bodies.insert(
        "cultist",
        body(
            json!({"look": {"trappings": ["habit", "cowl"], "hands": "bare", "eyeStyle": "glare", "loadouts": [
                {"armor": {"chest": {"type": "cloth", "style": "plain"}}},
                {"armor": {"chest": {"type": "leather", "style": "tattered"}}},
            ]}}),
        ),
    );
    bodies.insert("plain", body(json!({"look": {"hair": "short"}})));
    // Each of the eyes a body may have is worn with all it wears.
    bodies.insert(
        "ogre",
        body(json!({"look": {"trappings": ["fat"], "eyeStyle": ["beady", "one"]}})),
    );
    bodies.insert(
        "wolf",
        body(json!({"skeleton": "quadruped", "look": {"trappings": ["moss"]}})),
    );
    let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
    let worn = vec![
        pair("trappings", "habit"),
        pair("trappings", "cowl"),
        pair("hands", "bare"),
    ];
    let with = |armor: (String, String)| {
        let mut w = worn.clone();
        w.push(armor);
        w.push(pair("eyeStyle", "glare"));
        w
    };
    assert_eq!(
        super::people::worn_together(&bodies),
        vec![
            with(pair("armor:chest", "cloth")),
            with(pair("armor:chest", "leather-tattered")),
            vec![pair("trappings", "fat"), pair("eyeStyle", "beady")],
            vec![pair("trappings", "fat"), pair("eyeStyle", "one")],
        ]
    );
}

#[test]
fn the_dead_wear_their_flesh_trail_and_carried_head_together_with_their_own_armor_in_each_style() {
    use super::bodies::{Bodies, BodyDef};
    let mut bodies = Bodies::new();
    let body = |v: Value| BodyDef::from_value(&v);
    bodies.insert(
        "lich",
        body(json!({"look": {"flesh": "bone", "lower": "vortex", "armor": {
            "chest": {"type": "cloth", "style": ["fine", "tattered"]},
            "shoulders": {"type": "plate", "style": "fine"},
        }}})),
    );
    bodies.insert(
        "knight",
        body(json!({"look": {"flesh": "rotting", "headless": true, "eyeStyle": "ring"}})),
    );
    // A living flesh isn't the dead's, and wears nothing together.
    bodies.insert("golem", body(json!({"look": {"flesh": "stone"}})));
    let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
    let lich = |chest: &str| {
        vec![
            pair("flesh", "bone"),
            pair("lower", "vortex"),
            pair("armor:chest", chest),
            pair("armor:shoulders", "plate"),
        ]
    };
    assert_eq!(
        super::people::worn_together(&bodies),
        vec![
            vec![pair("flesh", "rotting"), pair("headless", "carried"),],
            lich("cloth"),
            lich("cloth-tattered"),
        ]
    );
}

#[test]
fn a_cultists_files_read_back_with_what_they_wear_together_and_the_limb_they_gave_up() {
    let mut some: Vec<Choice> = choices()
        .into_iter()
        .filter(|c| (c.key == "armor:chest" && c.value == "cloth") || (c.key == "hands" && c.value == "bare"))
        .collect();
    some.extend(super::people::trapping_choices(&["habit", "cowl", "tongue-arm"]));
    let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
    let together = vec![vec![
        pair("trappings", "habit"),
        pair("trappings", "cowl"),
        pair("trappings", "tongue-arm"),
        pair("armor:chest", "cloth"),
        pair("hands", "bare"),
    ]];
    let bodies = sample_bodies();
    let model = super::export::export_person_with("male", &some, &together, None);
    // The habit is cut over the robe, which is worn together.
    let keys: Vec<&str> = model.extras["options"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|o| o["key"].as_str())
        .collect();
    assert!(keys.contains(&"armor:chest+trappings"), "{keys:?}");
    let root = tempfile::tempdir().unwrap();
    super::people::write_these(
        super::people::person_files(&bodies, &model, "broad", &Default::default()),
        root.path(),
    )
    .unwrap();
    let imported = super::import::people(root.path()).unwrap().remove(0).1;
    // Its skin's marks are the shader's, read back too.
    assert_eq!(imported.extras["shaderMarks"], true);
    let raw = json!({"body": "humanoid", "bodyType": "male", "hair": "bald", "hands": "bare",
        "trappings": ["habit", "cowl", "tongue-arm"],
        "armor": {"chest": {"type": "cloth", "style": "plain", "colors": ["#4d453b", "#4a3e30"]}}});
    let look = super::look::Look::from_value(&raw);
    let counts = |m: &super::body::BodyMesh| {
        let mut out: std::collections::BTreeMap<String, usize> = Default::default();
        for &p in &m.parts {
            *out.entry(m.part_names[p as usize].clone()).or_default() += 1;
        }
        out
    };
    let want = counts(&super::export::person_as(&raw, false, true));
    assert_eq!(
        counts(&super::assemble::put_together(&model, &look, &bodies)),
        want
    );
    assert_eq!(
        counts(&super::assemble::put_together(&imported, &look, &bodies)),
        want
    );
}

#[test]
fn every_person_model_carries_each_creature_on_a_persons_skeleton_as_a_preset() {
    let bodies = crate::testing::creature_bodies();
    let presets = super::people::creature_presets(&bodies);
    let on_people: Vec<&str> = bodies
        .iter()
        .filter(|(n, b)| *n != "humanoid" && b.skeleton == "humanoid")
        .map(|(n, _)| n)
        .collect();
    assert!(!on_people.is_empty());
    for name in &on_people {
        assert_eq!(
            presets[name]["look"],
            json!(bodies.get(name).unwrap().look),
            "{name}"
        );
    }
    assert!(presets.get("wolf").is_none() && presets.get("humanoid").is_none());
}

#[test]
fn a_carried_heads_move_is_written_in_meters_and_read_back_in_feet() {
    let some: Vec<Choice> = choices().into_iter().filter(|c| c.key == "headless").collect();
    let bodies = sample_bodies();
    let model = super::export::export_person_with("male", &some, &[], None);
    let carry_of = |options: &Value| {
        options
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["key"] == "headless")
            .map(|o| o["carries"].clone())
            .unwrap()
    };
    let feet = carry_of(&model.extras["options"]);
    let root = tempfile::tempdir().unwrap();
    let files = super::people::person_files(&bodies, &model, "broad", &Default::default());
    let written = carry_of(&files[0].meta["game"]["options"]);
    for key in ["reach", "out", "up"] {
        let (f, m) = (feet[key].as_f64().unwrap(), written[key].as_f64().unwrap());
        assert!((m - f * f64::from(METERS)).abs() < 1e-9, "{key}: {m} for {f} ft");
    }
    super::people::write_these(files, root.path()).unwrap();
    let imported = super::import::people(root.path()).unwrap().remove(0).1;
    let back = carry_of(&imported.extras["options"]);
    for key in ["reach", "out", "up"] {
        let (f, b) = (feet[key].as_f64().unwrap(), back[key].as_f64().unwrap());
        assert!((b - f).abs() < 1e-5, "{key}: {b} back for {f} ft");
    }
}
