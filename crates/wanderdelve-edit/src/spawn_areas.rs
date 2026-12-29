//! Spawn areas, as the old browser editor's spawn area tool made them (`client/src/create/
//! spawnAreas.js` and `model/spawning.js`): an outline on the Land's spawn-areas record and the
//! spawns it holds, each a creature, how many to a 512 ft square, levels and packs. Making one
//! scatters its mobs over the ground in it once, as placed mobs that stay its own however they're
//! moved or changed by hand, where the old editor cut a mob loose once it was edited. Scattering
//! again is asked for, and puts a new scatter in place of all the area's mobs. An area marked refill
//! has its mobs come back faster the fewer of them are alive, which the game server does.
//!
//! The scatter is the old one: each pack gets the best of a few spots tried, farthest from those
//! taken (best-candidate sampling), then a few rounds of moving each spot to the middle of the
//! ground nearest it (Lloyd's relaxation over the ground sampled in a grid). Creatures that live
//! in water scatter over water deep enough to swim in, and the rest over dry ground not too steep
//! to walk. An area in a cave network scatters over that network's floors instead, on every level
//! of it its outline holds.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::CELL_FT;

use crate::Editing;
use crate::building::new_id;
use crate::noise::Mulberry;
use crate::outlines::bounds;
use crate::slab_shapes::{area, in_polygon, is_shape};
use crate::units::{self, DEFAULT_RESPAWN, Unit};
use crate::walking::{SWIM_FT, WALK_DEG};

/// The Land records spawn areas are.
pub const KIND: &str = "spawn-areas";
/// A spawn's density is how many mobs per square this many feet across.
pub const DENSITY_FT: f64 = 512.0;
/// The most one spawn area scatters.
pub const MOST_MOBS: usize = 2000;
/// How far apart packs, and mobs on their own, stand at least.
const APART_FT: f64 = 20.0;
/// How far a pack's mobs stand from its first.
const PACK_FT: f64 = 8.0;
/// How many spots to try for each pack before giving up on it.
const TRIES: usize = 40;
/// Of the good spots tried, how many to pick the farthest from the rest among.
const CANDIDATES: usize = 12;
/// How many samples of the ground, for each pack, spread the spots evenly.
const SAMPLES: f64 = 40.0;
/// How many times the spots move to the middles of their ground.
const RELAX_ROUNDS: usize = 8;

/// One of a spawn area's spawns: a creature, how many, at what levels, and how they come back.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Spawn {
    pub creature: String,
    /// Mobs per DENSITY_FT square.
    pub density: f64,
    /// A level, or [lowest, highest].
    pub levels: Value,
    /// How many to a pack, [fewest, most]; one to a pack when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawn: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wander: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_size: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scales_to_group: Option<bool>,
}

/// A spawn area, as its record holds it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SpawnArea {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its outline's corners, [x, z] ft. An older area names one of regions.json's in `area`
    /// instead, which the editor moves onto it as it's changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub area: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refill: bool,
    /// The cave network whose floors its mobs stand on, or "" for the ground.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cave: String,
    #[serde(default)]
    pub spawns: Vec<Spawn>,
    /// Its notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A walkable floor of a cave's bake at (x, z) for a creature that lives as `lives`, one of them
/// picked by where it is where there are several, so the levels share the mobs; None where there's
/// none, or for a creature that lives in water, as caves hold none.
fn cave_floor(bake: &wanderdelve_ground::CaveBake, x: f64, z: f64, lives: Lives) -> Option<f64> {
    if lives == Lives::Water {
        return None;
    }
    let floors: Vec<f64> = bake
        .floors_at(x, z)
        .into_iter()
        .filter(|c| c.slope <= WALK_DEG.to_radians().tan())
        .map(|c| c.height)
        .collect();
    if floors.is_empty() {
        return None;
    }
    // By the 8 ft square it's in, so a spot moved a little keeps its level.
    let pick = crate::noise::hash2((x / 8.0).floor() as i32, (z / 8.0).floor() as i32, 0x5ca7);
    Some(floors[(pick * floors.len() as f64) as usize])
}

/// How many mobs a spawn of `density` puts in `points`.
pub fn mobs_for(density: f64, points: &[[f64; 2]]) -> usize {
    (density * area(points).abs() / (DENSITY_FT * DENSITY_FT))
        .round()
        .max(0.0) as usize
}

/// Where a creature can be scattered, by the water it lives in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lives {
    Dry,
    Water,
    Either,
}

/// Spots by grid cell, to find the one nearest a point quickly.
struct SpotGrid {
    x0: f64,
    z0: f64,
    cell: f64,
    w: i64,
    h: i64,
    cells: std::collections::HashMap<i64, Vec<usize>>,
}

impl SpotGrid {
    fn new([x0, z0, x1, z1]: [f64; 4], cell: f64) -> SpotGrid {
        SpotGrid {
            x0,
            z0,
            cell,
            w: (((x1 - x0) / cell).ceil() as i64 + 1).max(1),
            h: (((z1 - z0) / cell).ceil() as i64 + 1).max(1),
            cells: Default::default(),
        }
    }

    fn at(&self, x: f64, z: f64) -> (i64, i64) {
        (
            (((x - self.x0) / self.cell).floor() as i64).clamp(0, self.w - 1),
            (((z - self.z0) / self.cell).floor() as i64).clamp(0, self.h - 1),
        )
    }

    fn add(&mut self, k: usize, x: f64, z: f64) {
        let (i, j) = self.at(x, z);
        self.cells.entry(j * self.w + i).or_default().push(k);
    }

    /// The spot nearest (x, z) in the cells within `reach` rings of its own, looking a ring
    /// further only while none's found.
    fn nearest(&self, spots: &[[f64; 3]], x: f64, z: f64, reach: i64) -> Option<usize> {
        let (ci, cj) = self.at(x, z);
        let mut best = None;
        let mut best_d = f64::INFINITY;
        for r in 0..=reach {
            for j in (cj - r).max(0)..=(cj + r).min(self.h - 1) {
                for i in (ci - r).max(0)..=(ci + r).min(self.w - 1) {
                    if (i - ci).abs() < r && (j - cj).abs() < r {
                        continue;
                    }
                    for &k in self.cells.get(&(j * self.w + i)).into_iter().flatten() {
                        let d = (spots[k][0] - x).powi(2) + (spots[k][2] - z).powi(2);
                        if d < best_d {
                            (best, best_d) = (Some(k), d);
                        }
                    }
                }
            }
            if best.is_some() && r >= 1 {
                break;
            }
        }
        best
    }
}

/// Moves each spot of `moving`, a few times over, to the ground sample nearest the middle of the
/// samples nearest it, so the spots share out the ground evenly.
fn relax(spots: &mut [[f64; 3]], bounds: [f64; 4], ground: &dyn Fn(f64, f64) -> Option<f64>) {
    let n = spots.len();
    if n < 2 {
        return;
    }
    let [x0, z0, x1, z1] = bounds;
    let step = ((x1 - x0) * (z1 - z0) / (n as f64 * SAMPLES)).sqrt().max(4.0);
    let mut samples = Vec::new();
    let mut z = z0 + step / 2.0;
    while z < z1 {
        let mut x = x0 + step / 2.0;
        while x < x1 {
            if let Some(y) = ground(x, z) {
                samples.push([x, y, z]);
            }
            x += step;
        }
        z += step;
    }
    if samples.len() < n {
        return;
    }
    let cell = 2.0 * step.max((samples.len() as f64 * step * step / n as f64).sqrt());
    for _ in 0..RELAX_ROUNDS {
        let mut grid = SpotGrid::new(bounds, cell);
        for (k, s) in spots.iter().enumerate() {
            grid.add(k, s[0], s[2]);
        }
        let owner: Vec<Option<usize>> = samples
            .iter()
            .map(|s| grid.nearest(spots, s[0], s[2], 64))
            .collect();
        let mut sums = vec![[0.0; 3]; n];
        for (s, o) in samples.iter().zip(&owner) {
            if let Some(k) = o {
                sums[*k][0] += s[0];
                sums[*k][1] += s[2];
                sums[*k][2] += 1.0;
            }
        }
        let mut best = vec![(None, f64::INFINITY); n];
        for (i, (s, o)) in samples.iter().zip(&owner).enumerate() {
            if let Some(k) = *o {
                let [sx, sz, c] = sums[k];
                let d = (s[0] - sx / c).powi(2) + (s[2] - sz / c).powi(2);
                if d < best[k].1 {
                    best[k] = (Some(i), d);
                }
            }
        }
        for (k, (i, _)) in best.into_iter().enumerate() {
            if let Some(i) = i {
                spots[k] = samples[i];
            }
        }
    }
}

impl Editing {
    /// The Land's spawn areas, in id order, each with its outline, an older one's from regions.json.
    pub fn spawn_areas(&self) -> Vec<SpawnArea> {
        let records = &self.package.lands[&self.land].records;
        let mut areas: Vec<SpawnArea> = self.rows(KIND);
        for a in &mut areas {
            if a.points.is_empty() && !a.area.is_empty() {
                a.points = records
                    .get("regions", &a.area)
                    .and_then(|r| serde_json::from_value(r.get("points")?.clone()).ok())
                    .unwrap_or_default();
            }
        }
        areas
    }

    /// The spawn area with id `id`.
    pub fn spawn_area(&self, id: &str) -> Result<SpawnArea, String> {
        self.spawn_areas()
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| format!("there's no spawn area {id}"))
    }

    /// The mobs of spawn area `id`.
    pub fn area_mobs(&self, id: &str) -> Vec<Unit> {
        self.units()
            .into_iter()
            .filter(|u| u.settings.get("spawnArea").and_then(Value::as_str) == Some(id))
            .collect()
    }

    /// The spawn areas whose outlines hold (x, z).
    pub fn spawn_areas_at(&self, x: f64, z: f64) -> Vec<SpawnArea> {
        self.spawn_areas()
            .into_iter()
            .filter(|a| a.points.len() >= 3 && in_polygon(&a.points, [x, z]))
            .collect()
    }

    /// Why spawn area `a` can't be as it is: its outline isn't a shape, or a spawn's creature
    /// isn't there, or its density, levels or pack can't be. None when it can.
    pub fn spawn_area_refusal(&mut self, a: &SpawnArea) -> Option<String> {
        let id = &a.id;
        if !is_shape(&a.points) {
            return Some(format!(
                "{id} needs an outline: 3 corners or more, edges not crossing"
            ));
        }
        if !a.cave.is_empty() && self.package.lands[&self.land].caves.get(&a.cave).is_none() {
            return Some(format!("{id} is in cave {}, which there isn't", a.cave));
        }
        for s in &a.spawns {
            let Some(kind) = self.unit_kind(false, &s.creature) else {
                return Some(format!("{id} spawns {}, which there isn't", s.creature));
            };
            if !s.density.is_finite() || s.density < 0.0 {
                return Some(format!("{id} needs densities of 0 or more"));
            }
            let levels: Option<[i64; 2]> = match &s.levels {
                Value::Number(n) => n.as_i64().map(|n| [n, n]),
                v => serde_json::from_value(v.clone()).ok(),
            };
            let Some([lo, hi]) = levels.filter(|[lo, hi]| *lo >= 1 && hi >= lo) else {
                return Some(format!(
                    "{id} needs levels from 1 up, lowest first, for {}",
                    s.creature
                ));
            };
            if let Some([a, b]) = kind.levels
                && (lo < a || hi > b)
            {
                return Some(format!(
                    "{id} spawns {} at {lo}-{hi}, outside its {a}-{b}",
                    kind.name
                ));
            }
            if s.pack.is_some_and(|[a, b]| a < 1 || b < a) {
                return Some(format!("{id} needs packs of 1 or more, fewest first"));
            }
            if s.respawn.is_some_and(|r| r <= 0.0) {
                return Some(format!("{id} needs a respawn of more than 0 seconds"));
            }
        }
        None
    }

    /// Makes a spawn area of outline `points`, its spawns `spawns`, refilling with `refill`, and
    /// scatters its mobs from `seed`. Gives it and its mobs.
    pub fn add_spawn_area(
        &mut self,
        name: &str,
        points: Vec<[f64; 2]>,
        spawns: Vec<Spawn>,
        refill: bool,
        seed: u32,
    ) -> Result<(SpawnArea, Vec<Unit>), String> {
        let mut taken = self.taken(KIND);
        let first = points.first().copied().unwrap_or_default();
        let a = SpawnArea {
            id: new_id("spawn-area", [first[0], 0.0, first[1]], &mut taken),
            name: name.to_string(),
            points,
            refill,
            spawns,
            ..SpawnArea::default()
        };
        if let Some(why) = self.spawn_area_refusal(&a) {
            return Err(why);
        }
        self.put_rows(KIND, std::slice::from_ref(&a), &[])?;
        let mobs = self.scatter_spawn_area(&a.id, seed)?;
        Ok((a, mobs))
    }

    /// Changes spawn area `id`: each key of `changes` set to its value, or taken away for null:
    /// `name`, `points`, `refill`, `cave`, `spawns` and `notes`. An older area's outline moves onto it.
    /// Its mobs stay as they are: scatter again for new ones. Gives it as changed.
    pub fn change_spawn_area(&mut self, id: &str, changes: &Map<String, Value>) -> Result<SpawnArea, String> {
        if changes.contains_key("id") {
            return Err("a spawn area's id doesn't change".into());
        }
        let was = self.spawn_area(id)?;
        let Value::Object(mut r) = serde_json::to_value(&was).expect("an area is JSON") else {
            unreachable!("an area is an object")
        };
        r.remove("area");
        for (k, v) in changes {
            if v.is_null() {
                r.remove(k);
            } else {
                r.insert(k.clone(), v.clone());
            }
        }
        let now: SpawnArea = serde_json::from_value(Value::Object(r)).map_err(|e| format!("{id}: {e}"))?;
        if let Some(why) = self.spawn_area_refusal(&now) {
            return Err(why);
        }
        self.put_rows(KIND, std::slice::from_ref(&now), &[])?;
        Ok(now)
    }

    /// Takes spawn area `id` away, its mobs with it, or with `keep_mobs` leaves them on their own.
    pub fn remove_spawn_area(&mut self, id: &str, keep_mobs: bool) -> Result<(), String> {
        let a = self.spawn_area(id)?;
        let mobs = self.area_mobs(id);
        if keep_mobs {
            let loose = Map::from_iter([("spawnArea".to_string(), Value::Null)]);
            let ids: Vec<String> = mobs.iter().map(|u| u.id.clone()).collect();
            self.change_units(&ids, &loose)?;
        } else {
            self.put_rows(units::KIND, &[], &mobs)?;
        }
        self.put_rows(KIND, &[], std::slice::from_ref(&a))
    }

    /// Scatters spawn area `id`'s mobs from `seed`, in place of all it has. Gives them.
    pub fn scatter_spawn_area(&mut self, id: &str, seed: u32) -> Result<Vec<Unit>, String> {
        let a = self.spawn_area(id)?;
        if let Some(why) = self.spawn_area_refusal(&a) {
            return Err(why);
        }
        let mut h: u32 = 0x811c_9dc5;
        for b in id.bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        let mut random = Mulberry::new(h ^ seed);
        let in_copies = self.in_copies();
        let old = self.area_mobs(id);
        let mut taken = self.taken(units::KIND);
        let mut packs_taken: BTreeSet<String> = BTreeSet::new();

        // The packs, each spawn's in turn, by where they live: how many mobs each has.
        let mut packs: Vec<(usize, usize, Lives)> = Vec::new();
        let mut total = 0;
        for (k, s) in a.spawns.iter().enumerate() {
            let lives = match self
                .unit_kind(false, &s.creature)
                .and_then(|c| c.water)
                .as_deref()
            {
                Some("aquatic") => Lives::Water,
                Some("amphibious") => Lives::Either,
                _ => Lives::Dry,
            };
            let mut left = mobs_for(s.density, &a.points).min(MOST_MOBS - total);
            while left > 0 {
                let [lo, hi] = s.pack.unwrap_or([1, 1]).map(|n| n.max(1) as usize);
                let size = left.min(lo + (random.draw() * (hi.max(lo) - lo + 1) as f64) as usize);
                left -= size;
                total += size;
                packs.push((k, size, lives));
            }
        }

        let bounds = bounds(&a.points);
        let [x0, z0, x1, z1] = bounds;
        let bake = match a.cave.as_str() {
            "" => None,
            net => Some(
                self.cave_ground()?
                    .cave_bake_of(net)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("{id} is in cave {net}, which has no air"))?,
            ),
        };
        let terrain = &self.terrain;
        let ground = |x: f64, z: f64, lives: Lives| -> Option<f64> {
            if !in_polygon(&a.points, [x, z]) {
                return None;
            }
            if let Some(bake) = &bake {
                return cave_floor(bake, x, z, lives);
            }
            let y = terrain.height_at(x, z)?;
            let swims = terrain.water_at(x, z).is_some_and(|w| w - y > SWIM_FT);
            let wet = terrain.water_at(x, z).is_some_and(|w| w > y);
            let walks = || {
                terrain
                    .steepness((x / CELL_FT).floor() as i64, (z / CELL_FT).floor() as i64)
                    .is_some_and(|d| d <= WALK_DEG)
            };
            let ok = match lives {
                Lives::Water => swims,
                Lives::Dry => !wet && walks(),
                Lives::Either => swims || walks(),
            };
            ok.then_some(y)
        };

        let cell = APART_FT.max(2.0 * ((x1 - x0) * (z1 - z0) / packs.len().max(1) as f64).sqrt());
        let mut grid = SpotGrid::new(bounds, cell);
        let mut spots: Vec<[f64; 3]> = Vec::new();
        let mut placed: Vec<Option<usize>> = Vec::new();
        for lives in [Lives::Dry, Lives::Either, Lives::Water] {
            let start = spots.len();
            for (_, _, l) in &packs {
                if *l != lives {
                    continue;
                }
                let mut best: Option<([f64; 3], f64)> = None;
                let mut found = 0;
                for _ in 0..TRIES {
                    if found >= CANDIDATES {
                        break;
                    }
                    let (x, z) = (x0 + random.draw() * (x1 - x0), z0 + random.draw() * (z1 - z0));
                    let nearest = grid
                        .nearest(&spots, x, z, 1)
                        .map_or(f64::INFINITY, |k| (spots[k][0] - x).hypot(spots[k][2] - z));
                    if nearest < APART_FT {
                        continue;
                    }
                    let Some(y) = ground(x, z, lives) else {
                        continue;
                    };
                    found += 1;
                    if best.is_none_or(|(_, d)| nearest > d) {
                        best = Some(([x, y, z], nearest));
                    }
                }
                if let Some((at, _)) = best {
                    grid.add(spots.len(), at[0], at[2]);
                    placed.push(Some(spots.len()));
                    spots.push(at);
                } else {
                    placed.push(None);
                }
            }
            relax(&mut spots[start..], bounds, &|x, z| ground(x, z, lives));
            grid = SpotGrid::new(bounds, cell);
            for (k, s) in spots.iter().enumerate() {
                grid.add(k, s[0], s[2]);
            }
        }
        // `placed` runs in the order packs were tried, by where they live.
        let order: Vec<usize> = [Lives::Dry, Lives::Either, Lives::Water]
            .iter()
            .flat_map(|l| {
                let packs = &packs;
                (0..packs.len()).filter(move |p| packs[*p].2 == *l)
            })
            .collect();

        let round = |v: f64| (v * 10.0).round() / 10.0 + 0.0;
        let mut mobs = Vec::new();
        for (tried, p) in order.into_iter().enumerate() {
            let Some(k) = placed[tried] else {
                continue;
            };
            let (row, size, lives) = packs[p];
            let s = &a.spawns[row];
            let first = spots[k];
            let pack = (size > 1).then(|| new_id("pack", first, &mut packs_taken));
            for m in 0..size {
                let mut at = first;
                if m > 0 {
                    for _ in 0..TRIES {
                        let angle = random.draw() * std::f64::consts::TAU;
                        let far = PACK_FT * (0.4 + 0.6 * random.draw());
                        let (x, z) = (first[0] + angle.cos() * far, first[2] + angle.sin() * far);
                        if let Some(y) = ground(x, z, lives) {
                            at = [x, y, z];
                            break;
                        }
                    }
                }
                let at = [round(at[0]), at[1], round(at[2])];
                let mut settings = Map::new();
                settings.insert("levels".into(), s.levels.clone());
                // In dungeon copies a unit takes its dungeon's respawn unless the area gives one.
                match (s.respawn, in_copies) {
                    (Some(r), _) => {
                        settings.insert("respawn".into(), Value::from(r));
                    }
                    (None, false) => {
                        settings.insert("respawn".into(), Value::from(DEFAULT_RESPAWN));
                    }
                    (None, true) => {}
                }
                if let Some(w) = s.wander {
                    settings.insert("wander".into(), Value::from(w));
                }
                if let Some(g) = s.group_size {
                    settings.insert("groupSize".into(), Value::from(g));
                }
                if let Some(g) = s.scales_to_group {
                    settings.insert("scalesToGroup".into(), Value::from(g));
                }
                if let Some(pack) = &pack {
                    settings.insert("pack".into(), Value::from(pack.clone()));
                }
                settings.insert("spawnArea".into(), Value::from(a.id.clone()));
                mobs.push(Unit {
                    id: new_id(&s.creature, at, &mut taken),
                    creature: s.creature.clone(),
                    npc: String::new(),
                    // In a cave it stands on the floor it was put on, a tenth of a foot up at most.
                    at: (
                        at[0],
                        (!a.cave.is_empty()).then(|| (at[1] * 10.0).ceil() / 10.0),
                        at[2],
                    ),
                    yaw: (random.draw() * 360.0).floor(),
                    settings,
                });
            }
        }
        self.put_rows(units::KIND, &[], &old)?;
        self.put_rows(units::KIND, &mobs, &[])?;
        Ok(mobs)
    }
}
