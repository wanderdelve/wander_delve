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
