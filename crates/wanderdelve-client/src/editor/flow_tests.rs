use wanderdelve_edit::erosion::flow::Flow;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_source::land::{Chunk, Ground};

use super::flow::overlay;

/// A valley down the middle of a chunk, falling north, so its water gathers.
fn valley() -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    for gz in 0..512i64 {
        for gx in 0..512i64 {
            let h = 40.0 + 0.4 * ((gx - 256) as f64).abs() + 0.2 * gz as f64;
            ground.set_height(gx, gz, (h * 4.0) as i32);
        }
    }
    ground
}

#[test]
fn the_overlay_tints_basins_and_lays_streams_over_the_ground() {
    let ground = valley();
    let flow = Flow::of(&ground).unwrap();
    let terrain = Terrain::new(ground);
    let shapes = overlay(&flow, &terrain, 2048.0, 2048.0);
    assert!(shapes.len() >= 2, "a basin's tint and the streams");
    let blue = shapes
        .iter()
        .filter(|s| s.look.color[2] > 0.8 && s.look.color[0] < 0.3)
        .count();
    assert_eq!(blue, 1, "the streams are one shape");
    assert!(
        overlay(&flow, &terrain, -90_000.0, 0.0).is_empty(),
        "nothing off the Land"
    );
}
