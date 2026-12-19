//! Places reachable from outside that have no walkable route back. Ground, stacked
//! footholds and cave spans share one directed graph so an exit can go through a cave.
use crate::{
    Editing,
    outlines::{inside, on_outline},
};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::Arc};
use wanderdelve_ground::{CELL_FT as STEP, Slab, face_slope, place, prepare, splits_down};

const MARGIN: f64 = 500.;
const DIR: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

struct Spot {
    at: [f64; 3],
    ground: Option<f64>,
    cave: Option<usize>,
    out: Vec<u32>,
    back: Vec<u32>,
    selected: bool,
}
#[derive(Default)]
struct Graph {
    spots: Vec<Spot>,
    edges: Vec<usize>,
    mouths: Vec<usize>,
}

impl Graph {
    fn add(&mut self, at: [f64; 3], ground: Option<f64>, cave: Option<usize>, selected: bool) -> usize {
        let n = self.spots.len();
        self.spots.push(Spot {
            at,
            ground,
            cave,
            selected,
            out: vec![],
            back: vec![],
        });
        n
    }
    fn link(&mut self, a: usize, b: usize) {
        self.spots[a].out.push(b as u32);
        self.spots[b].back.push(a as u32);
    }
    fn flood(&self, reverse: bool) -> Vec<bool> {
        let mut seen = vec![false; self.spots.len()];
        let mut todo = self.edges.clone();
        if !reverse {
            todo.extend(&self.mouths);
        }
        for &i in &todo {
            seen[i] = true;
        }
        while let Some(i) = todo.pop() {
            let s = &self.spots[i];
            let links = if reverse { &s.back } else { &s.out };
            for &n in links {
                if !std::mem::replace(&mut seen[n as usize], true) {
                    todo.push(n as usize);
                }
            }
        }
        seen
    }
    fn report(&self, names: &[&str]) -> Value {
        let escapes = self.flood(true);
        let mut reached = self.flood(false);
        let mut result = vec![];
        for (i, s) in self.spots.iter().enumerate() {
            if escapes[i] || !reached[i] {
                continue;
            }
            let mut todo = vec![i];
            let mut selected = false;
            let mut low = s.at;
            let mut rim = f64::INFINITY;
            let mut cells = HashSet::new();
            let mut bounds = [low[0], low[2], low[0], low[2]];
            while let Some(n) = todo.pop() {
                if !std::mem::take(&mut reached[n]) {
                    continue;
                }
                let p = &self.spots[n];
                let [x, y, z] = p.at;
                selected |= p.selected;
                if y < low[1] {
                    low = p.at
                }
                cells.insert((x as i64, z as i64));
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(z),
                    bounds[2].max(x),
                    bounds[3].max(z),
                ];
                for &m in p.out.iter().chain(&p.back) {
                    let m = m as usize;
                    if self.spots[m].cave != s.cave {
                        continue;
                    }
                    if escapes[m] {
                        rim = rim.min(self.spots[m].at[1]);
                    } else if reached[m] {
                        todo.push(m);
                    }
                }
            }
            if !selected {
                continue;
            }
            let [x, y, z] = low;
            let mut r = json!({"at":[x,z],"bounds":bounds,"low":y,"depth":rim.is_finite().then(||(rim-y).max(0.)),"size":cells.len()*64});
            if let Some(net) = s.cave {
                r["cave"] = json!(names[net]);
                r["at"] = json!(low);
                r["depth"] = Value::Null;
                r["size"] = json!(cells.len() * 16);
            }
            result.push(r);
        }
        result.sort_by_key(|v| std::cmp::Reverse(v["size"].as_u64()));
        Value::Array(result)
    }
}

struct Grid {
    origin: [i64; 2],
    width: usize,
    height: usize,
    columns: Vec<std::ops::Range<usize>>,
    faces: Vec<[bool; 2]>,
}
impl Grid {
    fn index(&self, i: i64, j: i64) -> Option<usize> {
        let x = (i - self.origin[0]) as usize;
        let z = (j - self.origin[1]) as usize;
        (x < self.width && z < self.height).then(|| z * self.width + x)
    }
    fn coords(&self, k: usize) -> (i64, i64) {
        (
            self.origin[0] + (k % self.width) as i64,
            self.origin[1] + (k / self.width) as i64,
        )
    }
    // A step along a crease needs one walkable face. Across it, both must be walkable.
    fn walkable(&self, i: i64, j: i64, di: i64, dj: i64) -> bool {
        let (x, z) = (i + di.min(0), j + dj.min(0));
        let at = |x, z| self.index(x, z).map_or([false; 2], |k| self.faces[k]);
        let [a, b] = at(x, z);
        let down = splits_down(x, z);
        if dj == 0 {
            return a || at(x, z - 1)[1];
        }
        if di == 0 {
            return at(x, z)[down as usize] || at(x - 1, z)[splits_down(x - 1, z) as usize ^ 1];
        }
        if down == (di == dj) { a || b } else { a && b }
    }
    fn connect(&self, g: &mut Graph, climb: f64) {
        for (k, col) in self.columns.iter().enumerate() {
            let (i, j) = self.coords(k);
            for u in col.clone() {
                for (di, dj) in DIR {
                    let Some(m) = self.index(i + di, j + dj) else {
                        continue;
                    };
                    let a = &g.spots[u];
                    let lift = STEP * climb * (di as f64).hypot(dj as f64);
                    let Some(v) = self.columns[m].clone().rev().find(|&v| {
                        let b = &g.spots[v];
                        b.at[1] - a.at[1] <= lift
                            || matches!((a.ground,b.ground),(Some(h),Some(t)) if b.at[1]>t && t<=h)
                    }) else {
                        continue;
                    };
                    let b = &g.spots[v];
                    if let (Some(h), Some(t)) = (a.ground, b.ground)
                        && b.at[1] > a.at[1]
                        && a.at[1] == h
                        && !(b.at[1] > t && t <= h)
                        && !self.walkable(i, j, di, dj)
                    {
                        continue;
                    }
                    g.link(u, v);
                }
            }
        }
    }
}

/// Inputs for running the walkability check off the UI thread.
pub struct TrapCheck {
    terrain: Arc<crate::Terrain>,
    caves: wanderdelve_source::caves::Caves,
    joins: Vec<Arc<wanderdelve_ground::joins::Piece>>,
    slabs: Vec<crate::slab_shapes::SlabShape>,
    zone: Option<crate::zones::Zone>,
    area: Option<([f64; 2], f64)>,
}

impl Editing {
    pub fn traps(&self, zone: Option<&str>, area: Option<([f64; 2], f64)>) -> Result<Value, String> {
        self.trap_check(zone, area)?.run()
    }

    pub fn trap_check(&self, zone: Option<&str>, area: Option<([f64; 2], f64)>) -> Result<TrapCheck, String> {
        Ok(TrapCheck {
            zone: zone.map(|id| self.zone(id)).transpose()?,
            area,
            terrain: self.terrain.clone(),
            slabs: self.slabs(),
            caves: self.package.lands[&self.land].caves.clone(),
            joins: crate::cave_joins::pieces(&self.package.lands[&self.land]),
        })
    }
}

impl TrapCheck {
    pub fn run(self) -> Result<Value, String> {
        let zone = self.zone;
        let area = self.area;
        if area.is_some_and(|([x, z], r)| !r.is_finite() || r <= 0. || !x.is_finite() || !z.is_finite()) {
            return Err("give a point and a positive radius".into());
        }
        let selected = |p: [f64; 2]| {
            zone.as_ref().is_none_or(|z| inside(&z.points, p))
                && area.is_none_or(|([x, z], r)| (x - p[0]).hypot(z - p[1]) <= r)
        };
        let (lo, hi) = if let Some(z) = &zone {
            if z.points.len() < 3 {
                return Err("the zone needs an outline".into());
            }
            let (mut lo, mut hi) = (z.points[0], z.points[0]);
            for p in &z.points {
                for d in 0..2 {
                    lo[d] = lo[d].min(p[d]);
                    hi[d] = hi[d].max(p[d]);
                }
            }
            (lo, hi)
        } else if let Some(([x, z], r)) = area {
            ([x - r, z - r], [x + r, z + r])
        } else {
            return Err("give a zone or area".into());
        };
        let origin = lo.map(|x| ((x - MARGIN) / STEP).floor() as i64);
        let end = hi.map(|x| ((x + MARGIN) / STEP).ceil() as i64);
        let [w, h] = [0, 1].map(|d| end[d].saturating_sub(origin[d]).saturating_add(1) as usize);
        if w.saturating_mul(h) > 8_000_000
            || origin
                .iter()
                .chain(&end)
                .any(|n| n.unsigned_abs() > i32::MAX as u64)
        {
            return Err("check a smaller area".into());
        }
        let mut grid = Grid {
            origin,
            width: w,
            height: h,
            columns: Vec::with_capacity(w * h),
            faces: vec![[false; 2]; w * h],
        };
        let mut g = Graph::default();
        let climb = 50f64.to_radians().tan();
        let plans: Vec<_> = self
            .terrain
            .structures()
            .into_iter()
            .map(|(p, s)| place(Arc::new(prepare(&s)), p.at, p.turn))
            .collect();
        let slabs: Vec<_> = self
            .slabs
            .iter()
            .filter_map(|s| Slab::read(json!(s)).ok())
            .collect();
        // Limit collision checks to the solids that can reach this tile.
        let tile = |v: f64| (v / wanderdelve_ground::TILE_FT).floor() as i64;
        let mut buildings = std::collections::HashMap::<_, Vec<_>>::new();
        for plan in &plans {
            for key in plan.tiles() {
                buildings.entry(key).or_default().push(plan);
            }
        }
        let mut by_tile = std::collections::HashMap::<_, Vec<_>>::new();
        for slab in &slabs {
            let [x, _, z] = slab.at;
            for i in tile(x - 257.)..=tile(x + 257.) {
                for j in tile(z - 257.)..=tile(z + 257.) {
                    by_tile.entry([i, j]).or_default().push(slab);
                }
            }
        }
        let mut near = vec![false; w * h];
        let mut heights = vec![f64::NAN; w * h];
        for k in 0..w * h {
            let (i, j) = grid.coords(k);
            let (x, z) = (i as f64 * STEP, j as f64 * STEP);
            let start = g.spots.len();
            heights[k] = self.terrain.standing_height(x, z).unwrap_or(f64::NAN);
            near[k] = if let Some(zone) = &zone {
                inside(&zone.points, [x, z]) || on_outline(&zone.points, [x, z]).off <= MARGIN
            } else {
                area.is_some_and(|([a, b], r)| (x - a).hypot(z - b) <= r + MARGIN)
            };
            if near[k] {
                let hit = selected([x, z]);
                let h = heights[k];
                let y = self.terrain.water_at(x, z).filter(|v| v - h > 4.).unwrap_or(h);
                let mut tops = vec![];
                let mut covered = false;
                let key = [tile(x), tile(z)];
                let plans = buildings.get(&key).map(Vec::as_slice).unwrap_or_default();
                let slabs = by_tile.get(&key).map(Vec::as_slice).unwrap_or_default();
                for p in plans {
                    covered |= p.in_footprint(x, z);
                    tops.extend(p.footholds(x, z, climb));
                }
                for s in slabs.iter().filter(|s| s.near(x, z, 0.)) {
                    tops.extend(s.footholds(x, z, climb));
                }
                let blocked = |y: f64| {
                    plans.iter().any(|p| p.hits_trunk(x, z, 1., y + 1.5, y + 5.5))
                        || slabs
                            .iter()
                            .any(|s| s.near(x, z, 1.) && s.enters([x, y + 1.5, z], [x, y + 5.5, z]))
                };
                if h.is_finite() && !covered && !blocked(y) {
                    g.add([x, y, z], Some(h), None, hit);
                }
                tops.sort_by(f64::total_cmp);
                tops.dedup();
                for top in tops {
                    if (!y.is_finite() || top >= y + 0.5) && !blocked(top) {
                        g.add([x, top, z], None, None, hit);
                    }
                }
            }
            grid.columns.push(start..g.spots.len());
        }
        for k in 0..w * h {
            let (i, j) = grid.coords(k);
            if near[k]
                && DIR
                    .iter()
                    .any(|&(di, dj)| grid.index(i + di, j + dj).is_none_or(|m| !near[m]))
            {
                g.edges.extend(grid.columns[k].clone());
            }
            if k % w + 1 < w && k + w + 1 < w * h {
                let down = splits_down(i, j);
                grid.faces[k] = [0.1, 0.9].map(|v| {
                    face_slope(
                        heights[k],
                        heights[k + 1],
                        heights[k + w],
                        heights[k + w + 1],
                        0.5,
                        v,
                        STEP,
                        down,
                    ) <= climb
                });
            }
        }
        drop(heights);
        grid.connect(&mut g, climb);
        let caves = &self.caves;
        let names: Vec<_> = caves.nets().collect();
        let blocks: Vec<_> = self.joins.iter().map(|p| crate::cave_joins::block(p)).collect();
        // Where to stand in front of each join's ends, by its place among them and which end it is.
        let mut fronts = std::collections::HashMap::<(usize, usize), usize>::new();
        for (net, name) in names.iter().enumerate() {
            let v = &caves.get(name).expect("listed cave").voxels;
            let (width, _) = v.size();
            let [x0, y0, z0] = [0, 1, 2].map(|d| f64::from(v.origin[d]) + f64::from(v.low[d]));
            let mut columns = std::collections::HashMap::<usize, Vec<(usize, f64, f64)>>::new();
            for (k, spans) in v.columns.iter().enumerate() {
                if spans.is_empty() {
                    continue;
                }
                let x = x0 + (k % width) as f64 * 4. + 2.;
                let z = z0 + (k / width) as f64 * 4. + 2.;
                let surface = self.terrain.height_at(x, z);
                for span in spans {
                    let y = y0 + f64::from(span.floor) * 4.;
                    let ceiling = y + f64::from(span.height) * 4.;
                    if ceiling - y < 6. {
                        continue;
                    }
                    let corner = ((x - 2.) as i32, (z - 2.) as i32);
                    if blocks
                        .iter()
                        .filter_map(|b| b.get(&corner))
                        .flatten()
                        .any(|b| y < f64::from(b.hi) && f64::from(b.lo) < ceiling)
                    {
                        continue;
                    }
                    let u = g.add([x, y, z], None, Some(net), selected([x, z]));
                    if surface.is_some_and(|h| y < h && (span.open || h < ceiling)) {
                        g.mouths.push(u);
                        let (i, j) = ((x / STEP).floor() as i64, (z / STEP).floor() as i64);
                        for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                            if let Some(q) = grid.index(a, b)
                                && near[q]
                            {
                                if let Some(t) = grid.columns[q].clone().next()
                                    && g.spots[t].ground.is_some()
                                {
                                    g.link(t, u);
                                    g.link(u, t);
                                }
                            } else {
                                g.edges.push(u);
                            }
                        }
                    }
                    for adj in [
                        k.checked_sub(width),
                        k.checked_sub(1).filter(|_| !k.is_multiple_of(width)),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        for &(t, f, c) in columns.get(&adj).into_iter().flatten() {
                            if ceiling.min(c) - y.max(f) < 6. {
                                continue;
                            }
                            if f - y <= 4. * climb {
                                g.link(u, t);
                            }
                            if y - f <= 4. * climb {
                                g.link(t, u);
                            }
                        }
                    }
                    columns.entry(k).or_default().push((u, y, ceiling));
                }
            }
            for (j, join) in self.joins.iter().map(|p| &p.join).enumerate() {
                for (n, end) in join.ends.iter().enumerate() {
                    if end.into != wanderdelve_ground::joins::Into::Net(name.to_string()) {
                        continue;
                    }
                    let [x, y, z] = crate::cave_joins::front(join, n);
                    let (i, j2) = ((x - x0) / 4., (z - z0) / 4.);
                    if i < 0. || j2 < 0. || i >= width as f64 {
                        continue;
                    }
                    let here = columns.get(&(j2 as usize * width + i as usize));
                    let at = here.into_iter().flatten().find(|(_, f, _)| (f - y).abs() <= 4.);
                    if let Some(&(u, ..)) = at {
                        fronts.insert((j, n), u);
                    }
                }
            }
        }
        for (j, piece) in self.joins.iter().enumerate() {
            match [0, 1].map(|n| fronts.get(&(j, n)).copied()) {
                [Some(a), Some(b)] => {
                    g.link(a, b);
                    g.link(b, a);
                }
                // A building's doorway leads on out through the building.
                [Some(one), None] | [None, Some(one)] if piece.join.nets().count() == 1 => g.edges.push(one),
                _ => {}
            }
        }
        drop(grid);
        Ok(g.report(&names))
    }
}
