use std::collections::HashMap;

use super::biomes::*;

/// Plate (0, 0)'s 64 x 64 squares: code 0 with a block of 3, a strip of 50 with narrow borders,
/// and a disc of 6; every other square 0. The old browser editor's `v2/seedMap.js` gave
/// `biomes/reference.txt` for this layout, with these numbers as its biome indices.
fn layout(sx: i64, sz: i64) -> u16 {
    if !(0..64).contains(&sx) || !(0..64).contains(&sz) {
        return 0;
    }
    if (sx - 20).pow(2) + (sz - 48).pow(2) < 64 {
        6
    } else if (40..43).contains(&sx) {
        50
    } else if (10..30).contains(&sx) && (10..30).contains(&sz) {
        3
    } else {
        0
    }
}

fn map() -> SeedMap<fn(i64, i64) -> u16> {
    // Sandy beach's borders are 40 ft; codes 48 to 63 are its terrains here.
    SeedMap::new(layout as fn(i64, i64) -> u16, HashMap::from([(48, 40.0)]))
}

fn runs(cells: &[u16]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let n = cells[i..].iter().take_while(|&&c| c == cells[i]).count();
        out.push(format!("{}x{n}", cells[i]));
        i += n;
    }
    out.join(",")
}

#[test]
fn cells_come_out_as_the_old_editor_worked_them_out() {
    let map = map();
    let mut tiles = 0;
    for line in include_str!("biomes/reference.txt").lines() {
        let words: Vec<&str> = line.split(' ').collect();
        if words[0] == "at" {
            let (x, z): (f64, f64) = (words[1].parse().unwrap(), words[2].parse().unwrap());
            assert_eq!(map.at(x, z).to_string(), words[3], "at {x}, {z}");
        } else {
            let (tx, tz): (i64, i64) = (words[0].parse().unwrap(), words[1].parse().unwrap());
            assert_eq!(runs(&map.tile(tx, tz)), words[2], "tile {tx}, {tz}");
            tiles += 1;
        }
    }
    assert_eq!(tiles, 8);
}

#[test]
fn a_tile_keeps_its_four_commonest_biomes() {
    // Five biomes in stripes, the narrowest, biome 4's, taken over by its neighbours.
    let side = 10;
    let mut cells: Vec<u16> = (0..side * side)
        .map(|k| match k % side {
            0..=1 => 0,
            2..=3 => 16,
            4 => 64,
            5..=6 => 32,
            _ => 48 + 1,
        })
        .collect();
    limit_biomes(&mut cells, side);
    assert!(!cells.contains(&64));
    assert_eq!(cells[4], 16, "the stripe west of it spreads first, being earlier");
    assert_eq!(
        cells[9], 49,
        "sub-biomes count with their biome and keep their code"
    );
}

#[test]
fn a_tile_with_four_biomes_is_left_alone() {
    let mut cells = vec![0, 16, 32, 48];
    limit_biomes(&mut cells, 2);
    assert_eq!(cells, [0, 16, 32, 48]);
}

mod kinds {
    use wanderdelve_source::grid::Water;
    use wanderdelve_source::land::{Chunk, Ground};

    use crate::biomes::kinds::{Kind, sort};

    /// One chunk of ground, 4,096 ft a side, its corners' heights in feet by `h`.
    fn ground(h: impl Fn(f64, f64) -> f64) -> Ground {
        let mut g = Ground::default();
        g.insert(0, 0, Chunk::flat(0));
        for gz in 0..=512 {
            for gx in 0..=512 {
                g.set_height(gx, gz, (h(gx as f64 * 8.0, gz as f64 * 8.0) * 4.0).round() as i32);
            }
        }
        g
    }

    /// The kind of the square at (x, z) ft.
    fn kind(kinds: &[Kind], x: f64, z: f64) -> Kind {
        kinds[(z / 64.0) as usize * 64 + (x / 64.0) as usize]
    }

    /// Ground falling gently west, at 100 ft over the middle.
    fn gentle(x: f64) -> f64 {
        50.0 + x * 0.025
    }

    #[test]
    fn gentle_ground_is_flat() {
        let kinds = sort(&ground(|x, _| gentle(x)), (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 2000.0, 2000.0), Kind::Flat);
    }

    #[test]
    fn a_steep_bank_is_steep() {
        // A bank at 45° between x 1,800 and 2,200 ft.
        let g = ground(|x, _| gentle(x) + (x - 1800.0).clamp(0.0, 400.0));
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 2000.0, 2000.0), Kind::Steep);
        assert_eq!(kind(&kinds, 1500.0, 2000.0), Kind::Flat);
    }

    #[test]
    fn a_hollow_and_still_waters_banks_are_wet() {
        // A hollow 20 ft deep, 300 ft across.
        let g = ground(|x, z| gentle(x) - (20.0 - (x - 2000.0).hypot(z - 1000.0) / 7.5).max(0.0));
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 2000.0, 1000.0), Kind::Wet);
        assert_eq!(kind(&kinds, 2000.0, 3000.0), Kind::Flat);
        let mut g = ground(|x, _| gentle(x));
        g.set_water(
            31,
            46,
            Water {
                kind: 3,
                level: 400,
                wet: 1,
            },
        );
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kinds[46 * 64 + 32], Kind::Wet);
        assert_eq!(kinds[46 * 64 + 34], Kind::Flat);
    }

    #[test]
    fn ground_low_by_the_sea_is_a_shore() {
        // Sea over the westmost squares, the ground rising 1 ft in 20 from it.
        let mut g = ground(|x, _| (x - 256.0) / 20.0);
        for sz in 0..64 {
            for sx in 0..4 {
                g.set_water(
                    sx,
                    sz,
                    Water {
                        kind: 1,
                        level: 0,
                        wet: u64::MAX,
                    },
                );
            }
        }
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 300.0, 2000.0), Kind::Shore);
        assert_eq!(kind(&kinds, 700.0, 2000.0), Kind::Flat, "too far from the sea");
    }

    #[test]
    fn ground_far_over_the_floor_round_it_is_high() {
        // A plateau 1,000 ft up over the east half, reached by a gentle ramp.
        let g = ground(|x, _| gentle(x) + ((x - 1000.0) * 0.5).clamp(0.0, 1000.0));
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 3500.0, 2000.0), Kind::High);
        assert_eq!(kind(&kinds, 500.0, 2000.0), Kind::Flat);
    }
}
