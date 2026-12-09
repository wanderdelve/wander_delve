//! fighter_test.go's test of action bars: kept when they're the right size, a phone's apart.

use super::Game;
use super::tests::{character, enter, test_world};

#[test]
fn action_bars_are_kept_when_theyre_the_right_size() {
    let mut game = Game::new(test_world(), None).without_ground();
    let (_, _a) = enter(&mut game, character(1, "Ada"));
    let bar = vec!["frst0001/frostbolt".to_string()];
    game.set_bars(1, vec![bar.clone()], false);
    game.set_bars(1, vec![bar.clone(), bar.clone()], true);
    game.set_bars(1, vec![bar.clone(); 7], false);
    game.set_bars(1, vec![vec!["x".repeat(65)]], true);
    let p = game.player(1).unwrap();
    assert_eq!(p.bars, Some(vec![bar.clone()]), "seven bars are too many");
    assert_eq!(
        p.phone_bars,
        Some(vec![bar.clone(), bar]),
        "too long an id is refused"
    );
}

#[test]
fn grid_spots_are_kept_told_and_come_back_on_entering() {
    use wanderdelve_protocol::messages::GridSpot;
    let mut game = Game::new(test_world(), None).without_ground();
    let mut c = character(1, "Ada");
    c.grid_spots = vec![wanderdelve_protocol::rails::GridSpot {
        spot: "top".into(),
        status: "renew".into(),
        color: String::new(),
        show: "dot".into(),
    }];
    let (_, mut a) = enter(&mut game, c);
    let told: Vec<_> = a
        .heard()
        .into_iter()
        .filter(|m| m["type"] == "gridSpots")
        .collect();
    assert_eq!(told.len(), 1, "as you enter");
    assert_eq!(told[0]["spots"][0]["status"], "renew");

    let spot = |spot: &str, status: &str, color: &str, show: &str| GridSpot {
        spot: spot.into(),
        status: status.into(),
        color: color.into(),
        show: show.into(),
    };
    game.set_grid_spots(
        1,
        vec![
            spot("left", "shield", "#ffcc00", "number"),
            spot("left", "renew", "", "sideways"),
            spot("topLeft", "renew", "", "dot"),
            spot("top", "renew", "red", "dot"),
            spot("bottom", "", "", "dot"),
        ],
    );
    let spots = game.player(1).unwrap().grid_spots.clone();
    let kept: Vec<(&str, &str, &str)> = spots
        .iter()
        .map(|s| (s.spot.as_str(), s.status.as_str(), s.show.as_str()))
        .collect();
    assert_eq!(
        kept,
        [("left", "renew", "dot")],
        "the last for a spot, as a dot unless it's a number; no unknown spots, colours or statuses"
    );
    let told: Vec<_> = a
        .heard()
        .into_iter()
        .filter(|m| m["type"] == "gridSpots")
        .collect();
    assert_eq!(told.len(), 1, "told what was kept");
}
