//! Filling a cave network with what its theme scatters, as a biome's scatters fill the ground
//! (`scatter.rs`): rubble on its floors, ferns on its ledges, fungus on its walls, roots and
//! stalactites under its ceilings. What's placed is ordinary objects in the network, which an author
//! can move or delete; what was placed by hand stays. The same network, theme and seed give the same
//! layout. A network with regions is filled a theme at a time, each spot from the theme it's
//! mostly drawn in.
//!
//! Where things go is found from the network's 4 ft voxel columns, each span of air in one a place
//! with a floor under it and a ceiling over it, and walls where the columns round it are rock. Each
//! thing is then put on the baked shell, which is eased and smoothed off the voxels, so it neither
//! floats nor sinks: a floor's things stand on the shell's floor there, a ceiling's hang from its
//! ceiling, and a wall's are put where a level line out from the air meets the rock, facing back
//! into the air. A hanging object's pieces are at its foot or below it; a wall object's back is at
//! x = 0, and it faces +x.
//!
//! The bands, each feet:
//! - headroom: from the floor to the ceiling over it;
//! - width: across the passage, the narrowest of four ways across, to a wall or a drop either side;
//! - wall: along the floor to the nearest wall;
//! - mouth: along the floor to the nearest air open to the sky;
//! - cliffTop: along the floor to the nearest edge with a drop of `CLIFF_FT` or more past it;
//! - cliffFoot: along the floor to the nearest rise of `CLIFF_FT` or more;
//! - lava, water: along the floor to the nearest edge of a pool of it, 0 in it. A pool down a drop
//!   of no more than `POOL_BELOW_FT` has its edge at the drop's top. A ceiling's things take the
//!   bands of the floor under them, so they can hang over a pool.
//!
//! A theme's decals are planned the same way, each mark a kind and its size a scale, apart from
//! its objects: a decal lies flat on the rock where an object would stand, hang or face out, and
//! decals keep clear of each other, not of objects.
//!
//! A ledge is a narrow floor beside a drop: no wider than `LEDGE_FT`, with a cliff's top within its
//! width. A scatter on floors leaves ledges out, and one on ledges goes only there. Where nothing's
//! in reach, it's `FAR_FT` away.

use std::collections::{HashMap, VecDeque};

use serde_json::{Value, json};
use wanderdelve_ground::{
    CaveBake,
    baking::{AirSpan, Network},
    cave_pools::{Flooded, Liquid},
    cave_themes::{Bands, CaveScatter, CaveWhere},
};
use wanderdelve_source::{
    caves::{Cave, DECAL_MARKS, Decal},
    edit::Stroke,
    placements::Placement,
};

use crate::{
    Editing,
    cave_ops::NET,
    growing::Objects,
    noise::hash2,
    placing::quarter,
    scatter::{FAR_FT, band_share, set_in_stands},
    walking::WALK_DEG,
};

/// A voxel column's side, ft.
const COLUMN_FT: f64 = 4.0;
/// How far a floor may step up or down to the next column's and still be walked on to.
const STEP_FT: i64 = 4;
/// How high a drop or a rise is to be a cliff.
pub const CLIFF_FT: i64 = 8;
/// How far down a drop a pool can lie and still have its edge at the drop's top.
const POOL_BELOW_FT: f64 = 16.0;
/// The widest a ledge is.
pub const LEDGE_FT: f64 = 12.0;
/// How far across a passage is measured each way, at most.
const ACROSS_FT: f64 = 128.0;
/// How far the shell may be from a voxel floor or ceiling to be taken as it.
const NEAR_FT: f64 = 6.0;
/// How far out past a column's side the shell's wall is looked for.
const OUT_FT: f64 = 6.0;
/// How far a wall thing keeps from the floor and the ceiling.
const WALL_MARGIN_FT: f64 = 1.0;
const DEFAULT_SCALE: [f64; 2] = [0.85, 1.15];
/// Degrees in a 64th of a turn.
const TURN_STEP: f64 = 5.625;

/// What a cave surface a scatter can go on is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Surface {
    Floor,
    Ledge,
    Wall,
    Ceiling,
}

impl Surface {
    fn named(name: &str) -> Option<Surface> {
        Some(match name {
            "floor" => Surface::Floor,
            "ledge" => Surface::Ledge,
            "wall" => Surface::Wall,
            "ceiling" => Surface::Ceiling,
            _ => return None,
        })
    }
}

/// A span of air in a column, its floor a place to stand: the column, which span, its floor and
/// ceiling, and its bands.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub column: (i64, i64),
    pub span: usize,
    pub floor: i64,
    pub ceiling: i64,
    pub open: bool,
    pub headroom: f64,
    pub width: f64,
    pub wall: f64,
    pub mouth: f64,
    pub cliff_top: f64,
    pub cliff_foot: f64,
    pub lava: f64,
    pub water: f64,
}

impl Place {
    /// Whether it's a ledge: narrow, beside a drop.
    pub fn ledge(&self) -> bool {
        self.width <= LEDGE_FT && self.cliff_top <= self.width
    }
}

/// A wall beside a place: the way out to it, [dx, dz], and the heights of rock there, from and to.
pub type Wall = ([i64; 2], i64, i64);

/// Something placed: where, and how far its footprint reaches.
type Spot = ([f64; 3], f64);

/// A network's places, and the sides of each that are walls: where the column that way is rock
/// from the floor up, with the heights of rock there.
pub struct Places {
    pub network: Network,
    pub places: Vec<Place>,
    /// Each place's walls.
    pub walls: Vec<Vec<Wall>>,
}

/// The four ways round a column, then the four across its corners.
const AROUND: [[i64; 2]; 8] = [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
    [1, 1],
    [1, -1],
    [-1, 1],
    [-1, -1],
];

/// The span of column `spans` a floor at `floor` walks on to: one whose floor is within a step
/// and that leaves room to pass between the two.
fn walks_to(spans: &[AirSpan], floor: i64, ceiling: i64) -> Option<usize> {
    spans.iter().position(|t| {
        (t.floor - floor).abs() <= STEP_FT && t.ceiling.min(ceiling) - t.floor.max(floor) >= STEP_FT
    })
}

impl Places {
    /// Network `network`'s places, with their bands, and no pools.
    pub fn of(network: Network) -> Places {
        Places::flooded(network, &Flooded::default())
    }

    /// Network `network`'s places, with their bands, `pools` its flooded air.
    pub fn flooded(network: Network, pools: &Flooded) -> Places {
        let (nx, nz) = network.size();
        let mut index: HashMap<(i64, i64, usize), usize> = HashMap::new();
        let mut places = Vec::new();
        for ck in 0..nz {
            for ci in 0..nx {
                for (s, span) in network.column(ci, ck).iter().enumerate() {
                    index.insert((ci, ck, s), places.len());
                    places.push(Place {
                        column: (ci, ck),
                        span: s,
                        floor: span.floor,
                        ceiling: span.ceiling,
                        open: span.open,
                        headroom: if span.open {
                            FAR_FT
                        } else {
                            (span.ceiling - span.floor) as f64
                        },
                        width: FAR_FT,
                        wall: FAR_FT,
                        mouth: FAR_FT,
                        cliff_top: FAR_FT,
                        cliff_foot: FAR_FT,
                        lava: FAR_FT,
                        water: FAR_FT,
                    });
                }
            }
        }
        // Each place's neighbours it walks to, and which of its sides are walls, drops and rises.
        let mut links: Vec<Vec<(usize, f64)>> = vec![Vec::new(); places.len()];
        let mut walls = vec![Vec::new(); places.len()];
        let mut seeds: [Vec<(usize, f64)>; 6] = Default::default();
        let b = network.bounds;
        // The liquids in column (ci, ck), each with its top.
        let wet_in = |ci: i64, ck: i64| {
            let (x, z) = (
                b[0] as f64 + (ci as f64 + 0.5) * COLUMN_FT,
                b[2] as f64 + (ck as f64 + 0.5) * COLUMN_FT,
            );
            pools.at(x, z).iter().map(|w| (w.liquid, w.bottom, w.top()))
        };
        let liquid_seed = |l: Liquid| if l == Liquid::Lava { 4 } else { 5 };
        for (k, p) in places.iter().enumerate() {
            let (ci, ck) = p.column;
            // In a pool, or beside one it walks into or looks down on.
            for (l, bottom, _) in wet_in(ci, ck) {
                if (bottom - p.floor as f64).abs() < 1.0 {
                    seeds[liquid_seed(l)].push((k, 0.0));
                }
            }
            for d in &AROUND[..4] {
                for (l, _, top) in wet_in(ci + d[0], ck + d[1]) {
                    let floor = p.floor as f64;
                    if top <= floor + STEP_FT as f64 && top >= floor - POOL_BELOW_FT {
                        seeds[liquid_seed(l)].push((k, COLUMN_FT / 2.0));
                    }
                }
            }
            for d in AROUND {
                let next = network.column(ci + d[0], ck + d[1]);
                if let Some(t) = walks_to(next, p.floor, p.ceiling) {
                    let step = if d[0] != 0 && d[1] != 0 {
                        COLUMN_FT * 2f64.sqrt()
                    } else {
                        COLUMN_FT
                    };
                    links[k].push((index[&(ci + d[0], ck + d[1], t)], step));
                    continue;
                }
                if d[0] != 0 && d[1] != 0 {
                    continue;
                }
                // Air level with the floor that way, but its floor lower: a drop.
                let level = next
                    .iter()
                    .find(|t| t.floor <= p.floor + 2 && t.ceiling > p.floor + 2);
                match level {
                    Some(t) if p.floor - t.floor >= CLIFF_FT => seeds[2].push((k, COLUMN_FT / 2.0)),
                    Some(_) => {}
                    None => {
                        // Rock that way from the floor up: a wall, to as high as it goes.
                        let top = next
                            .iter()
                            .map(|t| t.floor)
                            .filter(|f| *f > p.floor)
                            .min()
                            .unwrap_or(p.ceiling)
                            .min(p.ceiling);
                        walls[k].push((d, p.floor, top));
                        seeds[0].push((k, COLUMN_FT / 2.0));
                        if top - p.floor >= CLIFF_FT && top < p.ceiling {
                            seeds[3].push((k, COLUMN_FT / 2.0));
                        }
                    }
                }
            }
            if p.open {
                seeds[1].push((k, 0.0));
            }
        }
        let distances = seeds.map(|from| spread(&links, &from));
        for (k, p) in places.iter_mut().enumerate() {
            [p.wall, p.mouth, p.cliff_top, p.cliff_foot, p.lava, p.water] =
                [0, 1, 2, 3, 4, 5].map(|n| distances[n][k].min(FAR_FT));
        }
        // How wide: the narrowest of four ways across, each the steps it walks either way.
        let widths: Vec<f64> = (0..places.len())
            .map(|k| {
                let mut narrowest = FAR_FT;
                for d in [[1, 0], [0, 1], [1, 1], [1, -1]] {
                    let step = if d[0] != 0 && d[1] != 0 {
                        COLUMN_FT * 2f64.sqrt()
                    } else {
                        COLUMN_FT
                    };
                    let walk = |sign: i64| {
                        let (mut at, mut far) = (k, 0.0);
                        while far < ACROSS_FT {
                            let (ci, ck) = places[at].column;
                            let to = (ci + d[0] * sign, ck + d[1] * sign);
                            let Some(&(next, _)) = links[at].iter().find(|(n, _)| places[*n].column == to)
                            else {
                                break;
                            };
                            at = next;
                            far += step;
                        }
                        far
                    };
                    narrowest = narrowest.min(walk(1) + walk(-1) + step);
                }
                narrowest
            })
            .collect();
        for (p, w) in places.iter_mut().zip(widths) {
            p.width = w;
        }
        Places {
            network,
            places,
            walls,
        }
    }
}

/// How far along the floor each place is from the nearest of `from`, each with how far it starts.
fn spread(links: &[Vec<(usize, f64)>], from: &[(usize, f64)]) -> Vec<f64> {
    let mut far = vec![f64::INFINITY; links.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for &(k, d) in from {
        if d < far[k] {
            far[k] = d;
            queue.push_back(k);
        }
    }
    // Steps are near enough the same that a queue run again on each improvement settles quickly.
    while let Some(k) = queue.pop_front() {
        for &(n, step) in &links[k] {
            let d = far[k] + step;
            if d + 1e-9 < far[n] {
                far[n] = d;
                queue.push_back(n);
            }
        }
    }
    far
}

/// The share of full density `scatter` has on a place, for a surface.
fn share(w: &CaveWhere, surface: Surface, p: &Place) -> f64 {
    let wanted: Vec<Surface> = if w.surface.is_empty() {
        vec![Surface::Floor]
    } else {
        w.surface.iter().filter_map(|s| Surface::named(s)).collect()
    };
    if !wanted.contains(&surface) {
        return 0.0;
    }
    let bands: [(&Option<Bands>, f64); 8] = [
        (&w.headroom, p.headroom),
        (&w.width, p.width),
        (&w.wall, p.wall),
        (&w.mouth, p.mouth),
        (&w.cliff_top, p.cliff_top),
        (&w.cliff_foot, p.cliff_foot),
        (&w.lava, p.lava),
        (&w.water, p.water),
    ];
    bands.iter().map(|(b, v)| band_share(b.as_ref(), *v)).product()
}

/// The most share of full density it can have anywhere.
fn peak(w: &CaveWhere) -> f64 {
    [
        &w.headroom,
        &w.width,
        &w.wall,
        &w.mouth,
        &w.cliff_top,
        &w.cliff_foot,
        &w.lava,
        &w.water,
    ]
    .iter()
    .map(|b| {
        b.as_ref().map_or(1.0, |b| {
            b.iter()
                .fold(0.0f64, |m, band| m.max(band.get(2).copied().unwrap_or(1.0)))
        })
    })
    .product()
}

/// Something a cave fill places: its kind, where in continent feet, its turn in degrees and its
/// scale, and what it's on.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub kind: String,
    pub at: [f64; 3],
    pub turn: f64,
    pub scale: f64,
    pub surface: Surface,
}

/// What a cave fill reads besides the network.
pub struct Fill<'a> {
    pub scatters: &'a [CaveScatter],
    /// The kinds in each variant set a scatter names; none for one that names nothing.
    pub kinds: &'a dyn Fn(&str) -> Vec<String>,
    /// How far a kind's footprint reaches at a scale.
    pub reach: &'a dyn Fn(&str, f64) -> f64,
    /// What stands already and stays: where, and its reach.
    pub standing: Vec<([f64; 3], f64)>,
    pub seed: i32,
    /// Where it fills, of all the network's spots, or everywhere for None.
    pub within: Option<&'a dyn Fn([f64; 3]) -> bool>,
}

/// How many fall in a place expecting `mean`: a Poisson count.
fn poisson(mean: f64, roll: &mut impl FnMut() -> f64) -> usize {
    let limit = (-mean).exp();
    let (mut count, mut p) = (0, roll());
    while p > limit && count < 64 {
        count += 1;
        p *= roll();
    }
    count
}

/// What's placed, kept apart: two things clash where their footprints overlap across and they're
/// within `NEAR_FT` up or down of one another.
#[derive(Default)]
struct Taken {
    buckets: HashMap<(i64, i64), Vec<Spot>>,
    most: f64,
}

impl Taken {
    const BUCKET_FT: f64 = 16.0;

    fn key(x: f64, z: f64) -> (i64, i64) {
        (
            (x / Self::BUCKET_FT).floor() as i64,
            (z / Self::BUCKET_FT).floor() as i64,
        )
    }

    fn add(&mut self, at: [f64; 3], reach: f64) {
        self.buckets
            .entry(Self::key(at[0], at[2]))
            .or_default()
            .push((at, reach));
        self.most = self.most.max(reach);
    }

    fn clear(&self, at: [f64; 3], reach: f64) -> bool {
        let r = ((reach + self.most) / Self::BUCKET_FT).ceil() as i64;
        let (bi, bj) = Self::key(at[0], at[2]);
        for j in bj - r..=bj + r {
            for i in bi - r..=bi + r {
                for (o, or) in self.buckets.get(&(i, j)).into_iter().flatten() {
                    if (o[0] - at[0]).hypot(o[2] - at[2]) < or + reach && (o[1] - at[1]).abs() < NEAR_FT {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// The height of `bake`'s floor or ceiling at (x, z) nearest `near`, turned up or down, within
/// `NEAR_FT`; a floor only where it's walkable.
fn shell_at(bake: &CaveBake, x: f64, z: f64, near: f64, up: bool) -> Option<f64> {
    bake.crossings(x, z)
        .into_iter()
        .filter(|c| (c.up > 0.0) == up && (!up || c.slope <= WALK_DEG.to_radians().tan()))
        .map(|c| c.height)
        .filter(|h| (h - near).abs() <= NEAR_FT)
        .min_by(|a, b| (a - near).abs().total_cmp(&(b - near).abs()))
}

/// Where a level line from `from`, in the air, out along `way` first meets `bake`'s rock, within
/// `reach`; None where it doesn't, or `from` isn't in the air.
fn wall_at(bake: &CaveBake, from: [f64; 3], way: [f64; 2], reach: f64) -> Option<[f64; 3]> {
    let at = |t: f64| [from[0] + way[0] * t, from[1], from[2] + way[1] * t];
    if bake.clear(from, at(reach)) {
        return None;
    }
    let (mut lo, mut hi) = (0.0, reach);
    for _ in 0..10 {
        let mid = (lo + hi) / 2.0;
        if bake.clear(from, at(mid)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo > 0.25).then(|| at(lo))
}

/// `v` in quarter feet, rounded down.
fn down(v: f64) -> f64 {
    (v * 4.0).floor() / 4.0
}

/// Where to put what `fill`'s scatters place over `places`, on `bake`'s shell.
pub fn plan(fill: &Fill<'_>, places: &Places, bake: &CaveBake) -> Vec<Planned> {
    let mut taken = Taken::default();
    for &(at, reach) in &fill.standing {
        taken.add(at, reach);
    }
    let b = places.network.bounds;
    let mut out = Vec::new();
    for (n, scatter) in fill.scatters.iter().enumerate() {
        let sets: Vec<Vec<String>> = scatter
            .objects
            .iter()
            .map(|o| (fill.kinds)(o))
            .filter(|kinds| !kinds.is_empty())
            .collect();
        if sets.is_empty() || scatter.spacing <= 0.0 {
            continue;
        }
        let w = &scatter.conditions;
        let [s0, s1] = scatter.scale.unwrap_or(DEFAULT_SCALE);
        let most = peak(w);
        let per_ft2 = most / (scatter.spacing * scatter.spacing);
        let salt = fill.seed.wrapping_mul(7919).wrapping_add(n as i32 * 131);
        for (k, p) in places.places.iter().enumerate() {
            let (ci, ck) = p.column;
            let (x0, z0) = (
                b[0] as f64 + ci as f64 * COLUMN_FT,
                b[2] as f64 + ck as f64 * COLUMN_FT,
            );
            let on_floor = if p.ledge() { Surface::Ledge } else { Surface::Floor };
            let mut spots: Vec<(Surface, Option<Wall>)> = vec![(on_floor, None)];
            if !p.open {
                spots.push((Surface::Ceiling, None));
            }
            spots.extend(places.walls[k].iter().map(|w| (Surface::Wall, Some(*w))));
            for (m, (surface, wall)) in spots.into_iter().enumerate() {
                let share = share(w, surface, p);
                if share <= 0.0 {
                    continue;
                }
                let area = match wall {
                    Some((_, lo, hi)) => COLUMN_FT * (hi - lo) as f64,
                    None => COLUMN_FT * COLUMN_FT,
                };
                // Each spot its own numbers, the same whatever's round it.
                let mut draw: u32 = 0;
                let spot_salt = salt ^ (p.span as i32 * 16 + m as i32).wrapping_mul(0x2c1b_3c6d);
                let mut roll = || {
                    draw += 1;
                    hash2(
                        ci as i32,
                        ck as i32,
                        spot_salt ^ draw.wrapping_mul(0x9e37_79b1) as i32,
                    )
                };
                for _ in 0..poisson(area * per_ft2, &mut roll) {
                    let (u, v, take, pick_set, pick_kind, size, turn) =
                        (roll(), roll(), roll(), roll(), roll(), roll(), roll());
                    if take * most >= share {
                        continue;
                    }
                    let (cx, cz) = (x0 + u * COLUMN_FT, z0 + v * COLUMN_FT);
                    let set = set_in_stands(scatter.stands, sets.len(), cx, cz, salt, pick_set);
                    let kinds = &sets[set];
                    let kind = &kinds[(pick_kind * kinds.len() as f64) as usize];
                    let scale = s0 + (s1 - s0) * size;
                    let (at, facing) = match wall {
                        None => {
                            // In quarter feet, rounded down so it stays in its column.
                            let (x, z) = (down(x0 + u * COLUMN_FT), down(z0 + v * COLUMN_FT));
                            let up = surface != Surface::Ceiling;
                            let near = if up { p.floor } else { p.ceiling } as f64;
                            let Some(y) = shell_at(bake, x, z, near, up) else {
                                continue;
                            };
                            ([x, y, z], turn * 360.0)
                        }
                        Some((d, lo, hi)) => {
                            let (lo, hi) = (lo as f64 + WALL_MARGIN_FT, hi as f64 - WALL_MARGIN_FT);
                            if hi <= lo {
                                continue;
                            }
                            // Across the column's side, from its middle out.
                            let along = (u - 0.5) * COLUMN_FT;
                            let middle = [x0 + COLUMN_FT / 2.0, z0 + COLUMN_FT / 2.0];
                            let way = [d[0] as f64, d[1] as f64];
                            let from = [
                                middle[0] + way[1] * along,
                                lo + (hi - lo) * v,
                                middle[1] + way[0] * along,
                            ];
                            let Some(hit) = wall_at(bake, from, way, COLUMN_FT / 2.0 + OUT_FT) else {
                                continue;
                            };
                            // Facing back into the air: its +x along -way.
                            let facing = (way[1]).atan2(-way[0]).to_degrees();
                            (hit, facing)
                        }
                    };
                    if fill.within.is_some_and(|within| !within(at)) {
                        continue;
                    }
                    let reach = (fill.reach)(kind, scale);
                    if !taken.clear(at, reach) {
                        continue;
                    }
                    taken.add(at, reach);
                    out.push(Planned {
                        kind: kind.clone(),
                        at,
                        turn: facing,
                        scale,
                        surface,
                    });
                }
            }
        }
    }
    out
}

impl Editing {
    /// Fills cave network `op.net` with what its theme scatters, from `op.seed` (0 where it gives
    /// none), as part of the stroke being made: what the editor placed in it before goes, and what
    /// was placed by hand stays. Gives how many it cleared and placed.
    pub(crate) fn scatter_cave(&mut self, op: &Value) -> Result<Value, String> {
        let net = op["net"]
            .as_str()
            .ok_or("caveScatter needs the net it fills")?
            .to_string();
        let seed = op.get("seed").and_then(Value::as_i64).unwrap_or(0) as i32;
        let land = &self.package.lands[&self.land];
        if land.caves.get(&net).is_none() {
            return Err(format!("there's no cave network {net}"));
        }
        let theme_name = land
            .records
            .get(NET, &net)
            .and_then(|r| r.get("theme"))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("cave network {net} has no theme to scatter"))?
            .to_string();
        let cave: Cave = land.caves.get(&net).cloned().expect("just found");
        let set = self
            .surface()?
            .set
            .clone()
            .ok_or("the packages haven't been read")?;
        // Each theme the network's drawn in, its own first, then its regions' each once.
        let mut names = vec![theme_name.clone()];
        for r in &cave.regions {
            if !names.contains(&r.theme) {
                names.push(r.theme.clone());
            }
        }
        let mut layers = Vec::new();
        for name in names {
            let theme = wanderdelve_ground::cave_themes::find(&set, self.slug(), &name)?
                .ok_or_else(|| format!("there's no cave theme {name}"))?;
            let from = wanderdelve_source::names::package_of(&name)
                .unwrap_or(self.slug())
                .to_string();
            layers.push((name, theme, from));
        }
        let objects: std::sync::Arc<Objects> = self.objects()?;
        let ground = self.cave_ground()?;
        let bake = ground
            .cave_bake_of(&net)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("cave network {net} has no air to fill"))?;
        let origin = cave.voxels.origin.map(f64::from);
        let regions: Vec<_> = cave
            .regions
            .iter()
            .map(|r| wanderdelve_ground::cave_regions::on_land(r, origin))
            .collect();
        // The theme a spot's filled from: the last region holding half of it or more, or the
        // network's.
        let theme_at = |at: [f64; 3]| {
            let held = regions
                .iter()
                .rev()
                .find(|r| wanderdelve_ground::cave_regions::cover(r, at) >= 0.5);
            held.map_or(theme_name.as_str(), |r| r.theme.as_str())
        };
        let slug = self.slug().to_string();
        let key_of = |kind: &str| {
            let (s, id) = wanderdelve_source::names::split(&slug, kind);
            format!("{s}:{id}")
        };
        let (kept, gone): (Vec<Placement>, Vec<Placement>) =
            cave.objects.iter().cloned().partition(|p| p.by_hand);
        let standing = kept
            .iter()
            .filter_map(|p| {
                let kind = key_of(&p.kind);
                let reach = objects.reach(&kind, objects.scale_of(&kind, p))?;
                let at = [
                    p.x() + origin[0],
                    p.y().unwrap_or(0.0) + origin[1],
                    p.z() + origin[2],
                ];
                Some((at, reach))
            })
            .collect();
        let network = Network::of(&cave.voxels);
        let pools: Vec<wanderdelve_ground::cave_pools::Pool> = self.package.lands[&self.land]
            .records
            .of(crate::cave_pools::POOL)
            .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net.as_str()))
            .filter_map(|(id, r)| {
                let mut p: wanderdelve_ground::cave_pools::Pool =
                    serde_json::from_value(Value::Object(r.clone())).ok()?;
                p.id = id.to_string();
                Some(p)
            })
            .collect();
        let flooded = wanderdelve_ground::cave_pools::flood(&network, &pools);
        let places = Places::flooded(network, &flooded);
        let reach = |kind: &str, scale: f64| objects.reach(kind, scale).unwrap_or(0.0);
        let mut standing: Vec<([f64; 3], f64)> = standing;
        let mut planned = Vec::new();
        let (mut decals_now, decals_gone) = kept_decals(&cave);
        for (name, theme, from) in &layers {
            let kinds = |kind: &str| objects.kinds(from, kind);
            let within = |at: [f64; 3]| theme_at(at) == name;
            let only = (layers.len() > 1).then_some(&within as &dyn Fn([f64; 3]) -> bool);
            let fill = Fill {
                scatters: &theme.scatters,
                kinds: &kinds,
                reach: &reach,
                standing: standing.clone(),
                seed,
                within: only,
            };
            let here = plan(&fill, &places, &bake);
            standing.extend(here.iter().map(|p| (p.at, reach(&p.kind, p.scale))));
            planned.extend(here);
            lay(&theme.decals, &mut decals_now, origin, &places, &bake, seed, only);
        }
        let mut objects_now = kept;
        for p in &planned {
            let at = [
                down(p.at[0] - origin[0]),
                quarter(p.at[1] - origin[1]),
                down(p.at[2] - origin[2]),
            ];
            let mut placement = Placement::new(&p.kind, at[0], at[2]);
            placement.at = at.to_vec();
            placement.turn = ((p.turn / TURN_STEP).round() as i64).rem_euclid(64) as f64 * TURN_STEP;
            placement.scale = ((p.scale * 100.0).round() / 100.0).clamp(0.25, 5.0);
            placement.check().map_err(|why| format!("{}: {why}", p.kind))?;
            objects_now.push(placement);
        }
        objects_now.sort_by(|a, b| a.order(b));
        let land = self.package.lands.get_mut(&self.land).expect("open Land");
        self.stroke
            .get_or_insert_with(Stroke::default)
            .set_cave(
                &mut land.caves,
                &net,
                Some(Cave {
                    voxels: cave.voxels,
                    objects: objects_now,
                    decals: decals_now.clone(),
                    regions: cave.regions.clone(),
                }),
            )
            .map_err(|e| e.to_string())?;
        self.rows_edited();
        self.show_caves();
        let by = |s: Surface| planned.iter().filter(|p| p.surface == s).count();
        Ok(json!({
            "net": net,
            "cleared": gone.len(),
            "placed": planned.len(),
            "floors": by(Surface::Floor),
            "ledges": by(Surface::Ledge),
            "walls": by(Surface::Wall),
            "ceilings": by(Surface::Ceiling),
            "decalsCleared": decals_gone,
            "decals": decals_now.iter().filter(|d| !d.by_hand).count(),
        }))
    }
}

/// How far apart a decal of a size keeps from others, middle to middle, as a reach: decals fade at
/// their edges, so they can overlap a little.
fn decal_reach(size: f64) -> f64 {
    size * 0.4
}

/// `cave`'s decals laid by hand, which a fill keeps, and how many of the fill's from before go.
fn kept_decals(cave: &Cave) -> (Vec<Decal>, usize) {
    let (out, gone): (Vec<Decal>, Vec<Decal>) = cave.decals.iter().cloned().partition(|d| d.by_hand);
    (out, gone.len())
}

/// Lays `rules`' decals from `seed` among `out`, a network's from `origin`, keeping clear of those
/// there, `within` where it says.
fn lay(
    rules: &[wanderdelve_ground::cave_themes::CaveDecals],
    out: &mut Vec<Decal>,
    origin: [f64; 3],
    places: &Places,
    bake: &CaveBake,
    seed: i32,
    within: Option<&dyn Fn([f64; 3]) -> bool>,
) {
    let scatters: Vec<CaveScatter> = rules.iter().map(|r| r.as_scatter()).collect();
    let marks = |m: &str| match DECAL_MARKS.contains(&m) {
        true => vec![m.to_string()],
        false => Vec::new(),
    };
    let reach = |_: &str, size: f64| decal_reach(size);
    let fill = Fill {
        scatters: &scatters,
        kinds: &marks,
        reach: &reach,
        standing: out
            .iter()
            .map(|d| {
                let at = std::array::from_fn(|i| d.at[i] + origin[i]);
                (at, decal_reach(d.size[0].max(d.size[1])))
            })
            .collect(),
        seed: seed.wrapping_add(0x05ee_ddec),
        within,
    };
    let mut n = 0;
    for p in plan(&fill, places, bake) {
        let id = loop {
            n += 1;
            let id = format!("d{n}");
            if !out.iter().any(|d| d.id == id) {
                break id;
            }
        };
        out.push(decal_of(id, &p, origin));
    }
}

/// A planned decal as it's kept: lying on the floor or ledge it's on, its picture's top `turn`
/// round from +z, up into the ceiling the same, or into the wall it's on, upright; from `origin`.
fn decal_of(id: String, p: &Planned, origin: [f64; 3]) -> Decal {
    let t = p.turn.to_radians();
    let (facing, up) = match p.surface {
        Surface::Floor | Surface::Ledge => ([0.0, -1.0, 0.0], [t.sin(), 0.0, t.cos()]),
        Surface::Ceiling => ([0.0, 1.0, 0.0], [t.sin(), 0.0, t.cos()]),
        // A wall's turn faces back into the air, +x turned by it: (cos, -sin).
        Surface::Wall => ([-t.cos(), 0.0, t.sin()], [0.0, 1.0, 0.0]),
    };
    Decal {
        id,
        mark: p.kind.clone(),
        at: std::array::from_fn(|i| p.at[i] - origin[i]),
        facing,
        up,
        size: [p.scale, p.scale],
        by_hand: false,
    }
}
