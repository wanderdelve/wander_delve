use glam::Vec3;
use wanderdelve_protocol::messages::{SecretFoundFromServer, SecretSpot, SecretsFromServer, ServerMessage};
use wanderdelve_render::Camera;

use super::{Secrets, glow};

fn camera() -> Camera {
    Camera {
        at: Vec3::new(0.0, 5.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    }
}

fn spot(id: &str, at: [f64; 2], y: Option<f64>) -> SecretSpot {
    SecretSpot {
        id: id.into(),
        at,
        y,
        found: false,
    }
}

#[test]
fn a_secret_shimmers_from_30_ft_and_is_full_by_20() {
    assert_eq!(glow(31.0), 0.0);
    assert_eq!(glow(30.0), 0.0);
    assert!((glow(25.0) - 0.5).abs() < 1e-6);
    assert_eq!((glow(20.0), glow(0.0)), (1.0, 1.0));
}

#[test]
fn a_secret_you_havent_found_shimmers_near_you_at_its_height_or_on_the_ground() {
    let mut secrets = Secrets::default();
    secrets.hear(&ServerMessage::Secrets(SecretsFromServer {
        secrets: vec![
            spot("loft", [10.0, 0.0], Some(26.0)),
            spot("field", [0.0, 15.0], None),
            spot("far", [200.0, 0.0], None),
        ],
    }));
    let ground = |_: f64, _: f64| Some(3.0);
    let shapes = secrets.shimmer([0.0, 3.0, 0.0], ground, &camera(), 0.4);
    assert_eq!(shapes.len(), 2 * 16, "the two near it, not the far one");
    let heights: Vec<f32> = shapes.iter().map(|s| s.look.model[3][1]).collect();
    assert!(
        heights[..16].iter().all(|y| (26.0..=31.0).contains(y)),
        "in the loft: {heights:?}"
    );
    assert!(
        heights[16..].iter().all(|y| (3.0..=8.0).contains(y)),
        "on the ground: {heights:?}"
    );

    secrets.hear(&ServerMessage::SecretFound(SecretFoundFromServer {
        id: "loft".into(),
    }));
    let shapes = secrets.shimmer([0.0, 3.0, 0.0], ground, &camera(), 0.4);
    assert_eq!(shapes.len(), 16, "found, it shimmers no more");
    assert!(
        secrets
            .shimmer([0.0, 3.0, 0.0], |_, _| None, &camera(), 0.4)
            .is_empty(),
        "no ground"
    );
}
