use crate::Editing;
use crate::ops::Op;
use crate::painting::{Reach, look_id};
use crate::surface_tests::package;

/// The Land open with rock painted round (1300, 1300), square (20, 20).
fn painted() -> (tempfile::TempDir, Editing) {
    let (dir, installed) = package();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let rock = look_id("rock").unwrap();
    editing
        .paint_look(&Reach::brush([1300.0, 1300.0], 60.0), 1.0, Some(rock))
        .unwrap();
    editing.end_stroke();
    (dir, editing)
}

fn kept(editing: &Editing) -> bool {
    !editing.terrain().read(|g| g.paint(20, 20)).unwrap().is_none()
}

#[test]
fn small_edits_and_edits_elsewhere_keep_paint_by_hand() {
    let (_dir, mut editing) = painted();
    let far = Op::Raise {
        at: [3000.0, 3000.0],
        radius: 300.0,
        height: 30.0,
    };
    editing.apply(&far).unwrap();
    editing.end_stroke();
    assert!(kept(&editing), "far off");
    let small = Op::Raise {
        at: [1300.0, 1300.0],
        radius: 20.0,
        height: 3.0,
    };
    editing.apply(&small).unwrap();
    editing.end_stroke();
    assert!(kept(&editing), "narrower than 72 ft");
}

#[test]
fn ground_moved_widely_gives_paint_back_to_its_features_undoing_with_the_stroke() {
    let (_dir, mut editing) = painted();
    let wide = Op::Raise {
        at: [1300.0, 1300.0],
        radius: 200.0,
        height: 20.0,
    };
    editing.apply(&wide).unwrap();
    editing.end_stroke();
    assert!(!kept(&editing));
    editing.undo();
    assert!(
        kept(&editing),
        "the raise and the paint it took came back together"
    );
}

#[test]
fn water_changed_near_paint_gives_it_back_to_its_features() {
    let (_dir, mut editing) = painted();
    let dig = Op::Lower {
        at: [1400.0, 1300.0],
        radius: 30.0,
        height: 3.0,
    };
    editing.apply(&dig).unwrap();
    editing.end_stroke();
    assert!(kept(&editing));
    let fill = Op::Fill {
        at: [1400.0, 1300.0],
        level: 9.5,
        kind: Default::default(),
    };
    editing.apply(&fill).unwrap();
    editing.end_stroke();
    assert!(!kept(&editing), "the pond's square is beside it");
}
