use serde_json::json;

use super::body::body_mesh;
use super::clips::{Baked, Rig};
use super::look::Look;
use super::recipe_tests::sample_bodies;
use super::swing_check::{Weapon, check};

/// A greatsword in the right hand, as the posed clips hold one.
const GREATSWORD: Weapon = Weapon {
    grip: [0.0, -0.3, 0.02],
    toward: [0.0, -0.38, 0.92],
    length: 4.3,
};

/// A sword in the right hand.
const SWORD: Weapon = Weapon {
    grip: [0.0, -0.3, 0.02],
    toward: [0.0, -0.38, 0.92],
    length: 2.75,
};

fn sample() -> Baked {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters/clips.json");
    Baked::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn rig() -> Rig {
    let mut look = Look::from_value(&json!({"body": "humanoid", "hair": "bald"}));
    look.steady = true;
    let mesh = body_mesh(&look, &sample_bodies());
    Rig::new(&mesh.bones, &look)
}

#[test]
fn a_hand_posed_swing_the_old_client_played_breaks_the_rules() {
    // Its blade turns in the wrists, far faster than a wrist does.
    let rig = rig();
    let clip = rig.clip(&sample(), "TwoHand_Sweep").unwrap();
    let report = check(&rig, &clip, &GREATSWORD);
    assert!(
        report.fast.iter().any(|(bone, _, _)| bone.starts_with("hand_r")),
        "{report:#?}"
    );
}

#[test]
fn a_baked_swing_keeps_to_the_rules_for_swings() {
    let rig = rig();
    let clip = rig.clip(&sample(), "Sword_Attack").unwrap();
    let report = check(&rig, &clip, &SWORD);
    assert!(report.is_clean(), "{report:#?}");
}

#[test]
#[ignore = "reads the baked clips at $BAKED, such as stock-models' assets/clips/baked.clips.json; run by hand"]
fn the_baked_swings_as_the_rules_see_them() {
    // The rules' limits are set from what these, made by an animator, do.
    let baked = Baked::parse(&std::fs::read_to_string(std::env::var("BAKED").unwrap()).unwrap()).unwrap();
    let rig = rig();
    for name in [
        "Sword_Attack",
        "Sword_Regular_A",
        "Sword_Regular_B",
        "Sword_Regular_C",
        "Sword_Regular_Combo",
        "Punch_Jab",
        "Punch_Cross",
        "Melee_Hook",
        "Shield_OneShot",
        "OverhandThrow",
    ] {
        let clip = rig.clip(&baked, name).unwrap();
        println!("{name}: {:?}", check(&rig, &clip, &SWORD));
    }
}
