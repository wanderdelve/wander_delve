//! Whether every spot you can stand in a cave network reaches every other, as the old editor's
//! `model/cavePathing.js` finds it, so nobody's left stuck below a cliff. A spot is a span of a
//! column's air with room to stand in. You walk from one to the next column's where its floor rises
//! no more than the walkable slope allows, or drop to one any distance below, with room through the
//! gap either way. The spans the ground cuts through are where the cave opens, and outside joins
//! them all, as do the portal ends and Linkstones standing on a cave's floor. A join leads from one
//! network into another, so a network with no mouth can open through one that has one. Every spot has to be reached from outside and get back out.
use crate::Editing;
use crate::cave_air::{Air, Cuts, unpack};
use crate::cave_joins::{self, floor_near, front};
use crate::walking::WALK_DEG;
use std::collections::HashMap;
use wanderdelve_ground::joins::Into;

/// The room a character needs over its feet, ft.
const HEAD_FT: i32 = 6;
/// How wide a column is, ft.
const VOXEL_FT: i32 = 4;
/// How near a cave's floor something stands on it, ft.
const ON_FLOOR_FT: f64 = 3.0;

/// Network `net` and those joined to it, and to those, in `land`.
fn joined<'a>(
    land: &'a wanderdelve_source::Land,
    pieces: &'a [std::sync::Arc<wanderdelve_ground::joins::Piece>],
    net: &'a str,
) -> Vec<&'a str> {
    let mut names = vec![net];
    let mut next = 0;
    while let Some(&here) = names.get(next) {
        for piece in pieces.iter().filter(|p| p.join.nets().any(|n| n == here)) {
            for other in piece.join.nets() {
                if !names.contains(&other) && land.caves.get(other).is_some() {
                    names.push(other);
                }
            }
        }
        next += 1;
    }
    names
}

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

/// Where a join opens into a network: which of them, by its place among them, and where you stand in
/// front of it.
type Front = (usize, [f64; 3]);

/// The ways through the air of networks `nets`, joined where `joins` says, opening where `opens` says
/// and at `doors`, which lead out through a building. With no openings, it goes by the first spot.
/// What's said is of the first network.
fn ways_through(
    nets: &[Cuts],
    joins: &[[Front; 2]],
    doors: &[Front],
    opens: impl Fn((i32, i32), &Air) -> bool,
) -> CaveWays {
    let mut spots: Vec<((i32, i32), Air)> = Vec::new();
    let mut ids: HashMap<(usize, (i32, i32)), Vec<usize>> = HashMap::new();
    let mut of: Vec<usize> = Vec::new();
    for (net, cols) in nets.iter().enumerate() {
        for (&at, column) in cols {
            for air in column.iter().filter(|a| a.hi - a.lo >= HEAD_FT) {
                ids.entry((net, at)).or_default().push(spots.len());
                spots.push((at, *air));
                of.push(net);
            }
        }
    }
    let (mut out, mut back) = (vec![Vec::new(); spots.len()], vec![Vec::new(); spots.len()]);
    for (n, ((x, z), air)) in spots.iter().enumerate() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for &to in ids
                .get(&(of[n], (x + dx * VOXEL_FT, z + dz * VOXEL_FT)))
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
    let standing = |&(net, [x, y, z]): &Front| {
        let air = floor_near(&nets[net], x, z, y)?;
        let voxel = |v: f64| (v / f64::from(VOXEL_FT)).floor() as i32 * VOXEL_FT;
        let here = ids.get(&(net, (voxel(x), voxel(z))))?;
        here.iter().copied().find(|&n| spots[n].1 == air)
    };
    for [a, b] in joins {
        if let (Some(a), Some(b)) = (standing(a), standing(b)) {
            for (from, to) in [(a, b), (b, a)] {
                out[from].push(to);
                back[to].push(from);
            }
        }
    }
    let mut starts: Vec<usize> = (0..spots.len())
        .filter(|&n| opens(spots[n].0, &spots[n].1))
        .collect();
    starts.extend(doors.iter().filter_map(standing));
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
    let first = of.iter().filter(|&&net| net == 0).count();
    CaveWays {
        spots: first,
        stuck: (0..first).filter(|&n| to[n] && !from[n]).map(at).collect(),
        unreached: (0..first).filter(|&n| !to[n]).map(at).collect(),
    }
}

impl Editing {
    /// Where the spots in cave network `net` don't all reach each other, or None for one there
    /// isn't.
    pub fn cave_ways(&self, net: &str) -> Option<CaveWays> {
        let land = &self.package.lands[&self.land];
        land.caves.get(net)?;
        let pieces = cave_joins::pieces(land);
        let names = joined(land, &pieces, net);
        let nets: Vec<Cuts> = names
            .iter()
            .filter_map(|n| land.caves.get(n))
            .map(|cave| {
                let mut cols = unpack(&cave.voxels);
                cave_joins::without_blocks(&mut cols, pieces.iter());
                cols
            })
            .collect();
        let (mut joins, mut doors) = (Vec::new(), Vec::new());
        for piece in &pieces {
            let opens = [0, 1].map(|n| match &piece.join.ends[n].into {
                Into::Net(of) => names
                    .iter()
                    .position(|name| name == of)
                    .map(|k| (k, front(&piece.join, n))),
                Into::Structure(_) | Into::Open(_) => None,
            });
            match opens {
                [Some(a), Some(b)] => joins.push([a, b]),
                [Some(one), None] | [None, Some(one)] if piece.join.nets().count() == 1 => doors.push(one),
                _ => {}
            }
        }
        // A portal end or Linkstone standing on a network's floor takes you in and out of it.
        for at in self.ways_out_by_link() {
            if let Some(k) = (0..nets.len()).find(|&k| floor_near(&nets[k], at[0], at[2], at[1]).is_some()) {
                doors.push((k, at));
            }
        }
        Some(ways_through(&nets, &joins, &doors, |column, air| {
            self.opens(column, air)
        }))
    }

    /// Where the Land's portal ends and Linkstones stand, each a way in and out of a cave it's in.
    fn ways_out_by_link(&self) -> Vec<[f64; 3]> {
        let portals = self.portals().into_iter().map(|p| p.at);
        portals
            .chain(self.linkstones().into_iter().map(|l| l.at))
            .collect()
    }

    /// Whether the ground opens into a column's air at (x, z): it's marked open, or the ground's
    /// height there is within it.
    fn opens(&self, (x, z): (i32, i32), air: &Air) -> bool {
        let middle = f64::from(VOXEL_FT) / 2.0;
        air.open
            || self
                .terrain
                .height_at(f64::from(x) + middle, f64::from(z) + middle)
                .is_some_and(|h| f64::from(air.lo) < h && h < f64::from(air.hi))
    }

    /// The places in each cave network you can get into but not walk out of, judged on the floors
    /// the game bakes and walks (cave_floors), by network. Joined networks are flooded together,
    /// and a join into a structure is a way out. None where the ground can't be read, as before the
    /// packages are or while the Land's ground has changes unsaved, and a network too big to judge
    /// so is left out.
    pub(crate) fn cave_stuck_on_floors(&self) -> Option<HashMap<String, Vec<crate::cave_floors::Stuck>>> {
        // The game's ground is the Land's as it's saved, so it's judged so only with none unsaved.
        if self.terrain.read(wanderdelve_source::Ground::changed) {
            return None;
        }
        let (ground, _) = self.ground_as_edited().ok()?;
        let land = &self.package.lands[&self.land];
        let pieces = cave_joins::pieces(land);
        let mut out: HashMap<String, Vec<crate::cave_floors::Stuck>> = HashMap::new();
        let mut done: Vec<&str> = Vec::new();
        for net in land.caves.nets() {
            if done.contains(&net) {
                continue;
            }
            let names = joined(land, &pieces, net);
            done.extend(&names);
            let mut mouths = std::collections::HashSet::new();
            for cave in names.iter().filter_map(|n| land.caves.get(n)) {
                for (column, air) in unpack(&cave.voxels) {
                    if air.iter().any(|a| self.opens(column, a)) {
                        mouths.insert((i64::from(column.0), i64::from(column.1)));
                    }
                }
            }
            let mut outs = Vec::new();
            for piece in &pieces {
                let ends = &piece.join.ends;
                for n in [0, 1] {
                    let ours = matches!(&ends[n].into, Into::Net(of) if names.contains(&of.as_str()));
                    let beyond = match &ends[1 - n].into {
                        Into::Structure(_) | Into::Open(_) => true,
                        Into::Net(of) => land.caves.get(of).is_none(),
                    };
                    if ours && (beyond || piece.join.nets().count() == 1) {
                        outs.push(front(&piece.join, n));
                    }
                }
            }
            let net_at = |p: [f64; 3]| ground.cave_net(p[0], p[1] + 1.0, p[2]).ok().flatten();
            let inside = |p: [f64; 3]| net_at(p).is_some_and(|n| names.contains(&n.as_str()));
            outs.extend(self.ways_out_by_link().into_iter().filter(|&at| inside(at)));
            let Some(found) = crate::cave_floors::stuck(&ground, &mouths, &outs, inside) else {
                continue;
            };
            for n in &names {
                out.insert(n.to_string(), Vec::new());
            }
            for place in found {
                if let Some(n) = net_at(place.at) {
                    out.entry(n).or_default().push(place);
                }
            }
        }
        Some(out)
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
        ways_through(&[cols], &[], &[], |(x, _), _| x == 0)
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
            ways_through(&[Cuts::new()], &[], &[], |_, _| true),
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
        let ways = ways_through(&[cols.into_iter().collect()], &[], &[], |_, _| false);
        assert_eq!((ways.spots, ways.unreached.len()), (2, 1));
    }

    #[test]
    fn a_cave_with_no_mouth_opens_through_the_one_its_joined_to() {
        let room = |x: i32, lo: i32| -> Cuts {
            let air = Air {
                lo,
                hi: lo + 12,
                open: false,
            };
            [0, 4].into_iter().map(|dx| ((x + dx, 0), vec![air])).collect()
        };
        let nets = [room(0, 0), room(40, 8)];
        let join = [[(0, [5.0, 0.0, 2.0]), (1, [42.0, 8.0, 2.0])]];
        let opens = |(x, _): (i32, i32), _: &Air| x == 44;
        let fine = ways_through(&nets, &join, &[], opens);
        assert_eq!((fine.spots, fine.stuck.len(), fine.unreached.len()), (2, 0, 0));
        assert_eq!(ways_through(&nets, &[], &[], opens).unreached.len(), 2);
        let shut = |_: (i32, i32), _: &Air| false;
        let cellar = ways_through(&nets[..1], &[], &[(0, [5.0, 0.0, 2.0])], shut);
        assert_eq!((cellar.stuck.len(), cellar.unreached.len()), (0, 0));
    }
}
