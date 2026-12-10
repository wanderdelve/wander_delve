use super::body::skeleton;
use super::clips::{Baked, Rig, role_clips};
use super::look::Look;
use super::recipe_tests::fixture;

/// The sample of the baked clips the fixtures play, from testdata/characters/clips.json.
fn sample_clips() -> Baked {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters/clips.json");
    Baked::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn clips_pose_bodies_as_the_old_client_plays_them() {
    let baked = sample_clips();
    let poses = fixture("character-poses.json");
    let mut failures = Vec::new();
    for case in poses["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let look = Look::from_value(&case["look"]);
        let rig = Rig::new(&skeleton(&look), &look);
        let names: Vec<&str> = rig.bones.iter().map(|b| b.name.as_str()).collect();
        let want: Vec<&str> = case["bones"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_str().unwrap())
            .collect();
        assert_eq!(names, want, "{name}");
        for (clip_name, speed) in case["speeds"].as_object().unwrap() {
            if !baked.clips.contains_key(clip_name) {
                continue; // posed by hand (posed.js), not ported yet
            }
            let clip = rig
                .clip(&baked, clip_name)
                .unwrap_or_else(|| panic!("{name}: no {clip_name}"));
            assert_eq!(clip.speed, speed.as_f64().unwrap(), "{name} {clip_name}");
            let duration = case["durations"][clip_name].as_f64().unwrap();
            assert!(
                (clip.duration - duration).abs() < 1e-6,
                "{name} {clip_name}: {}",
                clip.duration
            );
        }
        for pose in case["poses"].as_array().unwrap() {
            let clip_name = pose["clip"].as_str().unwrap();
            if !baked.clips.contains_key(clip_name) {
                continue;
            }
            let t = pose["t"].as_f64().unwrap();
            let clip = rig.clip(&baked, clip_name).unwrap();
            let got = rig.pose(Some(&clip), t);
            for (b, (matrix, want)) in got.iter().zip(pose["matrices"].as_array().unwrap()).enumerate() {
                let want: Vec<f64> = want
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64().unwrap())
                    .collect();
                if matrix
                    .iter()
                    .zip(&want)
                    .any(|(g, w)| (f64::from(*g) - w).abs() > 2e-4)
                {
                    failures.push(format!(
                        "{name} {clip_name} at {t}: bone {}: {matrix:?}, want {want:?}",
                        names[b]
                    ));
                    break;
                }
            }
        }
        let roles = role_clips(&look);
        for (role, clip) in case["roles"].as_object().unwrap() {
            assert_eq!(roles.get(role.as_str()).copied(), clip.as_str(), "{name} {role}");
        }
    }
    assert!(
        failures.is_empty(),
        "{} poses differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn a_body_at_rest_is_unmoved() {
    let look = Look::from_value(&serde_json::json!({}));
    let rig = Rig::new(&skeleton(&look), &look);
    let identity = glam::Mat4::IDENTITY.to_cols_array();
    for matrix in rig.pose(None, 1.0) {
        assert!(
            matrix.iter().zip(&identity).all(|(a, b)| (a - b).abs() < 1e-6),
            "{matrix:?}"
        );
    }
}
