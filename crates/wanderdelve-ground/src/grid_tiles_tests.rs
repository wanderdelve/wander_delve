use wanderdelve_source::Chunk;
use wanderdelve_source::grid::{CELLS, CORNERS, Paint, SMALL, Water};

use crate::grid_tiles::tiles_of;
use crate::plate::{TILE_CELLS, code_flow};
use crate::things::Blocking;

#[test]
fn a_chunks_cells_make_its_tiles() {
    let mut c = Chunk::flat(40);
    // Tile 9, the second row's second, starts at cell (64, 64).
    c.heights.set((64 + 2) * CORNERS + 64 + 1, 41);
    c.terrain.set((64 + 3) * CELLS + 64 + 5, 30 * 16 + 1);
    let small = 8 * SMALL + 8; // the tile's first 64 ft chunk
    c.water.set(
        small,
        Water {
            kind: 3,
            level: 10,
            wet: 0b10,
        },
    );
    c.flows.insert(small as u32, [65; 64]);
    let mut paint = Paint::none();
    paint.looks[..2].copy_from_slice(&[7, 9]);
    paint.patches[0] = 5;
    paint.weights[0][80] = 15;
    c.paint.set(small, paint);
    c.blends
        .insert((64 * CELLS + 65) as u32, [1 + 2 * 16 + 3 * 256; 16]);
    let mut oak = wanderdelve_source::Placement::new("oak", 4096.0 * 2.0 + 520.0, 100.0);
    oak.turn = 90.0;
    oak.tilt = 45.0;
    oak.spin = 180.0;
    oak.segments = 3;
    oak.spots = Some(wanderdelve_source::placements::Spots {
        foot: [0.0, 0.0, -2.0],
        top: [0.0; 3],
    });
    oak.lift = 1.5;
    oak.by_hand = true;
    oak.blocking = Some(wanderdelve_source::placements::Blocking::Low);
    oak.id = Some("objx0001".into());
    oak.settings = serde_json::json!({"label": "x"}).as_object().cloned();
    let mut stone = wanderdelve_source::Placement::new("stone", 4096.0 * 2.0 + 10.0, 10.0);
    stone.at = vec![4096.0 * 2.0 + 10.0, 55.0, 10.0];

    let tiles = tiles_of(&c, &[oak, stone], 2, 0);
    assert_eq!(tiles.len(), 64, "every tile of a chunk is a tile");
    let t = &tiles[&9];
    assert_eq!(t.corner(1, 2), 10.25);
    assert_eq!(t.corner(0, 0), 10.0);
    assert_eq!(
        t.biome[3 * TILE_CELLS + 5],
        30 * 16 + 1,
        "dunes/rock, as the grid has it"
    );
    assert_eq!(t.biome[0], 0);
    let level = t.level.as_ref().unwrap();
    assert!(level[0].is_nan());
    assert_eq!((level[1], t.kind[1]), (2.5, 2));
    assert_eq!(t.flow.as_ref().unwrap()[0..2], [code_flow(65).0, code_flow(65).1]);
    let Some(p) = &t.paint else { panic!("no paint") };
    assert_eq!(p.chunks[0].looks, [7, 9]);
    assert_eq!(p.chunks[0].patches[0], 5);
    assert_eq!(p.chunks[0].weight(8, 8, 1), 15);
    assert!(
        p.chunks[1].looks.is_empty(),
        "an unpainted chunk of a painted tile"
    );
    assert_eq!(p.maps[&1][0..3], [1, 2, 3]);
    let t0 = &tiles[&0];
    assert!(t0.level.is_none() && t0.flow.is_none() && t0.paint.is_none());
    assert_eq!(t0.placed.len(), 1);
    assert!(t0.placed[0].absolute && t0.placed[0].y == 55.0);
    let t1 = &tiles[&1];
    let oak = &t1.placed[0];
    assert_eq!(oak.kind, "oak");
    assert!((oak.yaw - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert!((oak.tilt - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
    assert!((oak.spin - std::f64::consts::PI).abs() < 1e-9);
    assert_eq!((t0.placed[0].tilt, t0.placed[0].spin), (0.0, 0.0));
    assert_eq!((oak.segments, t0.placed[0].segments), (3, 1));
    assert_eq!(
        (oak.spots.unwrap().foot, t0.placed[0].spots),
        ([0.0, 0.0, -2.0], None)
    );
    assert!(!oak.absolute && oak.y == 1.5 && oak.hand);
    assert_eq!(oak.blocking, Some(Blocking::Low));
    assert_eq!(
        (oak.id.as_str(), oak.settings.as_deref()),
        ("objx0001", Some(r#"{"label":"x"}"#))
    );
}
