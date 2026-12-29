//! The mask cave themes' veins are drawn from (passes/caves.wgsl): how far each point of a tile is
//! from the nearest edge between two cells of a cellular noise, as real veins fill the cracks
//! between blocks of rock. Worked out once here, as cellular noise costs too much in a phone's
//! shader. It tiles, so the shader can lay it from above and both sides as it does textures.
//!
//! Two layers, one a channel: coarse cells for a theme's main veins, and finer ones, set off from
//! them, for the thin veins branching between.

/// How many pixels the mask has on a side.
pub const VEIN_PX: usize = 256;

/// How many cells each layer has on a side.
const CELLS: [usize; 2] = [6, 15];

/// How far from an edge, as a share of a cell, is the most a pixel records: past it, all the same.
const REACH: f32 = 0.5;

/// A small, fixed hash: the same for the same numbers on every machine.
fn hash(x: usize, y: usize, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed;
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// One layer: each pixel's distance to the nearest edge between cells (the second-nearest cell's
/// point less the nearest's), as a share of a cell, over `REACH`, 0 to 1.
fn layer(cells: usize, seed: u32) -> Vec<f32> {
    let point = |cx: usize, cy: usize| {
        let (x, y) = (cx % cells, cy % cells);
        [
            0.1 + 0.8 * hash(x, y, seed),
            0.1 + 0.8 * hash(x, y, seed ^ 0x9e37_79b9),
        ]
    };
    let mut out = Vec::with_capacity(VEIN_PX * VEIN_PX);
    for py in 0..VEIN_PX {
        for px in 0..VEIN_PX {
            let u = (px as f32 + 0.5) / VEIN_PX as f32 * cells as f32;
            let v = (py as f32 + 0.5) / VEIN_PX as f32 * cells as f32;
            let (cu, cv) = (u.floor() as isize, v.floor() as isize);
            let wrap = |c: isize| c.rem_euclid(cells as isize) as usize;
            let mut points = Vec::with_capacity(25);
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let (cx, cy) = (cu + dx, cv + dy);
                    let [ox, oy] = point(wrap(cx), wrap(cy));
                    points.push([cx as f32 + ox, cy as f32 + oy]);
                }
            }
            // The nearest point, then the nearest of the edges between it and each other point,
            // measured across the edge.
            let gap = |p: &[f32; 2]| (p[0] - u).hypot(p[1] - v);
            let a = *points
                .iter()
                .min_by(|p, q| gap(p).total_cmp(&gap(q)))
                .expect("there are points");
            let mut edge = f32::INFINITY;
            for b in points.iter().filter(|b| **b != a) {
                let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let across = [b[0] - a[0], b[1] - a[1]];
                let length = across[0].hypot(across[1]).max(1e-6);
                edge = edge.min(((mid[0] - u) * across[0] + (mid[1] - v) * across[1]) / length);
            }
            out.push((edge.max(0.0) / REACH).min(1.0));
        }
    }
    out
}

/// The mask, RGBA8, a pixel a row at a time: coarse veins' distance in red and fine ones' in
/// green, 0 on a vein.
pub fn vein_mask() -> Vec<u8> {
    let coarse = layer(CELLS[0], 0x1234_5678);
    let fine = layer(CELLS[1], 0x0bad_f00d);
    coarse
        .iter()
        .zip(&fine)
        .flat_map(|(c, f)| [(c * 255.0).round() as u8, (f * 255.0).round() as u8, 0, 255])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_is_mostly_rock_crossed_by_thin_veins_and_tiles() {
        let mask = vein_mask();
        assert_eq!(mask.len(), VEIN_PX * VEIN_PX * 4);
        for channel in 0..2 {
            let at = |x: usize, y: usize| mask[(y * VEIN_PX + x) * 4 + channel];
            let on = (0..VEIN_PX * VEIN_PX)
                .filter(|i| at(i % VEIN_PX, i / VEIN_PX) < 20)
                .count();
            let share = on as f64 / (VEIN_PX * VEIN_PX) as f64;
            assert!(
                (0.02..0.25).contains(&share),
                "channel {channel}: {share} on veins"
            );
            // Its edges meet: each row's ends and each column's are close.
            let mut worst = 0;
            for k in 0..VEIN_PX {
                worst = worst
                    .max(at(0, k).abs_diff(at(VEIN_PX - 1, k)))
                    .max(at(k, 0).abs_diff(at(k, VEIN_PX - 1)));
            }
            assert!(worst < 40, "channel {channel}: edges differ by {worst}");
        }
        assert_eq!(vein_mask(), mask, "the same every time");
    }
}
