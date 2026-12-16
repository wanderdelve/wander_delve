//! Cave mouths (client/src/v2/mouths.js): where a cave network's entrance opens
//! through the ground, a closed round of 4 ft points, each with its height. The cells it reaches are
//! cut into 4 ft squares, each split along its diagonal that meets the cell's middle, and the pieces
//! inside it are left out; the pieces' corners are on the ground's faces, but for the mouth's
//! points, which are at their heights.

use std::collections::{HashMap, HashSet};

use crate::plate::{CELL_FT, TILE_CELLS};
use crate::{MouthPieces, face_height, splits_down};

/// The ways a step goes: east, southeast, south, southwest, west, northwest, north, northeast.
pub(crate) const MOUTH_STEPS: [[i64; 2]; 8] = [
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
    [-1, -1],
    [0, -1],
    [1, -1],
];

/// A side of the 4 ft squares the cells along a mouth's edge are cut into, and how many a tile has
/// across.
pub const PIECE_FT: f64 = CELL_FT / 2.0;
pub const TILE_PIECES: i64 = TILE_CELLS as i64 * 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Mouth {
    pub net: String,
    pub entrance: String,
    pub locked: bool,
    /// 4 ft points, [si, sj], continent feet over PIECE_FT.
    pub points: Vec<[i64; 2]>,
    /// Each point's height, feet.
    pub heights: Vec<f64>,
}

/// Whether square (si, sj) is split from its northwest corner to its southeast: where it's the
/// northwest or southeast square of its cell, as its diagonal meets the cell's middle.
pub fn piece_splits_down(si: i64, sj: i64) -> bool {
    si & 1 == sj & 1
}

/// The corners of square (si, sj)'s triangle `half` (0 the one west of its diagonal, 1 east), as
/// [du, dv] from its northwest corner.
pub fn triangle_corners(si: i64, sj: i64, half: usize) -> [[i64; 2]; 3] {
    match (piece_splits_down(si, sj), half) {
        (true, 1) => [[0, 0], [1, 0], [1, 1]],
        (true, _) => [[0, 0], [0, 1], [1, 1]],
        (false, 1) => [[1, 0], [1, 1], [0, 1]],
        (false, _) => [[0, 0], [1, 0], [0, 1]],
    }
}

/// The middle of square (si, sj)'s triangle `half`, in squares.
pub fn triangle_middle(si: i64, sj: i64, half: usize) -> (f64, f64) {
    let c = triangle_corners(si, sj, half);
    (
        si as f64 + (c[0][0] + c[1][0] + c[2][0]) as f64 / 3.0,
        sj as f64 + (c[0][1] + c[1][1] + c[2][1]) as f64 / 3.0,
    )
}

/// The ground's height at continent feet (x, z) in a cell drawn in pieces, and how steep its piece
/// is there, rise over run: on the plane through its piece's corners, `corner_at(si, sj)` the height
/// at 4 ft point (si, sj).
pub fn piece_face(x: f64, z: f64, corner_at: impl Fn(i64, i64) -> f64) -> (f64, f64) {
    let (si, sj) = ((x / PIECE_FT).floor() as i64, (z / PIECE_FT).floor() as i64);
    let c = triangle_corners(si, sj, half_at(x, z));
    let (a, b) = (c[0][0] as f64, c[0][1] as f64);
    let (cc, d) = (c[1][0] as f64, c[1][1] as f64);
    let (e, f) = (c[2][0] as f64, c[2][1] as f64);
    let h0 = corner_at(si + c[0][0], sj + c[0][1]);
    let h1 = corner_at(si + c[1][0], sj + c[1][1]);
    let h2 = corner_at(si + c[2][0], sj + c[2][1]);
    let det = (cc - a) * (f - b) - (e - a) * (d - b);
    let gx = ((h1 - h0) * (f - b) - (h2 - h0) * (d - b)) / det;
    let gz = ((h2 - h0) * (cc - a) - (h1 - h0) * (e - a)) / det;
    let (u, v) = (x / PIECE_FT - si as f64, z / PIECE_FT - sj as f64);
    (h0 + gx * (u - a) + gz * (v - b), gx.hypot(gz) / PIECE_FT)
}

/// Which triangle of its square continent feet (x, z) is in: 0 west of its diagonal, 1 east.
pub fn half_at(x: f64, z: f64) -> usize {
    let (fi, fj) = (x / PIECE_FT, z / PIECE_FT);
    let (si, sj) = (fi.floor(), fj.floor());
    let (u, v) = (fi - si, fj - sj);
    let east = if piece_splits_down(si as i64, sj as i64) {
        u > v
    } else {
        u + v > 1.0
    };
    east as usize
}

impl Mouth {
    /// Whether (x, z), in squares, is inside the mouth's edge (even-odd).
    pub fn inside(&self, x: f64, z: f64) -> bool {
        let mut odd = false;
        let n = self.points.len();
        let mut j = n - 1;
        for i in 0..n {
            let (xi, zi) = (self.points[i][0] as f64, self.points[i][1] as f64);
            let (xj, zj) = (self.points[j][0] as f64, self.points[j][1] as f64);
            if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
                odd = !odd;
            }
            j = i;
        }
        odd
    }

    /// The 4 ft points round the mouth's, [si0, sj0, si1, sj1].
    pub fn bounds(&self) -> [i64; 4] {
        let p0 = self.points[0];
        self.points.iter().fold([p0[0], p0[1], p0[0], p0[1]], |b, p| {
            [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
        })
    }
}

/// The pieces of tile (tx, tz) inside `mouths`, as (4 ft square's index in the tile)*2 + half, as
/// the client's Renditions.mouthHoles has them.
pub fn holes(mouths: &[Mouth], tx: i64, tz: i64) -> HashSet<i64> {
    let mut out = HashSet::new();
    for m in mouths {
        let [i0, j0, i1, j1] = m.bounds();
        let (i0, j0) = (i0.max(tx * TILE_PIECES), j0.max(tz * TILE_PIECES));
        let (i1, j1) = (i1.min((tx + 1) * TILE_PIECES), j1.min((tz + 1) * TILE_PIECES));
        for sj in j0..j1 {
            for si in i0..i1 {
                for half in 0..2 {
                    let (u, v) = triangle_middle(si, sj, half);
                    if m.inside(u, v) {
                        out.insert(
                            ((sj - tz * TILE_PIECES) * TILE_PIECES + si - tx * TILE_PIECES) * 2 + half as i64,
                        );
                    }
                }
            }
        }
    }
    out
}

/// The cells of tile (tx, tz) that `mouths` reach, drawn in pieces, as j*TILE_CELLS + i: those with
/// a piece in `inside` and those with a mouth's point on them; and the heights the mouths' points
/// put the pieces' corners at, by the 4 ft point's index in the tile, (TILE_PIECES + 1) a side, as
/// the client's Renditions.mouthCut has them.
pub fn cut(mouths: &[Mouth], tx: i64, tz: i64, inside: &HashSet<i64>) -> (HashSet<i64>, HashMap<i64, f64>) {
    let cells_a_side = TILE_CELLS as i64;
    let mut cells = HashSet::new();
    let mut rim = HashMap::new();
    for &k in inside {
        let s = k / 2;
        cells.insert((s / TILE_PIECES / 2) * cells_a_side + (s % TILE_PIECES) / 2);
    }
    let side = TILE_PIECES + 1;
    for m in mouths {
        for (n, p) in m.points.iter().enumerate() {
            let (i, j) = (p[0] - tx * TILE_PIECES, p[1] - tz * TILE_PIECES);
            if i >= 0 && j >= 0 && i < side && j < side {
                rim.insert(j * side + i, m.heights[n]);
            }
            for ci in [(i - 1).div_euclid(2), i.div_euclid(2)] {
                for cj in [(j - 1).div_euclid(2), j.div_euclid(2)] {
                    if ci >= 0 && cj >= 0 && ci < cells_a_side && cj < cells_a_side {
                        cells.insert(cj * cells_a_side + ci);
                    }
                }
            }
        }
    }
    (cells, rim)
}

/// The height of 4 ft point (pi, pj) of a tile, counted from its northwest corner, in a cell a
/// mouth reaches: its height in `rim` (`cut`) where it has one, else on the cell's face, whose
/// corners' heights `corner` gives.
pub fn piece_height(rim: &HashMap<i64, f64>, corner: &impl Fn(usize, usize) -> f64, pi: i64, pj: i64) -> f64 {
    if let Some(&r) = rim.get(&(pj * (TILE_PIECES + 1) + pi)) {
        return r;
    }
    let last = TILE_CELLS as i64 - 1;
    let (ci, cj) = (last.min(pi / 2), last.min(pj / 2));
    let (cu, cv) = (ci as usize, cj as usize);
    face_height(
        corner(cu, cv),
        corner(cu + 1, cv),
        corner(cu, cv + 1),
        corner(cu + 1, cv + 1),
        pi as f64 / 2.0 - ci as f64,
        pj as f64 / 2.0 - cj as f64,
        splits_down(ci, cj),
    )
}

/// What's drawn in place of a tile's `cells` that mouths reach, leaving out the pieces in `holes`
/// (`cut` and `holes` give them, and `rim`); None where no mouth reaches any. `corner` gives the
/// tile's cell corners' heights.
pub fn pieces(
    cells: &HashSet<i64>,
    holes: &HashSet<i64>,
    rim: &HashMap<i64, f64>,
    corner: impl Fn(usize, usize) -> f64,
) -> Option<MouthPieces> {
    if cells.is_empty() {
        return None;
    }
    let mut cells: Vec<usize> = cells.iter().map(|&c| c as usize).collect();
    cells.sort_unstable();
    let mut corners = Vec::new();
    for &c in &cells {
        let (ci, cj) = ((c % TILE_CELLS) as i64, (c / TILE_CELLS) as i64);
        for pj in 2 * cj..2 * cj + 2 {
            for pi in 2 * ci..2 * ci + 2 {
                for half in 0..2 {
                    if holes.contains(&((pj * TILE_PIECES + pi) * 2 + half as i64)) {
                        continue;
                    }
                    for [du, dv] in triangle_corners(pi, pj, half) {
                        let (qi, qj) = (pi + du, pj + dv);
                        corners.push([
                            (qi as f64 * PIECE_FT) as f32,
                            piece_height(rim, &corner, qi, qj) as f32,
                            (qj as f64 * PIECE_FT) as f32,
                        ]);
                    }
                }
            }
        }
    }
    Some(MouthPieces { cells, corners })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mouth starting at 4 ft point `start`, a step each of `ways` round (`MOUTH_STEPS`, the
    /// last back to `start`), its points' heights rising a quarter foot each from `first`.
    fn mouth(start: [i64; 2], ways: &[usize], first: f64) -> Mouth {
        let mut points = vec![start];
        for &way in &ways[..ways.len() - 1] {
            let last = points[points.len() - 1];
            points.push([last[0] + MOUTH_STEPS[way][0], last[1] + MOUTH_STEPS[way][1]]);
        }
        let heights = (0..points.len()).map(|k| first + k as f64 / 4.0).collect();
        Mouth {
            net: "hollow".into(),
            entrance: "e1".into(),
            locked: false,
            points,
            heights,
        }
    }

    /// The square, diamond and offset mouths client/src/v2/mouths.test.js has, and the square
    /// across a tile's edge.
    fn square() -> Mouth {
        mouth([20, 20], &[0, 0, 0, 0, 2, 2, 2, 2, 4, 4, 4, 4, 6, 6, 6, 6], 40.0)
    }
    fn diamond() -> Mouth {
        mouth([20, 20], &[1, 1, 3, 3, 5, 5, 7, 7], -12.0)
    }
    fn offset() -> Mouth {
        mouth([22, 20], &[1, 1, 3, 3, 5, 5, 7, 7], 0.0)
    }
    fn across() -> Mouth {
        mouth([126, 20], &[0, 0, 0, 0, 2, 2, 2, 2, 4, 4, 4, 4, 6, 6, 6, 6], 40.0)
    }

    #[test]
    fn mouths_hole_the_pieces_inside_them() {
        let square = square();
        assert_eq!(square.points.len(), 16);
        assert_eq!(square.points[5], [24, 21]);
        assert_eq!((square.heights[0], square.heights[5]), (40.0, 41.25));
        let diamond = diamond();
        assert_eq!(holes(std::slice::from_ref(&square), 0, 0).len(), 32);
        let got = holes(std::slice::from_ref(&diamond), 0, 0);
        assert_eq!(got.len(), 16);
        for k in [
            (21 * 128 + 18) * 2 + 1,
            (20 * 128 + 19) * 2 + 1,
            (21 * 128 + 19) * 2,
            (21 * 128 + 19) * 2 + 1,
        ] {
            assert!(got.contains(&k), "piece {k}");
        }
        assert_eq!(holes(&[offset()], 0, 0).len(), 16);
        assert_eq!(
            [
                half_at(81.0, 83.0),
                half_at(83.0, 81.0),
                half_at(85.0, 81.0),
                half_at(87.0, 83.0)
            ],
            [0, 1, 0, 1]
        );
        let across = across();
        let a = std::slice::from_ref(&across);
        assert_eq!((holes(a, 0, 0).len(), holes(a, 1, 0).len()), (16, 16));
    }

    #[test]
    fn mouth_cut() {
        let square = square();
        let s = std::slice::from_ref(&square);
        let (cells, rim) = cut(s, 0, 0, &holes(s, 0, 0));
        assert_eq!(cells.len(), 16);
        assert!(
            cells.contains(&(9 * 64 + 9))
                && cells.contains(&(12 * 64 + 12))
                && !cells.contains(&(13 * 64 + 12))
        );
        assert_eq!(rim.len(), 16);
        assert_eq!(rim[&(21 * (TILE_PIECES + 1) + 24)], 41.25);
        let across = across();
        let a = std::slice::from_ref(&across);
        assert_eq!(cut(a, 0, 0, &holes(a, 0, 0)).0.len(), 8);
    }

    #[test]
    fn piece_face_stands_on_its_plane() {
        let plane = |si: i64, sj: i64| (2 * si - 3 * sj) as f64;
        for [x, z] in [
            [81.0, 83.0],
            [83.0, 81.0],
            [85.0, 81.0],
            [87.0, 87.0],
            [80.0, 80.0],
        ] {
            let (h, s) = piece_face(x, z, plane);
            assert!((h - (2.0 * x - 3.0 * z) / 4.0).abs() < 1e-9 && (s - 2f64.hypot(3.0) / 4.0).abs() < 1e-9);
        }
        let raised = |si: i64, sj: i64| if si == 21 && sj == 20 { 4.0 } else { 0.0 };
        for (x, z, want) in [(84.0, 80.0, 4.0), (81.0, 81.0, 0.0), (83.0, 81.0, 2.0)] {
            assert!((piece_face(x, z, raised).0 - want).abs() < 1e-9, "at {x}, {z}");
        }
    }
}
