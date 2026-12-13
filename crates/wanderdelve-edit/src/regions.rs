//! The regions round a zone's locations, as the old browser editor grew and edited them
//! (`v2/regionGrowth.js`, `v2/regionEdits.js`). Each location grows a region over the land, and the
//! regions cover the zone. Growth is a cost-distance spread over a grid: every cell goes to the
//! location that reaches it most cheaply, where climbing costs more than walking on the flat and
//! water costs more still, so boundaries settle on ridges, cliffs and rivers. The boundary between
//! two regions is traced once and simplified once, so neighbours share it point for point.
//!
//! Editing by hand keeps that: a boundary point is wherever two or more regions have a point at
//! the same spot, and moving, adding or taking one away does it in every region that has it.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

use solidmesh_clipper::clipper6::{
    ClipType, Clipper, IntPoint, Path, Paths, PolyFillType, PolyType, area, orientation,
};

use crate::outlines::{Outline, area_of, inside};

/// The grid's cells at most, which sets how fine it is.
const MOST_CELLS: f64 = 40_000.0;
/// Its cells' side at least, ft.
const FINEST_FT: f64 = 16.0;
/// How much a rise of 1 ft a foot multiplies a step's cost.
const SLOPE_COST: f64 = 8.0;
/// How much stepping into water multiplies it.
const WATER_COST: f64 = 12.0;
/// How far, in cells, a simplified boundary strays from the traced one.
const SIMPLE_CELLS: f64 = 1.2;
/// Points this near are the same point, ft.
const SAME_FT: f64 = 0.05;
/// A point this near the zone's outline is on its edge, ft.
const ON_EDGE_FT: f64 = 0.5;
/// Areas that differ by less than this are the same, square feet.
const SLACK_SQFT: f64 = 4.0;
/// Outline points per foot, for clipping.
const SCALE: f64 = 100.0;

/// Regions by their locations' ids.
pub type Regions = BTreeMap<String, Outline>;

/// The land at a spot: its height, and whether it's wet.
pub type Sample<'a> = &'a dyn Fn(f64, f64) -> (f64, bool);

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn path(points: &[[f64; 2]]) -> Path {
    let mut p: Path = points
        .iter()
        .map(|q| IntPoint::new((q[0] * SCALE).round() as i64, (q[1] * SCALE).round() as i64))
        .collect();
    if !orientation(&p) {
        p.reverse();
    }
    p
}

fn points_of(p: &Path) -> Outline {
    p.iter()
        .map(|q| [q.x as f64 / SCALE, q.y as f64 / SCALE])
        .collect()
}

fn clip(kind: ClipType, subject: &[Outline], clips: &[Outline]) -> Paths {
    let mut c = Clipper::new();
    let s: Paths = subject.iter().map(|o| path(o)).collect();
    let k: Paths = clips.iter().map(|o| path(o)).collect();
    let _ = c.add_paths(&s, PolyType::Subject, true);
    let _ = c.add_paths(&k, PolyType::Clip, true);
    let mut out = Paths::new();
    let _ = c.execute(kind, &mut out, PolyFillType::NonZero, PolyFillType::NonZero);
    out
}

/// The largest outer ring among these paths.
fn largest(paths: &Paths) -> Option<Outline> {
    paths
        .iter()
        .filter(|p| orientation(p))
        .max_by(|a, b| area(a).abs().total_cmp(&area(b).abs()))
        .map(points_of)
}

/// The area these paths cover, holes taken away, square feet.
fn covered(paths: &Paths) -> f64 {
    paths.iter().map(|p| area(p)).sum::<f64>() / (SCALE * SCALE)
}

/// The grid over a zone's box, a cell's margin all round.
struct Grid {
    x0: f64,
    z0: f64,
    cell: f64,
    cols: usize,
    rows: usize,
}

impl Grid {
    fn over(zone: &[[f64; 2]]) -> Grid {
        let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in zone {
            (x0, z0, x1, z1) = (x0.min(p[0]), z0.min(p[1]), x1.max(p[0]), z1.max(p[1]));
        }
        let cell = FINEST_FT.max(((x1 - x0) * (z1 - z0) / MOST_CELLS).sqrt());
        Grid {
            x0: x0 - cell,
            z0: z0 - cell,
            cell,
            cols: ((x1 - x0) / cell).ceil() as usize + 2,
            rows: ((z1 - z0) / cell).ceil() as usize + 2,
        }
    }

    fn center(&self, k: usize) -> [f64; 2] {
        [
            self.x0 + ((k % self.cols) as f64 + 0.5) * self.cell,
            self.z0 + ((k / self.cols) as f64 + 0.5) * self.cell,
        ]
    }

    fn cell_of(&self, p: [f64; 2]) -> Option<usize> {
        let (i, j) = (
            ((p[0] - self.x0) / self.cell).floor(),
            ((p[1] - self.z0) / self.cell).floor(),
        );
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.cols && (j as usize) < self.rows)
            .then(|| j as usize * self.cols + i as usize)
    }

    /// Which cells have their middles inside the outline.
    fn fill(&self, outline: &[[f64; 2]]) -> Vec<bool> {
        let mut out = vec![false; self.cols * self.rows];
        for j in 0..self.rows {
            let z = self.z0 + (j as f64 + 0.5) * self.cell;
            let mut crossings = Vec::new();
            let n = outline.len();
            for a in 0..n {
                let (pa, pb) = (outline[a], outline[(a + n - 1) % n]);
                if (pa[1] > z) != (pb[1] > z) {
                    crossings.push(pa[0] + (z - pa[1]) * (pb[0] - pa[0]) / (pb[1] - pa[1]));
                }
            }
            crossings.sort_by(f64::total_cmp);
            for c in crossings.chunks(2).filter(|c| c.len() == 2) {
                let from = ((c[0] - self.x0) / self.cell - 0.5).ceil().max(0.0) as usize;
                let to = ((c[1] - self.x0) / self.cell - 0.5).floor();
                if to < 0.0 {
                    continue;
                }
                for i in from..=(to as usize).min(self.cols - 1) {
                    out[j * self.cols + i] = true;
                }
            }
        }
        out
    }
}

struct Cheapest {
    cost: f64,
    cell: usize,
}
impl PartialEq for Cheapest {
    fn eq(&self, o: &Self) -> bool {
        self.cost == o.cost
    }
}
impl Eq for Cheapest {}
impl PartialOrd for Cheapest {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cheapest {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost)
    }
}

/// The middle of an outline's corners.
fn middle(points: &[[f64; 2]]) -> [f64; 2] {
    let n = points.len() as f64;
    [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    ]
}

/// The regions of `locations` (id and outline each) in the zone outlined by `zone`, each a closed
/// outline inside it. A location too small to hold a cell grows from the cell its middle's in.
pub fn grow_regions(zone: &[[f64; 2]], locations: &[(String, Outline)], sample: Sample) -> Regions {
    if locations.is_empty() || zone.len() < 3 {
        return Regions::new();
    }
    let grid = Grid::over(zone);
    let count = grid.cols * grid.rows;
    let in_zone = grid.fill(zone);
    let mut labels = vec![-1i32; count];
    for (n, (_, points)) in locations.iter().enumerate() {
        let own = grid.fill(points);
        let mut any = false;
        for k in 0..count {
            if own[k] && in_zone[k] {
                labels[k] = n as i32;
                any = true;
            }
        }
        if !any && let Some(k) = grid.cell_of(middle(points)) {
            labels[k] = n as i32;
        }
    }
    spread(&grid, &in_zone, &mut labels, sample);
    fill_rest(&grid, &mut labels);
    let rings = trace_rings(&grid, &labels, locations.len());
    let zone_o = vec![zone.to_vec()];
    let mut out = Regions::new();
    for (n, (id, _)) in locations.iter().enumerate() {
        let Some(ring) = &rings[n] else { continue };
        if let Some(clipped) = largest(&clip(ClipType::Intersection, std::slice::from_ref(ring), &zone_o)) {
            out.insert(
                id.clone(),
                clipped.iter().map(|p| [round(p[0]), round(p[1])]).collect(),
            );
        }
    }
    // Each region holds all of its own location and none of another's, though the grid's cells and
    // simplifying cut across them.
    let outlines: BTreeMap<&String, Outline> = locations
        .iter()
        .map(|(id, p)| (id, p.iter().map(|q| [round(q[0]), round(q[1])]).collect()))
        .collect();
    let ids: Vec<String> = out.keys().cloned().collect();
    for id in ids {
        let own = clip(ClipType::Intersection, &[outlines[&id].clone()], &zone_o);
        let mut with: Vec<Outline> = vec![out[&id].clone()];
        with.extend(own.iter().map(points_of));
        let joined: Vec<Outline> = clip(ClipType::Union, &with, &[]).iter().map(points_of).collect();
        let others: Vec<Outline> = outlines
            .iter()
            .filter(|(o, _)| **o != &id)
            .map(|(_, p)| p.clone())
            .collect();
        if let Some(held) = largest(&clip(ClipType::Difference, &joined, &others)) {
            out.insert(id, held.iter().map(|p| [round(p[0]), round(p[1])]).collect());
        }
    }
    share_points(&mut out);
    out
}

/// Spreads the labels over the zone's cells from the locations', cheapest first, each step costing
/// its length, more for climbing and for stepping into water.
fn spread(grid: &Grid, in_zone: &[bool], labels: &mut [i32], sample: Sample) {
    let count = grid.cols * grid.rows;
    let mut height = vec![0.0; count];
    let mut water = vec![false; count];
    for k in 0..count {
        if !in_zone[k] && labels[k] < 0 {
            continue;
        }
        let [x, z] = grid.center(k);
        (height[k], water[k]) = sample(x, z);
    }
    let mut cost = vec![f64::INFINITY; count];
    let mut heap = BinaryHeap::new();
    for k in 0..count {
        if labels[k] >= 0 {
            cost[k] = 0.0;
            heap.push(Cheapest { cost: 0.0, cell: k });
        }
    }
    let steps: Vec<(i64, i64, f64)> = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ]
    .iter()
    .map(|&(a, b)| (a, b, (a as f64).hypot(b as f64) * grid.cell))
    .collect();
    let (cols, rows) = (grid.cols as i64, grid.rows as i64);
    while let Some(Cheapest { cost: c, cell: k }) = heap.pop() {
        if c > cost[k] {
            continue;
        }
        let (i, j) = ((k % grid.cols) as i64, (k / grid.cols) as i64);
        for &(di, dj, run) in &steps {
            let (ni, nj) = (i + di, j + dj);
            if ni < 0 || nj < 0 || ni >= cols || nj >= rows {
                continue;
            }
            let n = (nj * cols + ni) as usize;
            if !in_zone[n] {
                continue;
            }
            let rise = (height[n] - height[k]).abs() / run;
            let step = run * (1.0 + SLOPE_COST * rise) * if water[n] { WATER_COST } else { 1.0 };
            if c + step >= cost[n] {
                continue;
            }
            cost[n] = c + step;
            labels[n] = labels[k];
            heap.push(Cheapest {
                cost: cost[n],
                cell: n,
            });
        }
    }
}

/// Gives every cell still without a label its nearest labelled cell's, so the regions reach past
/// the zone's edge, to be cut back to it.
fn fill_rest(grid: &Grid, labels: &mut [i32]) {
    let (cols, rows) = (grid.cols as i64, grid.rows as i64);
    let mut front: Vec<usize> = (0..labels.len()).filter(|&k| labels[k] >= 0).collect();
    while !front.is_empty() {
        let mut next = Vec::new();
        for k in front {
            let (i, j) = ((k % grid.cols) as i64, (k / grid.cols) as i64);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni >= cols || nj >= rows {
                    continue;
                }
                let n = (nj * cols + ni) as usize;
                if labels[n] < 0 {
                    labels[n] = labels[k];
                    next.push(n);
                }
            }
        }
        front = next;
    }
}

/// Each label's outer ring of grid corners, simplified with the boundaries it shares simplified the
/// same way from both sides.
fn trace_rings(grid: &Grid, labels: &[i32], count: usize) -> Vec<Option<Outline>> {
    let (cols, rows) = (grid.cols as i64, grid.rows as i64);
    let at = |i: i64, j: i64| {
        if i < 0 || j < 0 || i >= cols || j >= rows {
            -1
        } else {
            labels[(j * cols + i) as usize]
        }
    };
    let w = cols + 1;
    // A corner where three or more labels meet round it, counting off the grid as one, or two meet
    // only across its diagonal.
    let junction = |key: usize| {
        let (ci, cj) = (key as i64 % w, key as i64 / w);
        let round = [at(ci - 1, cj - 1), at(ci, cj - 1), at(ci, cj), at(ci - 1, cj)];
        let mut kinds = round.to_vec();
        kinds.sort_unstable();
        kinds.dedup();
        kinds.len() >= 3 || (kinds.len() == 2 && round[0] == round[2] && round[1] == round[3])
    };
    let mut edges: Vec<BTreeMap<usize, Vec<usize>>> = vec![BTreeMap::new(); count];
    let c = |ci: i64, cj: i64| (cj * w + ci) as usize;
    for j in 0..rows {
        for i in 0..cols {
            let l = labels[(j * cols + i) as usize];
            if l < 0 {
                continue;
            }
            let e = &mut edges[l as usize];
            let mut add = |a: usize, b: usize| e.entry(a).or_default().push(b);
            if at(i, j - 1) != l {
                add(c(i + 1, j), c(i, j));
            }
            if at(i - 1, j) != l {
                add(c(i, j), c(i, j + 1));
            }
            if at(i, j + 1) != l {
                add(c(i, j + 1), c(i + 1, j + 1));
            }
            if at(i + 1, j) != l {
                add(c(i + 1, j + 1), c(i + 1, j));
            }
        }
    }
    let point = |key: usize| {
        [
            grid.x0 + (key as i64 % w) as f64 * grid.cell,
            grid.z0 + (key as i64 / w) as f64 * grid.cell,
        ]
    };
    let tolerance = SIMPLE_CELLS * grid.cell;
    edges
        .into_iter()
        .map(|mut from| {
            let mut rings: Vec<Vec<usize>> = Vec::new();
            while let Some((&start, _)) = from.iter().next() {
                let mut ring = vec![start];
                let (mut prev, mut here) = (None, start);
                while let Some(nexts) = from.get_mut(&here) {
                    // At a pinch, turn the way that keeps the label's cells together.
                    let pick = match prev {
                        Some(p) if nexts.len() > 1 => sharpest(p, here, nexts, w),
                        _ => 0,
                    };
                    let next = nexts.remove(pick);
                    if nexts.is_empty() {
                        from.remove(&here);
                    }
                    if next == start {
                        break;
                    }
                    ring.push(next);
                    (prev, here) = (Some(here), next);
                }
                rings.push(ring);
            }
            let area_of_ring = |r: &Vec<usize>| area_of(&r.iter().map(|&k| point(k)).collect::<Vec<_>>());
            let outer = rings
                .into_iter()
                .max_by(|a, b| area_of_ring(a).total_cmp(&area_of_ring(b)))?;
            let fixed: Vec<bool> = outer.iter().map(|&k| junction(k)).collect();
            Some(simplify_ring(&outer, &fixed, &point, tolerance))
        })
        .collect()
}

/// Of `nexts`, the corner that turns most to the right coming from `prev` through `here`.
fn sharpest(prev: usize, here: usize, nexts: &[usize], w: i64) -> usize {
    let dir = |a: usize, b: usize| (b as i64 % w - a as i64 % w, b as i64 / w - a as i64 / w);
    let (dx, dz) = dir(prev, here);
    let mut best = (0, i64::MIN);
    for (k, &n) in nexts.iter().enumerate() {
        let (ex, ez) = dir(here, n);
        let turn = dx * ez - dz * ex;
        if turn > best.1 {
            best = (k, turn);
        }
    }
    best.0
}

/// A ring of corner keys simplified between its fixed corners, each stretch in the same direction
/// whichever ring it's in, so two regions simplify the boundary they share alike.
fn simplify_ring(
    ring: &[usize],
    fixed: &[bool],
    point: &dyn Fn(usize) -> [f64; 2],
    tolerance: f64,
) -> Outline {
    let n = ring.len();
    // With no junction, the ring's least corner stands in for one.
    let first = fixed
        .iter()
        .position(|&f| f)
        .unwrap_or_else(|| (0..n).min_by_key(|&k| ring[k]).expect("a ring has corners"));
    let mut out = Vec::new();
    let mut from = first;
    loop {
        let mut to = (from + 1) % n;
        while to != first && !fixed[to] {
            to = (to + 1) % n;
        }
        let mut stretch = Vec::new();
        let mut k = from;
        loop {
            stretch.push(ring[k]);
            if k == to && stretch.len() > 1 {
                break;
            }
            k = (k + 1) % n;
        }
        let last = stretch.len() - 1;
        let flip =
            stretch[last] < stretch[0] || (stretch[last] == stretch[0] && stretch[1] > stretch[last - 1]);
        if flip {
            stretch.reverse();
        }
        let mut kept = douglas_peucker(&stretch.iter().map(|&k| point(k)).collect::<Vec<_>>(), tolerance);
        if flip {
            kept.reverse();
        }
        kept.pop();
        out.extend(kept);
        from = to;
        if from == first {
            break;
        }
    }
    out
}

/// The points of a line simplified by Douglas and Peucker's method, its ends kept.
pub fn douglas_peucker(points: &[[f64; 2]], tolerance: f64) -> Outline {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut farthest) = (None, tolerance);
        for k in a + 1..b {
            let d = off_line(points[k], points[a], points[b]);
            if d > farthest {
                (far, farthest) = (Some(k), d);
            }
        }
        if let Some(f) = far {
            keep[f] = true;
            stack.push((a, f));
            stack.push((f, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

fn off_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dz);
    if length == 0.0 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    ((p[0] - a[0]) * dz - (p[1] - a[1]) * dx).abs() / length
}

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() <= SAME_FT && (a[1] - b[1]).abs() <= SAME_FT
}

/// How far `p` is from the segment a-b, and the nearest spot on it.
fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, [f64; 2]) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dz * dz;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let at = [a[0] + t * dx, a[1] + t * dz];
    ((p[0] - at[0]).hypot(p[1] - at[1]), at)
}

/// Whether `p` lies on the zone's outline.
pub fn on_zone_edge(zone: &[[f64; 2]], p: [f64; 2]) -> bool {
    (0..zone.len()).any(|k| to_segment(p, zone[k], zone[(k + 1) % zone.len()]).0 <= ON_EDGE_FT)
}

/// The regions with a point at `at`, and where in each.
fn holders(regions: &Regions, at: [f64; 2]) -> Vec<(String, usize)> {
    regions
        .iter()
        .filter_map(|(id, points)| points.iter().position(|&p| same(p, at)).map(|k| (id.clone(), k)))
        .collect()
}

/// Moves the boundary point at `from` to `to` in every region that has it. Refused for a point on
/// the zone's edge, which stays where the zone has it, and for one moved out of the zone.
pub fn move_boundary(
    zone: &[[f64; 2]],
    regions: &Regions,
    from: [f64; 2],
    to: [f64; 2],
) -> Result<Regions, String> {
    let found = holders(regions, from);
    if found.is_empty() {
        return Err("there's no region point there".into());
    }
    if on_zone_edge(zone, from) {
        return Err("a point on the zone's edge stays on it".into());
    }
    if !inside(zone, to) || on_zone_edge(zone, to) {
        return Err("a boundary stays inside its zone".into());
    }
    Ok(found
        .into_iter()
        .map(|(id, k)| {
            let mut points = regions[&id].clone();
            points[k] = to;
            (id, points)
        })
        .collect())
}

/// An edge's ends, and a spot on it.
pub type EdgeSpot = ([f64; 2], [f64; 2], [f64; 2]);

/// The regions' edge nearest `at`, within `reach` ft: its ends and the spot on it nearest `at`.
pub fn nearest_edge(regions: &Regions, at: [f64; 2], reach: f64) -> Option<EdgeSpot> {
    let mut best: Option<(f64, EdgeSpot)> = None;
    for points in regions.values() {
        for k in 0..points.len() {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            let (d, on) = to_segment(at, a, b);
            if d <= reach && best.is_none_or(|x| d < x.0) {
                best = Some((d, (a, b, on)));
            }
        }
    }
    best.map(|(_, e)| e)
}

/// Adds the point `at` to the edge from `a` to `b`, in every region that has that edge, either way
/// round.
pub fn add_boundary(regions: &Regions, a: [f64; 2], b: [f64; 2], at: [f64; 2]) -> Result<Regions, String> {
    let out: Regions = regions
        .iter()
        .filter_map(|(id, points)| {
            let n = points.len();
            let k = (0..n).find(|&j| {
                let (p, q) = (points[j], points[(j + 1) % n]);
                (same(p, a) && same(q, b)) || (same(p, b) && same(q, a))
            })?;
            let mut with = points.clone();
            with.insert(k + 1, at);
            Some((id.clone(), with))
        })
        .collect();
    if out.is_empty() {
        Err("there's no region edge there".into())
    } else {
        Ok(out)
    }
}

/// Takes the boundary point at `at` out of every region that has it. Refused for a point on the
/// zone's edge, one where three regions meet, and one that would leave a region with fewer than
/// three points.
pub fn remove_boundary(zone: &[[f64; 2]], regions: &Regions, at: [f64; 2]) -> Result<Regions, String> {
    let found = holders(regions, at);
    if found.is_empty() {
        return Err("there's no region point there".into());
    }
    if on_zone_edge(zone, at) {
        return Err("a point on the zone's edge stays on it".into());
    }
    if found.len() != 2 {
        return Err("that's where three regions meet".into());
    }
    let ends: Vec<([f64; 2], [f64; 2])> = found
        .iter()
        .map(|(id, k)| {
            let p = &regions[id];
            (p[(k + p.len() - 1) % p.len()], p[(k + 1) % p.len()])
        })
        .collect();
    let ((a0, a1), (b0, b1)) = (ends[0], ends[1]);
    if !((same(a0, b0) && same(a1, b1)) || (same(a0, b1) && same(a1, b0))) {
        return Err("that's where three regions meet".into());
    }
    let mut out = Regions::new();
    for (id, k) in found {
        let mut points = regions[&id].clone();
        if points.len() <= 3 {
            return Err("a region needs three points".into());
        }
        points.remove(k);
        out.insert(id, points);
    }
    Ok(out)
}

/// What's wrong with a zone's regions after an edit: one whose edge crosses itself, a location
/// outside its own, or two that overlap. Each entry is a location's name, outline and region.
pub fn regions_trouble(entries: &[(String, Outline, Outline)]) -> Option<String> {
    let mut rings = Vec::new();
    for (name, outline, region) in entries {
        if region.len() < 3 {
            continue;
        }
        let own = covered(&clip(ClipType::Union, std::slice::from_ref(region), &[]));
        if (own - area_of(region)).abs() > SLACK_SQFT {
            return Some(format!("{name}'s region crosses itself"));
        }
        if outline.len() >= 3
            && covered(&clip(
                ClipType::Difference,
                std::slice::from_ref(outline),
                std::slice::from_ref(region),
            )) > SLACK_SQFT
        {
            return Some(format!("{name} isn't inside its region"));
        }
        rings.push(region.clone());
    }
    if rings.len() < 2 {
        return None;
    }
    let sum: f64 = rings.iter().map(|r| area_of(r)).sum();
    let union = covered(&clip(ClipType::Union, &rings, &[]));
    (sum - union > SLACK_SQFT).then(|| "two regions overlap".to_string())
}

/// The id of the region that shares the longest edge with region `id`.
pub fn longest_neighbour(regions: &Regions, id: &str) -> Option<String> {
    let mine = regions.get(id)?;
    let edges = |p: &Outline| {
        (0..p.len())
            .map(|k| (p[k], p[(k + 1) % p.len()]))
            .collect::<Vec<_>>()
    };
    let my_edges = edges(mine);
    regions
        .iter()
        .filter(|(other, _)| other.as_str() != id)
        .map(|(other, points)| {
            let length: f64 = edges(points)
                .into_iter()
                .filter(|&(p, q)| {
                    my_edges
                        .iter()
                        .any(|&(a, b)| (same(a, q) && same(b, p)) || (same(a, p) && same(b, q)))
                })
                .map(|(p, q)| (q[0] - p[0]).hypot(q[1] - p[1]))
                .sum();
            (other, length)
        })
        .filter(|(_, l)| *l > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(o, _)| o.clone())
}

/// The largest outer ring of these outlines put together.
pub fn union_ring(rings: &[Outline]) -> Option<Outline> {
    largest(&clip(ClipType::Union, rings, &[]))
}

/// The part of `region` outside `cut`, its largest piece. A cut wholly inside it leaves a hole,
/// joined to the outline by a slit from its nearest corner, so it stays one outline.
pub fn cut_out(region: &Outline, cut: &Outline) -> Option<Outline> {
    let left = clip(
        ClipType::Difference,
        std::slice::from_ref(region),
        std::slice::from_ref(cut),
    );
    let mut outer = largest(&left)?;
    for hole in left.iter().filter(|p| !orientation(p)).map(points_of) {
        if !hole.iter().all(|&p| inside(&outer, p)) {
            continue;
        }
        let mut best = (0, 0, f64::INFINITY);
        for (i, a) in outer.iter().enumerate() {
            for (j, b) in hole.iter().enumerate() {
                let d = (a[0] - b[0]).hypot(a[1] - b[1]);
                if d < best.2 {
                    best = (i, j, d);
                }
            }
        }
        let (i, j, _) = best;
        let mut ring: Outline = outer[..=i].to_vec();
        ring.extend(&hole[j..]);
        ring.extend(&hole[..=j]);
        ring.extend(&outer[i..]);
        outer = ring;
    }
    Some(outer)
}

/// Gives each region every other region's point that lies along one of its edges, so regions that
/// share an edge share all its points, as moving one in all of them needs.
pub fn share_points(regions: &mut Regions) {
    let ids: Vec<String> = regions.keys().cloned().collect();
    for id in &ids {
        let points = regions[id].clone();
        let others: Vec<[f64; 2]> = regions
            .iter()
            .filter(|(o, _)| *o != id)
            .flat_map(|(_, p)| p.iter().copied())
            .collect();
        let mut out: Outline = Vec::new();
        for k in 0..points.len() {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            out.push(a);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
            let mut between: Vec<([f64; 2], f64)> = others
                .iter()
                .filter(|&&p| !same(p, a) && !same(p, b) && to_segment(p, a, b).0 <= SAME_FT)
                .map(|&p| (p, (p[0] - a[0]).hypot(p[1] - a[1]) / length))
                .collect();
            between.sort_by(|x, y| x.1.total_cmp(&y.1));
            for (p, _) in between {
                if !same(*out.last().expect("a point"), p) {
                    out.push(p);
                }
            }
        }
        if out.len() != points.len() {
            regions.insert(id.clone(), out);
        }
    }
}
