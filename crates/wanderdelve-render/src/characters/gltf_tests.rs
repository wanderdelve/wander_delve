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
        // Laid out along a spine, on the part the marks are drawn from elsewhere.
        pattern_at: if shown {
            vec![0.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.5, 2.0]
        } else {
            Vec::new()
        },
        // One corner glowing, and a flame's corners on the part that has one.
        glows: vec![0.0, 1.0, 0.0],
        flows: if shown {
            Vec::new()
        } else {
            [
                [1.0, 0.25, 0.5, 0.2, 0.3, 4.0],
                [1.0, 0.5, 1.0, 0.4, 0.3, 4.0],
                [1.0, 0.75, 1.5, 0.6, 0.3, 4.0],
            ]
            .concat()
        },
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
    // Colors come back to a byte, weights to a short; the rest as written.
    let close = |a: &[f32], b: &[f32], by: f32| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= by)
    };
    for (a, b) in back.parts.iter().zip(&model.parts) {
        assert!(close(&a.colors, &b.colors, 1.0 / 255.0), "{:?}", a.colors);
        assert!(close(&a.weights, &b.weights, 1e-4), "{:?}", a.weights);
        let plain = |p: &Part| Part {
            colors: Vec::new(),
            weights: Vec::new(),
            ..p.clone()
        };
        assert_eq!(plain(a), plain(b));
    }
    assert_eq!(back.targets, model.targets);
    assert_eq!(back.clips, model.clips);
    assert_eq!(back.extras, model.extras);
}

#[test]
fn a_morph_target_comes_back_within_a_ten_thousandth_of_a_foot() {
    let moves: Vec<f32> = (0..300).map(|i| ((i as f32) * 0.37).sin() * 1.7).collect();
    // A target moving only a few corners is written sparse.
    let sparse: Vec<f32> = (0..300)
        .map(|i| {
            if i / 3 % 25 == 4 {
                0.3 + i as f32 * 0.001
            } else {
                0.0
            }
        })
        .collect();
    let model = Model {
        bones: vec![bone("root", None, [0.0; 3])],
        targets: vec!["build_lo".into(), "jaw_lo".into()],
        parts: vec![Part {
            name: "trunk".into(),
            shown: true,
            positions: vec![0.0; 300],
            colors: vec![0.5; 300],
            joints: vec![0; 400],
            weights: vec![1.0; 400],
            paints: vec![0; 100],
            targets: vec![moves.clone(), sparse.clone()],
            ..Part::default()
        }],
        ..Model::default()
    };
    let back = read(&write(&model)).unwrap();
    let worst = back.parts[0].targets[0]
        .iter()
        .zip(&moves)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
    let worst = back.parts[0].targets[1]
        .iter()
        .zip(&sparse)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
}

#[test]
fn faces_share_the_corners_they_have_alike_and_read_back_with_their_own() {
    // Two faces of a square, meeting along a side: four corners alike in everything, and a
    // fifth where only a target moves it apart.
    let at = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let mut moves = vec![0.0f32; 18];
    moves[9] = 0.5;
    let part = Part {
        name: "trunk".into(),
        shown: true,
        positions: at.concat(),
        colors: vec![0.5; 18],
        joints: vec![0; 24],
        weights: [1.0, 0.0, 0.0, 0.0].repeat(6),
        paints: vec![0; 6],
        targets: vec![moves],
        ..Part::default()
    };
    let model = Model {
        bones: vec![bone("pelvis", None, [0.0, 3.0, 0.0])],
        targets: vec!["build_lo".into()],
        parts: vec![part],
        ..Model::default()
    };
    let bytes = write(&model);
    let doc = gltf::Gltf::from_slice(&bytes).unwrap();
    let prim = doc.meshes().next().unwrap().primitives().next().unwrap();
    assert_eq!(prim.get(&gltf::Semantic::Positions).unwrap().count(), 5);
    assert_eq!(prim.indices().unwrap().count(), 6);
    let back = read(&bytes).unwrap();
    let (a, b) = (&back.parts[0], &model.parts[0]);
    assert_eq!(
        (&a.positions, &a.joints, &a.paints),
        (&b.positions, &b.joints, &b.paints)
    );
    assert!(
        a.targets[0]
            .iter()
            .zip(&b.targets[0])
            .all(|(x, y)| (x - y).abs() < 1e-4)
    );
}
