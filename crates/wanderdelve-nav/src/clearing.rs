//! Finding somewhere clear to put someone near a place they're sent to.

use crate::{NavGround, reaches, standing_on};

/// How much nearer the middle each place that's tried is, in feet, and how many ways round it.
const NEARER_FT: f64 = 0.5;
const WAYS_ROUND: i32 = 16;

/// Where one who'd be put at `want`, by something standing at `middle`, can stand on `g`: there, or
/// else as near there toward `middle` as it can walk to from `nearest` ft out and back, or else the
/// same on another side of it, never nearer than `nearest`. None where there's nowhere. A Linkstone
/// puts those who arrive round it so, and a ladder those who climb it at each end.
pub fn clear_place(g: &dyn NavGround, middle: [f64; 3], want: [f64; 3], nearest: f64) -> Option<[f64; 3]> {
    let (dx, dz) = (want[0] - middle[0], want[2] - middle[2]);
    let (far, way) = (dx.hypot(dz).max(nearest), dx.atan2(dz));
    let spot = |way: f64, far: f64| -> Option<[f64; 3]> {
        let (x, z) = (middle[0] + far * way.sin(), middle[2] + far * way.cos());
        let s = g.at(x, z).ok()??;
        Some([x, standing_on(g, &s, middle[1]), z])
    };
    for n in 0..WAYS_ROUND {
        // This way, then a little to each side in turn, round to the far side.
        let side = f64::from((n + 1) / 2) * if n % 2 == 0 { 1.0 } else { -1.0 };
        let way = way + side * std::f64::consts::TAU / f64::from(WAYS_ROUND);
        // It's told from a wall by a step out from there being clear.
        let Some((near, out)) = spot(way, nearest).zip(spot(way, nearest + NEARER_FT)) else {
            continue;
        };
        if !reaches(g, near, out) || !reaches(g, out, near) {
            continue;
        }
        let mut at = far;
        while at > nearest {
            if let Some(p) = spot(way, at)
                && reaches(g, near, p)
                && reaches(g, p, near)
            {
                return Some(p);
            }
            at -= NEARER_FT;
        }
        return Some(near);
    }
    None
}

/// Where ladder `l` puts one who climbs it to its top, or down to its foot: on the ground nearest
/// its spot there that's within a walker's reach of that end's height, up or down. None where
/// there's nowhere, as at the top of one standing in the open.
pub fn ladder_landing(
    g: &dyn NavGround,
    l: &wanderdelve_ground::ladders::Ladder,
    top: bool,
) -> Option<[f64; 3]> {
    let (middle, spot) = if top {
        (l.top, l.top_spot)
    } else {
        (l.foot, l.foot_spot)
    };
    let found = clear_place(g, middle, spot, wanderdelve_ground::ladders::LADDER_CLEAR_FT)?;
    ((found[1] - middle[1]).abs() <= crate::MOVE_STAND_FT).then_some(found)
}
