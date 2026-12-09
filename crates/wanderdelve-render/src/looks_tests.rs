use crate::looks::LOOKS;

#[test]
fn each_looks_colour_is_its_textures_average_times_its_tint_as_the_old_client_has_it() {
    // What the old client's grounds.js gives.
    assert_eq!(LOOKS.names.len(), 65);
    assert_eq!((LOOKS.names[0].as_str(), LOOKS.rgb(0)), ("grass", [86, 105, 39]));
    assert_eq!(LOOKS.id("dirt"), Some(2));
    assert_eq!(LOOKS.rgb(2), [92, 60, 36]);
    assert_eq!(
        (LOOKS.names[64].as_str(), LOOKS.rgb(64)),
        ("lilacRock", [103, 89, 124])
    );
    // One it doesn't know takes the first's.
    assert_eq!(LOOKS.rgb(4000), LOOKS.rgb(0));
}
