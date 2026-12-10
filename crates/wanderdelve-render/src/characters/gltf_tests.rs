use serde_json::json;

use super::body::Bone;
use super::gltf::{Model, Part, Sampled, read, write};

fn bone(name: &str, parent: Option<&str>, at: [f64; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(str::to_string),
        at,
    }
}

#[test]
fn a_model_reads_back_as_it_was_written() {
    let bones = vec![
        bone("arm", Some("pelvis"), [1.0, 3.0, 0.0]),
        bone("pelvis", None, [0.0, 3.0, 0.0]),
        bone("hand", Some("arm"), [2.0, 3.0, 0.5]),
    ];
    let part = |name: &str, shown: bool| Part {
        name: name.into(),
        shown,
        extras: json!({"when": {"hair": "long"}}),
        positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        colors: vec![0.5; 9],
        joints: vec![1, 0, 0, 0, 0, 2, 0, 0, 2, 1, 0, 0],
        weights: vec![1.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0, 0.25, 0.75, 0.0, 0.0],
        paints: vec![0, 1, 1],
        wears: vec![0, 0, 1],
        mail: vec![0.0, 1.0, 0.0],
        targets: vec![vec![0.1; 9], vec![-0.2; 9]],
    };
    let model = Model {
        bones,
        targets: vec!["build_lo".into(), "build_hi".into()],
        parts: vec![part("trunk", true), part("hair:long", false)],
        clips: vec![Sampled {
            name: "Wave".into(),
            times: vec![0.0, 0.5],
            translations: vec![
                vec![[1.0, 0.0, 0.0]; 2],
                vec![[0.0, 3.0, 0.0]; 2],
                vec![[1.0, 0.0, 0.5]; 2],
            ],
            rotations: vec![vec![[0.0, 0.0, 0.0, 1.0], [0.0, 0.6, 0.0, 0.8]]; 3],
            scales: vec![vec![[1.0; 3]; 2]; 3],
        }],
        extras: json!({"paints": ["skin", "hair"]}),
    };
    let bytes = write(&model);
    let back = read(&bytes).unwrap();
    assert_eq!(back.bones.len(), 3);
    for (a, b) in model.bones.iter().zip(&back.bones) {
        assert_eq!((&a.name, &a.parent), (&b.name, &b.parent));
        assert!((0..3).all(|k| (a.at[k] - b.at[k]).abs() < 1e-6), "{a:?} {b:?}");
    }
    assert_eq!(back.parts, model.parts);
    assert_eq!(back.targets, model.targets);
    assert_eq!(back.clips, model.clips);
    assert_eq!(back.extras, model.extras);
}
