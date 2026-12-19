//! Reading the ground before it's walked on, so no frame waits on a file: round where you'll
//! stand before you do, and further out on a thread of its own as you go.

use std::sync::{Arc, mpsc};

use wanderdelve_ground::{Ground, TILE_FT};

/// How many tiles out from yours are read before you stand on the ground, and as you go.
pub const FIRST_TILES: i64 = 1;
const AHEAD_TILES: i64 = 3;
/// How far apart the spots read in a tile are, in feet: near enough to meet every cave and
/// structure there.
const SPOT_FT: f64 = 64.0;

/// The tile (x, z) is in.
fn tile_of(x: f64, z: f64) -> (i64, i64) {
    ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64)
}

/// Reads all that standing and walking in tile (tx, tz) asks of `ground`, which keeps it.
fn read_tile(ground: &Ground, (tx, tz): (i64, i64)) {
    let spots = (TILE_FT / SPOT_FT) as i64;
    for j in 0..spots {
        for i in 0..spots {
            let x = tx as f64 * TILE_FT + (i as f64 + 0.5) * SPOT_FT;
            let z = tz as f64 * TILE_FT + (j as f64 + 0.5) * SPOT_FT;
            // What can't be read is reported by what needs it.
            let y = ground.at(x, z).map_or(0.0, |s| s.ground);
            let _ = ground.enters([x, y, z], [x + 1.0, y, z]);
            let _ = ground.cave_net(x, y, z);
        }
    }
}

/// The tiles within `out` of `middle`, nearest first.
fn tiles_round((tx, tz): (i64, i64), out: i64) -> Vec<(i64, i64)> {
    let mut tiles: Vec<(i64, i64)> = (-out..=out)
        .flat_map(|dz| (-out..=out).map(move |dx| (dx, dz)))
        .collect();
    tiles.sort_by_key(|(dx, dz)| dx * dx + dz * dz);
    tiles.into_iter().map(|(dx, dz)| (tx + dx, tz + dz)).collect()
}

/// Reads `ground` within `out` tiles of (x, z).
pub fn read_round(ground: &Ground, x: f64, z: f64, out: i64) {
    for tile in tiles_round(tile_of(x, z), out) {
        read_tile(ground, tile);
    }
}

/// The thread reading the ground ahead of you, till it's dropped.
pub struct Ahead {
    tell: mpsc::Sender<(i64, i64)>,
    told: Option<(i64, i64)>,
}

impl Ahead {
    pub fn of(ground: Arc<Ground>) -> Ahead {
        let (tell, told) = mpsc::channel();
        std::thread::Builder::new()
            .name("ground ahead".into())
            .spawn(move || read_ahead(&ground, &told))
            .expect("the thread reading ahead starts");
        Ahead { tell, told: None }
    }

    /// Tells it you're at (x, z).
    pub fn follow(&mut self, x: f64, z: f64) {
        let tile = tile_of(x, z);
        if self.told != Some(tile) {
            self.told = Some(tile);
            let _ = self.tell.send(tile);
        }
    }
}

/// Reads the tiles round each one `told`, nearest first, starting again as you go on to another.
fn read_ahead(ground: &Ground, told: &mpsc::Receiver<(i64, i64)>) {
    let mut read = std::collections::HashSet::new();
    let mut next = told.recv().ok();
    while let Some(middle) = next.take() {
        for tile in tiles_round(middle, AHEAD_TILES) {
            match told.try_iter().last() {
                Some(on) => {
                    next = Some(on);
                    break;
                }
                None if read.insert(tile) => read_tile(ground, tile),
                None => {}
            }
        }
        if next.is_none() {
            next = told.recv().ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_round_one_come_nearest_first() {
        let tiles = tiles_round((4, -2), 1);
        assert_eq!(tiles.len(), 9);
        assert_eq!(tiles[0], (4, -2));
        assert!(tiles[5..].iter().all(|(x, z)| x != &4 && z != &-2), "{tiles:?}");
    }

    #[test]
    fn a_place_is_in_the_tile_under_it_either_side_of_nought() {
        assert_eq!(tile_of(0.0, -0.5), (0, -1));
        assert_eq!(tile_of(TILE_FT, TILE_FT * 2.5), (1, 2));
    }
}
