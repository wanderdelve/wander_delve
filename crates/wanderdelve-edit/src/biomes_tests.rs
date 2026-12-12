use std::collections::HashMap;

use super::biomes::*;

/// Plate (0, 0)'s 64 x 64 squares: code 0 with a block of 3, a strip of 50 with narrow borders,
/// and a disc of 6; every other square 0. The old browser editor's `v2/seedMap.js` gave
/// `biomes_reference.txt` for this layout, with these numbers as its biome indices.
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
    for line in include_str!("biomes_reference.txt").lines() {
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
