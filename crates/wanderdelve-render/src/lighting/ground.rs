//! Placed lights on the ground, as the old client's `lighting/lighting.js` adds them (addGround):
//! each tile keeps, at each of its 65 by 65 corners, how much light reaches it in each channel,
//! from each light that sees the corner, by how far off it is and how squarely the ground there
//! faces it. A corner on a tile's edge belongs to both tiles. Faces take light the same way
//! (faceAdds), but for how they face.

use std::collections::HashMap;

use wanderdelve_ground::{CELL_FT, TILE_FT};

use super::channels::CHANNELS;
use super::records::{FaceRecord, GroundRecord, Spot, falloff};

/// A tile's spots a side, less its last corner, and its corners a side.
pub const TILE_SPOTS: i64 = (TILE_FT / CELL_FT) as i64;
pub const TILE_CORNERS: usize = TILE_SPOTS as usize + 1;
/// A stored 1 means this much light, so lights can overlap.
pub const STORED_SCALE: f64 = 2.0;

/// Each lit tile's light, by (tx, tz): CHANNELS amounts a corner, row by row.
pub type TileLight = HashMap<(i64, i64), Vec<f32>>;

/// A light, as the ground takes it: where, how far it reaches, how bright, and its channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shining {
    pub at: [f64; 3],
    pub radius: f64,
    pub strength: f64,
    pub channel: usize,
}

/// The tiles a ground corner (gi, gj) belongs to: its own, (tx, tz), and the ones before when
/// it's on their far edge.
fn corner_tiles(gi: i64, gj: i64, tx: i64, tz: i64) -> Vec<(i64, i64)> {
    let mut out = vec![(tx, tz)];
    let on_x = gi - tx * TILE_SPOTS == 0;
    let on_z = gj - tz * TILE_SPOTS == 0;
    if on_x {
        out.push((tx - 1, tz));
    }
    if on_z {
        out.push((tx, tz - 1));
    }
    if on_x && on_z {
        out.push((tx - 1, tz - 1));
    }
    out
}

/// Adds what `light` sheds on the ground spots its record sees to `tiles`, the ground's height at
/// (x, z) given by `height_at`.
pub fn add_ground(
    light: Shining,
    record: &GroundRecord,
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    tiles: &mut TileLight,
) {
    let [lx, ly, lz] = light.at;
    for j in 0..record.h {
        for i in 0..record.w {
            if record.spots[j * record.w + i] != Spot::Seen {
                continue;
            }
            let (gi, gj) = (record.i0 + i as i64, record.j0 + j as i64);
            let (x, z) = (gi as f64 * CELL_FT, gj as f64 * CELL_FT);
            let Some(y) = height_at(x, z) else { continue };
            let d = ((x - lx).powi(2) + (y - ly).powi(2) + (z - lz).powi(2)).sqrt();
            // The ground's slope, from the heights a cell either way.
            let h = |x: f64, z: f64| height_at(x, z).unwrap_or(y);
            let (dx, dz) = (
                h(x + CELL_FT, z) - h(x - CELL_FT, z),
                h(x, z + CELL_FT) - h(x, z - CELL_FT),
            );
            let n = [-dx, 2.0 * CELL_FT, -dz];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let facing = (n[0] * (lx - x) + n[1] * (ly - y) + n[2] * (lz - z))
                / (length * if d == 0.0 { 1.0 } else { d });
            let value =
                falloff(d, light.radius) * light.strength * ((facing + 0.4) / 1.4).max(0.0) / STORED_SCALE;
            let (tx, tz) = (gi.div_euclid(TILE_SPOTS), gj.div_euclid(TILE_SPOTS));
            for (ax, az) in corner_tiles(gi, gj, tx, tz) {
                let values = tiles
                    .entry((ax, az))
                    .or_insert_with(|| vec![0.0; TILE_CORNERS * TILE_CORNERS * CHANNELS]);
                let k = ((gj - az * TILE_SPOTS) as usize * TILE_CORNERS + (gi - ax * TILE_SPOTS) as usize)
                    * CHANNELS
                    + light.channel;
                values[k] = (f64::from(values[k]) + value) as f32;
            }
        }
    }
}

/// A stored amount as the byte the shaders read.
pub fn byte(v: f32) -> u8 {
    (f64::from(v) * 255.0 + 0.5).floor().min(255.0) as u8
}

/// What a light at `at`, reaching `radius` with `strength`, adds to each spot of a face it sees,
/// before its channel: each spot's index and how much, by how far off it is and how squarely the
/// face there faces it.
pub fn face_adds(at: [f64; 3], radius: f64, strength: f64, face: &FaceRecord) -> Vec<(usize, f32)> {
    let f = &face.face;
    let mut out = Vec::new();
    for j in 0..f.nv {
        for i in 0..f.nu {
            if face.spots[j * f.nu + i] != Spot::Seen {
                continue;
            }
            let p = f.at(i, j);
            let to: [f64; 3] = std::array::from_fn(|k| at[k] - p[k]);
            let d = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            let d = if d == 0.0 { 1.0 } else { d };
            let n = f.normal(i);
            let facing = ((n[0] * to[0] + n[1] * to[1] + n[2] * to[2]) / d).max(0.0);
            let value = falloff(d, radius) * strength * (0.3 + 0.7 * facing) / STORED_SCALE;
            out.push((j * f.nu + i, value as f32));
        }
    }
    out
}
