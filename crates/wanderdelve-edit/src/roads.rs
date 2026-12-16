//! Roads, trails and footpaths, as the old browser editor's road tool drew them (`create/roads.js`,
//! `model/roadRouteOps.js`, `model/roadGrades.js`, `model/roadLevel.js`): the Land's roads records,
//! `{id, kind, points: [[x, z, width], ...], pins, grade, seed}`. They're paint only: a road marks
//! the cells it covers as soon as it's drawn, and never moves the ground. Its pins are the author's
//! own points, and the road is routed between them over the ground (`road_route.rs`). Checking a
//! road finds where the ground under it is steeper than its grade, and the gaps it would need a
//! bridge to cross, which the author builds. The level road brush levels the ground across roads,
//! never along them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::road_cells::{ROAD_KINDS, RoadCells, Track, road_track};
use wanderdelve_ground::{CELL_FT, TILE_FT};
use wanderdelve_source::edit::Corner;
use wanderdelve_source::grid::CELLS;

use crate::Editing;
use crate::building::Identified;
use crate::ops::{Changes, fade};
use crate::road_route::{Grid, Route, Way, length_of, route};

/// The Land records roads are.
pub const KIND: &str = "roads";
/// The Land records worn areas are, which paint as roads do.
pub const WORN: &str = "worn";

/// What a kind of road is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadKind {
    pub name: &'static str,
    /// A new one's width, ft.
    pub width: f64,
    /// How steeply it climbs at most, ft a foot.
    pub grade: f64,
    /// How wide a circle its corners are rounded to at least, as times its width.
    pub corner: f64,
    /// How far it can be bridged over a gap or water, ft at most; 0 for never.
    pub span: f64,
}

/// Footpaths, trails and roads.
pub const KINDS: [RoadKind; 3] = [
    RoadKind {
        name: "footpath",
        width: 3.0,
        grade: 0.4,
        corner: 6.0,
        span: 0.0,
    },
    RoadKind {
        name: "trail",
        width: 6.0,
        grade: 0.3,
        corner: 8.0,
        span: 30.0,
    },
    RoadKind {
        name: "road",
        width: 14.0,
        grade: 0.15,
        corner: 8.0,
        span: 100.0,
    },
];

/// The kind named `name`.
pub fn road_kind(name: &str) -> Result<RoadKind, String> {
    KINDS
        .iter()
        .find(|k| k.name == name)
        .copied()
        .ok_or_else(|| format!("a road's kind is one of {}", ROAD_KINDS.join(", ")))
}

/// How far round a stretch's ends routing looks, ft at least, and as a share of how far apart
/// they are.
const MARGIN_FT: f64 = 256.0;
const MARGIN_SHARE: f64 = 0.4;
/// How far apart two pins can be, ft.
pub const MOST_STRETCH_FT: f64 = 4000.0;
/// What crossing a cell with an object placed by hand costs, more, ft.
const HAND_FT: f32 = 120.0;
/// How far apart the ground's read down a road when checking it, ft.
const CHECK_STEP_FT: f64 = 4.0;
/// How far a climb's measured over, ft.
const WINDOW_FT: f64 = 32.0;
/// How far apart the ground's read for gaps, ft.
const GAP_STEP_FT: f64 = 8.0;
/// How far under a straight line from rim to rim a gap reaches at least, ft.
pub const GAP_DEEP_FT: f64 = 4.0;
/// How far it looks for a gap's far rim, ft.
const GAP_FAR_FT: f64 = 400.0;
/// How far either side the ground's slope is measured, ft.
const SLOPE_FT: f64 = 4.0;
/// How far past a road's edge the level road brush eases out, ft.
pub const EASE_FT: f64 = 6.0;

/// A road, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Road {
    pub id: String,
    /// footpath, trail or road.
    pub kind: String,
    /// [x, z, width] ft, from one end to the other.
    pub points: Vec<[f64; 3]>,
    /// The author's own points, the ones it's routed between: their places in `points`. None
    /// means every point is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<usize>,
    /// How steeply it's meant to climb at most, ft a foot, or None for its kind's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<f64>,
    /// How its track wobbles.
    #[serde(default)]
    pub seed: i64,
    /// Its notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Identified for Road {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Road {
    /// How steeply it's meant to climb at most.
    pub fn grade(&self) -> f64 {
        self.grade
            .or_else(|| road_kind(&self.kind).ok().map(|k| k.grade))
            .unwrap_or(1.0)
    }

    /// Its pins' places in its points.
    pub fn pin_indices(&self) -> Vec<usize> {
        if self.pins.is_empty() {
            (0..self.points.len()).collect()
        } else {
            self.pins.clone()
        }
    }

    /// Its pins, [x, z] each.
    pub fn pin_points(&self) -> Vec<[f64; 2]> {
        self.pin_indices()
            .into_iter()
            .filter_map(|k| self.points.get(k).map(|p| [p[0], p[1]]))
            .collect()
    }

    /// Its width, ft: its first point's.
    pub fn width(&self) -> f64 {
        self.points.first().map_or(0.0, |p| p[2])
    }

    /// The track it runs down.
    pub fn track(&self) -> Option<Track> {
        road_track(&self.points, &self.kind, self.seed as f64)
    }
}

/// A road routed through its pins.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Routed {
    /// [x, z] each, from one end to the other.
    pub points: Vec<[f64; 2]>,
    /// The pins' places in `points`.
    pub pins: Vec<usize>,
    /// Ft.
    pub length: f64,
    /// False where a stretch has no way at all and runs straight.
    pub found: bool,
    /// [from, to] ft along it where the ground's steeper than its grade.
    pub steep: Vec<[f64; 2]>,
    /// [from, to] ft along it where it crosses water, on a bridge the author builds.
    pub bridges: Vec<[f64; 2]>,
}

/// A route made ready to work out away from the editor: each stretch's grid and ends, and how
/// the road may run.
pub struct Routing {
    stretches: Vec<(Grid, [f64; 2], [f64; 2])>,
    way: Way,
}

impl Routing {
    /// Routes each stretch in turn. It takes a while over a long road, and needs no editor.
    pub fn work(self) -> Result<Routed, String> {
        let first = self.stretches.first().map_or([0.0, 0.0], |s| s.1);
        let mut out = Routed {
            points: vec![first],
            pins: vec![0],
            length: 0.0,
            found: true,
            steep: Vec::new(),
            bridges: Vec::new(),
        };
        for (grid, from, to) in &self.stretches {
            let r: Route = route(grid, *from, *to, self.way)?;
            let shift = |list: &[[f64; 2]]| {
                list.iter()
                    .map(|[a, b]| [round(out.length + a), round(out.length + b)])
                    .collect::<Vec<_>>()
            };
            let (steep, bridges) = (shift(&r.steep), shift(&r.bridges));
            out.steep.extend(steep);
            out.bridges.extend(bridges);
            out.points.extend(r.points.iter().skip(1));
            out.pins.push(out.points.len() - 1);
            out.length += r.length;
            out.found &= r.found;
        }
        out.points = out.points.iter().map(|p| [round(p[0]), round(p[1])]).collect();
        out.length = length_of(&out.points).round();
        Ok(out)
    }
}

/// What a road's routed as: a new one when `id` is None, else that road again, keeping what's left
/// out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoadRoute {
    pub id: Option<String>,
    /// [x, z] each, two or more.
    pub pins: Vec<[f64; 2]>,
    pub kind: Option<String>,
    pub width: Option<f64>,
    pub grade: Option<f64>,
}

/// What changes about a road, keeping its line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoadChange {
    pub kind: Option<String>,
    pub width: Option<f64>,
    pub grade: Option<f64>,
}

/// Why a stretch of road is in trouble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The ground under it is steeper than its grade, along it or across.
    Steep,
    /// It crosses a gap it would need a bridge for.
    Gap,
    /// It crosses a gap longer than its kind can bridge, or a footpath crosses one.
    Wide,
}

/// A stretch of road in trouble.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Trouble {
    /// Ft down its track.
    pub from: f64,
    pub to: f64,
    /// [x, z] ft, its middle.
    pub at: [f64; 2],
    pub why: Why,
}

/// How steeply a road climbs, and where it's in trouble.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RoadCheck {
    pub id: String,
    pub kind: String,
    pub grade: f64,
    /// Its steepest climb over WINDOW_FT, ft a foot, and where.
    pub steepest: f64,
    pub steepest_at: [f64; 2],
    pub trouble: Vec<Trouble>,
}

/// A track's points, with how far down it each is.
struct Along {
    points: Vec<[f64; 3]>,
    t: Vec<f64>,
}

impl Road {
    /// Its line from `from` to `to` ft down its track, [x, z] each.
    pub fn stretch(&self, from: f64, to: f64) -> Vec<[f64; 2]> {
        let Some(track) = self.track() else {
            return Vec::new();
        };
        let along = Along::of(&track);
        let between = along.points.iter().zip(&along.t);
        std::iter::once(along.at(from))
            .chain(
                between
                    .filter(|(_, t)| from < **t && **t < to)
                    .map(|(p, _)| [p[0], p[1]]),
            )
            .chain([along.at(to)])
            .collect()
    }
}

impl Along {
    fn of(track: &Track) -> Along {
        let points = track.points();
        let mut t = vec![0.0];
        for k in 1..points.len() {
            t.push(t[k - 1] + (points[k][0] - points[k - 1][0]).hypot(points[k][1] - points[k - 1][1]));
        }
        Along { points, t }
    }

    fn length(&self) -> f64 {
        *self.t.last().unwrap_or(&0.0)
    }

    /// [x, z] `t` ft down it.
    fn at(&self, t: f64) -> [f64; 2] {
        let k = self
            .t
            .partition_point(|&v| v < t)
            .clamp(1, self.t.len().max(2) - 1);
        if self.points.len() < 2 {
            return [self.points[0][0], self.points[0][1]];
        }
        let span = self.t[k] - self.t[k - 1];
        let u = if span > 0.0 {
            ((t - self.t[k - 1]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (a, b) = (self.points[k - 1], self.points[k]);
        [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]
    }

    /// The nearest place on it to (x, z): how far from it, how far down it, the spot, and its
    /// width there.
    fn nearest(&self, x: f64, z: f64) -> Option<(f64, f64, [f64; 2], f64)> {
        let mut best: Option<(f64, f64, [f64; 2], f64)> = None;
        for k in 1..self.points.len() {
            let (a, b) = (self.points[k - 1], self.points[k]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dz * dz;
            let u = if l2 > 0.0 {
                (((x - a[0]) * dx + (z - a[1]) * dz) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let p = [a[0] + dx * u, a[1] + dz * u];
            let d = (p[0] - x).hypot(p[1] - z);
            if best.is_none_or(|b| d < b.0) {
                let t = self.t[k - 1] + (self.t[k] - self.t[k - 1]) * u;
                best = Some((d, t, p, a[2] + (b[2] - a[2]) * u));
            }
        }
        best
    }
}

/// The gaps in the ground under a road's middle, read every GAP_STEP_FT, as [from, to] ft down it
/// from rim to rim (the old `gapsIn`): where the ground falls away more steeply than its grade and
/// comes back, at least GAP_DEEP_FT under a straight line from rim to rim.
pub fn gaps_in(middle: &[f64], grade: f64) -> Vec<[f64; 2]> {
    let step = grade * GAP_STEP_FT;
    let deepest = |m: &[f64], a: usize, b: usize| {
        (a + 1..b)
            .map(|k| m[a] + (m[b] - m[a]) * (k - a) as f64 / (b - a) as f64 - m[k])
            .fold(0.0, f64::max)
    };
    let one = |ground: &[f64], back: bool| {
        let far = (GAP_FAR_FT / GAP_STEP_FT).round() as usize;
        let n = ground.len();
        let mut found = Vec::new();
        let mut a = 0;
        while a + 2 < n {
            if ground[a + 1] >= ground[a] - step {
                a += 1;
                continue;
            }
            let b = (a + 2..n.min(a + far + 1)).find(|&k| ground[k] >= ground[a] - step * (k - a) as f64);
            let Some(b) = b else {
                a += 1;
                continue;
            };
            let gap = if back { (n - 1 - b, n - 1 - a) } else { (a, b) };
            if deepest(middle, gap.0, gap.1) < GAP_DEEP_FT {
                a += 1;
                continue;
            }
            found.push(gap);
            a = b;
        }
        found
    };
    // Looking down the road finds a gap from the top of its near wall, and looking back from the
    // top of its far wall. Where both find it, it's from where the ground's back on either side.
    let ahead = one(middle, false);
    let reversed: Vec<f64> = middle.iter().rev().copied().collect();
    let behind = one(&reversed, true);
    let mut both = Vec::new();
    for &gap in &ahead {
        match behind.iter().find(|&&(a, b)| a < gap.1 && b > gap.0) {
            None => both.push(gap),
            Some(&other) => {
                let meet = (gap.0.max(other.0), gap.1.min(other.1));
                both.push(
                    if meet.1 > meet.0 + 1 && deepest(middle, meet.0, meet.1) >= GAP_DEEP_FT {
                        meet
                    } else if gap.1 - gap.0 <= other.1 - other.0 {
                        gap
                    } else {
                        other
                    },
                );
            }
        }
    }
    for &gap in &behind {
        if !ahead.iter().any(|&(a, b)| a < gap.1 && b > gap.0) {
            both.push(gap);
        }
    }
    both.sort();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (a, b) in both {
        match out.last_mut() {
            Some(prev) if a < prev.1 => prev.1 = prev.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out.into_iter()
        .map(|(a, b)| [a as f64 * GAP_STEP_FT, b as f64 * GAP_STEP_FT])
        .collect()
}

/// A new road id, "road" and 4 base-36 characters, from `seed`, one not in `taken`.
fn new_road_id(seed: &str, taken: &BTreeSet<String>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    loop {
        let mut v = h;
        let id: String = (0..4)
            .map(|_| {
                let c = DIGITS[(v % 36) as usize] as char;
                v /= 36;
                c
            })
            .collect();
        let id = format!("road{id}");
        if !taken.contains(&id) {
            return id;
        }
        h = h.wrapping_mul(0x0100_0000_01b3).wrapping_add(1);
    }
}

impl Editing {
    /// The Land's roads, in id order.
    pub fn roads(&self) -> Vec<Road> {
        self.package.lands[&self.land]
            .records
            .of(KIND)
            .filter_map(|(id, r)| {
                let mut road: Road = serde_json::from_value(Value::Object(r.clone())).ok()?;
                road.id = id.to_string();
                Some(road)
            })
            .collect()
    }

    /// The road with id `id`.
    pub fn road(&self, id: &str) -> Result<Road, String> {
        self.roads()
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("there's no road {id}"))
    }

    /// The grid routing reads round `ends`: the ground's heights, its water, structures, and what's
    /// placed by hand. Off the ground counts as a structure, never crossed.
    pub fn road_grid(&mut self, ends: &[[f64; 2]]) -> Grid {
        let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in ends {
            (x0, z0, x1, z1) = (x0.min(p[0]), z0.min(p[1]), x1.max(p[0]), z1.max(p[1]));
        }
        let margin = MARGIN_FT.max((x1 - x0).hypot(z1 - z0) * MARGIN_SHARE);
        let (i0, j0) = (
            ((x0 - margin) / CELL_FT).floor() as i64,
            ((z0 - margin) / CELL_FT).floor() as i64,
        );
        let (i1, j1) = (
            ((x1 + margin) / CELL_FT).ceil() as i64,
            ((z1 + margin) / CELL_FT).ceil() as i64,
        );
        let (w, h) = ((i1 - i0) as usize, (j1 - j0) as usize);
        let mut grid = Grid::new(i0 as f64 * CELL_FT, j0 as f64 * CELL_FT, w, h);
        let middle = |i: usize, j: usize| {
            (
                grid.x0 + (i as f64 + 0.5) * CELL_FT,
                grid.z0 + (j as f64 + 0.5) * CELL_FT,
            )
        };
        for j in 0..h {
            for i in 0..w {
                let (x, z) = middle(i, j);
                let n = j * w + i;
                match self.terrain.height_at(x, z) {
                    None => grid.blocked[n] = true,
                    Some(y) => {
                        grid.height[n] = y as f32;
                        grid.water[n] = self.terrain.water_at(x, z).is_some();
                    }
                }
            }
        }
        // Structures, by the cells whose middles their floors cover.
        let (gx1, gz1) = (grid.x0 + w as f64 * CELL_FT, grid.z0 + h as f64 * CELL_FT);
        for p in self.structures() {
            let Some(cover) = self.cover_of(&p) else { continue };
            let b = cover.bounds;
            if b[2] < grid.x0 || b[0] > gx1 || b[3] < grid.z0 || b[1] > gz1 {
                continue;
            }
            let cell =
                |v: f64, from: f64, n: usize| (((v - from) / CELL_FT).floor().max(0.0) as usize).min(n - 1);
            for j in cell(b[1], grid.z0, h)..=cell(b[3], grid.z0, h) {
                for i in cell(b[0], grid.x0, w)..=cell(b[2], grid.x0, w) {
                    let (x, z) = middle(i, j);
                    if cover.contains(x, z) {
                        grid.blocked[j * w + i] = true;
                    }
                }
            }
        }
        // What's placed by hand, by the cell it stands in and those round it.
        let chunk_ft = CELLS as f64 * CELL_FT;
        let chunks = |v0: f64, v1: f64| (v0 / chunk_ft).floor() as i32..=(v1 / chunk_ft).floor() as i32;
        let hand: Vec<(f64, f64)> = self.terrain.read_placed(|placed| {
            chunks(grid.z0, gz1)
                .flat_map(|cz| chunks(grid.x0, gx1).map(move |cx| (cx, cz)))
                .flat_map(|(cx, cz)| placed.chunk(cx, cz).iter())
                .filter(|p| p.by_hand)
                .map(|p| (p.x(), p.z()))
                .collect()
        });
        for (x, z) in hand {
            let (ci, cj) = (
                ((x - grid.x0) / CELL_FT).floor() as i64,
                ((z - grid.z0) / CELL_FT).floor() as i64,
            );
            for j in cj - 1..=cj + 1 {
                for i in ci - 1..=ci + 1 {
                    if i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h {
                        grid.extra[j as usize * w + i as usize] += HAND_FT;
                    }
                }
            }
        }
        grid
    }

    /// A road of `kind`, `width` ft wide and meant to climb at most `grade`, routed through `pins`
    /// a stretch at a time, without keeping it: what the road tool draws as pins are placed and
    /// dragged.
    pub fn route_through(
        &mut self,
        pins: &[[f64; 2]],
        kind: &str,
        width: f64,
        grade: f64,
    ) -> Result<Routed, String> {
        self.routing(pins, kind, width, grade)?.work()
    }

    /// What routing a road through `pins` needs, read from the Land, to work out on another
    /// thread with `Routing::work`, as `route_through` does.
    pub fn routing(
        &mut self,
        pins: &[[f64; 2]],
        kind: &str,
        width: f64,
        grade: f64,
    ) -> Result<Routing, String> {
        let k = road_kind(kind)?;
        if pins.len() < 2 || pins.iter().flatten().any(|v| !v.is_finite()) {
            return Err("a road needs two pins or more, [x, z] each".into());
        }
        if !(width > 0.0 && width.is_finite()) {
            return Err("a road's width is feet, more than 0".into());
        }
        if !(grade > 0.0 && grade <= k.grade) {
            return Err(format!(
                "a {kind}'s grade is how steeply it's meant to climb, ft a foot, more than 0 and at most {}",
                k.grade
            ));
        }
        for (n, p) in pins.windows(2).enumerate() {
            if (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]) > MOST_STRETCH_FT {
                return Err(format!(
                    "pins {} and {} are over {MOST_STRETCH_FT} ft apart: add one between them",
                    n + 1,
                    n + 2
                ));
            }
        }
        let way = Way {
            grade,
            corner: k.corner * width,
            span: k.span,
        };
        let stretches = pins.windows(2).map(|p| (self.road_grid(p), p[0], p[1])).collect();
        Ok(Routing { stretches, way })
    }

    /// Routes a road through `r.pins` and keeps it: a new one, a trail unless it says, its kind's
    /// width and grade unless it says; or road `r.id` again, keeping its kind, width and grade
    /// unless it says. Gives the road as kept, and how it was routed.
    pub fn route_road(&mut self, r: &RoadRoute) -> Result<(Road, Routed), String> {
        let (kind, width, grade) = self.road_way(r)?;
        let routed = self.route_through(&r.pins, &kind, width, grade)?;
        let road = self.keep_routed(r, &routed)?;
        Ok((road, routed))
    }

    /// The kind, width and grade road `r` is routed with: as it says, or else as road `r.id` has
    /// them, or else a trail's.
    pub fn road_way(&self, r: &RoadRoute) -> Result<(String, f64, f64), String> {
        let old = r.id.as_deref().map(|id| self.road(id)).transpose()?;
        let kind = r
            .kind
            .clone()
            .or_else(|| old.as_ref().map(|o| o.kind.clone()))
            .unwrap_or_else(|| "trail".into());
        let k = road_kind(&kind)?;
        let width = r
            .width
            .or_else(|| old.as_ref().map(Road::width))
            .unwrap_or(k.width);
        let grade = r
            .grade
            .or_else(|| old.as_ref().map(|o| o.grade().min(k.grade)))
            .unwrap_or(k.grade);
        Ok((kind, width, grade))
    }

    /// Keeps road `r` along `routed`, worked out for it with the way `road_way` gives, as
    /// `route_road` does.
    pub fn keep_routed(&mut self, r: &RoadRoute, routed: &Routed) -> Result<Road, String> {
        let (kind, width, grade) = self.road_way(r)?;
        let old = r.id.as_deref().map(|id| self.road(id)).transpose()?;

        let road = match old {
            Some(o) => Road {
                kind,
                points: routed.points.iter().map(|p| [p[0], p[1], width]).collect(),
                pins: routed.pins.clone(),
                grade: Some(grade),
                ..o
            },
            None => {
                let taken: BTreeSet<String> = self.roads().into_iter().map(|r| r.id).collect();
                let id = new_road_id(&format!("{:?}{kind}", r.pins), &taken);
                Road {
                    seed: id.bytes().fold(0i64, |s, b| (s * 31 + i64::from(b)) % 1000),
                    id,
                    kind,
                    points: routed.points.iter().map(|p| [p[0], p[1], width]).collect(),
                    pins: routed.pins.clone(),
                    grade: Some(grade),
                    rest: Map::new(),
                }
            }
        };
        self.put_rows(KIND, std::slice::from_ref(&road), &[])?;
        Ok(road)
    }

    /// Changes road `id`'s kind, width or grade, keeping its line. A grade past its kind's is
    /// brought down to it.
    pub fn change_road(&mut self, id: &str, change: &RoadChange) -> Result<Road, String> {
        let mut road = self.road(id)?;
        if let Some(kind) = &change.kind {
            road_kind(kind)?;
            road.kind.clone_from(kind);
        }
        let k = road_kind(&road.kind)?;
        if let Some(width) = change.width {
            if !(width > 0.0 && width.is_finite()) {
                return Err("a road's width is feet, more than 0".into());
            }
            for p in &mut road.points {
                p[2] = width;
            }
        }
        if let Some(grade) = change.grade
            && !(grade > 0.0 && grade <= k.grade)
        {
            return Err(format!(
                "a {}'s grade is more than 0 and at most {}",
                k.name, k.grade
            ));
        }
        road.grade = Some(change.grade.unwrap_or_else(|| road.grade()).min(k.grade));
        self.put_rows(KIND, std::slice::from_ref(&road), &[])?;
        Ok(road)
    }

    /// Takes away the roads with ids `ids`.
    pub fn remove_roads(&mut self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() {
            return Err("pick a road".into());
        }
        let gone: Vec<Road> = ids.iter().map(|id| self.road(id)).collect::<Result<_, _>>()?;
        self.put_rows(KIND, &[], &gone)
    }

    /// The roads with ids `ids`, or all of them for none: how steeply each climbs, and where it's
    /// in trouble, from the ground as it is.
    pub fn check_roads(&self, ids: &[String]) -> Result<Vec<RoadCheck>, String> {
        let roads = if ids.is_empty() {
            self.roads()
        } else {
            ids.iter().map(|id| self.road(id)).collect::<Result<_, _>>()?
        };
        Ok(roads.iter().filter_map(|r| self.check_road(r)).collect())
    }

    fn check_road(&self, road: &Road) -> Option<RoadCheck> {
        let k = road_kind(&road.kind).ok()?;
        let along = Along::of(&road.track()?);
        let grade = road.grade();
        let ground = |p: [f64; 2]| self.terrain.height_at(p[0], p[1]).unwrap_or(0.0);
        let length = along.length();
        let spots: Vec<(f64, [f64; 2], f64)> = (0..=(length / CHECK_STEP_FT).floor() as usize)
            .map(|n| {
                let t = n as f64 * CHECK_STEP_FT;
                let p = along.at(t);
                (t, p, ground(p))
            })
            .collect();
        let reach = (WINDOW_FT / CHECK_STEP_FT).round() as usize;
        let (mut steepest, mut steepest_at) = (0.0, spots[0].1);
        for w in spots.windows(reach + 1) {
            let (a, b) = (w[0], w[reach]);
            let climb = (b.2 - a.2).abs() / (b.0 - a.0);
            if climb > steepest {
                steepest = climb;
                steepest_at = [round((a.1[0] + b.1[0]) / 2.0), round((a.1[1] + b.1[1]) / 2.0)];
            }
        }
        // Gaps first, since over a gap it's on a bridge, never steep.
        let middle: Vec<f64> = (0..=(length / GAP_STEP_FT).floor() as usize)
            .map(|n| ground(along.at(n as f64 * GAP_STEP_FT)))
            .collect();
        let gaps = gaps_in(&middle, grade);
        let mut trouble: Vec<Trouble> = Vec::new();
        let add = |from: f64, to: f64, why: Why, list: &mut Vec<Trouble>| match list.last_mut() {
            Some(last) if last.why == why && last.to >= from - 1e-6 => last.to = to,
            _ => list.push(Trouble {
                from,
                to,
                at: [0.0, 0.0],
                why,
            }),
        };
        for &(t, p, _) in &spots {
            if gaps.iter().any(|g| t > g[0] && t < g[1]) {
                continue;
            }
            let slope = |dx: f64, dz: f64| ground([p[0] + dx, p[1] + dz]) - ground([p[0] - dx, p[1] - dz]);
            let s = slope(SLOPE_FT, 0.0).hypot(slope(0.0, SLOPE_FT)) / (2.0 * SLOPE_FT);
            if s > grade + 0.01 {
                add((t - CHECK_STEP_FT).max(0.0), t, Why::Steep, &mut trouble);
            }
        }
        for g in &gaps {
            let why = if g[1] - g[0] > k.span { Why::Wide } else { Why::Gap };
            trouble.push(Trouble {
                from: g[0],
                to: g[1],
                at: [0.0, 0.0],
                why,
            });
        }
        trouble.sort_by(|a, b| a.from.total_cmp(&b.from));
        for t in &mut trouble {
            let m = along.at((t.from + t.to) / 2.0);
            t.at = [round(m[0]), round(m[1])];
            (t.from, t.to) = (round(t.from), round(t.to));
        }
        Some(RoadCheck {
            id: road.id.clone(),
            kind: road.kind.clone(),
            grade,
            steepest: (steepest * 1000.0).round() / 1000.0,
            steepest_at,
            trouble,
        })
    }

    /// What the level road brush changes at `at`, `radius` ft round, `share` of the way at its
    /// middle: each corner on a road, or within EASE_FT past its edge, moves toward the ground under
    /// the road's middle beside it, all the way on the road and easing out past its edge and toward
    /// the brush's rim. The middle never moves, so a road up a hill keeps climbing it, level side to
    /// side. Corners off every road stay as they are.
    pub fn level_road_changes(&self, at: [f64; 2], radius: f64, share: f64) -> Result<Changes, String> {
        if !(radius > 0.0 && radius <= crate::ops::MOST_FT) {
            return Err(format!(
                "give a radius over 0 and at most {} ft",
                crate::ops::MOST_FT
            ));
        }
        if !(share > 0.0 && share <= 1.0) {
            return Err("the share is more than 0 and at most 1".into());
        }
        let b = [at[0] - radius, at[1] - radius, at[0] + radius, at[1] + radius];
        let tracks: Vec<Along> = self
            .roads()
            .iter()
            .filter_map(Road::track)
            .filter(|t| {
                let r = t.bounds();
                r[0] <= b[2] && r[2] >= b[0] && r[1] <= b[3] && r[3] >= b[1]
            })
            .map(|t| Along::of(&t))
            .collect();
        let mut heights = Vec::new();
        if tracks.is_empty() {
            return Ok(Changes::default());
        }
        let span = |v: f64| ((v - radius) / CELL_FT).ceil() as i64..=((v + radius) / CELL_FT).floor() as i64;
        for gz in span(at[1]) {
            for gx in span(at[0]) {
                let (x, z) = (gx as f64 * CELL_FT, gz as f64 * CELL_FT);
                let d = (x - at[0]).hypot(z - at[1]) / radius;
                if d >= 1.0 {
                    continue;
                }
                let best = tracks
                    .iter()
                    .filter_map(|t| t.nearest(x, z))
                    .filter(|n| n.0 <= n.3 / 2.0 + EASE_FT)
                    .min_by(|a, b| (a.0 - a.3 / 2.0).total_cmp(&(b.0 - b.3 / 2.0)));
                let Some((near, _, middle, width)) = best else {
                    continue;
                };
                let corner: Corner = (gx, gz);
                let Some(h) = self.terrain.read(|g| g.height(corner.0, corner.1)) else {
                    continue;
                };
                let Some(target) = self.terrain.height_at(middle[0], middle[1]) else {
                    continue;
                };
                let h = f64::from(h) / 4.0;
                let ease = if near <= width / 2.0 {
                    1.0
                } else {
                    1.0 - (near - width / 2.0) / EASE_FT
                };
                let after = h + (target - h) * (share * fade(d, 0.5) * ease).min(1.0);
                let q = (after * 4.0).round() as i32;
                if q != (h * 4.0).round() as i32 {
                    heights.push((corner, q));
                }
            }
        }
        Ok(Changes {
            heights,
            ..Changes::default()
        })
    }

    /// Levels the ground across roads at `at`, as level_road_changes says, in the stroke. How many
    /// corners it changed.
    pub fn level_road(&mut self, at: [f64; 2], radius: f64, share: f64) -> Result<usize, String> {
        let changes = self.level_road_changes(at, radius, share)?;
        self.apply_changes(&changes)
    }

    /// Hands the roads and worn areas to whatever draws the ground, which paints the cells they
    /// cover, drawing those that changed again.
    pub fn show_roads(&mut self) {
        let records = &self.package.lands[&self.land].records;
        let rows = |kind: &str| -> Vec<(String, Value)> {
            records
                .of(kind)
                .map(|(id, r)| (id.to_string(), Value::Object(r.clone())))
                .collect()
        };
        self.terrain.set_roads(RoadCells::read(rows(KIND), rows(WORN)));
    }
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The tiles a box, west, north, east and south, reaches.
pub(crate) fn tiles_of(b: [f64; 4]) -> impl Iterator<Item = (i64, i64)> {
    let t = |v: f64| (v / TILE_FT).floor() as i64;
    let (x0, x1) = (t(b[0]), t(b[2]));
    (t(b[1])..=t(b[3])).flat_map(move |tz| (x0..=x1).map(move |tx| (tx, tz)))
}
