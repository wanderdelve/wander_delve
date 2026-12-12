use wanderdelve_source::land::SquarePaint;

use crate::Editing;
use crate::painting::{Reach, look_id};
use crate::surface_tests::package;

fn open() -> (tempfile::TempDir, Editing) {
    let (dir, installed) = package();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    (dir, editing)
}

fn square(editing: &Editing, sx: i64, sz: i64) -> SquarePaint {
    editing.terrain().read(|g| g.paint(sx, sz)).unwrap()
}

#[test]
fn painting_a_look_paints_the_squares_it_covers_and_undoes() {
    let (_dir, mut editing) = open();
    let rock = look_id("rock").unwrap();
    let tiles = editing
        .paint_look(&Reach::brush([1300.0, 1300.0], 100.0), 1.0, Some(rock))
        .unwrap();
    assert_eq!(tiles, 1);
    let middle = square(&editing, 20, 20);
    assert!(middle.paint.looks.contains(&rock), "{:?}", middle.paint.looks);
    assert!(square(&editing, 0, 0).is_none(), "far off");
    let painted = editing.terrain().tile_paint(2, 2).expect("the tile's painted");
    assert!(
        painted.chunks[0].looks.is_empty(),
        "its far chunks draw from their features"
    );
    editing.end_stroke();
    editing.undo();
    assert!(square(&editing, 20, 20).is_none());
}

#[test]
fn erasing_takes_painting_by_hand_away_leaving_the_ground_unpainted() {
    let (_dir, mut editing) = open();
    let rock = look_id("rock").unwrap();
    let dab = Reach::brush([1300.0, 1300.0], 100.0);
    editing.paint_look(&dab, 1.0, Some(rock)).unwrap();
    editing.end_stroke();
    let wide = Reach::Circle {
        at: [1300.0, 1300.0],
        radius: 200.0,
        fade: 0.0,
    };
    editing.paint_look(&wide, 1.0, None).unwrap();
    assert!(square(&editing, 20, 20).is_none());
    assert_eq!(editing.terrain().tile_paint(2, 2), None);
}

#[test]
fn paint_takes_a_look_it_knows_a_strength_and_a_reach_not_too_big() {
    let (_dir, mut editing) = open();
    assert!(look_id("nothing").unwrap_err().contains("no look nothing"));
    let dab = Reach::brush([10.0, 10.0], 10.0);
    assert!(editing.paint_look(&dab, 0.0, None).is_err());
    let huge = Reach::brush([10.0, 10.0], 9000.0);
    assert!(
        editing
            .paint_look(&huge, 1.0, None)
            .unwrap_err()
            .contains("too big")
    );
    let outline = Reach::Area {
        points: vec![[100.0, 100.0], [600.0, 100.0], [100.0, 600.0]],
        fade: 0.0,
    };
    let sand = look_id("sand").unwrap();
    assert!(editing.paint_look(&outline, 1.0, Some(sand)).unwrap() >= 1);
    assert!(square(&editing, 2, 2).paint.looks.contains(&sand));
    assert!(square(&editing, 8, 8).is_none(), "outside the outline");
}
