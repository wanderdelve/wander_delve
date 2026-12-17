//! A cave network's air as sparse columns, and what opens and fills it.
use std::collections::{BTreeMap, BTreeSet};
use wanderdelve_source::caves::{MOST_COLUMNS, Span, Voxels};

// Sparse columns in absolute feet, so a passage can grow the box in any direction
// without moving a network's origin or the objects relative to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Air {
    pub lo: i32,
    pub hi: i32,
    pub open: bool,
}
pub(crate) type Cuts = BTreeMap<(i32, i32), Vec<Air>>;
pub(crate) fn insert(column: &mut Vec<Air>, mut air: Air) {
    column.retain(|s| {
        if s.hi < air.lo || s.lo > air.hi {
            return true;
        }
        air.lo = air.lo.min(s.lo);
        air.hi = air.hi.max(s.hi);
        air.open |= s.open;
        false
    });
    column.push(air);
    column.sort_by_key(|s| s.lo);
}
pub(crate) fn unpack(v: &Voxels) -> Cuts {
    let mut cols = Cuts::new();
    let (w, _) = v.size();
    let [x, y, z] = [0, 1, 2].map(|i| v.origin[i] + v.low[i]);
    for (i, col) in v.columns.iter().enumerate().filter(|(_, c)| !c.is_empty()) {
        cols.insert(
            (x + (i % w) as i32 * 4, z + (i / w) as i32 * 4),
            col.iter()
                .map(|s| {
                    let lo = y + 4 * i32::from(s.floor);
                    Air {
                        lo,
                        hi: lo + 4 * i32::from(s.height),
                        open: s.open,
                    }
                })
                .collect(),
        );
    }
    cols
}
pub(crate) fn pack(cols: Cuts, origin: [i32; 3]) -> Result<Voxels, String> {
    if cols.is_empty() {
        return Ok(Voxels::empty(origin, [0; 3], [4; 3]));
    }
    let mut low = [i32::MAX; 3];
    let mut high = [i32::MIN; 3];
    for (&(x, z), col) in &cols {
        for s in col {
            for (i, (a, b)) in [(x, x + 4), (s.lo, s.hi), (z, z + 4)].into_iter().enumerate() {
                low[i] = low[i].min(a - origin[i]);
                high[i] = high[i].max(b - origin[i]);
            }
        }
    }
    if i64::from(high[0] - low[0]) * i64::from(high[2] - low[2]) > MOST_COLUMNS as i64 * 16
        || high[1] - low[1] > i32::from(u16::MAX) * 4
    {
        return Err("the cave box is too large".into());
    }
    let mut v = Voxels::empty(origin, low, high);
    let (w, _) = v.size();
    for ((x, z), col) in cols {
        let index = ((z - origin[2] - low[2]) / 4) as usize * w + ((x - origin[0] - low[0]) / 4) as usize;
        v.columns[index] = col
            .iter()
            .map(|s| Span {
                floor: ((s.lo - origin[1] - low[1]) / 4) as u16,
                height: ((s.hi - s.lo) / 4) as u16,
                open: s.open,
            })
            .collect();
    }
    v.check()?;
    Ok(v)
}

/// The voxel level nearest height `v`.
pub(crate) fn snap(v: f64) -> i32 {
    ((v / 4. + 0.5).floor() as i32) * 4
}
/// Opens `cuts` in `cols`.
pub(crate) fn open(cols: &mut Cuts, cuts: Cuts) {
    for (key, spans) in cuts {
        let col = cols.entry(key).or_default();
        spans.into_iter().for_each(|s| insert(col, s));
    }
}

/// Fills `cuts` in `cols` with rock. What's left under the rock isn't open.
pub(crate) fn fill(cols: &mut Cuts, cuts: &Cuts) {
    for (key, spans) in cuts {
        let Some(col) = cols.get_mut(key) else { continue };
        for cut in spans {
            for s in std::mem::take(col) {
                if s.hi <= cut.lo || s.lo >= cut.hi {
                    col.push(s);
                    continue;
                }
                if s.lo < cut.lo {
                    col.push(Air {
                        hi: cut.lo,
                        open: false,
                        ..s
                    });
                }
                if cut.hi < s.hi {
                    col.push(Air { lo: cut.hi, ..s });
                }
            }
        }
    }
    cols.retain(|_, c| !c.is_empty());
}

pub(crate) const SIDES: [(i32, i32); 4] = [(4, 0), (-4, 0), (0, 4), (0, -4)];
/// A column's corner and a span's floor in it.
pub(crate) type Spot = (i32, i32, i32);

/// The ground's height over column `(x, z)`, by its corner.
fn over(ground: &impl Fn(f64, f64) -> Option<f64>, x: i32, z: i32) -> Option<f64> {
    ground(f64::from(x + 2), f64::from(z + 2))
}

fn remove(cols: &mut Cuts, (x, z, lo): Spot) {
    if let Some(col) = cols.get_mut(&(x, z)) {
        col.retain(|s| s.lo != lo);
        if col.is_empty() {
            cols.remove(&(x, z));
        }
    }
}

/// Closes the pockets of air that filling `rock` left beside it, smaller than an 8 ft cube and
/// nowhere reaching the ground.
pub(crate) fn close_pockets(cols: &mut Cuts, rock: &Cuts, ground: impl Fn(f64, f64) -> Option<f64>) {
    const VOXELS: i32 = 8;
    let near: BTreeSet<(i32, i32)> = rock
        .keys()
        .flat_map(|&(x, z)| {
            SIDES
                .into_iter()
                .chain([(0, 0)])
                .map(move |(dx, dz)| (x + dx, z + dz))
        })
        .collect();
    for (x, z) in near {
        for start in cols.get(&(x, z)).cloned().unwrap_or_default() {
            let mut met = BTreeSet::from([(x, z, start.lo)]);
            let mut todo = vec![(x, z, start)];
            let mut size = 0;
            let mut keep = false;
            while let Some((x, z, here)) = todo.pop() {
                size += (here.hi - here.lo) / 4;
                keep = size >= VOXELS || over(&ground, x, z).is_none_or(|g| f64::from(here.hi) >= g);
                if keep {
                    break;
                }
                for (dx, dz) in SIDES {
                    for s in cols.get(&(x + dx, z + dz)).into_iter().flatten() {
                        if s.lo < here.hi && s.hi > here.lo && met.insert((x + dx, z + dz, s.lo)) {
                            todo.push((x + dx, z + dz, *s));
                        }
                    }
                }
            }
            if !keep {
                met.into_iter().for_each(|spot| remove(cols, spot));
            }
        }
    }
}

/// The air no character can get to from outside, or out of again, a list for each piece of spots that
/// touch. A spot is a span with room to stand. From one a character walks to a spot beside it no
/// more than a voxel up, or drops any way down. A cave with no way in goes by its biggest piece.
pub(crate) fn strays(cols: &Cuts, ground: impl Fn(f64, f64) -> Option<f64>) -> Vec<Vec<Spot>> {
    const HEAD: i32 = 8; // a character needs 6 ft, so two voxels
    let mut ids = BTreeMap::new();
    let mut spots = vec![];
    for (&(x, z), col) in cols.iter() {
        for s in col.iter().filter(|s| s.hi - s.lo >= HEAD) {
            ids.insert((x, z, s.lo), spots.len());
            spots.push((x, z, *s));
        }
    }
    let mut out = vec![vec![]; spots.len()];
    let mut back = vec![vec![]; spots.len()];
    for (i, &(x, z, a)) in spots.iter().enumerate() {
        for (dx, dz) in SIDES {
            for b in cols.get(&(x + dx, z + dz)).into_iter().flatten() {
                if let Some(&j) = ids.get(&(x + dx, z + dz, b.lo))
                    && b.lo - a.lo <= 4
                    && a.hi.min(b.hi) - a.lo.max(b.lo) >= HEAD
                {
                    out[i].push(j);
                    back[j].push(i);
                }
            }
        }
    }
    let mut starts: Vec<usize> = (0..spots.len())
        .filter(|&i| {
            let (x, z, s) = spots[i];
            over(&ground, x, z).is_some_and(|g| f64::from(s.lo) < g && g < f64::from(s.hi))
        })
        .collect();
    // pieces of spots joined either way, of those `of` takes
    let pieces = |of: &dyn Fn(usize) -> bool| -> Vec<Vec<usize>> {
        let mut seen = vec![false; spots.len()];
        let mut all = vec![];
        for i in 0..spots.len() {
            if seen[i] || !of(i) {
                continue;
            }
            seen[i] = true;
            let mut piece = vec![i];
            let mut n = 0;
            while n < piece.len() {
                for &j in out[piece[n]].iter().chain(&back[piece[n]]) {
                    if !seen[j] && of(j) {
                        seen[j] = true;
                        piece.push(j);
                    }
                }
                n += 1;
            }
            all.push(piece);
        }
        all
    };
    // a cave with no way in goes by its biggest piece
    if starts.is_empty() {
        starts.extend(
            pieces(&|_| true)
                .iter()
                .max_by_key(|p| p.len())
                .and_then(|p| p.first()),
        );
    }
    let reached = |ways: &[Vec<usize>]| {
        let mut seen = vec![false; spots.len()];
        let mut todo = starts.clone();
        while let Some(i) = todo.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                todo.extend(&ways[i]);
            }
        }
        seen
    };
    let (from, to) = (reached(&out), reached(&back));
    pieces(&|i| !from[i] || !to[i])
        .into_iter()
        .map(|piece| {
            let at = |i: usize| (spots[i].0, spots[i].1, spots[i].2.lo);
            piece.into_iter().map(at).collect()
        })
        .collect()
}

/// Fills the strays of 4 spots at most: slivers the edge of a carved shape leaves, not caves left
/// unjoined. How many spots it filled.
pub(crate) fn slivers(cols: &mut Cuts, ground: impl Fn(f64, f64) -> Option<f64>) -> usize {
    let thin: Vec<Spot> = strays(cols, ground)
        .into_iter()
        .filter(|piece| piece.len() <= 4)
        .flatten()
        .collect();
    thin.iter().for_each(|&spot| remove(cols, spot));
    thin.len()
}
