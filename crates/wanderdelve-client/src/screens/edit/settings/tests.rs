use crate::edit_screen_tests::with_structures;
use crate::editor::picked::Picked;
use crate::screens::edit::EditScreen;

#[test]
fn what_pokes_into_a_structure_is_worked_out_again_as_the_land_changes() {
    let (_dir, mut editing) = with_structures();
    let hut = editing
        .place_structure("cott0000", &[2048.0, 3128.0], 0.0)
        .unwrap();
    editing.end_stroke();
    let mut screen = EditScreen::of(editing);
    screen.pick.picked = vec![Picked::Structure(hut)];
    assert!(screen.objects_inside().is_empty());
    let editing = screen.editing.as_mut().unwrap();
    editing
        .place_object(wanderdelve_source::placements::Placement::new(
            "bio:post", 2048.0, 3140.0,
        ))
        .unwrap();
    assert_eq!(screen.objects_inside().len(), 1);
}
