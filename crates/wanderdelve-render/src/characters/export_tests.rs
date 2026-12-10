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
    let model = export("humanoid", &sample_bodies(), &some);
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
