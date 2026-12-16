use wanderdelve_ground::paint::{Chunk, PATCH_STEPS, Paint};

use crate::looks::{Shares, brush_paint, build_chunk, point_shares, tidy_with_maps};

const POINTS: usize = 81;

/// A chunk from its points' shares, tidied, as a brush leaves one.
fn chunk_from_shares(points: &[Shares]) -> Chunk {
    tidy_with_maps(build_chunk(points, &[]), Vec::new()).0
}

fn weights(f: impl Fn(usize, usize) -> u8) -> Option<Vec<u8>> {
    Some((0..POINTS * 3).map(|k| f(k / 3, k % 3)).collect())
}

fn close(a: f64, b: f64, places: i32) -> bool {
    (a - b).abs() < 0.5 * 10f64.powi(-places)
}

#[test]
fn shares_say_how_much_of_each_look_shows_at_a_point_patches_apart() {
    let chunk = Chunk {
        looks: vec![1, 2, 3],
        weights: weights(|_, l| if l < 2 { 15 } else { 0 }),
        patches: [0, 21, 0],
    };
    let shares = point_shares(&chunk, 0);
    assert!(close(shares.get((3, 21)), 1.0 / 3.0, 2));
    assert!(close(shares.get((2, 0)), 2.0 / 3.0, 2));
    assert!(close(shares.get((1, 0)), 0.0, 2));
}

#[test]
fn shares_make_the_chunk_back_that_they_came_from() {
    let chunk = Chunk {
        looks: vec![1, 2, 3],
        weights: weights(|p, l| match l {
            0 => (p % 16) as u8,
            1 => 15 - (p % 16) as u8,
            _ => 0,
        }),
        patches: [0, PATCH_STEPS / 3, 0],
    };
    let shares: Vec<Shares> = (0..POINTS).map(|p| point_shares(&chunk, p)).collect();
    let back = chunk_from_shares(&shares);
    for (p, want) in shares.iter().enumerate() {
        let again = point_shares(&back, p);
        for key in [(1, 0), (2, 0), (3, PATCH_STEPS / 3)] {
            assert!(close(again.get(key), want.get(key), 1), "point {p} {key:?}");
        }
    }
}

#[test]
fn a_chunk_keeps_the_4_looks_with_the_most_share_the_commonest_under_the_rest() {
    let point = Shares::of(&[
        ((1, 0), 0.4),
        ((2, 0), 0.25),
        ((3, 0), 0.2),
        ((4, 0), 0.1),
        ((5, 0), 0.05),
    ]);
    let shares = vec![point; POINTS];
    assert_eq!(chunk_from_shares(&shares).looks, [1, 4, 3, 2]);
}

#[test]
fn brushing_moves_the_points_it_covers_toward_a_look_and_leaves_the_rest() {
    let mut paint = Paint::plain(0);
    paint.maps.insert(3 * 64 + 3, [0; 48]);
    paint.maps.insert(4095, [0; 48]);
    let dab = |x: f64, z: f64| {
        if (x - 32.0).hypot(z - 32.0) <= 16.0 {
            1.0
        } else {
            0.0
        }
    };
    let out = brush_paint(&paint, dab, |_, _, _| Shares::look(7)).unwrap();
    assert_eq!(out.chunks[0].looks, [0, 7]);
    assert_eq!(point_shares(&out.chunks[0], 4 * 9 + 4).get((7, 0)), 1.0);
    assert_eq!(point_shares(&out.chunks[0], 0).get((7, 0)), 0.0);
    assert_eq!(out.chunks[1], paint.chunks[1]);
    assert!(out.maps.contains_key(&4095), "in a chunk it didn't touch");
    assert!(
        !out.maps.contains_key(&(3 * 64 + 3)),
        "all one look, as its corners are"
    );
    assert!(
        out.maps.len() > 2,
        "the brush's edge, sharper than its points blend"
    );
    assert_eq!(brush_paint(&paint, |_, _| 0.0, |_, _, _| Shares::look(7)), None);
}

#[test]
fn a_dab_narrower_than_the_points_paints_a_cells_blend_map() {
    let dab = |x: f64, z: f64| {
        if (x - 100.0).hypot(z - 100.0) <= 3.0 {
            1.0
        } else {
            0.0
        }
    };
    let out = brush_paint(&Paint::plain(0), dab, |_, _, _| Shares::look(7)).unwrap();
    let cell = 12 * 64 + 12;
    assert_eq!(out.maps.keys().copied().collect::<Vec<_>>(), [cell]);
    assert_eq!(out.chunks[9].looks, [0, 7]);
    let map = out.maps[&cell];
    assert_eq!(map[(4 + 1) * 3], 15, "a spot by the middle");
    assert_eq!(map[0], 0, "a corner spot");
}

#[test]
fn less_than_full_strength_moves_them_part_of_the_way() {
    let out = brush_paint(&Paint::plain(0), |_, _| 0.5, |_, _, _| Shares::look(7)).unwrap();
    assert!(close(point_shares(&out.chunks[9], 40).get((7, 0)), 0.5, 1));
}
