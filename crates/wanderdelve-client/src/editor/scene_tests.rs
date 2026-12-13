use super::scene::framing;

#[test]
fn framing_aims_at_the_middle_and_fits_the_farthest_corners() {
    let (aim, size) = framing(&[[0.0, 0.0, 0.0], [30.0, 10.0, 40.0]]);
    assert_eq!(aim, [15.0, 5.0, 20.0]);
    assert_eq!(size, 50.0);
    assert_eq!(framing(&[[1.0, 1.0, 1.0]]).1, 8.0, "never less than a little");
    assert_eq!(framing(&[]), ([0.0; 3], 8.0));
}
