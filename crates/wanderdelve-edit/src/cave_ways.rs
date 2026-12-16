//! Whether every spot you can stand in a cave network reaches every other, as the old editor's
//! `model/cavePathing.js` finds it, so nobody's left stuck below a cliff. A spot is a span of a
//! column's air with room to stand in. You walk from one to the next column's where its floor rises
//! no more than the walkable slope allows, or drop to one any distance below, with room through the
//! gap either way. The spans the ground cuts through are where the cave opens, and outside joins
//! them all. Every spot has to be reached from outside and get back out.
use crate::Editing;
use crate::cave_air::{Air, unpack};
use std::collections::HashMap;

/// The room a character needs over its feet, ft.
const HEAD_FT: i32 = 6;
/// How wide a column is, ft.
const VOXEL_FT: i32 = 4;
/// The walkable slope limit, degrees.
const WALK_DEG: f64 = 50.0;
/// How near a cave's floor something stands on it, ft.
const ON_FLOOR_FT: f64 = 3.0;

/// Where a network's spots don't all reach each other, each at its floor's middle, [x, y, z] ft.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaveWays {
    pub spots: usize,
    /// Those you can get to, but not back out of.
    pub stuck: Vec<[f64; 3]>,
    /// Those you can't get to at all.
    pub unreached: Vec<[f64; 3]>,
}

/// Whether you get from air `a` to `b` in the column beside it.
fn walks(a: &Air, b: &Air) -> bool {
    let rise = f64::from(VOXEL_FT) * WALK_DEG.to_radians().tan();
    f64::from(b.lo - a.lo) <= rise && a.hi.min(b.hi) - a.lo.max(b.lo) >= HEAD_FT
}

/// The ways through air in columns `cols`, by their northwest corners, opening where `opens` says.
/// With no openings, it goes by the first spot.
fn ways_through(
    cols: &std::collections::BTreeMap<(i32, i32), Vec<Air>>,
    opens: impl Fn((i32, i32), &Air) -> bool,
) -> CaveWays {
    let mut spots: Vec<((i32, i32), Air)> = Vec::new();
    let mut ids: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (&at, column) in cols {
        for air in column.iter().filter(|a| a.hi - a.lo >= HEAD_FT) {
            ids.entry(at).or_default().push(spots.len());
            spots.push((at, *air));
        }
    }
    let (mut out, mut back) = (vec![Vec::new(); spots.len()], vec![Vec::new(); spots.len()]);
    for (n, ((x, z), air)) in spots.iter().enumerate() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for &to in ids
                .get(&(x + dx * VOXEL_FT, z + dz * VOXEL_FT))
                .into_iter()
                .flatten()
            {
                if walks(air, &spots[to].1) {
                    out[n].push(to);
                    back[to].push(n);
                }
            }
        }
    }
    let mut starts: Vec<usize> = (0..spots.len())
        .filter(|&n| opens(spots[n].0, &spots[n].1))
        .collect();
    if starts.is_empty() && !spots.is_empty() {
        starts.push(0);
    }
    let flood = |ways: &[Vec<usize>]| {
        let mut seen = vec![false; spots.len()];
        let mut todo = starts.clone();
        starts.iter().for_each(|&n| seen[n] = true);
        while let Some(n) = todo.pop() {
            for &to in &ways[n] {
                if !std::mem::replace(&mut seen[to], true) {
                    todo.push(to);
                }
            }
        }
        seen
    };
    let (to, from) = (flood(&out), flood(&back));
    let at = |n: usize| {
        let ((x, z), air) = &spots[n];
        [x + VOXEL_FT / 2, air.lo, z + VOXEL_FT / 2].map(f64::from)
    };
    CaveWays {
        spots: spots.len(),
        stuck: (0..spots.len()).filter(|&n| to[n] && !from[n]).map(at).collect(),
        unreached: (0..spots.len()).filter(|&n| !to[n]).map(at).collect(),
    }
}

impl Editing {
    /// Where the spots in cave network `net` don't all reach each other, or None for one there
    /// isn't.
    pub fn cave_ways(&self, net: &str) -> Option<CaveWays> {
        let cave = self.package.lands[&self.land].caves.get(net)?;
        let middle = f64::from(VOXEL_FT) / 2.0;
        Some(ways_through(&unpack(&cave.voxels), |(x, z), air| {
            air.open
                || self
                    .terrain
                    .height_at(f64::from(x) + middle, f64::from(z) + middle)
                    .is_some_and(|h| f64::from(air.lo) < h && h < f64::from(air.hi))
        }))
    }

    /// Whether (x, y, z) is on a cave's floor, or near enough.
    pub fn on_cave_floor(&self, [x, y, z]: [f64; 3]) -> bool {
        let caves = &self.package.lands[&self.land].caves;
        caves.nets().filter_map(|net| caves.get(net)).any(|cave| {
            let v = &cave.voxels;
            let low = |d: usize| f64::from(v.origin[d] + v.low[d]);
            let column = |v: f64, d: usize| ((v - low(d)) / f64::from(VOXEL_FT)).floor();
            let (i, j) = (column(x, 0), column(z, 2));
            let (wide, deep) = v.size();
            if i < 0.0 || j < 0.0 || i >= wide as f64 || j >= deep as f64 {
                return false;
            }
            v.columns[j as usize * wide + i as usize].iter().any(|s| {
                let floor = low(1) + f64::from(s.floor) * f64::from(VOXEL_FT);
                (y - floor).abs() <= ON_FLOOR_FT
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of columns going east, each with air from its floor to 20 ft over it, the first open.
    fn row(floors: &[i32]) -> CaveWays {
        let cols = floors
            .iter()
            .enumerate()
            .map(|(k, &lo)| {
                let air = Air {
                    lo,
                    hi: lo + 20,
                    open: false,
                };
                ((k as i32 * 4, 0), vec![air])
            })
            .collect();
        ways_through(&cols, |(x, _), _| x == 0)
    }

    #[test]
    fn it_walks_up_a_voxel_a_column_and_drops_any_height() {
        let air = |lo, hi| Air { lo, hi, open: false };
        assert!(walks(&air(0, 20), &air(4, 24)));
        assert!(!walks(&air(0, 20), &air(8, 28)));
        assert!(walks(&air(12, 32), &air(0, 20)));
        assert!(!walks(&air(0, 4), &air(0, 4)), "no room");
    }

    #[test]
    fn where_every_spot_reaches_every_other_nothings_wrong() {
        let ways = row(&[0, 4, 8, 4, 0]);
        assert_eq!((ways.spots, ways.stuck.len(), ways.unreached.len()), (5, 0, 0));
        assert_eq!(
            ways_through(&Default::default(), |_, _| true),
            CaveWays::default()
        );
    }

    #[test]
    fn spots_below_a_cliff_are_stuck_and_those_up_one_arent_reached() {
        let down = row(&[12, 12, 0, 0]);
        assert_eq!(down.stuck, [[10.0, 0.0, 2.0], [14.0, 0.0, 2.0]]);
        assert!(down.unreached.is_empty());
        let up = row(&[0, 0, 12, 12]);
        assert_eq!(up.unreached, [[10.0, 12.0, 2.0], [14.0, 12.0, 2.0]]);
        assert!(up.stuck.is_empty());
    }

    #[test]
    fn a_cave_with_no_opening_goes_by_its_first_spot() {
        let cols = [
            (
                (0, 0),
                vec![Air {
                    lo: 0,
                    hi: 12,
                    open: false,
                }],
            ),
            (
                (8, 0),
                vec![Air {
                    lo: 0,
                    hi: 12,
                    open: false,
                }],
            ),
        ];
        let ways = ways_through(&cols.into_iter().collect(), |_, _| false);
        assert_eq!((ways.spots, ways.unreached.len()), (2, 1));
    }
}
