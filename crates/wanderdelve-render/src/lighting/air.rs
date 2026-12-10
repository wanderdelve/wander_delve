//! The placed lights' light in the air, for what stands on the ground: objects and trees, and
//! later characters. The old client cast a line from each lit instance's bottom and top to each
//! light near it; here the lights are worked out at AIR_FT over each ground corner near them, as
//! the ground's are, and what stands there takes the light at its height between them. Each level
//! keeps its eight channels' amounts and the way the light comes from, so a lit thing's faces
//! turned from the lights get less.

use std::collections::HashMap;

use wanderdelve_ground::CELL_FT;

use super::channels::CHANNELS;
use super::ground::{STORED_SCALE, Shining, byte};
use super::records::{AirRecord, falloff};

/// The heights over the ground the air's light is worked out at.
pub const AIR_FT: [f64; 3] = [1.0, 8.0, 24.0];
/// Layers a level takes in the window: two of four channels each, and the way the light comes.
pub const LAYERS_PER_LEVEL: usize = 3;

/// One ground corner's air light: each level's channels' amounts and its light's way, summed by
/// amount.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AirSpot {
    pub amounts: [[f32; CHANNELS]; AIR_FT.len()],
    pub ways: [[f32; 3]; AIR_FT.len()],
}

/// The air light by ground corner.
pub type AirLight = HashMap<(i64, i64), AirSpot>;

/// Adds what `light` sheds into the air it sees, by `record`, to `air`.
pub fn add_air(
    light: Shining,
    record: &AirRecord,
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    air: &mut AirLight,
) {
    for j in 0..record.h {
        for i in 0..record.w {
            let seen = &record.seen[j * record.w + i];
            if !seen.contains(&true) {
                continue;
            }
            let (gi, gj) = (record.i0 + i as i64, record.j0 + j as i64);
            let (x, z) = (gi as f64 * CELL_FT, gj as f64 * CELL_FT);
            let Some(g) = height_at(x, z) else { continue };
            let spot = air.entry((gi, gj)).or_default();
            for (k, up) in AIR_FT.iter().enumerate() {
                if !seen[k] {
                    continue;
                }
                let to = [light.at[0] - x, light.at[1] - (g + up), light.at[2] - z];
                let d = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
                let amount = falloff(d, light.radius) * light.strength / STORED_SCALE;
                spot.amounts[k][light.channel] += amount as f32;
                let d = if d == 0.0 { 1.0 } else { d };
                for a in 0..3 {
                    spot.ways[k][a] += (amount * to[a] / d) as f32;
                }
            }
        }
    }
}

/// The air light in the window from corner `at`, `side` texels a side: for each level, a layer of
/// channels 0 to 3, one of 4 to 7, and one of the way the light comes from, as 0.5 + way / 2, its
/// alpha 1 where any comes.
pub fn air_window(air: &AirLight, at: (i64, i64), side: usize) -> Vec<Vec<u8>> {
    let mut out = vec![vec![0u8; side * side * 4]; AIR_FT.len() * LAYERS_PER_LEVEL];
    for (&(gi, gj), spot) in air {
        let (wi, wj) = (gi - at.0, gj - at.1);
        if !(0..side as i64).contains(&wi) || !(0..side as i64).contains(&wj) {
            continue;
        }
        let to = (wj as usize * side + wi as usize) * 4;
        for k in 0..AIR_FT.len() {
            let layer = k * LAYERS_PER_LEVEL;
            for c in 0..CHANNELS {
                out[layer + (c >> 2)][to + (c & 3)] = byte(spot.amounts[k][c]);
            }
            let way = spot.ways[k];
            let length = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
            if length > 1e-6 {
                for a in 0..3 {
                    out[layer + 2][to + a] = ((0.5 + 0.5 * way[a] / length) * 255.0).round() as u8;
                }
                out[layer + 2][to + 3] = 255;
            }
        }
    }
    out
}
