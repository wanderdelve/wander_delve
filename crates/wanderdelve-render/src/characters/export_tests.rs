use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::body::body_mesh;
use super::export::{Choice, choices, export};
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
    let (positions, rgb) = super::weapons::weapon_mesh("sword", colors, "fine").unwrap();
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
        r#"{"slug": "stock-models", "kind": "assets", "name": "Stock models", "version": "0.1", "format": 1, "dependencies": []}"#,
    )
    .unwrap();
    let assets = package.join("assets");
    let written = super::export::write_all(&bodies, None, &[], &assets).unwrap();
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
