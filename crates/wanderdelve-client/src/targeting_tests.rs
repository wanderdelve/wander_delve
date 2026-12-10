use wanderdelve_protocol::messages::Character;

use crate::targeting::{Seen, drops_target, next_target, pick_nearest, right_click_attacks};

fn unit(id: i64, x: f32, gap: f64) -> Seen {
    Seen {
        id,
        x,
        y: 100.0,
        gap,
        on_screen: true,
        dead: false,
    }
}

#[test]
fn a_click_picks_the_nearest_chest_within_reach() {
    let units = [unit(1, 100.0, 20.0), unit(2, 140.0, 30.0), unit(3, 300.0, 10.0)];
    assert_eq!(pick_nearest(&units, 130.0, 100.0), Some(2));
    assert_eq!(pick_nearest(&units, 220.0, 100.0), None);
    let far = [unit(4, 100.0, 200.0)];
    assert_eq!(pick_nearest(&far, 100.0, 100.0), None);
}

#[test]
fn tab_goes_nearest_to_furthest_and_back_round_past_the_dead() {
    let mut dead = unit(4, 0.0, 5.0);
    dead.dead = true;
    let units = [
        unit(1, 0.0, 30.0),
        unit(2, 0.0, 10.0),
        unit(3, 0.0, 20.0),
        dead,
        unit(5, 0.0, 400.0),
    ];
    assert_eq!(next_target(&units, 0), Some(2));
    assert_eq!(next_target(&units, 2), Some(3));
    assert_eq!(next_target(&units, 3), Some(1));
    assert_eq!(next_target(&units, 1), Some(2));
    assert_eq!(next_target(&[], 1), None);
}

#[test]
fn a_target_too_far_off_or_gone_is_let_go_but_your_party_is_kept() {
    assert!(!drops_target(Some(180.0), false));
    assert!(drops_target(Some(220.0), false));
    assert!(drops_target(None, false));
    assert!(!drops_target(None, true));
}

#[test]
fn a_right_click_attacks_living_mobs_that_arent_friendly() {
    let mob = Character {
        id: -4,
        reaction: "hostile".into(),
        ..Default::default()
    };
    assert!(right_click_attacks(&mob));
    let neutral = Character {
        reaction: "neutral".into(),
        ..mob.clone()
    };
    assert!(right_click_attacks(&neutral));
    for not in [
        Character {
            reaction: "friendly".into(),
            ..mob.clone()
        },
        Character {
            dead: true,
            ..mob.clone()
        },
        Character {
            npc: true,
            ..mob.clone()
        },
        Character {
            id: 7,
            ..Default::default()
        },
    ] {
        assert!(!right_click_attacks(&not), "{not:?}");
    }
}
