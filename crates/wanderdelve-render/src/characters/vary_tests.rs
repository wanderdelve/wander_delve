use serde_json::{Value, json};

use super::bodies::{Bodies, BodyDef};
use super::body::BodyMesh;
use super::look::Look;
use super::vary::vary;

const SKIN: [f32; 3] = [0.5, 0.3, 0.2];
const EYES: [f32; 3] = [1.0, 0.2, 0.2];
const CLOTH: [f32; 3] = [0.1, 0.4, 0.6];

/// A body whose first coloration is `coloration`, and a mesh with a skin corner, a darker one, an
/// eye and a cloth one.
fn setup(coloration: Value) -> (Bodies, Look, BodyMesh) {
    let mut bodies = Bodies::new();
    bodies.insert(
        "orc",
        BodyDef::from_value(&json!({"skeleton": "humanoid", "colorations": [coloration]})),
    );
    let look = Look::from_value(&json!({"body": "orc"}));
    let colors = [SKIN, SKIN.map(|v| v * 0.6), EYES, CLOTH].concat();
    let mut mesh = super::body::body_mesh(&look, &Bodies::new());
    mesh.colors = colors;
    (bodies, look, mesh)
}

fn coloration(range: Value) -> Value {
    json!({"name": "a", "colors": {"skin": "#804d33", "eyes": "#ff3333"}, "range": range})
}

fn corner(m: &BodyMesh, i: usize) -> [f32; 3] {
    [m.colors[i * 3], m.colors[i * 3 + 1], m.colors[i * 3 + 2]]
}

#[test]
fn seed_zero_and_a_body_without_colorations_keep_the_looks_colors() {
    let (bodies, look, mut m) = setup(coloration(json!({})));
    let was = m.colors.clone();
    vary(&mut m, &look, &bodies, 0);
    assert_eq!(m.colors, was);
    let mut bare = Bodies::new();
    bare.insert("orc", BodyDef::from_value(&json!({"skeleton": "humanoid"})));
    vary(&mut m, &look, &bare, 7);
    assert_eq!(m.colors, was);
}

#[test]
fn eyes_and_skin_wander_a_little_round_their_color_and_the_rest_keep_theirs() {
    let (bodies, look, base) = setup(coloration(json!({})));
    let mut moved = 0;
    for seed in 1..20 {
        let mut m = base.clone();
        vary(&mut m, &look, &bodies, seed);
        assert_eq!(corner(&m, 3), CLOTH);
        for (i, was) in [(0, SKIN), (2, EYES)] {
            let now = corner(&m, i);
            assert!(
                (0..3).all(|k| (now[k] - was[k]).abs() < 0.2),
                "{now:?} from {was:?}"
            );
            moved += usize::from(now != was);
        }
        // A darker corner of skin stays as much darker.
        let (light, dark) = (corner(&m, 0), corner(&m, 1));
        assert!((0..3).all(|k| (dark[k] - light[k] * 0.6).abs() < 0.01));
    }
    assert!(moved > 30, "{moved}");
}

#[test]
fn a_range_picks_between_its_ends_and_one_color_twice_holds_it() {
    let (bodies, look, base) = setup(coloration(
        json!({"eyes": ["#ff0000", "#8000ff"], "skin": ["#804d33", "#804d33"]}),
    ));
    let mut blues = Vec::new();
    for seed in 1..30 {
        let mut m = base.clone();
        vary(&mut m, &look, &bodies, seed);
        let eye = corner(&m, 2);
        assert!(eye[1].abs() < 0.01 && eye[0] >= 0.49, "{eye:?}");
        blues.push(eye[2]);
        let skin = corner(&m, 0);
        assert!(
            (0..3).all(|k| (skin[k] - SKIN[k]).abs() < 0.005),
            "held: {skin:?}"
        );
    }
    let (low, high) = blues
        .iter()
        .fold((1.0f32, 0.0f32), |(l, h), b| (l.min(*b), h.max(*b)));
    assert!(low < 0.3 && high > 0.7, "{low} to {high}");
}
