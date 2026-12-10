use serde_json::Value;

use super::body::body_mesh;
use super::look::Look;
use super::recipe_tests::{fixture, sample_bodies};

/// A fixture number, NaN where the old client's was not a number (null in JSON).
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

/// Whether two numbers match within `tol` of the larger's size, NaN matching NaN.
fn near(a: f64, b: f64, tol: f64) -> bool {
    (a.is_nan() && b.is_nan()) || (a - b).abs() <= tol * a.abs().max(b.abs()).max(1.0)
}

/// Sums weighted by place, as the fixture's script makes them, leaving out what isn't a number.
fn sum(values: impl Iterator<Item = f64>, width: usize) -> f64 {
    values
        .enumerate()
        .filter(|(_, v)| !v.is_nan())
        .map(|(i, v)| (((i / width) % 97) + 1) as f64 * v)
        .sum()
}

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
