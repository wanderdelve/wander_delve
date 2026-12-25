use super::body::body_mesh;
use super::look::Look;
use super::recipe_tests::{fixture, near, num, sample_bodies, sum};

#[test]
fn bodies_are_built_as_the_old_client_builds_them() {
    let bodies = sample_bodies();
    let looks = fixture("character-looks.json");
    let meshes = fixture("character-bodies.json");
    let mut failures = Vec::new();
    let mut wrong_tint = Vec::new();
    for (case, want) in looks["looks"]
        .as_array()
        .unwrap()
        .iter()
        .zip(meshes["meshes"].as_array().unwrap())
    {
        let name = case["name"].as_str().unwrap();
        assert_eq!(name, want["name"].as_str().unwrap());
        let mut mesh = body_mesh(&Look::from_value(&case["look"]), &bodies);
        if mesh.colors.iter().any(|v| v.is_nan()) {
            wrong_tint.push(format!("{name}: a corner has no color"));
        }
        // Lips and scars take the skin's color, darkened, where the old client left them with
        // none: they're colors, and left out of the sums as the old client's were.
        for &i in &mesh.tinted {
            let rgb = &mut mesh.colors[i * 3..i * 3 + 3];
            if !rgb.iter().all(|v| (0.0..=1.0).contains(v)) {
                wrong_tint.push(format!("{name}: tinted corner {i} is {rgb:?}"));
            }
            rgb.fill(f32::NAN);
        }
        let mut wrong = Vec::new();
        let n = mesh.positions.len() / 3;
        if n as u64 != want["vertices"].as_u64().unwrap() {
            failures.push(format!("{name}: {n} vertices, want {}", want["vertices"]));
            continue;
        }
        let bones = want["bones"].as_array().unwrap();
        if mesh.bones.len() != bones.len() {
            wrong.push(format!("{} bones, want {}", mesh.bones.len(), bones.len()));
        }
        for (got, b) in mesh.bones.iter().zip(bones) {
            let parent = b["parent"].as_str();
            let at_ok = (0..3).all(|k| near(got.at[k], num(&b["at"][k]), 1e-9));
            if got.name != b["name"].as_str().unwrap() || got.parent.as_deref() != parent || !at_ok {
                wrong.push(format!("bone {got:?}, want {b}"));
            }
        }
        let sums = &want["sums"];
        let checks = [
            (
                "positions",
                sum(mesh.positions.iter().map(|&v| v as f64), 3),
                1e-6,
            ),
            ("colors", sum(mesh.colors.iter().map(|&v| v as f64), 3), 1e-6),
            (
                "nanColors",
                mesh.colors.iter().filter(|v| v.is_nan()).count() as f64,
                0.0,
            ),
            (
                "skinIndex",
                sum(mesh.skin_index.iter().map(|&v| v as f64), 4),
                0.0,
            ),
            (
                "skinWeight",
                sum(mesh.skin_weight.iter().map(|&v| v as f64), 4),
                1e-6,
            ),
            ("mail", sum(mesh.mail.iter().map(|&v| v as f64), 1), 0.0),
        ];
        for (key, got, tol) in checks {
            if !near(got, num(&sums[key]), tol) {
                wrong.push(format!("sum of {key} {got}, want {}", sums[key]));
            }
        }
        for sample in want["samples"].as_array().unwrap() {
            let i = sample["i"].as_u64().unwrap() as usize;
            let close = |got: &[f32], key: &str, tol: f64| {
                got.iter()
                    .enumerate()
                    .all(|(k, &g)| near(g as f64, num(&sample[key][k]), tol))
            };
            if !close(&mesh.positions[i * 3..i * 3 + 3], "position", 1e-5)
                || !close(&mesh.colors[i * 3..i * 3 + 3], "color", 1e-5)
                || !close(&mesh.skin_weight[i * 4..i * 4 + 4], "skinWeight", 1e-6)
                || (0..4)
                    .any(|k| mesh.skin_index[i * 4 + k] as u64 != sample["skinIndex"][k].as_u64().unwrap())
                || mesh.mail[i] as f64 != num(&sample["mail"])
            {
                wrong.push(format!(
                    "vertex {i}: {:?} {:?} {:?} {:?}, want {sample}",
                    &mesh.positions[i * 3..i * 3 + 3],
                    &mesh.colors[i * 3..i * 3 + 3],
                    &mesh.skin_index[i * 4..i * 4 + 4],
                    &mesh.skin_weight[i * 4..i * 4 + 4]
                ));
                break;
            }
        }
        if !wrong.is_empty() {
            failures.push(format!(
                "{name}:\n  {}",
                wrong.into_iter().take(4).collect::<Vec<_>>().join("\n  ")
            ));
        }
    }
    assert!(wrong_tint.is_empty(), "{}", wrong_tint.join("\n"));
    assert!(
        failures.is_empty(),
        "{} of the bodies differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Each part's corners, where they are and what they hang on, by part name.
fn parts_of(m: &super::BodyMesh) -> std::collections::BTreeMap<String, Vec<u32>> {
    let mut out: std::collections::BTreeMap<String, Vec<u32>> = Default::default();
    for c in 0..m.positions.len() / 3 {
        let e = out.entry(m.part_names[m.parts[c] as usize].clone()).or_default();
        e.extend(m.positions[c * 3..c * 3 + 3].iter().map(|v| v.to_bits()));
        e.extend(m.skin_index[c * 4..c * 4 + 4].iter().map(|&i| u32::from(i)));
    }
    out
}

#[test]
fn every_corner_says_which_part_of_the_body_it_is() {
    let bodies = sample_bodies();
    let plain = serde_json::json!({"body": "humanoid", "hair": "bald"});
    let base = body_mesh(&Look::from_value(&plain), &bodies);
    assert_eq!(base.parts.len(), base.positions.len() / 3);
    let parts = parts_of(&base);
    for want in [
        "trunk", "head", "ears", "nose", "eyes", "mouth", "arm_l", "leg_r", "foot_l",
    ] {
        assert!(parts.contains_key(want), "{want} in {:?}", parts.keys());
    }
    assert!(!parts.contains_key("body"), "nothing left unsaid");
    // What each option changes, by part: + added, - gone, ~ reshaped.
    let changes = |key: &str, value: serde_json::Value| {
        let mut look = plain.clone();
        look[key] = value;
        let with = parts_of(&body_mesh(&Look::from_value(&look), &bodies));
        let mut out = Vec::new();
        for name in parts
            .keys()
            .chain(with.keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            match (parts.get(name), with.get(name)) {
                (Some(a), Some(b)) if a == b => {}
                (None, Some(_)) => out.push(format!("+{name}")),
                (Some(_), None) => out.push(format!("-{name}")),
                _ => out.push(format!("~{name}")),
            }
        }
        out.join(" ")
    };
    assert_eq!(changes("hair", "long".into()), "+hair");
    assert_eq!(changes("horns", "ram".into()), "+horns");
    assert_eq!(changes("tail", "whip".into()), "+tail");
    assert_eq!(
        changes("face", serde_json::json!(["scar", "glasses"])),
        "+face:glasses +face:scar"
    );
    assert_eq!(changes("jewelry", serde_json::json!(["crown"])), "+jewelry:crown");
    assert_eq!(changes("ears", "pointed".into()), "~ears");
    assert_eq!(changes("muzzle", "canine".into()), "-ears -mouth +muzzle -nose");
    assert_eq!(
        changes("lower", "horse".into()),
        "-foot_l -foot_r -leg_l -leg_r +lower"
    );
    let plate = serde_json::json!({"chest": {"type": "plate", "colors": ["#888888", "#444444"]}});
    assert_eq!(changes("armor", plate), "+armor:chest");
}

#[test]
fn a_body_painted_again_from_its_corners_paints_is_painted_as_it_was_built() {
    let bodies = sample_bodies();
    for look in [
        serde_json::json!({"body": "humanoid", "hair": "long", "beard": "goatee", "tail": "whip", "horns": "ram"}),
        serde_json::json!({"body": "humanoid", "lips": "full", "face": ["scar", "warpaint"], "jewelry": ["necklace"]}),
        serde_json::json!({"body": "humanoid", "armor": {"chest": {"type": "chain", "colors": ["#888888", "#444444"]}}}),
    ] {
        let look = Look::from_value(&look);
        let mesh = body_mesh(&look, &bodies);
        let again = mesh.painted_by(&super::paint::Painter::for_look(&look, &bodies));
        let differ = (0..mesh.colors.len() / 3)
            .filter(|&c| !mesh.tinted.contains(&c))
            .filter(|&c| (0..3).any(|k| (mesh.colors[c * 3 + k] - again[c * 3 + k]).abs() > 1e-6))
            .count();
        assert_eq!(differ, 0, "{look:?}");
    }
}

#[test]
fn built_steady_every_slider_keeps_the_same_corners() {
    let bodies = sample_bodies();
    let base = serde_json::json!({"body": "humanoid", "hair": "long", "beard": "goatee", "horns": "ram",
        "armor": {"head": {"type": "chain", "colors": ["#888888", "#444444"]}}});
    let steady = |look: &serde_json::Value| {
        let mut look = Look::from_value(look);
        look.steady = true;
        body_mesh(&look, &bodies)
    };
    let neutral = steady(&base);
    let sliders = [
        "build",
        "limbs",
        "shoulders",
        "waist",
        "hips",
        "jaw",
        "arms",
        "legs",
        "head",
        "faceLength",
        "chin",
        "eyeSize",
        "feet",
        "hornThickness",
        "snout",
        "brow",
        "bust",
        "rear",
    ];
    for slider in sliders {
        for v in [0.0, 0.25, 1.0] {
            let mut look = base.clone();
            look[slider] = v.into();
            let mesh = steady(&look);
            assert_eq!(mesh.positions.len(), neutral.positions.len(), "{slider} at {v}");
            assert_eq!(mesh.parts, neutral.parts, "{slider} at {v}");
        }
    }
    // The brow's extra ring changes nothing about the face but its corners: the eyes are where
    // they were.
    let plain = body_mesh(&Look::from_value(&base), &bodies);
    let eyes = |m: &super::BodyMesh| -> Vec<f32> {
        let i = m.part_names.iter().position(|p| p == "eyes").unwrap() as u16;
        (0..m.parts.len())
            .filter(|&c| m.parts[c] == i)
            .flat_map(|c| m.positions[c * 3..c * 3 + 3].to_vec())
            .collect()
    };
    let (a, b) = (eyes(&plain), eyes(&neutral));
    assert_eq!(a.len(), b.len());
    assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-5));
}

#[test]
fn built_steady_wear_is_noted_on_each_corner_and_not_put_on() {
    let bodies = sample_bodies();
    let steady = |flesh: &str| {
        let mut look = Look::from_value(&serde_json::json!({"body": "humanoid", "flesh": flesh}));
        look.steady = true;
        body_mesh(&look, &bodies)
    };
    let (living, rotting) = (steady("living"), steady("rotting"));
    assert_eq!(rotting.positions, living.positions, "no holes, no dents");
    assert!(living.wears.iter().all(|&w| w == 0));
    let worn = rotting.wears.iter().filter(|&&w| w != 0).count();
    assert!(
        worn > rotting.wears.len() / 2,
        "{worn} of {}",
        rotting.wears.len()
    );
    assert_eq!(rotting.wear_list[0].style, "rot");
}

#[test]
fn built_steady_armor_is_painted_by_its_pieces_colors() {
    let bodies = sample_bodies();
    for kind in ["cloth", "leather", "chain", "plate"] {
        let mut armor = serde_json::Map::new();
        for slot in super::look::ARMOR_SLOTS {
            armor.insert(
                slot.into(),
                serde_json::json!({"type": kind, "colors": ["#a05020", "#3060c0"]}),
            );
        }
        // A short face has its brow ring built or not, so both builds have the same corners.
        let raw = serde_json::json!({"body": "humanoid", "faceLength": 0.2, "armor": armor});
        let plain = body_mesh(&Look::from_value(&raw), &bodies);
        let mut look = Look::from_value(&raw);
        look.steady = true;
        let steady = body_mesh(&look, &bodies);
        assert_eq!(steady.positions, plain.positions, "{kind}");
        assert!(
            steady.paint_list.iter().all(|p| !matches!(p, super::mesh::Paint::Rgb(c) if *c == [160.0 / 255.0, 80.0 / 255.0, 32.0 / 255.0])),
            "{kind}: no piece color left fixed"
        );
        let again = steady.painted_by(&super::paint::Painter::for_look(&look, &bodies));
        let worst = (0..again.len())
            .filter(|i| !plain.tinted.contains(&(i / 3)))
            .map(|i| (again[i] - plain.colors[i]).abs())
            .fold(0.0, f32::max);
        assert!(worst < 2e-3, "{kind}: {worst}");
    }
}

#[test]
fn a_tinted_element_wears_its_colorations_own_color() {
    let green = [0.3, 0.8, 0.2];
    for style in ["flame", "liquid", "vapor"] {
        assert!(
            super::body::flesh_wear_of(style, 1.0).is_some(),
            "{style} is a flesh"
        );
        let mut shades = Vec::new();
        for i in 0..20 {
            let c = super::mesh::worn(green, style, f64::from(i) / 20.0);
            assert!(c[1] >= c[0] && c[1] >= c[2], "{style} keeps green: {c:?}");
            shades.push(c);
        }
        shades.dedup();
        assert!(shades.len() > 2, "{style} varies its faces: {shades:?}");
    }
    // The fixed elements stay as they were, whatever the coloration.
    assert_eq!(
        super::mesh::worn(green, "fire", 0.5),
        super::mesh::worn([0.1; 3], "fire", 0.5)
    );
}
