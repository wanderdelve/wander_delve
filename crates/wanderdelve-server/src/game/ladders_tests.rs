//! Climbing a ladder on the test World's Land, flat at 10 ft: one leant on a 10 ft cube of stone by
//! where characters start, at (300, 300).

use serde_json::{Value, json};
use wanderdelve_source::Placement;
use wanderdelve_source::testing::own_kind;

use super::Event;
use super::copies_tests::{Cellar, cellar_changed, pass, play};
use super::tests::{Conn, client};

/// The game, with its clock and Ada at the ladder's foot.
struct Climbing {
    cellar: Cellar,
    clock: std::sync::Arc<std::sync::atomic::AtomicU64>,
    ada: Conn,
}

/// The ladder's foot is 3 ft north of the start, its top leant back to touch the cube's north face.
fn climbing() -> Climbing {
    use std::sync::atomic::{AtomicU64, Ordering};
    let secs = std::sync::Arc::new(AtomicU64::new(1_800_000_000));
    let read = secs.clone();
    let clock: super::Clock = std::sync::Arc::new(move || {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(read.load(Ordering::Relaxed))
    });
    let mut cellar = cellar_changed(Some(clock), |package| {
        let rung = json!({"type": "box", "size": [3, 0.4, 0.4], "at": [0, 1, 0], "turn": [0, 0, 0], "repeat": "each"});
        own_kind(
            package,
            "ladder",
            json!({"footprint": {"radius": 1.5}, "height": 2, "step": [0, 2, 0], "solid": {"pieces": [rung]},
                "ladder": {"foot": [0, 0, 2.5], "top": [0, 0, -2]}}),
        );
        let block = json!({"type": "box", "size": [10, 10, 10], "at": [0, 5, 0], "turn": [0, 0, 0]});
        own_kind(
            package,
            "block",
            json!({"footprint": {"outlines": [[[-5, -5], [5, -5], [5, 5], [-5, 5]]]}, "height": 10,
                "solid": {"pieces": [block]}}),
        );
        let land = package.lands.get_mut("main").unwrap();
        let mut cube = Placement::new("block", 300.0, 290.0);
        cube.by_hand = true;
        land.placements.add(cube).unwrap();
        let mut ladder = Placement::new("ladder", 300.0, 297.0);
        (ladder.segments, ladder.tilt, ladder.by_hand) = (5, -5.7, true);
        land.placements.add(ladder).unwrap();
    });
    let ada = play(&mut cellar.game, 1, "Ada");
    // Arriving spreads players out round the start.
    cellar.game.player_mut(1).unwrap().at = [300.0, 10.0, 300.0];
    Climbing {
        cellar,
        clock: secs,
        ada,
    }
}

impl Climbing {
    /// Ada's app sending a message: what she hears.
    fn says(&mut self, m: Value) -> Vec<Value> {
        self.ada.heard();
        let session = self.cellar.game.session_of(1).unwrap();
        self.cellar.game.handle(Event::Message {
            id: 1,
            session,
            message: client(&m.to_string()),
        });
        self.cellar.game.settle();
        self.ada.heard()
    }

    fn at(&self) -> [f64; 3] {
        self.cellar.game.player(1).unwrap().at
    }

    fn pass(&mut self, secs: u64) {
        pass(&mut self.cellar.game, &self.clock, secs);
    }
}

fn of<'a>(heard: &'a [Value], kind: &str) -> Vec<&'a Value> {
    heard.iter().filter(|m| m["type"] == kind).collect()
}

#[test]
fn a_player_is_told_where_the_ladders_are_and_climbs_one_up_and_back_down() {
    let mut c = climbing();
    let key = "ladder:300.00,10.00,297.00";
    let heard = c.ada.heard();
    let ladders = of(&heard, "ladders");
    assert_eq!(ladders.len(), 1, "told as she entered: {heard:?}");
    assert_eq!(ladders[0]["ladders"][0]["key"], key, "{:?}", ladders[0]);
    let started = c.says(json!({"type": "useObject", "key": key}));
    assert_eq!(
        of(&started, "objectUsing")[0]["label"],
        "Climbing",
        "{started:?} at {:?}",
        c.at()
    );
    let from = c.at();
    c.pass(2);
    assert_eq!(c.at(), from, "still climbing");
    c.pass(2);
    let top = c.at();
    assert!(
        (top[1] - 20.0).abs() < 0.5 && top[2] < 295.0,
        "on the cube: {top:?}"
    );
    let yaw = c.cellar.game.player(1).unwrap().yaw;
    assert!(yaw.cos() < -0.9, "facing away from the ladder, south: {yaw}");
    let down = c.says(json!({"type": "useObject", "key": key}));
    assert_eq!(of(&down, "objectUsing")[0]["label"], "Climbing", "{down:?}");
    c.pass(4);
    let foot = c.at();
    assert!(
        (foot[1] - 10.0).abs() < 0.5 && foot[2] > 298.0,
        "in front of its foot: {foot:?}"
    );
}

#[test]
fn a_ladder_can_t_be_climbed_from_far_off() {
    let mut c = climbing();
    let heard = c.says(json!({"type": "useObject", "key": "ladder:nowhere"}));
    assert!(
        heard.iter().any(|m| m["text"] == "You can't use that."),
        "{heard:?}"
    );
    c.cellar.game.player_mut(1).unwrap().at = [300.0, 10.0, 320.0];
    let heard = c.says(json!({"type": "useObject", "key": "ladder:300.00,10.00,297.00"}));
    assert!(
        heard
            .iter()
            .any(|m| m["text"] == "You're too far away to climb that."),
        "{heard:?}"
    );
}

#[test]
fn those_near_see_a_player_climbing_for_as_long_as_it_takes() {
    let mut c = climbing();
    let mut bob = play(&mut c.cellar.game, 2, "Bob");
    c.cellar.game.player_mut(2).unwrap().at = [305.0, 10.0, 300.0];
    c.pass(0);
    bob.heard();
    let using = |heard: &[Value]| -> Vec<Value> { of(heard, "using").into_iter().cloned().collect() };
    let started = c.says(json!({"type": "useObject", "key": "ladder:300.00,10.00,297.00"}));
    assert!(using(&started).is_empty(), "told as the game ticks");
    c.pass(0);
    let on = json!({"type": "using", "id": 1, "using": true});
    assert_eq!(using(&c.ada.heard()), std::slice::from_ref(&on), "she's told too");
    assert_eq!(using(&bob.heard()), [on]);
    c.pass(1);
    assert!(using(&bob.heard()).is_empty(), "told once");
    let shown = c
        .cellar
        .game
        .seen(super::shown(&c.cellar.game.player(1).unwrap()));
    assert!(shown.using, "one coming into view sees her at it");
    c.pass(4);
    assert_eq!(
        using(&bob.heard()),
        [json!({"type": "using", "id": 1, "using": false})]
    );
}
