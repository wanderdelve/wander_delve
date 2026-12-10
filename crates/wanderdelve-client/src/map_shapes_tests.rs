//! The ground's shapes on the map: which cells are reached, and their smoothed outlines.

use wanderdelve_ground::platter::{PARTS, Platter, RENDITION_CORNERS, Rendition};

use crate::map::PART_FT;
use crate::map_shapes::{Kernel, fill, grid, land_mask, outlines, shapes, solid_mask, thin_mask};

/// A platter of one tile, its parts steep where `steep(a, b)` says, part (a, b) its column and row.
fn platter(steep: impl Fn(usize, usize) -> bool) -> Platter {
    let shares = (0..PARTS)
        .map(|p| if steep(p % 8, p / 8) { 63 } else { 0 })
        .collect();
    let tile = Rendition {
        heights: vec![10.0; RENDITION_CORNERS * RENDITION_CORNERS],
        peak: None,
        water: None,
        steep: Some(shares),
    };
    Platter {
        tiles: [(0, tile)].into(),
        ..Default::default()
    }
}

/// Whether cell (a, b) of the tile is set in a mask of its grid.
fn at(mask: &[bool], w: usize, a: usize, b: usize) -> bool {
    mask[(b + 1) * w + a + 1]
}

#[test]
fn a_ring_of_cliffs_walls_off_what_it_holds_unless_you_start_inside() {
    let ring = |a: usize, b: usize| {
        (1..=5).contains(&a) && (1..=5).contains(&b) && (a == 1 || a == 5 || b == 1 || b == 5)
    };
    let p = platter(ring);
    let g = grid(&[((0, 0), &p)]).unwrap();
    assert_eq!(land_mask(&g).iter().filter(|&&l| l).count(), PARTS);
    let solid = solid_mask(&g, &[]);
    assert!(at(&solid, g.w, 1, 1), "the cliff");
    assert!(at(&solid, g.w, 3, 3), "what it walls off");
    assert!(!at(&solid, g.w, 7, 7), "open ground");
    let inside = [3.5 * PART_FT, 3.5 * PART_FT];
    let solid = solid_mask(&g, &[inside]);
    assert!(
        at(&solid, g.w, 1, 1) && !at(&solid, g.w, 3, 3),
        "reached from inside"
    );
}

#[test]
fn a_speck_of_steep_ground_is_let_through() {
    let p = platter(|a, b| (a, b) == (3, 3) || (a, b) == (4, 3));
    let g = grid(&[((0, 0), &p)]).unwrap();
    assert!(!solid_mask(&g, &[]).contains(&true));
}

#[test]
fn a_cliff_a_cell_across_is_kept_as_thin() {
    let p = platter(|a, _| a == 4);
    let g = grid(&[((0, 0), &p)]).unwrap();
    let solid = solid_mask(&g, &[]);
    let thin = thin_mask(&solid, &g);
    assert!(at(&thin, g.w, 4, 2));
    let p = platter(|a, _| (2..=6).contains(&a));
    let g = grid(&[((0, 0), &p)]).unwrap();
    let thin = thin_mask(&solid_mask(&g, &[]), &g);
    assert!(!at(&thin, g.w, 4, 4), "a thick one's middle isn't thin");
}

#[test]
fn a_shapes_outline_is_one_smooth_loop_round_it_filled_with_its_holes() {
    let p = platter(|a, b| (2..=5).contains(&a) && (2..=5).contains(&b));
    let g = grid(&[((0, 0), &p)]).unwrap();
    let solid = solid_mask(&g, &[]);
    let loops = outlines(&solid, &g, 2, 0.5, Kernel::Box);
    assert_eq!(loops.len(), 1);
    let (lo, hi) = crate::map::bounds(&loops[0]).unwrap();
    assert!(
        lo[0] > 2.0 * PART_FT && hi[0] < 6.0 * PART_FT,
        "smoothed inside its cells"
    );
    assert!(loops[0].len() > 8, "rounded, not four corners");

    let square = |s: f64| vec![[-s, -s], [s, -s], [s, s], [-s, s]];
    let ring = fill(&[square(10.0), square(5.0)]);
    assert_eq!(ring.corners.len(), 8);
    assert_eq!(ring.triangles.len(), 8 * 3, "a square with a square hole");
    let island = fill(&[square(10.0), square(5.0), square(2.0)]);
    assert_eq!(island.triangles.len(), 10 * 3, "and an island in the hole");
}

#[test]
fn land_is_filled_and_outlined_and_water_isnt() {
    let p = platter(|_, _| false);
    let s = shapes(&[((0, 0), &p)], &[]);
    assert_eq!(s.shore.len(), 1);
    assert!(!s.land.triangles.is_empty());
    assert!(s.solid.triangles.is_empty());
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/platter/-1_0.platter"
    ))
    .unwrap();
    let sea = wanderdelve_ground::platter::read_platter(&bytes).unwrap();
    let s = shapes(&[((-1, 0), &sea)], &[]);
    assert!(
        s.shore.is_empty() && s.land.triangles.is_empty(),
        "the test platter's all water"
    );
}
