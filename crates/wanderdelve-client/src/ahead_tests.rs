use wanderdelve_protocol::messages::Character;

use super::{enemy, friend, in_front, nearest};

fn unit(id: i64, x: f64, z: f64) -> Character {
    Character {
        id,
        at: [x, 0.0, z],
        ..Default::default()
    }
}

#[test]
fn ahead_is_the_half_circle_you_face() {
    // Facing yaw 0 is facing +z.
    assert!(in_front([0.0; 3], 0.0, [3.0, 1.0]));
    assert!(!in_front([0.0; 3], 0.0, [0.0, -1.0]));
    assert!(in_front([0.0; 3], std::f64::consts::FRAC_PI_2, [1.0, -3.0]));
}

#[test]
fn the_nearest_in_front_within_reach_is_picked() {
    let spots = [
        ("behind", [0.0, -2.0]),
        ("far", [0.0, 30.0]),
        ("near", [1.0, 5.0]),
        ("nearer", [0.0, 3.0]),
    ];
    assert_eq!(nearest(spots, [0.0; 3], 0.0, 20.0), Some("nearer"));
    assert_eq!(
        nearest(spots, [0.0; 3], std::f64::consts::PI, 20.0),
        Some("behind")
    );
    assert_eq!(nearest(spots, [0.0; 3], 0.0, 1.0), None);
}

#[test]
fn target_ahead_takes_an_enemy_and_talk_ahead_an_npc_that_talks() {
    let mut npc = unit(-1, 0.0, 4.0);
    npc.npc = true;
    npc.talk = Some(Default::default());
    let wolf = unit(-2, 0.0, 9.0);
    let mut friendly = unit(-3, 0.0, 2.0);
    friendly.reaction = "friendly".into();
    let player = unit(7, 0.0, 1.0);
    let units = [npc, wolf, friendly, player];
    assert_eq!(enemy(&units, [0.0; 3], 0.0), Some(-2));
    assert_eq!(friend(&units, [0.0; 3], 0.0), Some(-1));
    assert_eq!(friend(&units, [0.0; 3], std::f64::consts::PI), None);
}
