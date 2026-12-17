//! The ground over a Land's caves, after the old editor's `mouths.js` and `caveGuard.js`: what
//! keeps it from being moved so it breaks a cave or a locked mouth, and what brings it to a cave
//! that's moved. The game works each mouth out from the cave's air, so a mouth's edge keeps its
//! height whatever the ground does; this keeps the ground round it.
use crate::{
    cave_air::Cuts,
    cave_ops::{ENTRY, Point},
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use wanderdelve_ground::{
    CELL_FT,
    baking::Network,
    entrance_mouths::{entrance_mouth, mouth_cells},
    face_height,
    mouths::{Mouth, PIECE_FT},
    splits_down,
};
use wanderdelve_source::{
    caves::{Span, Voxels},
    edit::Corner,
    land::{Ground, Land},
};

/// How far the ground is brought up or down to meet a moved cave.
pub const PULL_FT: f64 = 32.;
/// How far round a mouth's corners bringing them to it moves the ground, easing off: at least this,
/// and this many feet for each it's brought up or down, so the slope it makes can be walked.
const PULL_REACH_FT: f64 = 24.;
const PULL_REACH_EACH: f64 = 2.5;
/// The least ground over a moved cave's air, outside its mouths.
pub const LIFT_FT: f64 = 2.;

/// Corners' heights, quarter feet.
pub(crate) type Heights = HashMap<Corner, i32>;

/// The ground with some corners at other heights.
pub(crate) struct Moved<'a> {
    pub ground: &'a Ground,
    pub to: Heights,
}
impl Moved<'_> {
    fn corner(&self, at: Corner) -> Option<i32> {
        self.to
            .get(&at)
            .copied()
            .or_else(|| self.ground.height(at.0, at.1))
    }
}

/// The height at (x, z), feet, of ground whose corners are at `corner`'s heights.
fn height(corner: &impl Fn(Corner) -> Option<i32>, x: f64, z: f64) -> Option<f64> {
    let (u, v) = (x / CELL_FT, z / CELL_FT);
    let (i, j) = (u.floor(), v.floor());
    let (gi, gj) = (i as i64, j as i64);
    let at = |di, dj| corner((gi + di, gj + dj)).map(|h| f64::from(h) / 4.);
    Some(face_height(
        at(0, 0)?,
        at(1, 0)?,
        at(0, 1)?,
        at(1, 1)?,
        u - i,
        v - j,
        splits_down(gi, gj),
    ))
}

fn around((ci, cj): (i64, i64)) -> [Corner; 4] {
    [(ci, cj), (ci + 1, cj), (ci, cj + 1), (ci + 1, cj + 1)]
}

/// The mouth entrance record `r` opens, as it was last carved, in its network's `air`.
fn mouth_of(id: &str, r: &Map<String, Value>, air: &Network) -> Option<Mouth> {
    let carved = r.get("carved").and_then(Value::as_object).unwrap_or(r);
    let at: Point = serde_json::from_value(carved.get("mouth")?.clone()).ok()?;
    let net = r.get("net")?.as_str()?;
    entrance_mouth(id, net, air, at, |_, _| 0.)
}

/// Each entrance of network `net` with its mouth in the air `voxels` holds, where it has one.
pub(crate) fn mouths(land: &Land, net: &str, voxels: &Voxels) -> Vec<Mouth> {
    let air = Network::of(voxels);
    land.records
        .of(ENTRY)
        .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net))
        .filter_map(|(id, r)| mouth_of(id, r, &air))
        .collect()
}

/// The points of `mouth` on the ground's grid, each with its height, quarter feet.
fn grid_points(mouth: &Mouth) -> impl Iterator<Item = (Corner, i32)> + '_ {
    mouth
        .points
        .iter()
        .zip(&mouth.heights)
        .filter(|([si, sj], _)| si % 2 == 0 && sj % 2 == 0)
        .map(|([si, sj], h)| ((si / 2, sj / 2), (h * 4.).round() as i32))
}

/// Where the ground at height `h` is of a span from `lo` to `hi`.
fn place(h: f64, lo: f64, hi: f64) -> u8 {
    u8::from(h > lo) + u8::from(h >= hi)
}

/// What moving the ground at `changed` from `before`'s heights to `after`'s breaks: the corners of
/// each cell that does, and why. Ground that was over a cave's air has to stay over it, ground in a
/// mouth in it, and ground at a locked mouth where it was. Network `but`'s caves aren't looked at.
fn broken(
    land: &Land,
    changed: &[Corner],
    before: impl Fn(Corner) -> Option<i32>,
    after: impl Fn(Corner) -> Option<i32>,
    but: Option<&str>,
) -> Vec<([Corner; 4], String)> {
    let mut out = vec![];
    let moved = |c: Corner| before(c) != after(c);
    for net in land.caves.nets().filter(|n| Some(*n) != but) {
        let voxels = &land.caves.get(net).expect("a listed network").voxels;
        let low: [i64; 3] = std::array::from_fn(|i| i64::from(voxels.origin[i] + voxels.low[i]));
        let high: [i64; 3] = std::array::from_fn(|i| i64::from(voxels.origin[i] + voxels.high[i]));
        // the cells the changed corners are on, of those over its box and the one round it
        let cells: BTreeSet<(i64, i64)> = changed
            .iter()
            .filter(|(gx, gz)| {
                let (x, z) = (gx * 8, gz * 8);
                x >= low[0] - 16 && x <= high[0] + 16 && z >= low[2] - 16 && z <= high[2] + 16
            })
            .flat_map(|&(gx, gz)| [(gx - 1, gz - 1), (gx, gz - 1), (gx - 1, gz), (gx, gz)])
            .collect();
        if cells.is_empty() {
            continue;
        }
        let locked: Vec<_> = land
            .records
            .of(ENTRY)
            .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net) && is_locked(r))
            .collect();
        if !locked.is_empty() {
            let air = Network::of(voxels);
            for mouth in locked.iter().filter_map(|(id, r)| mouth_of(id, r, &air)) {
                for cell in mouth_cells(&mouth).into_iter().filter(|c| cells.contains(c)) {
                    if let Some(at) = around(cell).into_iter().find(|&c| moved(c)) {
                        out.push((
                            around(cell),
                            format!(
                                "that would move the ground at {net}'s locked mouth {}, at {}, {}: unlock it first",
                                mouth.entrance,
                                at.0 * 8,
                                at.1 * 8
                            ),
                        ));
                    }
                }
            }
        }
        let (width, _) = voxels.size();
        for cell in cells {
            let columns = [(0, 0), (4, 0), (0, 4), (4, 4)].map(|(dx, dz)| (cell.0 * 8 + dx, cell.1 * 8 + dz));
            let why = columns.into_iter().find_map(|(x, z)| {
                if x < low[0] || x >= high[0] || z < low[2] || z >= high[2] {
                    return None;
                }
                let spans: &[Span] =
                    &voxels.columns[((z - low[2]) / 4) as usize * width + ((x - low[0]) / 4) as usize];
                if spans.is_empty() {
                    return None;
                }
                let (mx, mz) = (x as f64 + 2., z as f64 + 2.);
                let (was, now) = (height(&before, mx, mz)?, height(&after, mx, mz)?);
                spans.iter().find_map(|s| {
                    let lo = low[1] as f64 + 4. * f64::from(s.floor);
                    let hi = lo + 4. * f64::from(s.height);
                    // at a cliff's foot the ground may be under the floor, which is at the voxel
                    // nearest it
                    let lo = if s.open && s.height == 1 { lo - 3. } else { lo };
                    let what = match (place(was, lo, hi), place(now, lo, hi)) {
                        (a, b) if a == b => return None,
                        (2, _) => "open the roof of",
                        (1, 2) => "bury a mouth of",
                        (1, _) => "drop the ground below a mouth of",
                        _ => "raise the ground into",
                    };
                    Some(format!("that would {what} cave {net} at {mx}, {mz}"))
                })
            });
            if let Some(why) = why {
                out.push((around(cell), why));
            }
        }
    }
    out
}

/// Whether an entrance's record keeps the ground at its mouth where it is.
pub(crate) fn is_locked(r: &Map<String, Value>) -> bool {
    r.get("locked") == Some(&Value::Bool(true))
}

/// Refuses moving `ground`'s corners to `heights` where it breaks a cave, other than `but`.
pub(crate) fn guard<'a>(
    land: &Land,
    ground: &Ground,
    heights: impl IntoIterator<Item = &'a (Corner, i32)>,
    but: Option<&str>,
) -> Result<(), String> {
    if land.caves.nets().next().is_none() {
        return Ok(());
    }
    let to: Heights = heights.into_iter().copied().collect();
    let changed: Vec<Corner> = to.keys().copied().collect();
    let moved = Moved { ground, to };
    let before = |c: Corner| ground.height(c.0, c.1);
    match broken(land, &changed, before, |c| moved.corner(c), but)
        .into_iter()
        .next()
    {
        Some((_, why)) => Err(why),
        None => Ok(()),
    }
}

/// The corners of `heights`, each with its height before and after, that have to stay as they were
/// so none breaks a cave.
pub(crate) fn held(
    land: &Land,
    ground: impl Fn(Corner) -> Option<i32>,
    heights: &[(Corner, i32, i32)],
) -> HashSet<Corner> {
    let mut stay = HashSet::new();
    if land.caves.nets().next().is_none() {
        return stay;
    }
    let was: Heights = heights.iter().map(|&(c, b, _)| (c, b)).collect();
    let now: Heights = heights.iter().map(|&(c, _, a)| (c, a)).collect();
    let mut changed: Vec<Corner> = now.keys().copied().collect();
    loop {
        let before = |c: Corner| was.get(&c).copied().or_else(|| ground(c));
        let after = |c: Corner| {
            if stay.contains(&c) {
                before(c)
            } else {
                now.get(&c).copied().or_else(|| ground(c))
            }
        };
        let cells = broken(land, &changed, before, after, None);
        if cells.is_empty() {
            return stay;
        }
        // holding one cell still tips those beside it, so they're looked at again
        changed = cells.iter().flat_map(|(c, _)| *c).collect();
        stay.extend(changed.iter().copied());
    }
}

/// What brings the ground to network `net`'s air, `voxels`, with its mouths `mouths`.
pub(crate) struct Meeting {
    /// The corners' new heights.
    pub heights: Vec<(Corner, i32)>,
    pub warnings: Vec<String>,
}

/// Brings `ground` to a network that's been moved: up or down to its mouths' edges, easing off round
/// them, then up where less than `LIFT_FT` of it is over the air, neither by more than `PULL_FT`.
pub(crate) fn meet(ground: &Ground, net: &str, cols: &Cuts, mouths: &[Mouth]) -> Meeting {
    let mut moved = Moved {
        ground,
        to: Heights::new(),
    };
    let mut warnings = vec![];
    let mut pulls: Vec<(Corner, f64)> = vec![];
    for mouth in mouths {
        let by: Vec<(Corner, Option<f64>)> = grid_points(mouth)
            .map(|(c, h)| (c, moved.corner(c).map(|was| f64::from(h - was) / 4.)))
            .collect();
        let off = by
            .iter()
            .map(|(_, b)| b.map_or(f64::INFINITY, f64::abs))
            .fold(0., f64::max);
        if off.is_infinite() {
            warnings.push(format!("there's no ground at entrance {} now", mouth.entrance));
        } else if off > PULL_FT {
            warnings.push(format!(
                "the ground at entrance {} is up to {} ft off its edge, more than {PULL_FT} ft, so it's left as it is and {net} doesn't meet the ground there",
                mouth.entrance,
                off.round()
            ));
        } else {
            pulls.extend(by.into_iter().filter_map(|(c, b)| Some((c, b?))));
        }
    }
    pull(&mut moved, &pulls);
    let pinned: HashSet<Corner> = mouths
        .iter()
        .flat_map(|m| grid_points(m).map(|(c, _)| c))
        .collect();
    let short = lift(&mut moved, cols, mouths, &pinned);
    if short > 0. {
        warnings.push(format!(
            "the ground over {net} is up to {} ft short of {LIFT_FT} ft over its air, as it'd have to go up more than {PULL_FT} ft: move the network down, or raise the ground",
            short.round().max(1.)
        ));
    }
    let mut heights: Vec<(Corner, i32)> = moved
        .to
        .into_iter()
        .filter(|((gx, gz), h)| ground.height(*gx, *gz).is_some_and(|was| was != *h))
        .collect();
    heights.sort_unstable();
    Meeting { heights, warnings }
}

/// Takes each corner of `pulls` up or down by its feet, and those round them with them.
fn pull(moved: &mut Moved, pulls: &[(Corner, f64)]) {
    if pulls.iter().all(|(_, by)| *by == 0.) {
        return;
    }
    let furthest = pulls.iter().map(|(_, by)| by.abs()).fold(0., f64::max);
    let reach_ft = PULL_REACH_FT.max(furthest * PULL_REACH_EACH);
    let reach = (reach_ft / CELL_FT).ceil() as i64;
    let near: BTreeSet<Corner> = pulls
        .iter()
        .flat_map(|&((gx, gz), _)| {
            (-reach..=reach).flat_map(move |i| (-reach..=reach).map(move |j| (gx + i, gz + j)))
        })
        .collect();
    let exact: BTreeMap<Corner, f64> = pulls.iter().copied().collect();
    for at in near {
        let Some(was) = moved.corner(at) else { continue };
        let by = exact.get(&at).copied().unwrap_or_else(|| {
            let (mut sum, mut weights, mut nearest) = (0., 0., f64::INFINITY);
            for (&(gx, gz), by) in &exact {
                let d = CELL_FT * ((at.0 - gx) as f64).hypot((at.1 - gz) as f64);
                let w = 1. / (d * d);
                sum += w * by;
                weights += w;
                nearest = nearest.min(d);
            }
            let t = (1. - nearest / reach_ft).max(0.);
            sum / weights * t * t * (3. - 2. * t)
        });
        moved.to.insert(at, was + (by * 4.).round() as i32);
    }
}

/// Lifts the ground to `LIFT_FT` over the air of `cols`, outside `mouths`, but for `pinned`; how far
/// short it's left, feet, where it'd go up more than `PULL_FT`.
fn lift(moved: &mut Moved, cols: &Cuts, mouths: &[Mouth], pinned: &HashSet<Corner>) -> f64 {
    let mut lifts = Heights::new();
    let mut short: f64 = 0.;
    for (&(x, z), spans) in cols {
        let (px, pz) = ((f64::from(x) + 2.) / PIECE_FT, (f64::from(z) + 2.) / PIECE_FT);
        if spans.iter().any(|s| s.open) || mouths.iter().any(|m| m.inside(px, pz)) {
            continue;
        }
        let Some(top) = spans.iter().map(|s| s.hi).max() else {
            continue;
        };
        let least = top * 4 + (LIFT_FT * 4.) as i32;
        let cell = (i64::from(x).div_euclid(8), i64::from(z).div_euclid(8));
        for at in around(cell).into_iter().filter(|c| !pinned.contains(c)) {
            let Some(was) = moved.corner(at).filter(|&h| h < least) else {
                continue;
            };
            let most = was + (PULL_FT * 4.) as i32;
            short = short.max(f64::from(least - most) / 4.);
            let to = lifts.entry(at).or_insert(was);
            *to = (*to).max(least.min(most));
        }
    }
    moved.to.extend(lifts);
    short
}
