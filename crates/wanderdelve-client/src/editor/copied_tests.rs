use wanderdelve_source::placements::Placement;

use super::copied::Copied;

#[test]
fn copies_keep_their_places_from_their_middle_and_heights_over_the_ground() {
    let a = Placement::new("post", 10.0, 20.0);
    let mut b = Placement::new("lamp", 14.0, 20.0);
    b.at = vec![14.0, 35.0, 20.0];
    b.turn = 90.0;
    assert!(Copied::of(&[], |_, _| None).is_none());
    let copied = Copied::of(&[a, b], |_, _| Some(30.0)).unwrap();
    let pasted = copied.at([100.0, 200.0], 0.0, 50.0);
    assert_eq!(pasted[0].at, [98.0, 200.0]);
    assert_eq!(pasted[1].at, [102.0, 55.0, 200.0], "5 ft over the ground still");
    let turned = copied.at([100.0, 200.0], 90.0, 50.0);
    assert!((turned[0].x() - 100.0).abs() < 1e-9 && (turned[0].z() - 202.0).abs() < 1e-9);
    assert_eq!((turned[0].turn, turned[1].turn), (90.0, 180.0));
}
