use glam::{DMat4, DVec3};
use serde_json::json;

use super::body::body_mesh;
use super::clips::{Baked, Rig};
use super::look::Look;
use super::recipe_tests::sample_bodies;

/// How far the right hand wanders over clip `name`, end to end, ft.
fn hand_wander(name: &str) -> f64 {
    let baked = Baked::parse(r#"{"fps": 30, "bones": [], "clips": {}}"#).unwrap();
    let mut look = Look::from_value(&json!({"body": "humanoid", "hair": "bald"}));
    look.steady = true;
    let mesh = body_mesh(&look, &sample_bodies());
    let rig = Rig::new(&mesh.bones, &look);
    let clip = rig.clip(&baked, name).unwrap();
    let hand = mesh.bones.iter().position(|b| b.name == "hand_r").unwrap();
    let rest = DVec3::from(mesh.bones[hand].at);
    let places: Vec<DVec3> = (0..20)
        .map(|k| {
            let m = rig.pose(Some(&clip), 0.66 * k as f64 / 20.0)[hand].map(f64::from);
            DMat4::from_cols_array(&m).transform_point3(rest)
        })
        .collect();
    let (lo, hi) = places
        .iter()
        .fold((places[0], places[0]), |(l, h), p| (l.min(*p), h.max(*p)));
    (hi - lo).length()
}

#[test]
fn running_with_a_two_handed_weapon_carries_it_steady_where_a_bare_run_swings_the_arms() {
    let (bare, carried) = (hand_wander("Run_Fwd_Loop"), hand_wander("Run_Fwd_Carry_Loop"));
    assert!(bare > 1.0, "{bare}");
    assert!(carried < bare / 3.0, "{carried} against {bare}");
    for way in ["Left", "Right", "Back"] {
        assert!(
            hand_wander(&format!("Run_{way}_Carry_Loop")) < bare / 3.0,
            "{way}"
        );
    }
}

#[test]
fn running_with_a_one_handed_weapon_swings_its_arm_less() {
    let (bare, armed) = (hand_wander("Run_Fwd_Loop"), hand_wander("Run_Fwd_Armed_Loop"));
    assert!(armed < bare * 0.6, "{armed} against {bare}");
    assert!(hand_wander("Run_Back_Armed_Loop") < hand_wander("Run_Back_Loop"));
}
