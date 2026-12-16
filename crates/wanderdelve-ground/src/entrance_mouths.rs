//! The mouth an entrance makes where its network's air opens through the ground, worked out from the
//! voxels alone as the bake is, as the old builder did (client/src/model/entranceMouth.js): the
//! network's open 4 ft columns joined to the one nearest the entrance's mouth, with what they close
//! round taken in, and its corners cut across a column where the bake's rim is. Its points are its
//! edge's every 4 ft, each at the rim there, where the bake's walls end.

use std::collections::{HashMap, HashSet};

use crate::baking::{Network, rim_at, rim_cut, rim_level};
use crate::mouths::{MOUTH_STEPS, Mouth, PIECE_FT, TILE_PIECES, piece_splits_down, triangle_middle};

/// How far from an entrance's mouth its opening may be found.
const SEEK_FT: f64 = 32.0;

/// The mouth of entrance `id` of network `net` (`network`), its mouth at `at`, as its air's carved;
/// or None where none of its air's open near its mouth. `height_at(x, z)` the ground's height, for
/// a point with no open column round it.
pub fn entrance_mouth(
    id: &str,
    net: &str,
    network: &Network,
    at: [f64; 3],
    height_at: impl Fn(f64, f64) -> f64,
) -> Option<Mouth> {
    let levels = std::cell::RefCell::new(HashMap::new());
    let level_at = |ci: i64, cj: i64| -> Option<f64> {
        *levels.borrow_mut().entry((ci, cj)).or_insert_with(|| {
            rim_level(network.spans_at((ci as f64 + 0.5) * PIECE_FT, (cj as f64 + 0.5) * PIECE_FT))
        })
    };
    let open = |ci: i64, cj: i64| level_at(ci, cj).is_some();
    // the open column nearest the entrance's mouth, then those joined to it
    let (c0, c1) = (
        (at[0] / PIECE_FT).floor() as i64,
        (at[2] / PIECE_FT).floor() as i64,
    );
    let seek = (SEEK_FT / PIECE_FT) as i64;
    let mut start = None;
    'seek: for r in 0..=seek {
        for dj in -r..=r {
            for di in -r..=r {
                if di.abs().max(dj.abs()) == r && open(c0 + di, c1 + dj) {
                    start = Some((c0 + di, c1 + dj));
                    break 'seek;
                }
            }
        }
    }
    let start = start?;
    let mut columns: HashSet<(i64, i64)> = HashSet::from([start]);
    let mut queue = vec![start];
    while let Some((ci, cj)) = queue.pop() {
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = (ci + di, cj + dj);
            if !columns.contains(&next) && open(next.0, next.1) {
                columns.insert(next);
                queue.push(next);
            }
        }
    }
    // each corner the rim cuts across a column at, as the bake cuts it
    let round = outline(&simple(columns));
    let cut: Vec<[i64; 2]> = round
        .iter()
        .copied()
        .filter(|&[si, sj]| rim_cut(&level_at, si, sj, &piece_splits_down).is_none())
        .collect();
    let points = if cut.len() >= 3 && fits(&cut) { cut } else { round };
    let heights = points
        .iter()
        .map(|&[si, sj]| {
            let h = match rim_at(&level_at, si, sj) {
                Some(rim) => rim.at,
                None => height_at(si as f64 * PIECE_FT, sj as f64 * PIECE_FT),
            };
            (h * 4.0 + 0.5).floor() / 4.0
        })
        .collect();
    Some(Mouth {
        net: net.to_string(),
        entrance: id.to_string(),
        locked: false,
        points,
        heights,
    })
}

/// `cells` (4 ft columns), with what they close round taken in, and where two touch only at a
/// corner, one added to join them, so their edge is one round that never touches itself.
fn simple(mut cells: HashSet<(i64, i64)>) -> HashSet<(i64, i64)> {
    loop {
        let (mut i0, mut j0, mut i1, mut j1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for &(i, j) in &cells {
            (i0, j0, i1, j1) = (i0.min(i), j0.min(j), i1.max(i), j1.max(j));
        }
        let (i0, j0, i1, j1) = (i0 - 1, j0 - 1, i1 + 1, j1 + 1);
        // what the outside reaches, round the box's border; the rest is in
        let mut outside = HashSet::from([(i0, j0)]);
        let mut queue = vec![(i0, j0)];
        while let Some((ci, cj)) = queue.pop() {
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (i, j) = (ci + di, cj + dj);
                if i < i0
                    || j < j0
                    || i > i1
                    || j > j1
                    || outside.contains(&(i, j))
                    || cells.contains(&(i, j))
                {
                    continue;
                }
                outside.insert((i, j));
                queue.push((i, j));
            }
        }
        for j in j0..=j1 {
            for i in i0..=i1 {
                if !outside.contains(&(i, j)) {
                    cells.insert((i, j));
                }
            }
        }
        let mut joined = false;
        for j in j0..j1 {
            for i in i0..i1 {
                let [a, b, c, d] =
                    [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|p| cells.contains(&p));
                if (a && d && !b && !c) || (b && c && !a && !d) {
                    cells.insert(if a { (i + 1, j) } else { (i, j) });
                    joined = true;
                }
            }
        }
        if !joined {
            return cells;
        }
    }
}

/// The 4 ft points round `cells`, clockwise from above (x east, z south), from the lowest.
fn outline(cells: &HashSet<(i64, i64)>) -> Vec<[i64; 2]> {
    let mut next: HashMap<[i64; 2], [i64; 2]> = HashMap::new();
    for &(ci, cj) in cells {
        let has = |di: i64, dj: i64| cells.contains(&(ci + di, cj + dj));
        if !has(0, -1) {
            next.insert([ci, cj], [ci + 1, cj]);
        }
        if !has(1, 0) {
            next.insert([ci + 1, cj], [ci + 1, cj + 1]);
        }
        if !has(0, 1) {
            next.insert([ci + 1, cj + 1], [ci, cj + 1]);
        }
        if !has(-1, 0) {
            next.insert([ci, cj + 1], [ci, cj]);
        }
    }
    let first = *next
        .keys()
        .min_by_key(|p| (p[1], p[0]))
        .expect("cells have an edge");
    let mut points = vec![first];
    let mut p = next[&first];
    while p != first {
        points.push(p);
        p = next[&p];
    }
    points
}

/// Whether `points` make a mouth that can be kept (v2/mouths.js mouthProblem): a closed round of
/// neighbouring 4 ft points, each diagonal step along its square's diagonal, its edge never
/// touching itself, with ground inside it.
fn fits(points: &[[i64; 2]]) -> bool {
    let mut seen = HashSet::new();
    for n in 0..points.len() {
        let (a, b) = (points[n], points[(n + 1) % points.len()]);
        let Some(step) = MOUTH_STEPS
            .iter()
            .position(|s| a[0] + s[0] == b[0] && a[1] + s[1] == b[1])
        else {
            return false;
        };
        if step & 1 == 1 && piece_splits_down(a[0].min(b[0]), a[1].min(b[1])) != (step == 1 || step == 5) {
            return false;
        }
        if !seen.insert(a) {
            return false;
        }
    }
    let twice: i64 = (0..points.len())
        .map(|n| {
            let (a, b) = (points[n], points[(n + 1) % points.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() as f64 >= 0.5
}

/// The 8 ft cells `mouth` reaches, as (ci, cj): those with ground inside it or its edge on them
/// (v2/mouths.js mouthCells).
pub fn mouth_cells(mouth: &Mouth) -> HashSet<(i64, i64)> {
    let mut cells: HashSet<(i64, i64)> = HashSet::new();
    let [i0, j0, i1, j1] = mouth.bounds();
    for sj in j0..j1 {
        for si in i0..i1 {
            for half in 0..2 {
                let (u, v) = triangle_middle(si, sj, half);
                if mouth.inside(u, v) {
                    cells.insert((si.div_euclid(2), sj.div_euclid(2)));
                }
            }
        }
    }
    for &[si, sj] in &mouth.points {
        for ci in [(si - 1).div_euclid(2), si.div_euclid(2)] {
            for cj in [(sj - 1).div_euclid(2), sj.div_euclid(2)] {
                cells.insert((ci, cj));
            }
        }
    }
    cells
}

/// The tiles `mouth` reaches, as (tx, tz): those its cells are in, each of which keeps it
/// (v2/mouths.js mouthTiles).
pub fn mouth_tiles(mouth: &Mouth) -> Vec<(i64, i64)> {
    let side = TILE_PIECES / 2;
    let mut tiles: Vec<(i64, i64)> = mouth_cells(mouth)
        .into_iter()
        .map(|(ci, cj)| (ci.div_euclid(side), cj.div_euclid(side)))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    tiles.sort_by_key(|&(tx, tz)| (tz, tx));
    tiles
}
