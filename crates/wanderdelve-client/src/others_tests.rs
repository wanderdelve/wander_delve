use wanderdelve_ground::Sample;
use wanderdelve_protocol::messages::{
    AppearFromServer, Character, Move, MovedFromServer, ServerMessage, SnapshotFromServer, VanishFromServer,
};

use crate::others::{Others, ease_yaw, speed_of, step_of};
use crate::walker::{RUN_FT, TURN_RATE, WalkGround, Walker};

struct Flat;

impl WalkGround for Flat {
    fn sample(&self, _x: f64, _z: f64) -> Option<Sample> {
        Some(Sample {
            water: f64::NAN,
            ..Default::default()
        })
    }

    fn blocks(&self, _a: [f64; 3], _b: [f64; 3]) -> bool {
        false
    }
}

fn character(id: i64, at: [f64; 3]) -> Character {
    Character {
        id,
        at,
        ..Default::default()
    }
}

fn running() -> Move {
    Move {
        forward: 1,
        gait: "run".into(),
        ..Default::default()
    }
}

fn frames(others: &mut Others, seconds: f64) {
    let walker = Walker::new([0.0; 3], 0.0, &Flat);
    for _ in 0..(seconds * 60.0) as usize {
        others.frame(1.0 / 60.0, &Flat, &walker);
    }
}

#[test]
fn speeds_and_steps_as_moves_say() {
    assert_eq!(speed_of(&Move::default()), 0.0);
    assert_eq!(speed_of(&running()), RUN_FT);
    let (dx, dz) = step_of(&running(), 0.0, 1.0);
    assert_eq!((dx, dz), (0.0, RUN_FT));
    // Slowed, it goes and steps at the pace the server says.
    let slowed = Move {
        pace: 0.5,
        ..running()
    };
    assert_eq!(speed_of(&slowed), RUN_FT / 2.0);
    assert_eq!(step_of(&slowed, 0.0, 1.0), (0.0, RUN_FT / 2.0));
    assert_eq!(
        crate::cast::their_stance(&slowed, false, false).speed,
        RUN_FT / 2.0,
        "its legs keep pace"
    );
    // Turning the short way round, faster on the move.
    let standing = ease_yaw(0.0, 3.0, 0.1, &Move::default());
    assert!((standing - TURN_RATE * 0.1).abs() < 1e-12);
    assert!(ease_yaw(0.0, 3.0, 0.1, &running()) > standing);
    assert!(
        ease_yaw(0.1, -3.0, 0.01, &Move::default()) < 0.1,
        "back round past pi"
    );
}

#[test]
fn others_carry_on_as_they_said_and_ease_to_where_they_are() {
    let mut others = Others::default();
    others.hear(
        &ServerMessage::Snapshot(SnapshotFromServer {
            characters: vec![character(1, [0.0; 3]), character(2, [10.0, 0.0, 0.0])],
        }),
        Some(1),
    );
    assert_eq!(others.drawn.keys().copied().collect::<Vec<_>>(), [2], "not you");
    others.hear(
        &ServerMessage::Moved(MovedFromServer {
            id: 2,
            at: [10.0, 0.0, 0.0],
            yaw: 0.0,
            r#move: running(),
        }),
        Some(1),
    );
    frames(&mut others, 1.0);
    let d = &others.drawn[&2];
    assert!((d.at[2] - RUN_FT).abs() < 0.01, "{:?}", d.at);
    assert!(d.shown[2] > RUN_FT - 3.0 && d.shown[2] < d.at[2], "{:?}", d.shown);

    // Told it's somewhere a little off, it eases there; far off, it jumps.
    others.hear(
        &ServerMessage::Moved(MovedFromServer {
            id: 2,
            at: [14.0, 0.0, 21.0],
            yaw: 0.0,
            r#move: Move::default(),
        }),
        Some(1),
    );
    assert_ne!(others.drawn[&2].shown[0], 14.0);
    frames(&mut others, 1.0);
    assert!((others.drawn[&2].shown[0] - 14.0).abs() < 0.01);
    others.hear(
        &ServerMessage::Moved(MovedFromServer {
            id: 2,
            at: [200.0, 0.0, 0.0],
            ..Default::default()
        }),
        Some(1),
    );
    assert_eq!(others.drawn[&2].shown[0], 200.0);
}

#[test]
fn a_jump_goes_up_and_comes_down() {
    let mut others = Others::default();
    others.hear(
        &ServerMessage::Appear(AppearFromServer {
            character: character(3, [0.0; 3]),
        }),
        None,
    );
    others.hear(
        &ServerMessage::Moved(MovedFromServer {
            id: 3,
            r#move: Move {
                jump: true,
                ..Default::default()
            },
            ..Default::default()
        }),
        None,
    );
    frames(&mut others, 0.3);
    assert!(others.drawn[&3].at[1] > 3.0);
    frames(&mut others, 1.0);
    assert_eq!(others.drawn[&3].at[1], 0.0);
    others.hear(&ServerMessage::Vanish(VanishFromServer { id: 3 }), None);
    assert!(others.drawn.is_empty());
}
