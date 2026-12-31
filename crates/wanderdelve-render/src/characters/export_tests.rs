use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::beast_export::export;
use super::body::body_mesh;
use super::export::{Choice, choices, export_person};
use super::gltf::{Model, read, write};
use super::look::Look;
use super::recipe_tests::sample_bodies;

/// The parts a reader puts together for `picked` options and `sliders`, by the plain part each
/// stands for: positions only.
fn assemble(m: &Model, picked: &[(&str, &str)], sliders: &[(&str, f64)]) -> BTreeMap<String, Vec<f32>> {
    let mut on: BTreeMap<String, usize> = m
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.shown)
        .map(|(i, p)| (p.name.clone(), i))
        .collect();
    let options = m.extras["options"].as_array().unwrap();
    for (key, value) in picked {
        let Some(o) = options.iter().find(|o| o["key"] == *key && o["value"] == *value) else {
            continue;
        };
        for h in o["hides"].as_array().unwrap() {
            on.remove(h.as_str().unwrap());
        }
        for name in o["parts"].as_array().unwrap() {
            let name = name.as_str().unwrap();
            let i = m.parts.iter().position(|p| p.name == name).unwrap();
            on.insert(name.split('|').next().unwrap().to_string(), i);
        }
    }
    let weight = |target: &str| {
        let (slider, end) = target.rsplit_once('_').unwrap();
        let v = sliders
            .iter()
            .find(|(s, _)| *s == slider)
            .map_or(0.5, |(_, v)| *v);
        match end {
            "lo" => ((0.5 - v) / 0.5).max(0.0),
            _ => ((v - 0.5) / 0.5).max(0.0),
        }
    };
    on.into_iter()
        .map(|(name, i)| {
            let p = &m.parts[i];
            let mut at = p.positions.clone();
            for (t, target) in m.targets.iter().enumerate() {
                let w = weight(target) as f32;
                if w != 0.0 {
                    for (a, d) in at.iter_mut().zip(&p.targets[t]) {
                        *a += w * d;
                    }
                }
            }
            (name, at)
        })
        .collect()
}

fn built(raw: &Value) -> BTreeMap<String, Vec<f32>> {
    let mut look = Look::from_value(raw);
    look.steady = true;
    let m = body_mesh(&look, &sample_bodies());
    let mut out: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    for c in 0..m.parts.len() {
        out.entry(m.part_names[m.parts[c] as usize].clone())
            .or_default()
            .extend_from_slice(&m.positions[c * 3..c * 3 + 3]);
    }
    out
}

#[test]
fn an_exported_body_put_back_together_is_the_body_built() {
    let picked = [
        ("hair", "long"),
        ("ears", "pointed"),
        ("armor:chest", "plate"),
        ("face", "scar"),
    ];
    let some: Vec<Choice> = choices()
        .into_iter()
        .filter(|c| picked.contains(&(c.key.as_str(), c.value.as_str())) || c.key == "tail")
        .collect();
    let model = export("humanoid", &sample_bodies(), &some, None);
    let back = read(&write(&model)).unwrap();
    assert_eq!(back.parts.len(), model.parts.len());
    let sliders = [("build", 0.2), ("legs", 0.9), ("jaw", 0.0)];
    let got = assemble(&back, &picked, &sliders);
    let want = built(
        &json!({"body": "humanoid", "hair": "long", "ears": "pointed", "face": ["scar"],
        "armor": {"chest": {"type": "plate", "colors": ["#808080", "#404040"]}},
        "build": 0.2, "legs": 0.9, "jaw": 0.0}),
    );
    assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>());
    for (name, at) in &want {
        let worst = at
            .iter()
            .zip(&got[name])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(worst < 0.05, "{name} is off by {worst} ft");
    }
    // Every option the export knows of is in it, with what it puts on and takes off.
    let options = back.extras["options"].as_array().unwrap();
    let tails = options.iter().filter(|o| o["key"] == "tail").count();
    assert_eq!(tails, super::look::TAIL.len() - 1);
    let long = options.iter().find(|o| o["value"] == "long").unwrap();
    // Long hair paints the back of the head besides growing hair.
    assert_eq!(long["parts"], json!(["hair|hair=long", "head|hair=long"]));
    assert_eq!(long["hides"], json!(["head"]));
    let pointed = options.iter().find(|o| o["value"] == "pointed").unwrap();
    assert_eq!(pointed["hides"], json!(["ears"]));
}

#[test]
fn an_exported_bodys_clips_pose_it_as_its_rig_does() {
    use glam::{DMat4, DQuat, DVec3};
    let baked = super::clips::Baked::parse(r#"{"fps": 30, "bones": [], "clips": {}}"#).unwrap();
    let bodies = sample_bodies();
    let model = read(&write(&export("humanoid", &bodies, &[], Some(&baked)))).unwrap();
    assert_eq!(model.clips.len(), super::posed::POSED.len());
    let mut look = Look::from_value(&json!({"body": "humanoid", "hair": "bald"}));
    look.steady = true;
    let mesh = body_mesh(&look, &bodies);
    let rig = super::clips::Rig::new(&mesh.bones, &look);
    let run = rig.clip(&baked, "Run_Fwd_Loop").unwrap();
    let sampled = model.clips.iter().find(|c| c.name == "Run_Fwd_Loop").unwrap();
    assert!(model.extras["clips"]["Run_Fwd_Loop"]["speed"].as_f64().unwrap() > 0.0);
    let at = |i: usize| DVec3::from(model.bones[i].at);
    let parent = |i: usize| {
        let p = model.bones[i].parent.as_deref()?;
        model.bones.iter().position(|b| b.name == p)
    };
    for k in [0, 7, 15] {
        let t = f64::from(sampled.times[k]);
        let want = rig.pose(Some(&run), t);
        let mut world: Vec<DMat4> = Vec::new();
        for i in 0..model.bones.len() {
            let rest = parent(i).map_or(at(i), |p| at(i) - at(p));
            let tr = sampled.translations[i]
                .get(k)
                .map_or(rest, |v| DVec3::from(v.map(f64::from)));
            let ro = sampled.rotations[i]
                .get(k)
                .map_or(DQuat::IDENTITY, |q| DQuat::from_array(q.map(f64::from)));
            let sc = sampled.scales[i]
                .get(k)
                .map_or(DVec3::ONE, |v| DVec3::from(v.map(f64::from)));
            let local = DMat4::from_scale_rotation_translation(sc, ro, tr);
            world.push(parent(i).map_or(local, |p| world[p] * local));
        }
        for (i, w) in want.iter().enumerate() {
            let got = world[i] * DMat4::from_translation(-at(i));
            let worst = got
                .to_cols_array()
                .iter()
                .zip(w)
                .map(|(a, b)| (a - f64::from(*b)).abs())
                .fold(0.0, f64::max);
            assert!(
                worst < 1e-3,
                "{} at frame {k} is off by {worst}",
                model.bones[i].name
            );
        }
    }
}

#[test]
fn an_exported_weapon_is_the_weapon_built_painted_by_area() {
    let sword = read(&write(&super::export::export_weapon("sword", "fine").unwrap())).unwrap();
    let plain = Look::default();
    let colors = super::weapons::weapon_mesh_colors(&plain);
    let (positions, rgb) = super::weapon_builder::weapon_mesh("sword", colors, "fine").unwrap();
    let part = &sword.parts[0];
    assert_eq!(
        part.positions,
        positions.iter().map(|&v| v as f32).collect::<Vec<_>>()
    );
    let srgb = |v: f32| {
        if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let worst = part
        .colors
        .iter()
        .zip(&rgb)
        .map(|(a, b)| (srgb(*a) - *b as f32).abs())
        .fold(0.0, f32::max);
    // Colors are kept to a byte, for other viewers; ours paints by area.
    assert!(worst < 0.02, "colors off by {worst}");
    let areas: Vec<&str> = sword.extras["paints"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["area"].as_str())
        .collect();
    assert_eq!(areas, ["wood", "metal", "steel"]);
    assert_eq!(sword.extras["places"]["main"]["inHand"]["bone"], "hand_r");
    assert_eq!(sword.extras["places"]["off"]["inHand"]["bone"], "hand_l");
    assert!(sword.extras["places"]["main"]["away"]["bone"].is_string());
    // A crude one notes its wear on its corners; a bow is never held in the off hand.
    let crude = super::export::export_weapon("axe", "crude").unwrap();
    assert!(crude.parts[0].wears.iter().all(|&w| w == 1));
    let bow = super::export::export_weapon("bow", "fine").unwrap();
    assert!(bow.extras["places"].get("off").is_none());
    assert!(super::export::export_weapon("none", "fine").is_none());
}

#[test]
fn every_model_is_written_into_its_folder() {
    let mut bodies = super::bodies::Bodies::new();
    bodies.insert("goblin", sample_bodies().get("goblin").unwrap().clone());
    let creatures = super::frames::tests::creature_bodies();
    bodies.insert("wolf", creatures.get("wolf").unwrap().clone());
    let root = tempfile::tempdir().unwrap();
    let package = root.path().join("stock-models");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("package.json"),
        r#"{"slug": "stock-models", "kind": "assets", "name": "Stock models", "version": "0.1", "format": 3, "dependencies": []}"#,
    )
    .unwrap();
    let assets = package.join("assets");
    let written = super::beast_export::write_all(&bodies, None, &[], &assets).unwrap();
    let name = |p: &std::path::PathBuf| p.strip_prefix(&assets).unwrap().display().to_string();
    let names: Vec<String> = written.iter().map(name).collect();
    // The goblin is a look of the person; the wolf is a creature of its own.
    assert_eq!(names[..2], ["models/humanoid.glb", "models/wolf.glb"]);
    assert!(names.contains(&"weapons/sword-savage.glb".to_string()));
    assert!(names.contains(&"weapons/shield-fine.glb".to_string()));
    // Each beside the asset file naming it, as a package's assets are.
    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(assets.join("weapons/shield-fine.json")).unwrap())
            .unwrap();
    assert_eq!(meta, json!({"name": "fine shield", "file": "shield-fine.glb"}));
    assert_eq!(names.len(), 2 + 17 * 3);
    // The game's kit reads them from the package.
    let set = wanderdelve_source::PackageSet::in_folder(root.path()).unwrap();
    let kit = super::cast::Kit::read(&set).unwrap();
    assert!(kit.models.contains_key("humanoid") && kit.weapons.contains_key("sword-savage"));
    let wolf = read(&std::fs::read(&written[1]).unwrap()).unwrap();
    assert_eq!(wolf.extras["body"], "wolf");
    assert!(wolf.clips.len() > 3);
}

#[test]
fn a_models_paints_carry_the_marks_a_body_draws_and_the_area_it_goes_plain_in() {
    let bodies = crate::testing::creature_bodies();
    let paints = |body: &str| {
        export(body, &bodies, &[], None).extras["paints"]
            .as_array()
            .unwrap()
            .clone()
    };
    let barred = paints("barracuda")
        .into_iter()
        .find(|p| p["marks"].is_array())
        .expect("its bars");
    assert_eq!(barred["area"], "back");
    assert_eq!(barred["marks"][0]["area"], "back");
    assert!(
        paints("snake").iter().any(|p| p["plain"] == "scales"),
        "markings that go plain"
    );
    assert!(
        paints("wolf")
            .iter()
            .all(|p| p["marks"].is_null() && p["plain"].is_null())
    );
}

#[test]
fn a_man_put_back_together_from_his_model_is_the_man_built() {
    put_back_together("male");
}

#[test]
fn an_androgynous_person_put_back_together_from_their_model_is_the_person_built() {
    put_back_together("andro");
}

#[test]
fn a_woman_put_back_together_from_her_model_is_the_woman_built() {
    put_back_together("female");
}

/// A person of `body_type` put back together from their model, worn and plain, is the person
/// built, part by part.
fn put_back_together(body_type: &str) {
    let picked = [
        ("hair", "long"),
        ("ears", "pointed"),
        ("armor:chest", "plate"),
        ("armor:feet", "leather"),
        ("armor:legs", "cloth-tattered"),
        ("armor:hands", "chain-savage"),
        ("armor:legs", "cloth"),
        ("armor:hands", "chain"),
        ("nose", "broad"),
        ("jewelry", "crown"),
        ("armor:head", "chain"),
        ("expression", "smile"),
        ("lips", "full"),
        ("expression+lips", "smile+full"),
    ];
    let some: Vec<Choice> = choices()
        .into_iter()
        .chain(super::export::armor_choices(&["tattered", "savage"]))
        .filter(|c| picked.contains(&(c.key.as_str(), c.value.as_str())))
        .collect();
    let bodies = sample_bodies();
    let model = read(&write(&export_person(body_type, &some, None))).unwrap();
    // Wear's picked by where a face is, so worn pieces come back as built where the model's
    // corners are the builder's own: at its plain sliders.
    for (sliders, worn) in [
        (json!({}), true),
        (json!({"build": 0.2, "legs": 0.9, "jaw": 0.0, "head": 0.7}), false),
    ] {
        let mut raw = json!({"body": "humanoid", "bodyType": body_type, "hair": "long", "ears": "pointed",
            "nose": "broad", "jewelry": ["crown"], "expression": "smile", "lips": "full",
            "colors": {"skin": "#c08060", "hair": "#402010", "primary": "#8080c0", "secondary": "#604020"},
            "armor": {"chest": {"type": "plate", "colors": ["#808080", "#404040"]},
                      "feet": {"type": "leather", "colors": ["#808080", "#404040"]},
                      "legs": {"type": "cloth", "style": "tattered", "colors": ["#808080", "#404040"]},
                      "hands": {"type": "chain", "style": "savage", "colors": ["#808080", "#404040"]}}});
        // A coif, covering the hair and the crown.
        if !worn {
            for slot in ["legs", "hands"] {
                raw["armor"][slot]["style"] = json!("fine");
            }
            raw["armor"]["head"] = json!({"type": "chain", "colors": ["#808080", "#404040"]});
        }
        for (k, v) in sliders.as_object().unwrap() {
            raw[k] = v.clone();
        }
        let look = Look::from_value(&raw);
        let got = super::assemble::put_together(&model, &look, &bodies);
        let want = super::export::person_as(&raw, false, false);
        // Each part's corners, where they are and their colors, by the part's name.
        let by_part = |m: &super::body::BodyMesh| {
            let mut out: BTreeMap<String, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
            for c in 0..m.parts.len() {
                let e = out.entry(m.part_names[m.parts[c] as usize].clone()).or_default();
                e.0.extend_from_slice(&m.positions[c * 3..c * 3 + 3]);
                e.1.extend_from_slice(&m.colors[c * 3..c * 3 + 3]);
            }
            out
        };
        let (got, want) = (by_part(&got), by_part(&want));
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>(),
            "{body_type} {sliders}"
        );
        for (name, (at, colors)) in &want {
            let (got_at, got_colors) = &got[name];
            assert_eq!(got_at.len(), at.len(), "{body_type} {sliders} {name}");
            let off = crate::testing::off_by(got_at, at);
            assert!(off < 0.05, "{body_type} {sliders} {name}: off by {off} ft");
            let colored = got_colors
                .iter()
                .zip(colors)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(
                colored < 1e-3,
                "{body_type} {sliders} {name}: colored off by {colored}"
            );
        }
    }
}

#[test]
fn a_person_put_together_at_any_slider_or_origin_fits_the_person_built() {
    let bodies = sample_bodies();
    // Each slider at either end, and the far corners of the origins' ranges: a dwarf, a gnome, an
    // elf (past its sliders' ends) and a halfling, and heights from a gnome's to an elf's.
    let mut cases: Vec<Value> = Vec::new();
    for s in super::export::SLIDERS {
        for v in [0.0, 1.0] {
            cases.push(json!({s: v}));
        }
    }
    for h in [2.8, 4.3, 7.0] {
        cases.push(json!({"height": h}));
    }
    cases.push(json!({"height": 4.3, "build": 1.0, "limbs": 1.0, "shoulders": 1.0, "jaw": 1.0, "legs": 0.15, "head": 0.7, "faceLength": 0.0}));
    cases.push(json!({"height": 2.8, "legs": 0.25, "head": 0.95, "faceLength": 0.4, "eyeSize": 1.0}));
    cases.push(
        json!({"height": 7.0, "build": -0.2, "limbs": -0.2, "shoulders": -0.2, "waist": -0.2, "hips": -0.2}),
    );
    cases.push(json!({"height": 3.2, "legs": 0.3, "head": 0.75, "eyeSize": 0.85, "feet": 1.0}));
    let by_part = |m: &super::body::BodyMesh| {
        let mut out: BTreeMap<String, Vec<f32>> = BTreeMap::new();
        for c in 0..m.parts.len() {
            out.entry(m.part_names[m.parts[c] as usize].clone())
                .or_default()
                .extend_from_slice(&m.positions[c * 3..c * 3 + 3]);
        }
        out
    };
    for body_type in ["male", "andro", "female"] {
        let model = read(&write(&export_person(body_type, &[], None))).unwrap();
        for case in &cases {
            let mut raw = json!({"body": "humanoid", "bodyType": body_type, "hair": "bald"});
            for (k, v) in case.as_object().unwrap() {
                raw[k] = v.clone();
            }
            let got = by_part(&super::assemble::put_together(
                &model,
                &Look::from_value(&raw),
                &bodies,
            ));
            let want = by_part(&super::export::person(&raw, false));
            for (name, at) in &want {
                let off = crate::testing::off_by(&got[name], at);
                // One slider at a time fits exactly; sliders together a little less.
                assert!(off < 0.075, "{body_type} {case} {name}: off by {off} ft");
            }
        }
    }
}

#[test]
fn an_exported_person_carries_the_clips_posed_by_hand_besides_those_baked() {
    let baked = super::clips::Baked::parse(r#"{"fps": 30, "bones": [], "clips": {}}"#).unwrap();
    let model = export_person("andro", &[], Some(&baked));
    let names: Vec<&str> = model.clips.iter().map(|c| c.name.as_str()).collect();
    for name in ["TwoHand_Sweep", "Run_Fwd_Carry_Loop", "Sneak_Fwd_Loop"] {
        assert!(names.contains(&name), "{name}");
    }
    assert_eq!(names.len(), super::posed::POSED.len());
}

/// Void cultists as the stock bodies dress them: their trappings, their robe and bare hands.
const CULT: [(&str, &[&str]); 5] = [
    (
        "hollowed",
        &[
            "habit",
            "cowl",
            "wrong-arm",
            "stilt-leg",
            "cut-scars",
            "no-ears",
            "no-nose",
        ],
    ),
    (
        "penitent",
        &["habit", "bare", "cut-scars", "scourge", "carved-eye", "lidless"],
    ),
    (
        "tongue-armed",
        &[
            "habit",
            "cowl",
            "tongue-arm",
            "cut-scars",
            "ritual-knife",
            "no-nose",
            "one-ear",
        ],
    ),
    (
        "seer",
        &["habit", "cowl", "sewn-eyes", "brow-eye", "palm-eye", "eye-sigil"],
    ),
    (
        "void-priest",
        &[
            "habit",
            "tall-hood",
            "stole",
            "finger-chain",
            "eye-staff",
            "void-eye",
            "no-ears",
        ],
    ),
];

#[test]
fn cultists_put_together_from_a_model_of_their_trappings_are_shaped_and_painted_as_built() {
    use super::export::{Choice, export_person_on};
    let mut trappings: Vec<&str> = CULT.iter().flat_map(|(_, t)| t.iter().copied()).collect();
    trappings.sort();
    trappings.dedup();
    let mut choices: Vec<Choice> = trappings
        .iter()
        .map(|t| Choice {
            key: "trappings".into(),
            value: (*t).into(),
            patch: json!({"trappings": [t]}),
        })
        .collect();
    choices.extend(super::export::choices().into_iter().filter(|c| {
        c.key == "hands" || c.key == "eyeStyle" || (c.key == "armor:chest" && c.value == "cloth")
    }));
    // What each wears together, as the exporter's told: the pairs and threes of those that make
    // something together are found from them.
    let together: Vec<Vec<(String, String)>> = CULT
        .iter()
        .map(|(_, t)| {
            let mut g: Vec<(String, String)> = t
                .iter()
                .map(|t| ("trappings".to_string(), t.to_string()))
                .collect();
            g.push(("armor:chest".into(), "cloth".into()));
            g.push(("hands".into(), "bare".into()));
            g.push(("eyeStyle".into(), "glare".into()));
            g
        })
        .collect();
    let model = read(&write(&export_person_on(
        "male",
        &choices,
        &together,
        &["build", "head"],
        None,
    )))
    .unwrap();
    // A robe hangs whole where a leg's gone, which the model says rather than holding the robe
    // again for each that's worn with a stilt.
    let options: Vec<&serde_json::Value> = model.extras["options"].as_array().unwrap().iter().collect();
    let stilted = options
        .iter()
        .find(|o| o["value"] == "cloth+stilt-leg")
        .expect("a robe worn with a stilt");
    assert_eq!(stilted["keeps"], json!(["armor:chest"]));
    assert_eq!(stilted["parts"], json!([]));
    assert!(!options.iter().any(|o| o["value"] == "cloth+habit+stilt-leg"));
    let bodies = super::recipe_tests::sample_bodies();
    for (name, trappings) in CULT {
        for build in [0.5, 0.9] {
            let raw = json!({
                // A cultist's a creature on a person's body: a smaller head, its eyes a glare.
                "body": "cultist", "bodyType": "male", "hair": "bald", "hands": "bare", "build": build,
                "trappings": trappings,
                "colors": {"skin": "#b08a70", "primary": "#241f1c", "secondary": "#2a2420", "eyes": "#305070"},
                "armor": {"chest": {"type": "cloth", "style": "plain", "colors": ["#4d453b", "#4a3e30"]}},
            });
            let got = crate::testing::by_part(&super::assemble::put_together(
                &model,
                &Look::from_value(&raw),
                &bodies,
            ));
            let want = crate::testing::by_part(&super::export::person_as(&raw, false, true));
            assert_eq!(
                got.keys().collect::<Vec<_>>(),
                want.keys().collect::<Vec<_>>(),
                "{name} {build}"
            );
            for (part, (at, rgb)) in &want {
                let (got_at, got_rgb) = &got[part];
                assert_eq!(at.len(), got_at.len(), "{part} of {name} at build {build}");
                let off = crate::testing::off_by(at, got_at);
                assert!(off < 0.05, "{part} of {name} at build {build} is off by {off} ft");
                let off = rgb
                    .iter()
                    .zip(got_rgb)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f32::max);
                assert!(
                    off < 1e-3,
                    "{part} of {name} at build {build} is colored off by {off}"
                );
            }
        }
    }
}

#[test]
fn muscled_fat_and_young_people_put_together_from_a_models_sliders_fit_them_as_built() {
    use super::export::{Choice, export_person_on};
    let mut choices: Vec<Choice> = ["muscle", "fat"]
        .iter()
        .map(|t| Choice {
            key: "trappings".into(),
            value: (*t).into(),
            patch: json!({"trappings": [t]}),
        })
        .collect();
    choices.extend(
        super::export::choices()
            .into_iter()
            .filter(|c| c.key == "armor:chest" && c.value == "leather"),
    );
    let model = read(&write(&export_person_on(
        "male",
        &choices,
        &[],
        &["build", "muscle", "fat", "young"],
        None,
    )))
    .unwrap();
    // Fat reshapes only what's worn, so its option puts on nothing: it's a slider.
    let options = model.extras["options"].as_array().unwrap();
    assert!(options.iter().any(|o| o["value"] == "muscle"));
    let fat = options.iter().find(|o| o["value"] == "fat").unwrap();
    assert_eq!(fat["parts"], json!([]));
    let bodies = super::recipe_tests::sample_bodies();
    for shape in ["muscle", "fat", "young"] {
        let (trappings, young) = if shape == "young" {
            (json!([]), true)
        } else {
            (json!([shape]), false)
        };
        for build in [0.5, 0.2, 0.9] {
            let raw = json!({
                "body": "humanoid", "bodyType": "male", "hair": "bald", "build": build,
                "trappings": trappings, "young": young,
                "armor": {"chest": {"type": "leather", "style": "plain", "colors": ["#4d453b", "#4a3e30"]}},
            });
            let got = crate::testing::by_part(&super::assemble::put_together(
                &model,
                &Look::from_value(&raw),
                &bodies,
            ));
            let want = crate::testing::by_part(&super::export::person_as(&raw, false, true));
            assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>());
            // Exact at the middle build; blended with the build slider, within under an inch.
            let most = if build == 0.5 { 1e-3 } else { 0.06 };
            for (part, (at, _)) in &want {
                let off = crate::testing::off_by(at, &got[part].0);
                assert!(
                    off < most,
                    "{part} of a {shape} body at build {build} is off by {off} ft"
                );
            }
        }
    }
}

#[test]
fn a_marked_skin_put_together_from_a_model_carries_the_marks_it_does_as_built() {
    use super::bodies::{Bodies, BodyDef};
    use super::export::export_person_on;
    let mut bodies = Bodies::new();
    bodies.insert(
        "orc",
        BodyDef::from_value(&json!({
            "skeleton": "humanoid",
            "patterns": {"standard": {"areas": {"skin": {"color": "skin", "marks": [
                {"kind": "stripes", "style": "tattoo", "color": "ink", "width": 0.02, "gap": 0.06}
            ]}}}},
            "colorations": [{"name": "rust", "pattern": "standard", "colors": {"skin": "#8a4a38", "ink": "#101010"}}]
        })),
    );
    let model = read(&write(&export_person_on("male", &[], &[], &["build"], None))).unwrap();
    let look = super::toon::colored(
        &Look::from_value(&json!({"body": "orc", "hair": "bald"})),
        &bodies,
    );
    let got = super::assemble::put_together(&model, &look, &bodies);
    let want = super::toon::marked_person_mesh(&look, &bodies);
    // The same marks on the same skin: what's not skin is unmarked either way.
    let marks = |m: &super::body::BodyMesh| {
        let mut v: Vec<[[u32; 4]; 2]> = m.patterns.clone();
        v.sort();
        v.dedup();
        v
    };
    assert_eq!(marks(&got), marks(&want));
    assert_eq!(marks(&got).len(), 2);
    let marked = |m: &super::body::BodyMesh| m.patterns.iter().filter(|p| p[0][0] != 0).count();
    assert!(
        marked(&got) > marked(&want) / 2,
        "{} of {}",
        marked(&got),
        marked(&want)
    );
}

#[test]
fn a_headless_body_put_together_from_a_model_carries_its_head_where_its_built() {
    use super::bodies::Bodies;
    use super::export::export_person_on;
    let some: Vec<Choice> = choices()
        .into_iter()
        .filter(|c| c.key == "headless" || (c.key == "hair" && c.value == "long"))
        .collect();
    let model = read(&write(&export_person_on("male", &some, &[], &["build"], None))).unwrap();
    let option = model.extras["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["key"] == "headless")
        .unwrap();
    assert_eq!(option["carries"]["bone"], "head");
    assert_eq!(option["carries"]["hand"], "hand_l");
    let look = Look::from_value(&json!({"hair": "long", "headless": true}));
    let got = super::assemble::put_together(&model, &look, &Bodies::new());
    let want = super::toon::person_mesh(&look);
    // Its head and hair are in its hand as built: their middles meet.
    let middle = |m: &super::body::BodyMesh| {
        let hand = m.bones.iter().position(|b| b.name == "hand_l").unwrap() as u16;
        let held: Vec<usize> = (0..m.positions.len() / 3)
            .filter(|&c| m.skin_index[c * 4] == hand && m.skin_weight[c * 4] == 1.0)
            .collect();
        let sum = held.iter().fold([0.0f32; 3], |a, &c| {
            [0, 1, 2].map(|k| a[k] + m.positions[c * 3 + k])
        });
        (sum.map(|v| v / held.len() as f32), held.len())
    };
    let ((g, gn), (w, wn)) = (middle(&got), middle(&want));
    assert!(gn > 100 && wn > 100, "{gn} {wn}");
    for k in 0..3 {
        assert!((g[k] - w[k]).abs() < 0.05, "{g:?} {w:?}");
    }
}

#[test]
fn an_option_that_changes_nothing_is_kept_and_the_deads_flesh_wears_its_clothes_torn_but_not_its_face() {
    use super::export::export_person_on;
    let some: Vec<Choice> = choices()
        .into_iter()
        .filter(|c| {
            (c.key == "hands" && c.value == "pincers")
                || (c.key == "flesh" && ["rotting", "fur"].contains(&c.value.as_str()))
        })
        .collect();
    let model = export_person_on("male", &some, &[], &["build"], None);
    let option = |key: &str, value: &str| {
        model.extras["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["key"] == key && o["value"] == value)
            .cloned()
            .unwrap_or_else(|| panic!("{key} {value}"))
    };
    // A person's builder draws pincers as hands, and the model says so.
    let pincers = option("hands", "pincers");
    assert_eq!(pincers["parts"], json!([]));
    assert_eq!(pincers["hides"], json!([]));
    let rotting = option("flesh", "rotting");
    assert_eq!(rotting["wear"], Value::Null);
    assert_eq!(rotting["bare"], json!(false));
    assert_eq!(option("flesh", "fur")["bare"], json!(true));
}

#[test]
fn a_beasts_model_names_its_roles_and_its_clips_pose_it_as_its_frame_does() {
    let bodies = crate::testing::creature_bodies();
    for name in ["wolf", "owl", "snake", "bat"] {
        let model = export(name, &bodies, &[], None);
        let look = super::look::Look::from_value(&json!({"body": name}));
        let roles = super::clips::model_roles(&model).unwrap();
        let want: Vec<(String, String)> = super::frames::roles(&look, &bodies)
            .into_iter()
            .filter_map(|(r, c)| Some((r.to_string(), c?.to_string())))
            .collect();
        assert_eq!(roles, want, "{name}");
        let body = super::assemble::put_together(&model, &look, &bodies);
        let rig = super::frames::rig_of(&body);
        for (_, clip) in &roles {
            let from_model = rig.model_clip(&model, clip).unwrap();
            let built = super::frames::clip(&look, &bodies, &rig, clip).unwrap();
            assert!(
                (from_model.duration - built.duration).abs() < 0.05,
                "{name} {clip}"
            );
            assert_eq!(from_model.speed, built.speed, "{name} {clip}");
            // At each of the model's frames, a 30th of a second apart: between them, a fast flap
            // sampled twice differs a little.
            for &t in &from_model.times {
                let t = f64::from(t).min(built.duration - 1e-6);
                let (a, b) = (rig.pose(Some(&from_model), t), rig.pose(Some(&built), t));
                let worst = a
                    .iter()
                    .zip(&b)
                    .flat_map(|(x, y)| x.iter().zip(y).map(|(p, q)| (p - q).abs()))
                    .fold(0.0f32, f32::max);
                assert!(worst < 1e-3, "{name} {clip} at {t}: {worst}");
            }
        }
    }
}

#[test]
fn a_beasts_model_says_how_tall_it_stands_on_its_own_as_its_frame_does() {
    let bodies = crate::testing::creature_bodies();
    for name in ["wolf", "owl", "snake", "bat", "slime"] {
        let model = export(name, &bodies, &[], None);
        for raw in [
            json!({"body": name}),
            json!({"body": name, "build": 0.9, "limbs": 0.2}),
        ] {
            let look = super::look::Look::from_value(&raw);
            let from_model = super::assemble::native_height(&model, &look).unwrap();
            let built = super::frames::native_height(&look, &bodies).unwrap();
            assert!(
                (from_model - built).abs() < 1e-3 * built,
                "{name} {raw}: {from_model} {built}"
            );
        }
    }
}

#[test]
fn a_model_carries_its_bodys_look_as_a_preset_and_its_source_file_does_in_meters() {
    let bodies = crate::testing::creature_bodies();
    let wolf = bodies.get("wolf").unwrap();
    let model = export("wolf", &bodies, &[], None);
    let preset = super::bodies::preset(&model, "wolf").unwrap();
    assert_eq!(preset["look"], json!(wolf.look));
    assert_eq!(preset["colorations"], json!(wolf.colorations));
    // A body with no look of its own is its preset's; one with a setting of its own keeps it.
    let bare = super::bodies::BodyDef {
        skeleton: "canine".into(),
        ..Default::default()
    };
    assert_eq!(bare.over(preset).look, wolf.look);
    assert_eq!(bare.over(preset).colorations, wolf.colorations);
    let mut tweaked = bare.clone();
    tweaked.look.insert("build".into(), json!(0.9));
    assert_eq!(tweaked.over(preset).look["build"], json!(0.9));
    // Through its source files and back, as it was.
    let s = super::creature_source::source("wolf", &bodies);
    let made = super::import::import(&s.glb, &s.meta).unwrap();
    assert_eq!(made.extras["presets"], model.extras["presets"]);
    let tall = json!({"x": {"look": {"height": [5.0, 6.0], "bodyType": "female"}}});
    let filed = super::source::presets_in_files(&tall);
    assert_eq!(filed["x"]["look"]["height"], json!([1.524, 1.8288]));
    assert_eq!(filed["x"]["look"]["bodyType"], "curved");
    assert_eq!(super::source::presets_from_files(&filed), tall);
}

/// Where the test packages keep their person models.
fn test_person_models() -> std::path::PathBuf {
    wanderdelve_source::testing::folder().join("stock-models/assets/models")
}

/// Writes the test packages' person models: one of each body type, with no options or clips.
/// Run with `--ignored` after the person builder changes.
#[test]
#[ignore]
fn write_the_test_packages_person_models() {
    let to = test_person_models();
    std::fs::create_dir_all(&to).unwrap();
    for (body_type, id) in wanderdelve_models::offers::PERSON_MODELS {
        let model = super::export::export_person(body_type, &[], None);
        std::fs::write(to.join(format!("{id}.glb")), super::gltf::write(&model)).unwrap();
        let meta = json!({"name": id, "file": format!("{id}.glb")});
        std::fs::write(to.join(format!("{id}.json")), format!("{meta:#}\n")).unwrap();
    }
}

#[test]
fn the_test_packages_person_models_are_as_the_builder_makes_them() {
    for (body_type, id) in wanderdelve_models::offers::PERSON_MODELS {
        let kept = std::fs::read(test_person_models().join(format!("{id}.glb"))).unwrap();
        let made = super::gltf::write(&super::export::export_person(body_type, &[], None));
        assert!(
            kept == made,
            "{id} is out of date: run write_the_test_packages_person_models"
        );
    }
}
