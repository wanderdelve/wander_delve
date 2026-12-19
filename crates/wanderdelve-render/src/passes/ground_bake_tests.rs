use super::*;

#[test]
fn every_image_reaches_as_far_round_the_camera_as_the_shader_takes_it_to() {
    for (x, z) in [(0.0, 0.0), (7.9, 8.1), (-1234.5, 99.9), (20000.3, -15999.0)] {
        let blocks: HashSet<Block> = wanted(x, z, f32::INFINITY).into_iter().collect();
        assert_eq!(blocks.len(), LEVELS * 64);
        for level in 0..LEVELS {
            let ft = BLOCK_FT * (1 << level) as f32;
            let reach = 55.75 * (1 << level) as f32;
            for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0)] {
                let at = [x + dx * reach, z + dz * reach].map(|v| (v / ft).floor() as i64);
                let block = Block {
                    level,
                    at: (at[0], at[1]),
                };
                assert!(blocks.contains(&block), "level {level} from {x}, {z}");
            }
        }
    }
    const { assert!(REACH_FT == 896.0) };
}

#[test]
fn the_coarsest_comes_first_and_each_images_nearest_first() {
    let blocks = wanted(100.0, 100.0, 600.0);
    assert_eq!(blocks[0].level, LEVELS - 1);
    assert_eq!(blocks[0].off(100.0, 100.0), 0.0);
    for pair in blocks.windows(2) {
        assert!(pair[0].level >= pair[1].level);
        if pair[0].level == pair[1].level {
            assert!(pair[0].off(100.0, 100.0) <= pair[1].off(100.0, 100.0));
        }
    }
    assert!(blocks.iter().all(|block| block.off(100.0, 100.0) < 600.0));
}

#[test]
fn a_block_knows_its_tile_and_place_either_side_of_the_worlds_middle() {
    let block = Block {
        level: 1,
        at: (-1, 17),
    };
    assert_eq!(block.tile(), (-1, 1));
    assert_eq!(block.local(), [480.0, 32.0]);
    assert_eq!(block.place(), (7, 1));
}

#[test]
fn moving_on_draws_only_what_comes_into_the_images() {
    let mut held = Held::default();
    let first = wanted(8.0, 8.0, f32::INFINITY);
    let todo = held.keep(&first, |_| true);
    assert_eq!(todo, first);
    held.blocks.extend(todo);
    assert!(held.keep(&first, |_| true).is_empty());
    let on = wanted(24.0, 8.0, f32::INFINITY);
    let todo = held.keep(&on, |_| true);
    assert_eq!(todo.iter().filter(|block| block.level == 0).count(), 8);
    assert!(todo.len() <= 16, "{}", todo.len());
    // Nothing's held twice over in one place.
    held.blocks.extend(todo);
    let bits: u32 = held.bits().iter().flatten().map(|b| b.count_ones()).sum();
    assert_eq!(bits as usize, held.blocks.len());
    assert_eq!(bits as usize, LEVELS * 64);
}

#[test]
fn a_tile_waits_till_its_read_and_is_drawn_again_when_it_changes() {
    let mut held = Held::default();
    let blocks = wanted(0.0, 0.0, f32::INFINITY);
    let todo = held.keep(&blocks, |tile| tile == (0, 0));
    assert!(!todo.is_empty() && todo.iter().all(|block| block.tile() == (0, 0)));
    held.blocks.extend(todo.iter().copied());
    assert!(held.keep(&blocks, |tile| tile == (0, 0)).is_empty());
    held.forget((-1, 0));
    assert!(held.keep(&blocks, |tile| tile == (0, 0)).is_empty());
    held.forget((0, 0));
    assert_eq!(held.keep(&blocks, |tile| tile == (0, 0)), todo);
}

#[test]
fn a_frame_in_play_draws_a_few_blocks_and_a_picture_all_of_them() {
    let blocks = wanted(0.0, 0.0, f32::INFINITY);
    assert_eq!(how_many(&blocks, true), blocks.len());
    assert_eq!(how_many(&blocks, false), AT_FIRST);
    assert_eq!(how_many(&blocks[64..], false), A_FRAME);
    assert_eq!(how_many(&blocks[..1], false), 1);
    assert_eq!(how_many(&[], false), 0);
}
