//! Routes a road between two pins over the ground's 8 ft cells, as the old browser editor's
//! `v2/roadRoute.js` did: a state-lattice search, A* over (cell, heading), 16 headings, the
//! knight's moves between the straight and diagonal ones so lines needn't zig-zag. A turn is one
//! heading (22.5°) at a time and runs on straight for as far as the kind's corner needs, so the
//! route never turns tighter than its kind can and never switches back up a face on its own: the
//! author adds pins for that.
//!
//! Each step costs its length, more where the ground under it is steeper, in any direction, than
//! the road's grade, and a little more on any slope, so routes keep to benches and valley floors.
//! Nothing's too steep to cross, only costly: the route says where it is. Structures are never
//! crossed. Water's crossed only straight, no longer than the kind's span, costing more the longer
//! it is: the route says where a bridge would have to be. Objects placed by hand cost what the
//! grid says.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use wanderdelve_ground::CELL_FT;

/// The 16 headings, a cell step each.
const HEADINGS: [(i64, i64); 16] = [
    (1, 0),
    (2, 1),
    (1, 1),
    (1, 2),
    (0, 1),
    (-1, 2),
    (-1, 1),
    (-2, 1),
    (-1, 0),
    (-2, -1),
    (-1, -1),
    (-1, -2),
    (0, -1),
    (1, -2),
    (1, -1),
    (2, -1),
];
const H: usize = HEADINGS.len();
/// How much more a foot costs, per grade over the road's, as a share of it.
const STEEP: f64 = 12.0;
/// How much more a foot costs on any slope, per foot a foot.
const SLOPE: f64 = 2.0;
/// How much more a foot of bridge costs than a foot of road.
const BRIDGE: f64 = 6.0;
/// How near the goal's cell, in cells, the search may stop.
const GOAL_CELLS: f64 = 2.0;
/// The states it looks at, at most, before it gives up.
const MOST_OPENED: usize = 4_000_000;

/// The cells a route is found over: `w` by `h` from the cell whose corner is (x0, z0).
#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub x0: f64,
    pub z0: f64,
    pub w: usize,
    pub h: usize,
    /// Each cell's middle's height, ft.
    pub height: Vec<f32>,
    /// Where a cell's wet.
    pub water: Vec<bool>,
    /// Where a structure stands, or there's no ground.
    pub blocked: Vec<bool>,
    /// What more it costs to cross a cell, ft.
    pub extra: Vec<f32>,
}

impl Grid {
    /// A grid of `w` by `h` cells from (x0, z0), flat, dry and open.
    pub fn new(x0: f64, z0: f64, w: usize, h: usize) -> Grid {
        Grid {
            x0,
            z0,
            w,
            h,
            height: vec![0.0; w * h],
            water: vec![false; w * h],
            blocked: vec![false; w * h],
            extra: vec![0.0; w * h],
        }
    }
}

/// How a road of a kind is routed.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// How steeply it's meant to climb at most, ft a foot.
    pub grade: f64,
    /// How long a turn of one heading runs on for, ft: its kind's corner times its width.
    pub corner: f64,
    /// How far it crosses water, ft at most; 0 for never.
    pub span: f64,
}

/// A route between two pins.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// [x, z] from its start to its end, each a point where it turns.
    pub points: Vec<[f64; 2]>,
    /// Ft.
    pub length: f64,
    /// [from, to] ft along it where the ground's steeper than its grade.
    pub steep: Vec<[f64; 2]>,
    /// [from, to] ft along it where it crosses water.
    pub bridges: Vec<[f64; 2]>,
    /// False where there's no way at all, and it runs straight.
    pub found: bool,
}

/// A state waiting to be looked at, cheapest guess first.
struct Open {
    guess: f32,
    state: u32,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.guess == other.guess
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.guess.total_cmp(&self.guess)
    }
}

/// How a state was come to.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Step,
    Turn,
    Bridge,
}

/// The route from `from` to `to` over `grid`, both inside it, for a road that goes `way`.
pub fn route(grid: &Grid, from: [f64; 2], to: [f64; 2], way: Way) -> Result<Route, String> {
    let (w, h) = (grid.w as i64, grid.h as i64);
    let cell_of = |p: [f64; 2]| {
        (
            ((p[0] - grid.x0) / CELL_FT).floor() as i64,
            ((p[1] - grid.z0) / CELL_FT).floor() as i64,
        )
    };
    let inside = |i: i64, j: i64| i >= 0 && j >= 0 && i < w && j < h;
    let (si, sj) = cell_of(from);
    let (gi, gj) = cell_of(to);
    if !inside(si, sj) || !inside(gi, gj) {
        return Err("both ends of a route are in its grid".into());
    }
    let idx = |i: i64, j: i64| (j * w + i) as usize;
    let slope = slopes(grid);
    let turn = std::f64::consts::TAU / H as f64;
    let radius = way.corner;
    // How many steps of each heading run on after turning to it.
    let runs: Vec<usize> = HEADINGS
        .iter()
        .map(|&(a, b)| {
            ((radius * turn) / ((a as f64).hypot(b as f64) * CELL_FT))
                .ceil()
                .max(1.0) as usize
        })
        .collect();
    let step_length = |k: usize| (HEADINGS[k].0 as f64).hypot(HEADINGS[k].1 as f64) * CELL_FT;
    let steepest = |i: i64, j: i64, k: usize| {
        let (a, b) = HEADINGS[k];
        let n = idx(i + a, j + b);
        let along = f64::from((grid.height[n] - grid.height[idx(i, j)]).abs()) / step_length(k);
        along.max(slope[n])
    };
    // The cost of one step of heading k from cell (i, j), or None where it can't go. Water and
    // structures stop it; a knight's move looks at both cells it passes by.
    let step_cost = |i: i64, j: i64, k: usize| -> Option<f64> {
        let (a, b) = HEADINGS[k];
        let (ni, nj) = (i + a, j + b);
        if !inside(ni, nj) {
            return None;
        }
        let n = idx(ni, nj);
        if grid.blocked[n] || grid.water[n] {
            return None;
        }
        let mut passed = 0.0;
        if a.abs() + b.abs() == 3 {
            let (p, q) = if a.abs() == 2 {
                ((i + a / 2, j), (i + a / 2, j + b))
            } else {
                ((i, j + b / 2), (i + a, j + b / 2))
            };
            for (ci, cj) in [p, q] {
                let m = idx(ci, cj);
                if grid.blocked[m] || grid.water[m] {
                    return None;
                }
                passed += f64::from(grid.extra[m]) / 2.0;
            }
        }
        let over = (steepest(i, j, k) - way.grade).max(0.0) / way.grade;
        Some(step_length(k) * (1.0 + SLOPE * slope[n] + STEEP * over) + f64::from(grid.extra[n]) + passed)
    };
    // Across water from (i, j) going k: the dry cell past it and the bridge's length, or None
    // where there's no water ahead, it's longer than the span, or it lands on a structure.
    let bridge = |i: i64, j: i64, k: usize| -> Option<((i64, i64), f64)> {
        if way.span <= 0.0 {
            return None;
        }
        let (a, b) = HEADINGS[k];
        let (mut ci, mut cj) = (i + a, j + b);
        if !inside(ci, cj) || !grid.water[idx(ci, cj)] {
            return None;
        }
        let mut steps = 1;
        while inside(ci, cj) && grid.water[idx(ci, cj)] {
            (ci, cj) = (ci + a, cj + b);
            steps += 1;
            if (steps - 1) as f64 * step_length(k) > way.span {
                return None;
            }
        }
        if !inside(ci, cj) || grid.blocked[idx(ci, cj)] {
            return None;
        }
        Some(((ci, cj), steps as f64 * step_length(k)))
    };

    let states = grid.w * grid.h * H;
    let key = |i: i64, j: i64, k: usize| idx(i, j) * H + k;
    let mut cost = vec![f32::INFINITY; states];
    let mut came = vec![u32::MAX; states];
    let mut how = vec![How::Step; states];
    let mut done = vec![false; states];
    let guess = |i: i64, j: i64| ((i - gi) as f64).hypot((j - gj) as f64) * CELL_FT;
    let mut open = BinaryHeap::new();
    for k in 0..H {
        let s = key(si, sj, k);
        cost[s] = 0.0;
        open.push(Open {
            guess: guess(si, sj) as f32,
            state: s as u32,
        });
    }
    let mut reached = None;
    let mut opened = 0;
    while let Some(Open { state, .. }) = open.pop() {
        let s = state as usize;
        if done[s] {
            continue;
        }
        done[s] = true;
        let k = s % H;
        let cell = (s / H) as i64;
        let (i, j) = (cell % w, cell / w);
        if ((i - gi) as f64).hypot((j - gj) as f64) <= GOAL_CELLS {
            reached = Some(s);
            break;
        }
        opened += 1;
        if opened > MOST_OPENED {
            break;
        }
        let here = f64::from(cost[s]);
        let mut reach = |ni: i64, nj: i64, nk: usize, add: f64, by: How| {
            let n = key(ni, nj, nk);
            let c = (here + add) as f32;
            if done[n] || c >= cost[n] {
                return;
            }
            cost[n] = c;
            came[n] = s as u32;
            how[n] = by;
            open.push(Open {
                guess: c + guess(ni, nj) as f32,
                state: n as u32,
            });
        };
        // On straight.
        if let Some(c) = step_cost(i, j, k) {
            reach(i + HEADINGS[k].0, j + HEADINGS[k].1, k, c, How::Step);
        }
        // A turn, running on straight after it.
        for nk in [(k + 1) % H, (k + H - 1) % H] {
            let (mut ci, mut cj, mut total) = (i, j, Some(0.0));
            for _ in 0..runs[nk] {
                total = total.and_then(|t| Some(t + step_cost(ci, cj, nk)?));
                if total.is_none() {
                    break;
                }
                (ci, cj) = (ci + HEADINGS[nk].0, cj + HEADINGS[nk].1);
            }
            if let Some(t) = total {
                reach(ci, cj, nk, t, How::Turn);
            }
        }
        // A bridge over water, straight on.
        if let Some(((ci, cj), length)) = bridge(i, j, k) {
            reach(ci, cj, k, length * BRIDGE, How::Bridge);
        }
    }
    let Some(reached) = reached else {
        return Ok(straight(from, to));
    };

    // Back from the goal, state by state.
    let mut steps = vec![reached];
    while came[*steps.last().expect("a step")] != u32::MAX {
        steps.push(came[*steps.last().expect("a step")] as usize);
    }
    steps.reverse();
    let middle = |s: usize| {
        let cell = (s / H) as i64;
        [
            grid.x0 + ((cell % w) as f64 + 0.5) * CELL_FT,
            grid.z0 + ((cell / w) as f64 + 0.5) * CELL_FT,
        ]
    };
    let mut points = vec![from];
    let (mut steep, mut bridges) = (Vec::new(), Vec::new());
    let mut t = 0.0;
    let mark = |list: &mut Vec<[f64; 2]>, a: f64, b: f64| match list.last_mut() {
        Some(last) if last[1] >= a - 1e-6 => last[1] = b,
        _ => list.push([a, b]),
    };
    for n in 1..steps.len() {
        let (s, prev) = (steps[n], steps[n - 1]);
        let (k, pk) = (s % H, prev % H);
        let (p, q) = (middle(prev), middle(s));
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        if how[s] == How::Bridge {
            mark(&mut bridges, t, t + length);
        } else {
            let pcell = (prev / H) as i64;
            let (mut ci, mut cj) = (pcell % w, pcell / w);
            let count = if how[s] == How::Turn { runs[k] } else { 1 };
            let step = length / count as f64;
            for r in 0..count {
                if steepest(ci, cj, k) > way.grade + 1e-9 {
                    mark(&mut steep, t + r as f64 * step, t + (r + 1) as f64 * step);
                }
                (ci, cj) = (ci + HEADINGS[k].0, cj + HEADINGS[k].1);
            }
        }
        // A point where it turns: where the heading before this move ends.
        if k != pk && n > 1 {
            points.push(p);
        }
        t += length;
    }
    points.push(to);
    let points = tidy(points);
    Ok(Route {
        length: length_of(&points),
        points,
        steep,
        bridges,
        found: true,
    })
}

/// The steepest slope of each cell's ground, ft a foot, from its neighbours either side.
fn slopes(grid: &Grid) -> Vec<f64> {
    let (w, h) = (grid.w as i64, grid.h as i64);
    let at = |a: i64, b: i64| f64::from(grid.height[(b.clamp(0, h - 1) * w + a.clamp(0, w - 1)) as usize]);
    let mut out = Vec::with_capacity(grid.w * grid.h);
    for j in 0..h {
        for i in 0..w {
            let across = |lo: i64, hi: i64| match (hi - lo) as f64 * CELL_FT {
                0.0 => 1.0,
                d => d,
            };
            let dx = (at(i + 1, j) - at(i - 1, j)) / across((i - 1).max(0), (i + 1).min(w - 1));
            let dz = (at(i, j + 1) - at(i, j - 1)) / across((j - 1).max(0), (j + 1).min(h - 1));
            out.push(dx.hypot(dz));
        }
    }
    out
}

fn straight(from: [f64; 2], to: [f64; 2]) -> Route {
    Route {
        points: vec![from, to],
        length: length_of(&[from, to]),
        steep: Vec::new(),
        bridges: Vec::new(),
        found: false,
    }
}

/// How long a line through `points` is, ft.
pub fn length_of(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .sum()
}

/// `points` without those nearer than a cell to the one before, but its ends.
fn tidy(points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let last = *points.last().expect("a route has ends");
    let mut out = vec![points[0]];
    for &p in &points[1..points.len() - 1] {
        if far(p, *out.last().expect("a point")) >= CELL_FT {
            out.push(p);
        }
    }
    if out.len() > 1 && far(last, *out.last().expect("a point")) < CELL_FT {
        out.pop();
    }
    out.push(last);
    out
}
