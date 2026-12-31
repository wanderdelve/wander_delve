use super::clips::{Baked, Rig, role_clips};
use super::look::Look;

/// The sample of the baked clips the fixtures play, from testdata/characters/clips.json.
fn sample_clips() -> Baked {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters/clips.json");
    Baked::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_body_at_rest_is_unmoved() {
    let look = Look::from_value(&serde_json::json!({}));
    let rig = Rig::new(&crate::testing::person(&look).bones, &look);
    let identity = glam::Mat4::IDENTITY.to_cols_array();
    for matrix in rig.pose(None, 1.0) {
        assert!(
            matrix.iter().zip(&identity).all(|(a, b)| (a - b).abs() < 1e-6),
            "{matrix:?}"
        );
    }
}

#[test]
fn an_upright_rig_stands_straight_in_the_idle_and_its_legs_move_as_before() {
    let baked = sample_clips();
    let look = Look::default();
    let bones = crate::testing::person(&look).bones;
    let leaning = Rig::new(&bones, &look);
    let upright = Rig::new(&bones, &look).upright(&baked);
    let idle = leaning.clip(&baked, "Idle_Loop").unwrap();
    // How far a bone's matrix turns its way up from straight up, in degrees.
    let tilt = |m: &[f32; 16]| {
        glam::Vec3::new(m[4], m[5], m[6])
            .normalize()
            .angle_between(glam::Vec3::Y)
            .to_degrees()
    };
    let at = |name: &str| bones.iter().position(|b| b.name == name).unwrap();
    let (lean, up) = (leaning.pose(Some(&idle), 0.0), upright.pose(Some(&idle), 0.0));
    assert!(tilt(&lean[at("head")]) > 5.0, "the clips lean");
    for bone in ["pelvis", "spine_03", "head"] {
        assert!(tilt(&up[at(bone)]) < 0.5, "{bone}: {}", tilt(&up[at(bone)]));
    }
    // A leg turns in the world as the clip turns it.
    let walk = leaning.clip(&baked, "Walk_Loop").unwrap();
    for t in [0.0, 0.3, 0.6] {
        let (a, b) = (leaning.pose(Some(&walk), t), upright.pose(Some(&walk), t));
        let calf = at("calf_l");
        let turn = |m: &[f32; 16]| glam::Mat4::from_cols_array(m).to_scale_rotation_translation().1;
        assert!(turn(&a[calf]).angle_between(turn(&b[calf])) < 1e-3, "at {t}");
    }
}

#[test]
fn each_kind_of_swing_plays_the_clip_that_fits_what_a_person_holds() {
    let roles = |look: serde_json::Value| role_clips(&Look::from_value(&look));
    let sword = roles(serde_json::json!({"weapon": "sword"}));
    assert_eq!(sword["stab"], "Sword_Stab");
    assert_eq!(sword["spinningAttack"], "Sword_Spin");
    assert_eq!(sword["groundSlam"], "Sword_Slam");
    assert_eq!(sword["punch"], "Punch_Offhand");
    assert_eq!(sword["kick"], "Kick_Front");
    assert!(!sword.contains_key("shieldBash"));
    // A weapon in each hand spins with both, and a shield shoves.
    assert_eq!(
        roles(serde_json::json!({"weapon": "axe", "offhand": "dagger"}))["spinningAttack"],
        "Dual_Spin"
    );
    assert_eq!(
        roles(serde_json::json!({"weapon": "mace", "offhand": "shield"}))["shieldBash"],
        "Shield_Shove"
    );
    let greatsword = roles(serde_json::json!({"weapon": "greatsword"}));
    assert_eq!(greatsword["attack"], "TwoHand_Strike");
    assert_eq!(greatsword["stab"], "TwoHand_Thrust");
    assert_eq!(greatsword["spinningAttack"], "TwoHand_Spin");
    assert_eq!(greatsword["groundSlam"], "TwoHand_Slam");
    // Empty-handed, a punch or stab is the jab, as is any plain attack.
    let bare = roles(serde_json::json!({}));
    assert_eq!(bare["spinningAttack"], "Punch_Spin");
    assert_eq!(bare["groundSlam"], "Punch_Slam");
    assert!(!bare.contains_key("punch") && !bare.contains_key("stab"));
    // Claws only tear.
    let claws = roles(serde_json::json!({"unarmed": "claw"}));
    assert!(
        super::clips::SWINGS
            .iter()
            .all(|(kind, _)| !claws.contains_key(kind))
    );
}
