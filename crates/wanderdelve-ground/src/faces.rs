//! The faces the ground and caves' floors are walked as, as client/src/v2/faces.js has them: each
//! square of a grid of corner heights is two flat triangles, their creases alternating in a
//! checkerboard. A square whose column and row add up to an even number is split from its
//! northwest corner to its southeast, into a northeast triangle where fu >= fv and a southwest one
//! past it; an odd one from its northeast corner to its southwest, into a northwest triangle where
//! fu + fv <= 1 and a southeast one past it. fu and fv run 0 to 1 across the square, east and south.

/// Whether the square at column i, row j is split from its northwest corner to its southeast.
pub fn splits_down(i: i64, j: i64) -> bool {
    (i + j) & 1 == 0
}

/// The height at (fu, fv) on a square with these corners' heights, split as `down` says.
#[allow(clippy::too_many_arguments)]
pub fn face_height(nw: f64, ne: f64, sw: f64, se: f64, fu: f64, fv: f64, down: bool) -> f64 {
    if down {
        if fu >= fv {
            return nw + (ne - nw) * fu + (se - ne) * fv;
        }
        return nw + (se - sw) * fu + (sw - nw) * fv;
    }
    if fu + fv <= 1.0 {
        return nw + (ne - nw) * fu + (sw - nw) * fv;
    }
    se + (sw - se) * (1.0 - fu) + (ne - se) * (1.0 - fv)
}

/// How steep the triangle (fu, fv) is in, rise over run, on a square `width` across.
#[allow(clippy::too_many_arguments)]
pub fn face_slope(nw: f64, ne: f64, sw: f64, se: f64, fu: f64, fv: f64, width: f64, down: bool) -> f64 {
    if down && fu >= fv {
        (ne - nw).hypot(se - ne) / width
    } else if down {
        (se - sw).hypot(sw - nw) / width
    } else if fu + fv <= 1.0 {
        (ne - nw).hypot(sw - nw) / width
    } else {
        (se - sw).hypot(se - ne) / width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As client/src/v2/faces.test.js has them: a square with its northeast corner raised 4 ft,
    /// split either way.
    #[test]
    fn faces_split_either_way() {
        assert!(splits_down(0, 0) && !splits_down(1, 0) && !splits_down(-1, 0) && splits_down(-1, -1));
        let s2 = 2f64.sqrt();
        for (fu, fv, down, height, slope) in [
            (0.5, 0.5, false, 2.0, 1.0),
            (0.9, 0.9, false, 0.4, 1.0),
            (0.75, 0.25, true, 2.0, s2),
            (0.25, 0.75, true, 0.0, 0.0),
            (0.5, 0.5, true, 0.0, s2),
        ] {
            assert!((face_height(0.0, 4.0, 0.0, 0.0, fu, fv, down) - height).abs() < 1e-9);
            assert!((face_slope(0.0, 4.0, 0.0, 0.0, fu, fv, 4.0, down) - slope).abs() < 1e-9);
        }
    }
}
