//! Moves along the ground: how far along a straight line a walker gets, as a forced move or a step
//! of a path search does. It stops at the edge of the land, at the foot of anything too steep to
//! walk up and at the side of what's in the way; it swims in deep water, and strides across dips
//! narrower than its stride. A port of the Go server's moves.go, the part pathing shares.

use wanderdelve_ground::{MOB_STEP_FT, Sample};

use crate::ground::{NavGround, Wrap};
use crate::pathing::{PATH_LOOK_FT, climb_of, climbs_as_mob, stride_of};

/// How often a move looks for what's in the way, and back for a lip.
pub const MOVE_STEP_FT: f64 = 1.0;
/// How far above its feet a move can find something to stand on.
pub const MOVE_STAND_FT: f64 = 4.0;
/// How much further than its step up a mob's move finds something to stand on.
pub const MOB_STAND_OVER_FT: f64 = 0.5;
/// How far below both sides the ground between has to go to count as a dip a walker steps across.
pub const DIP_FT: f64 = 1.0;
/// How much higher than the slope it can walk the ground can rise, once, for a walker to step up
/// it.
pub const RISER_FT: f64 = 2.5;

/// Running speed, feet a second, as client/src/play/walker.js moves characters.
pub const RUN_FT: f64 = 21.0;
/// Swimming speed.
pub const SWIM_FT: f64 = 14.2;
/// Feet up or down a foot across, walking up or down the steepest ground a character walks.
pub const SLOPE_RISE: f64 = 1.5;

/// The distance across the ground from a to b, as Go's math.Hypot works it out.
pub fn horizontal(a: [f64; 3], b: [f64; 3]) -> f64 {
    hypot(b[0] - a[0], b[2] - a[2])
}

/// The distance from a to b.
pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    hypot(hypot(a[0] - b[0], a[2] - b[2]), a[1] - b[1])
}

/// Go's math.Hypot, to the bit, so lengths come out as the Go server has them.
pub(crate) fn hypot(p: f64, q: f64) -> f64 {
    let (mut p, mut q) = (p.abs(), q.abs());
    if p.is_infinite() || q.is_infinite() {
        return f64::INFINITY;
    }
    if p.is_nan() || q.is_nan() {
        return f64::NAN;
    }
    if p < q {
        (p, q) = (q, p);
    }
    if p == 0.0 {
        return 0.0;
    }
    q /= p;
    p * (1.0 + q * q).sqrt()
}

/// How far along the straight line from a to b a move gets: to the edge of the land, and unless it
/// flies, to the foot of anything too steep to walk up or the side of a slab. The end is on
/// whatever's there to stand on.
pub fn stopping_at(g: &dyn NavGround, a: [f64; 3], b: [f64; 3], flies: bool) -> [f64; 3] {
    step_along(g, a, b, flies, PATH_LOOK_FT, MOVE_STEP_FT).0
}

/// stopping_at looking at the ground every `step_ft` and for what's in the way every `block_ft`,
/// and whether it got to b.
pub fn step_along(
    g: &dyn NavGround,
    a: [f64; 3],
    b: [f64; 3],
    flies: bool,
    step_ft: f64,
    block_ft: f64,
) -> ([f64; 3], bool) {
    let (end, ok, _) = wading(g, a, b, flies, step_ft, block_ft);
    (end, ok)
}

/// step_along, and how far of the way it swims.
pub(crate) fn wading(
    g: &dyn NavGround,
    a: [f64; 3],
    b: [f64; 3],
    flies: bool,
    step_ft: f64,
    block_ft: f64,
) -> ([f64; 3], bool, f64) {
    let mut wet = 0.0;
    let gap = horizontal(a, b);
    let steps = ((gap / step_ft).ceil() as i64).max(1);
    let (mut at, mut checked) = (a, a);
    // How far it has climbed over the slope, the way to a counted in once it first climbs, as most
    // lines never do, less what it has made up for since a by walking less steeply.
    let (mut climb, mut made_up, mut climbed) = (0.0, 0.0, flies);
    let (slope, riser) = climb_of(g);
    for i in 1..=steps {
        let u = i as f64 / steps as f64;
        let (x, z) = (a[0] + (b[0] - a[0]) * u, a[2] + (b[2] - a[2]) * u);
        let s = match g.at(x, z) {
            Ok(Some(s)) => s,
            Ok(None) => return (at, false, wet),
            Err(e) => {
                ground_error(&e.to_string());
                return (at, false, wet);
            }
        };
        let mut feet = at[1];
        if flies {
            feet = a[1].max(b[1]);
        }
        let mut next = [x, standing_on(g, &s, feet), z];
        // In deep water it swims, from its depth toward b's, between the bottom and the surface.
        let mut swims = false;
        if !flies && let Some(y) = swim_at(&s, feet, a[1] + (b[1] - a[1]) * u) {
            (next[1], swims) = (y, true);
        }
        // Over a dip narrower than its stride, a walker that strides is mid-stride, on the way from
        // the lip behind to the landing ahead, rather than walking down in, where that's nearer the
        // height it's going to.
        if !flies && !swims && gap > 0.0 && next[1] < at[1] - DIP_FT {
            let want = a[1] + (b[1] - a[1]) * u;
            if let Some(y) = mid_stride(g, x, z, (b[0] - a[0]) / gap, (b[2] - a[2]) / gap, feet)
                && (y - want).abs() < (next[1] - want).abs()
            {
                next[1] = y;
            }
        }
        if !flies {
            let (rise, across) = (next[1] - at[1], horizontal(at, next));
            if !climbed && rise > across * slope {
                climbed = true;
                climb = (climbed_to(g, a, b, step_ft) - made_up).max(0.0);
            } else if !climbed {
                made_up += across * slope - rise;
            }
            climb = climb_on(climb, rise, across, slope);
            if swims {
                (climbed, climb) = (true, 0.0);
            } else if climb > riser {
                if !steps_over(g, a, b, next) {
                    return (at, false, wet);
                }
                climb = 0.0;
            }
            if block_ft <= step_ft || i == steps || horizontal(checked, next) >= block_ft - 1e-9 {
                if enters_on(g, checked, next) {
                    return (checked, false, wet);
                }
                checked = next;
            }
        }
        if swims {
            wet += horizontal(at, next);
        }
        at = next;
    }
    (at, true, wet)
}

/// The height a walker that strides is at over a dip at (x, z), going (dx, dz) with its feet at
/// `feet`, mid-stride: on the straight way from the lip behind it to the landing ahead, where both
/// are within its stride of each other, it could climb from the one to the other, the dip between
/// goes lower than both by more than DIP_FT, and nothing's in the way from one to the other. Each
/// place is looked at as a walk looks, every PATH_LOOK_FT; so it's the same whether a walk comes to
/// it in one move or many short ones.
fn mid_stride(g: &dyn NavGround, x: f64, z: f64, dx: f64, dz: f64, feet: f64) -> Option<f64> {
    let stride = stride_of(g);
    if stride <= 0.0 {
        return None;
    }
    let (slope, riser) = climb_of(g);
    let at = |d: f64, from: f64| -> Option<f64> {
        match g.at(x + dx * d, z + dz * d) {
            Ok(Some(s)) => Some(standing_on(g, &s, from)),
            _ => None,
        }
    };
    let here = at(0.0, feet)?;
    // The lip: the nearest place behind higher than the dip's floor here by more than DIP_FT.
    let mut lowest = here;
    let mut back = PATH_LOOK_FT;
    let lip;
    loop {
        if back > stride + 1e-9 {
            return None;
        }
        let y = at(-back, feet)?;
        if y > here + DIP_FT {
            lip = y;
            break;
        }
        lowest = lowest.min(y);
        back += PATH_LOOK_FT;
    }
    // The landing: the nearest place ahead, seen from the lip, higher than the dip's floor.
    let mut fwd = PATH_LOOK_FT;
    while back + fwd <= stride + 1e-9 {
        let y = at(fwd, lip)?;
        if y <= here + DIP_FT {
            lowest = lowest.min(y);
            fwd += PATH_LOOK_FT;
            continue;
        }
        let span = back + fwd;
        if lowest >= lip.min(y) - DIP_FT || y - lip > span * slope + riser {
            return None;
        }
        let (from, to) = (
            [x - dx * back, lip, z - dz * back],
            [x + dx * fwd, y, z + dz * fwd],
        );
        if enters_on(g, from, to) {
            return None;
        }
        saw_dip(g);
        return Some(lip + (y - lip) * back / span);
    }
    None
}

/// Whether a walker going from a to b runs into something in the way. Going down, it counts as
/// clear where it is clear walking on at a's height and then dropping, as a walker steps off a riser
/// in a cave's floor, or a deck's or an object's edge, rather than down through its corner.
pub(crate) fn enters_on(g: &dyn NavGround, a: [f64; 3], b: [f64; 3]) -> bool {
    if !matches!(g.enters(a, b), Ok(Some(_))) {
        return false;
    }
    if b[1] >= a[1] {
        return true;
    }
    let over = [b[0], a[1], b[2]];
    if !matches!(g.enters(a, over), Ok(None)) {
        return true;
    }
    matches!(g.enters(over, b), Ok(Some(_)))
}

/// How far a walker has climbed over the slope it can walk, `slope`, after a rise over `across`: all
/// of a rise steeper than that, as a step up, less what it walks on less steeply. A walker steps up
/// its riser at once (climb_of), or climbs that much steeper than the slope, and walks on as far as
/// the slope makes it up before the next, however often the ground is looked at and however short
/// its moves.
pub(crate) fn climb_on(climb: f64, rise: f64, across: f64, slope: f64) -> f64 {
    if rise > across * slope {
        return climb + rise;
    }
    (climb - (across * slope - rise)).max(0.0)
}

/// How far a walker at a, going toward b, has climbed over the slope on its way there, the ground
/// behind it looked at every step_ft.
fn climbed_to(g: &dyn NavGround, a: [f64; 3], b: [f64; 3], step_ft: f64) -> f64 {
    let gap = horizontal(a, b);
    if gap == 0.0 {
        return 0.0;
    }
    let (dx, dz) = ((b[0] - a[0]) / gap, (b[2] - a[2]) / gap);
    let (slope, riser) = climb_of(g);
    let n = (riser / slope / step_ft).ceil() as i64;
    let (mut climb, mut y) = (0.0, f64::NAN);
    for back in (0..=n).rev() {
        let mut next = a[1];
        if back > 0 {
            match g.at(
                a[0] - dx * back as f64 * step_ft,
                a[2] - dz * back as f64 * step_ft,
            ) {
                Ok(Some(s)) => next = standing_on(g, &s, a[1]),
                _ => continue,
            }
        }
        if !y.is_nan() {
            climb = climb_on(climb, next - y, step_ft, slope);
        }
        y = next;
    }
    climb
}

/// Whether a walker coming from a toward b can step across the dip just behind next, onto next:
/// when, within its stride back along the way, there's a lip it could climb to next from, with only
/// lower ground between. A climb straight up from flat ground isn't a dip.
fn steps_over(g: &dyn NavGround, a: [f64; 3], b: [f64; 3], next: [f64; 3]) -> bool {
    let stride = stride_of(g);
    let gap = horizontal(a, b);
    if stride <= 0.0 || gap == 0.0 {
        return false;
    }
    let (dx, dz) = ((b[0] - a[0]) / gap, (b[2] - a[2]) / gap);
    let (slope, riser) = climb_of(g);
    let mut lowest = f64::INFINITY;
    let mut back = MOVE_STEP_FT;
    while back <= stride + 1e-9 {
        let Ok(Some(s)) = g.at(next[0] - dx * back, next[2] - dz * back) else {
            return false;
        };
        let y = standing_on(g, &s, next[1]);
        if next[1] - y <= back * slope + riser && lowest < y.min(next[1]) - DIP_FT {
            saw_dip(g);
            return true; // a lip it could climb to next from, with a dip between
        }
        lowest = lowest.min(y);
        back += MOVE_STEP_FT;
    }
    false
}

/// Notes, on ground that watches for them, that its walker stepped across a dip.
fn saw_dip(g: &dyn NavGround) {
    if let Some((inner, Wrap::Stride { .. })) = g.wraps()
        && let Some((_, Wrap::DipWatch(dips))) = inner.wraps()
    {
        dips.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Where feet at `feet`, going for `want`, are in deep water here: want, kept between the bottom and
/// the swimming depth under the surface. None where the water's too shallow to swim in, or the feet
/// are over the swimming depth, on a slab or coming down to the water.
pub fn swim_at(s: &Sample, feet: f64, want: f64) -> Option<f64> {
    let water = s.water_for(feet);
    if water.is_nan() || s.open {
        return None;
    }
    let (top, bed) = (s.swim_top(feet), s.bed_for(feet));
    if top <= bed || feet > top + 0.01 {
        return None;
    }
    Some(want.max(bed).min(top))
}

/// Whether something with its feet at `at` swims there.
pub fn swims_at(g: &dyn NavGround, at: [f64; 3]) -> bool {
    match g.at(at[0], at[2]) {
        Ok(Some(s)) => swim_at(&s, at[1], at[1]).is_some(),
        _ => false,
    }
}

/// The height a walker on g comes down on there, from feet at this height: the highest thing to
/// stand on not far above them, or else the lowest there is; for a mob, faces too steep for a
/// character among them (Sample::steep_footholds).
pub fn standing_on(g: &dyn NavGround, s: &Sample, feet: f64) -> f64 {
    let mob = climbs_as_mob(g);
    let reach = if mob {
        MOB_STEP_FT + MOB_STAND_OVER_FT // over the most it steps up, so it sees all it does
    } else {
        MOVE_STAND_FT
    };
    s.stand_as(feet, reach, mob).map_or(feet, |st| st.at)
}

/// Logs a ground read that failed, once for each error: a broken world file fails the same way on
/// every step that crosses it, and would otherwise fill the log.
fn ground_error(err: &str) {
    static SEEN: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.get_or_insert_with(Default::default).insert(err.to_string()) {
        tracing::error!(err, "movement: reading the ground (logged once)");
    }
}
