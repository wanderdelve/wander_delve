use serde_json::Value;

use crate::ground::colors::{painted, unpainted};
use crate::looks::LOOKS;

#[test]
fn painted_cells_colour_as_the_old_client_colours_them_from_afar() {
    let expected: Value =
        serde_json::from_str(include_str!("../../../../testdata/paint/expected.json")).unwrap();
    let paint = crate::testworld::fixture_paint();
    let colors = painted(&paint);
    for want in expected["colors"].as_array().unwrap() {
        let cell = want[0].as_u64().unwrap() as usize;
        let rgb: [u8; 3] = serde_json::from_value(want[1].clone()).unwrap();
        assert_eq!(colors[cell], rgb, "cell {cell}");
    }
}

#[test]
fn unpainted_cells_take_their_biomes_look_for_flat_ground() {
    // Terrain 0 is plains, whose flat ground is grass.
    assert_eq!(
        unpainted(&[0, 0], &wanderdelve_ground::Biomes::stock()),
        vec![LOOKS.rgb(0); 2]
    );
}
