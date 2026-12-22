use super::*;

#[test]
fn a_point_a_hair_before_a_tiles_edge_is_in_the_tiles_last_cell() {
    let last = TILE_CELLS - 1;
    let hair = -1e-14;
    assert_eq!(Ground::cell(10.0, hair), (0, -1, last * TILE_CELLS + 1));
    assert_eq!(Ground::cell(hair, 10.0), (-1, 0, TILE_CELLS + last));
    assert_eq!(Ground::cell(hair, hair), (-1, -1, last * TILE_CELLS + last));
    assert_eq!(Ground::cell(TILE_FT - 1e-13, 0.0), (0, 0, last));
}
