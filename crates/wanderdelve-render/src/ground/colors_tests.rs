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

#[test]
fn cells_of_chunks_no_one_painted_keep_the_colour_under_them() {
    let mut paint = wanderdelve_ground::paint::Paint::plain(3);
    paint.chunks[0].looks.clear();
    let n = wanderdelve_ground::TILE_CELLS;
    let colors = crate::ground::colors::painted_over(&paint, vec![[1, 2, 3]; n * n]);
    assert_eq!(colors[0], [1, 2, 3]);
    assert_ne!(colors[n * n - 1], [1, 2, 3]);
}

#[test]
fn cells_of_a_glowing_look_are_warmed_toward_its_glow_and_say_how_much_they_shine() {
    let basalt = LOOKS.id("basalt").unwrap();
    let paint = wanderdelve_ground::paint::Paint::plain(basalt);
    let mut glows = vec![[0.0f32; 4]; LOOKS.names.len()];
    let mut cells = painted(&paint);
    let none = crate::ground::colors::shining(&paint, &glows, &mut cells);
    assert!(none.iter().all(|&a| a == 0), "nothing glows");
    assert_eq!(cells, painted(&paint));
    glows[usize::from(basalt)] = [1.0, 0.2, 0.0, 0.25];
    let shine = crate::ground::colors::shining(&paint, &glows, &mut cells);
    assert!(shine.iter().all(|&a| a == 64), "{:?}", &shine[..4]);
    let [r, g, b] = cells[0];
    let [r0, g0, b0] = LOOKS.rgb(basalt);
    assert!(
        r > r0 + 40 && g >= g0 && b <= b0,
        "warmed: {:?} from {:?}",
        cells[0],
        LOOKS.rgb(basalt)
    );
}
