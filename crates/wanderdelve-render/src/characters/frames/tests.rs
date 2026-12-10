//! Frames held to the old client's: testdata/character-frames.json, made by running the old
//! client's frames under node (`$CLUSTER_ROOT/tmp/stock-packages/frames.mjs`), holds for each
//! case a recipe and the look it resolves to, the body's own height, the mesh summed and sampled,
//! its roles' clips, its clips, and its bones' skinning matrices through them.

use serde_json::Value;

use super::super::bodies::{Bodies, BodyDef};
use super::super::look::Look;
use super::super::recipe::resolve_recipe_value;
use super::super::recipe_tests::{close, fixture, lcg, sample_bodies};
use super::{clip, clip_names, mesh, native_height, rig_of, roles};

/// The sample bodies and every creature body, from testdata/characters.
pub(in super::super) fn creature_bodies() -> Bodies {
    let mut bodies = sample_bodies();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters/creatures");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .trim_end_matches(".body.json")
            .to_string();
        bodies.insert(
            name,
            BodyDef::parse(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        );
    }
    bodies
}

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

/// Holds the frames of the fixture's cases on `skeletons` to the old client's, panicking with
/// every difference.
pub(in super::super) fn check(skeletons: &[&str]) {
    let bodies = creature_bodies();
    let frames = fixture("character-frames.json");
    let mut failures = Vec::new();
    let mut checked = 0;
    for case in frames["cases"].as_array().unwrap() {
        if !skeletons.contains(&case["skeleton"].as_str().unwrap()) {
            continue;
        }
        checked += 1;
        let name = case["name"].as_str().unwrap();
        let mut fail = |what: String| failures.push(format!("{name}: {what}"));
        let resolved = Value::Object(resolve_recipe_value(
            &case["recipe"],
            &bodies,
            &mut lcg(case["seed"].as_u64().unwrap()),
        ));
        if !close(&resolved, &case["look"]) {
            fail(format!("look {resolved}, want {}", case["look"]));
        }
        let look = Look::from_value(&case["look"]);
        let native = native_height(&look, &bodies).unwrap_or(f64::NAN);
        if !near(native, num(&case["native"]), 1e-9) {
            fail(format!("native height {native}, want {}", case["native"]));
        }
        let Some(mesh) = mesh(&look, &bodies) else {
            fail("no mesh".into());
            continue;
        };
        let want = &case["mesh"];
        let n = mesh.positions.len() / 3;
        if n as u64 != want["vertices"].as_u64().unwrap() {
            fail(format!("{n} vertices, want {}", want["vertices"]));
            continue;
        }
        if !near(mesh.scale, num(&want["scale"]), 1e-9) || mesh.glow != want["glow"].as_bool().unwrap() {
            fail(format!(
                "scale {} glow {}, want {} {}",
                mesh.scale, mesh.glow, want["scale"], want["glow"]
            ));
        }
        let bones = want["bones"].as_array().unwrap();
        if mesh.bones.len() != bones.len() {
            fail(format!("{} bones, want {}", mesh.bones.len(), bones.len()));
        }
        for (got, b) in mesh.bones.iter().zip(bones) {
            let at_ok = (0..3).all(|k| (got.at[k] - num(&b["at"][k])).abs() <= 2e-6);
            if got.name != b["name"].as_str().unwrap()
                || got.parent.as_deref() != b["parent"].as_str()
                || !at_ok
            {
                fail(format!("bone {got:?}, want {b}"));
            }
        }
        let sums = &want["sums"];
        for (what, got) in [
            ("positions", sum(mesh.positions.iter().map(|&v| f64::from(v)), 3)),
            ("colors", sum(mesh.colors.iter().map(|&v| f64::from(v)), 3)),
            ("skinIndex", sum(mesh.skin_index.iter().map(|&v| f64::from(v)), 4)),
            (
                "skinWeight",
                sum(mesh.skin_weight.iter().map(|&v| f64::from(v)), 4),
            ),
            ("mail", sum(mesh.mail.iter().map(|&v| f64::from(v)), 1)),
        ] {
            if !near(got, num(&sums[what]), 1e-6) {
                fail(format!("{what} sum {got}, want {}", sums[what]));
            }
        }
        for sample in want["samples"].as_array().unwrap() {
            let i = sample["i"].as_u64().unwrap() as usize;
            let floats = |key: &str, got: &[f32], width: usize| {
                (0..width).all(|k| near(f64::from(got[i * width + k]), num(&sample[key][k]), 1e-6))
            };
            let index_ok = (0..4)
                .all(|k| u64::from(mesh.skin_index[i * 4 + k]) == sample["skinIndex"][k].as_u64().unwrap());
            if !floats("position", &mesh.positions, 3)
                || !floats("color", &mesh.colors, 3)
                || !floats("skinWeight", &mesh.skin_weight, 4)
                || !index_ok
            {
                fail(format!(
                    "corner {i}: {:?} {:?} {:?} {:?}, want {sample}",
                    &mesh.positions[i * 3..i * 3 + 3],
                    &mesh.colors[i * 3..i * 3 + 3],
                    &mesh.skin_index[i * 4..i * 4 + 4],
                    &mesh.skin_weight[i * 4..i * 4 + 4]
                ));
                break;
            }
        }
        let got_roles = roles(&look, &bodies);
        let want_roles = case["roles"].as_object().unwrap();
        let roles_ok = got_roles.len() == want_roles.len()
            && got_roles.iter().all(|(role, clip)| {
                want_roles
                    .get(*role)
                    .is_some_and(|w| w.as_str() == *clip && (clip.is_some() || w.is_null()))
            });
        if !roles_ok {
            fail(format!("roles {got_roles:?}, want {}", case["roles"]));
        }
        let names = clip_names(&look, &bodies);
        let want_names: Vec<&str> = case["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["name"].as_str().unwrap())
            .collect();
        if names != want_names {
            fail(format!("clips {names:?}, want {want_names:?}"));
            continue;
        }
        let rig = rig_of(&mesh);
        for want in case["clips"].as_array().unwrap() {
            let clip_name = want["name"].as_str().unwrap();
            let got = clip(&look, &bodies, &rig, clip_name).unwrap();
            let breath = want["breath"].as_array().map(|b| [num(&b[0]), num(&b[1])]);
            let breath_ok = match (got.breath, breath) {
                (Some(a), Some(b)) => near(a[0], b[0], 1e-9) && near(a[1], b[1], 1e-9),
                (a, b) => a.is_none() && b.is_none(),
            };
            if !near(got.duration, num(&want["duration"]), 1e-9)
                || !near(got.speed, num(&want["speed"]), 1e-9)
                || !breath_ok
            {
                fail(format!(
                    "{clip_name}: duration {} speed {} breath {:?}, want {want}",
                    got.duration, got.speed, got.breath
                ));
            }
        }
        let bone_names: Vec<&str> = mesh.bones.iter().map(|b| b.name.as_str()).collect();
        for pose in case["poses"].as_array().unwrap() {
            let clip_name = pose["clip"].as_str().unwrap();
            let t = num(&pose["t"]);
            let made = clip(&look, &bodies, &rig, clip_name).unwrap();
            let got = rig.pose(Some(&made), t);
            // Each matrix but its last row, which is always 0, 0, 0, 1.
            let entries = |m: &[f32; 16]| -> Vec<f64> {
                m.iter()
                    .enumerate()
                    .filter(|(k, _)| k % 4 != 3)
                    .map(|(_, &v)| f64::from(v))
                    .collect()
            };
            if let Some(matrices) = pose["matrices"].as_array() {
                for (b, (matrix, want)) in got.iter().zip(matrices).enumerate() {
                    let want: Vec<f64> = want.as_array().unwrap().iter().map(num).collect();
                    if entries(matrix)
                        .iter()
                        .zip(&want)
                        .any(|(g, w)| (g - w).abs() > 2e-4)
                    {
                        fail(format!(
                            "{clip_name} at {t}: bone {}: {:?}, want {want:?}",
                            bone_names[b],
                            entries(matrix)
                        ));
                        break;
                    }
                }
            }
            if let Some(sums) = pose["sums"].as_array() {
                for (b, (matrix, want)) in got.iter().zip(sums).enumerate() {
                    let total: f64 = entries(matrix)
                        .iter()
                        .enumerate()
                        .map(|(k, v)| (k + 1) as f64 * v)
                        .sum();
                    if (total - num(want)).abs() > 2e-3 {
                        fail(format!(
                            "{clip_name} at {t}: bone {}: sum {total}, want {want}",
                            bone_names[b]
                        ));
                        break;
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no cases on {skeletons:?}");
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
