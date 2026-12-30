use serde_json::json;

use super::body::{BodyMesh, Bone, Carry};

/// A bone named `name` under `parent` at `at`.
fn bone(name: &str, parent: Option<&str>, at: [f64; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(str::to_string),
        at,
    }
}

#[test]
fn a_carried_bones_corners_go_into_the_hand_and_the_rest_stay() {
    let mut mesh = BodyMesh {
        bones: vec![
            bone("root", None, [0.0, 0.0, 0.0]),
            bone("head", Some("root"), [0.0, 5.0, 0.0]),
            bone("jaw", Some("head"), [0.0, 4.8, 0.1]),
            bone("lowerarm_l", Some("root"), [1.0, 3.0, 0.0]),
            bone("hand_l", Some("lowerarm_l"), [1.0, 2.0, 0.0]),
        ],
        // A corner on the head, one on the jaw below it, one mostly the root's.
        positions: vec![0.0, 5.5, 0.0, 0.0, 4.8, 0.2, 0.0, 1.0, 0.0],
        colors: vec![0.5; 9],
        skin_index: vec![1, 0, 0, 0, 2, 0, 0, 0, 0, 1, 0, 0],
        skin_weight: vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.7, 0.3, 0.0, 0.0],
        mail: vec![0.0; 3],
        patterns: Vec::new(),
        pattern_at: Vec::new(),
        scale: 1.0,
        glow: false,
        glows: Vec::new(),
        flows: Vec::new(),
        tinted: Vec::new(),
        parts: vec![0; 3],
        part_names: vec!["body".into()],
        paints: vec![0; 3],
        paint_list: Vec::new(),
        paint_notes: Vec::new(),
        wears: vec![0; 3],
        wear_list: Vec::new(),
        frame_painting: None,
    };
    let carry =
        Carry::from_value(&json!({"bone": "head", "hand": "hand_l", "reach": 0.5, "out": 0.25, "up": 0.5}))
            .unwrap();
    assert_eq!(carry.to_value()["reach"], 0.5);
    mesh.carry(&carry);
    // The head's place, half a foot above it, lands half a foot on down the forearm from the hand
    // and a quarter ahead: the head moves by (1, -4, 0.25).
    let near = |c: usize, want: [f32; 3]| {
        let got = [0, 1, 2].map(|k| mesh.positions[c * 3 + k]);
        assert!(
            (0..3).all(|k| (got[k] - want[k]).abs() < 1e-5),
            "{got:?} {want:?}"
        );
    };
    near(0, [1.0, 1.5, 0.25]);
    near(1, [1.0, 0.8, 0.45]);
    near(2, [0.0, 1.0, 0.0]);
    assert_eq!(&mesh.skin_index[0..8], &[4, 0, 0, 0, 4, 0, 0, 0]);
    assert_eq!(&mesh.skin_weight[0..4], &[1.0, 0.0, 0.0, 0.0]);
    assert_eq!(&mesh.skin_index[8..12], &[0, 1, 0, 0]);
}
