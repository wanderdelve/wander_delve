//! Filling an area with what its biomes grow, and clearing what's placed, with undo, as the old
//! browser editor did (`client/src/model/scatterOps.js`). A fill covers an outline, or the region
//! of the biome at a point: the 64 ft chunks whose middles are that biome joined to the one there,
//! across gaps of a chunk, as far as 4 miles across round it. What the editor placed in the area
//! goes first; what was placed by hand stays. The seed picks the layout: the same area, biomes and
//! seed give the same one. Nothing grows within reach of a road or of the ground a structure stands
//! over.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use wanderdelve_ground::KindEntry;
use wanderdelve_source::PackageSet;
use wanderdelve_source::placements::{CHUNK_FT as PLACEMENT_CHUNK_FT, Placement};

use crate::Editing;
use crate::growing_clear::KeepClear;
use crate::outlines::{Outline, bounds, inside};
use crate::scatter::{Area, Biome, CHUNK_FT, Fill, Grid, Land, Scatter, plan};
use crate::terrain::Terrain;

/// Round the area, what stands is kept clear of.
const MARGIN_FT: f64 = 64.0;
/// With no radius, clearing takes the nearest within this.
const NEAREST_FT: f64 = 4.0;
/// The widest a fill goes, ft: 4 miles.
const MOST_FT: f64 = 21120.0;
/// Degrees in a 64th of a turn.
const TURN_STEP: f64 = 5.625;

/// Where a fill grows.
#[derive(Clone, Debug, PartialEq)]
pub enum Grow {
    /// Inside an outline of three points or more.
    Outline(Vec<[f64; 2]>),
    /// Over the region of the biome at a point.
    BiomeAt([f64; 2]),
}

/// The objects the packages have, as a fill places them: each variant set's kinds, each kind's
/// set and footprint, and which are trees. Kinds are `<slug>:<id>`.
#[derive(Debug, Default)]
pub struct Objects {
    sets: HashMap<String, Vec<String>>,
    set_of: HashMap<String, String>,
    /// Each kind's size and solid, as its definition keeps them.
    entries: HashMap<String, KindEntry>,
    trees: HashSet<String>,
    /// Each kind's tags, as its metadata gives them.
    tags: HashMap<String, Vec<String>>,
    /// Each kind's name and collection, `<slug>:<collection>`, as its metadata gives them.
    names: HashMap<String, String>,
    collection_of: HashMap<String, String>,
    /// How high each waterfall's water starts, ft, for those with flowing water.
    drops: HashMap<String, f64>,
}

/// Where a placed tree or object stands, and how big it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    /// Its kind, `<slug>:<id>`.
    pub kind: String,
    /// The height its foot's at, ft.
    pub foot: f64,
    pub scale: f64,
    /// How far its footprint reaches and how tall it is, ft, or None for a kind no package has.
    pub size: Option<(f64, f64)>,
}

/// A collection of objects as a library shows it: its name, its package, and its tiles in order
/// of name.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub name: String,
    pub package: String,
    pub tiles: Vec<Tile>,
}

/// A tile on a library's shelf: one object, or a variant set's kinds, under one name.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub name: String,
    pub kinds: Vec<String>,
}

/// How high an object's flowing water reaches at most, ft, or None for one with none: each flowing
/// piece's ribbons, from where the piece is.
fn water_top(bytes: &[u8]) -> Option<f64> {
    let object: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let pieces = object.get("pieces")?.as_array()?;
    pieces
        .iter()
        .filter(|p| p["type"] == "flowingSurface")
        .flat_map(|p| {
            let y = p["at"][1].as_f64().unwrap_or(0.0);
            let strips = p["strips"].as_array().cloned().unwrap_or_default();
            strips
                .into_iter()
                .flat_map(|s| s.as_array().cloned().unwrap_or_default())
                .filter_map(move |point| point[1].as_f64().map(|v| y + v))
                .collect::<Vec<_>>()
        })
        .reduce(f64::max)
}

impl Objects {
    /// The objects in `set`'s packages, and the sizes of the kinds built into the game, which no shelf
    /// has.
    pub fn read(set: &PackageSet) -> Result<Objects, String> {
        let mut out = Objects::default();
        for kind in wanderdelve_world::linkstones::built_in_kinds() {
            let definition = wanderdelve_world::linkstones::built_in(kind).unwrap_or_default();
            let entry = serde_json::from_str(definition).map_err(|e| format!("{kind}: {e}"))?;
            out.entries.insert(kind.to_string(), entry);
        }
        for member in set.members() {
            let slug = member.slug();
            let listed =
                wanderdelve_source::assets::list(&member.folder, "objects").map_err(|e| e.to_string())?;
            for l in listed {
                let kind = format!("{slug}:{}", l.id);
                if let Some(name) = wanderdelve_source::assets::set_name(&l.meta) {
                    let key = format!("{slug}:{name}");
                    out.sets.entry(key.clone()).or_default().push(kind.clone());
                    out.set_of.insert(kind.clone(), key);
                }
                let collection = l
                    .meta
                    .get("collection")
                    .and_then(|c| c.as_str())
                    .unwrap_or("other");
                if collection == "trees" {
                    out.trees.insert(kind.clone());
                }
                out.collection_of
                    .insert(kind.clone(), format!("{slug}:{collection}"));
                if let Some(tags) = l.meta.get("tags").and_then(|t| t.as_array()) {
                    let tags = tags
                        .iter()
                        .filter_map(|t| t.as_str().map(str::to_string))
                        .collect();
                    out.tags.insert(kind.clone(), tags);
                }
                let name = l.meta.get("name").and_then(|n| n.as_str()).unwrap_or(&l.id);
                out.names.insert(kind.clone(), name.to_string());
                let asset = wanderdelve_source::assets::read_one(&member.folder, "objects", &l.id)
                    .map_err(|e| e.to_string())?;
                let falls = out
                    .tags
                    .get(&kind)
                    .is_some_and(|t| t.iter().any(|t| t == "waterfall"));
                if let Some(drop) = asset.as_ref().filter(|_| falls).and_then(|a| water_top(&a.bytes)) {
                    out.drops.insert(kind.clone(), drop);
                }
                let entry = asset.and_then(|a| serde_json::from_slice::<KindEntry>(&a.bytes).ok());
                out.entries.insert(kind, entry.unwrap_or_default());
            }
        }
        for kinds in out.sets.values_mut() {
            kinds.sort();
        }
        Ok(out)
    }

    /// The kinds scatter object `name` stands for, in package `from`'s naming: a variant set's,
    /// or an object's whole set's; none where it names nothing.
    pub fn kinds(&self, from: &str, name: &str) -> Vec<String> {
        let (slug, own) = wanderdelve_source::names::split(from, name);
        let key = format!("{slug}:{own}");
        if let Some(kinds) = self.sets.get(&key) {
            return kinds.clone();
        }
        if !self.entries.contains_key(&key) {
            return Vec::new();
        }
        match self.set_of.get(&key) {
            Some(set) => self.sets[set].clone(),
            None => vec![key],
        }
    }

    /// How far kind `kind`'s footprint reaches at `scale`, or None for one no package has.
    pub fn reach(&self, kind: &str, scale: f64) -> Option<f64> {
        self.entries.get(kind).map(|k| k.footprint.scaled(scale).reach())
    }

    /// How big placement `p` of kind `kind` is: its own scale times its kind's size where it stands.
    pub fn scale_of(&self, kind: &str, p: &Placement) -> f64 {
        p.scale * self.entries.get(kind).map_or(1.0, |k| k.size_at(p.x(), p.z()))
    }

    /// Where placement `p` in package `slug` stands on `terrain` and how big it is, as play has it,
    /// or None off the ground.
    pub fn stand(&self, terrain: &Terrain, slug: &str, p: &Placement) -> Option<Stand> {
        let (of, id) = wanderdelve_source::names::split(slug, &p.kind);
        let kind = format!("{of}:{id}");
        let scale = self.scale_of(&kind, p);
        let known = self.entries.get(&kind).map(|k| {
            // A repeating one rises by its step each segment past its first.
            let rise = k.step.map_or(0.0, |s| s[1].max(0.0)) * f64::from(p.segments.max(1) - 1);
            (k.footprint.scaled(scale), (k.height + rise) * scale)
        });
        let foot = match p.y() {
            Some(y) => y,
            None => {
                let middle = terrain.standing_height(p.x(), p.z())?;
                let round = known
                    .as_ref()
                    .map_or(0.0, |(footprint, _)| footprint.seat_reach());
                let ground = |x: f64, z: f64| Ok(terrain.standing_height(x, z));
                let low = wanderdelve_ground::lowest_round(p.x(), p.z(), round, &ground);
                low.ok().flatten().unwrap_or(middle) + p.lift
            }
        };
        Some(Stand {
            foot,
            scale,
            size: known.map(|(footprint, height)| (footprint.reach(), height)),
            kind,
        })
    }

    /// Kind `kind`'s height at scale 1, or 0 for one no package has.
    pub fn height(&self, kind: &str) -> f64 {
        self.entries.get(kind).map_or(0.0, |k| k.height)
    }

    /// How far kind `kind`'s water falls, ft: how high its flowing water starts, or for one with
    /// none, its height. A fall's stones and spray can stand higher than its water.
    pub fn water_drop(&self, kind: &str) -> f64 {
        self.drops.get(kind).copied().unwrap_or_else(|| self.height(kind))
    }

    /// Kind `kind`'s size and solid, or None for one no package has.
    pub fn entry(&self, kind: &str) -> Option<&KindEntry> {
        self.entries.get(kind)
    }

    /// Kind `kind`'s tags; none for one no package has.
    pub fn tags(&self, kind: &str) -> &[String] {
        self.tags.get(kind).map_or(&[], Vec::as_slice)
    }

    /// The kinds tagged `tag`, in order.
    pub fn tagged(&self, tag: &str) -> Vec<&str> {
        let has = |tags: &Vec<String>| tags.iter().any(|t| t == tag);
        let mut kinds: Vec<&str> = self
            .tags
            .iter()
            .filter(|(_, tags)| has(tags))
            .map(|(kind, _)| kind.as_str())
            .collect();
        kinds.sort_unstable();
        kinds
    }

    pub fn is_tree(&self, kind: &str) -> bool {
        self.trees.contains(kind)
    }

    /// Kind `kind`'s name, or the kind itself for one no package has.
    pub fn name<'a>(&'a self, kind: &'a str) -> &'a str {
        self.names.get(kind).map_or(kind, String::as_str)
    }

    /// The other kinds in kind `kind`'s variant set, if it's in one.
    pub fn variants(&self, kind: &str) -> &[String] {
        self.set_of.get(kind).map_or(&[], |set| self.sets[set].as_slice())
    }

    /// The objects as a library shows them: each package's collections in order, each variant set
    /// one tile named for its set.
    pub fn library(&self) -> Vec<Shelf> {
        let mut shelves: std::collections::BTreeMap<&str, Vec<Tile>> = Default::default();
        let mut seen = HashSet::new();
        for (kind, collection) in &self.collection_of {
            let tile = match self.set_of.get(kind) {
                Some(set) if seen.insert(set.clone()) => Tile {
                    name: set.rsplit('/').next().unwrap_or(set).to_string(),
                    kinds: self.sets[set].clone(),
                },
                Some(_) => continue,
                None => Tile {
                    name: self.name(kind).to_string(),
                    kinds: vec![kind.clone()],
                },
            };
            shelves.entry(collection).or_default().push(tile);
        }
        shelves
            .into_iter()
            .map(|(key, mut tiles)| {
                tiles.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.kinds.cmp(&b.kinds)));
                let (package, name) = key.split_once(':').unwrap_or(("", key));
                Shelf {
                    name: name.to_string(),
                    package: package.to_string(),
                    tiles,
                }
            })
            .collect()
    }
}

/// The ground as a fill reads it.
struct Ground<'a>(&'a Terrain);

impl Land for Ground<'_> {
    fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        self.0.height_at(x, z)
    }

    fn slope_at(&self, x: f64, z: f64) -> f64 {
        let (gx, gz) = ((x / 8.0).floor() as i64, (z / 8.0).floor() as i64);
        self.0.read(|g| {
            let h = |a: i64, b: i64| g.height(gx + a, gz + b).map(|h| f64::from(h) / 4.0);
            let (Some(nw), Some(ne), Some(sw), Some(se)) = (h(0, 0), h(1, 0), h(0, 1), h(1, 1)) else {
                return 0.0;
            };
            let dx = (ne - nw + se - sw) / 16.0;
            let dz = (sw - nw + se - ne) / 16.0;
            dx.hypot(dz).atan().to_degrees()
        })
    }

    fn biome_at(&self, x: f64, z: f64) -> (usize, u8) {
        let code = self
            .0
            .read(|g| g.terrain((x / 8.0).floor() as i64, (z / 8.0).floor() as i64))
            .unwrap_or(0);
        (usize::from(code / 16), (code % 16) as u8)
    }

    fn water_at(&self, x: f64, z: f64) -> Option<f64> {
        self.0.water_at(x, z)
    }
}

/// The area a fill covers: its bounds, which places it holds, and the biome it keeps to.
struct Covered {
    bounds: [f64; 4],
    outline: Option<Outline>,
    chunks: HashSet<(i64, i64)>,
    biome: Option<usize>,
}

impl Covered {
    fn holds(&self, x: f64, z: f64) -> bool {
        match &self.outline {
            Some(o) => inside(o, [x, z]),
            None => self
                .chunks
                .contains(&((x / CHUNK_FT).floor() as i64, (z / CHUNK_FT).floor() as i64)),
        }
    }
}

impl Editing {
    /// The objects the packages have, read the first time they're asked for.
    pub fn objects(&mut self) -> Result<Arc<Objects>, String> {
        let surface = self.surface()?;
        if surface.objects.is_none() {
            let set = surface.set.as_ref().ok_or("the packages haven't been read")?;
            surface.objects = Some(Arc::new(Objects::read(set)?));
        }
        Ok(surface.objects.clone().expect("just read"))
    }

    /// The area `grow` covers.
    fn covered(&self, grow: &Grow) -> Result<Covered, String> {
        let biome_at = |x: f64, z: f64| {
            self.terrain
                .read(|g| g.terrain((x / 8.0).floor() as i64, (z / 8.0).floor() as i64))
                .map(|c| usize::from(c / 16))
        };
        let covered = match grow {
            Grow::Outline(points) => {
                if points.len() < 3 {
                    return Err("a fill's outline takes 3 points or more".into());
                }
                let bounds = bounds(points);
                Covered {
                    bounds,
                    outline: Some(points.clone()),
                    chunks: HashSet::new(),
                    biome: None,
                }
            }
            Grow::BiomeAt([x, z]) => {
                let biome = biome_at(*x, *z).ok_or("there's no ground there to fill")?;
                let of =
                    |ci: i64, cj: i64| biome_at((ci as f64 + 0.5) * CHUNK_FT, (cj as f64 + 0.5) * CHUNK_FT);
                let start = ((x / CHUNK_FT).floor() as i64, (z / CHUNK_FT).floor() as i64);
                let mut chunks = HashSet::from([start]);
                let mut front = std::collections::VecDeque::from([start]);
                let mut b = [start.0, start.1, start.0, start.1];
                while let Some((a, c)) = front.pop_front() {
                    for dj in -2..=2 {
                        for di in -2..=2 {
                            let at = (a + di, c + dj);
                            if chunks.contains(&at) || of(at.0, at.1) != Some(biome) {
                                continue;
                            }
                            // Kept within the widest a fill goes, round where it starts.
                            let wide = |lo: i64, hi: i64, v: i64| {
                                (hi.max(v) - lo.min(v) + 1) as f64 * CHUNK_FT > MOST_FT
                            };
                            if wide(b[0], b[2], at.0) || wide(b[1], b[3], at.1) {
                                continue;
                            }
                            chunks.insert(at);
                            front.push_back(at);
                            b = [b[0].min(at.0), b[1].min(at.1), b[2].max(at.0), b[3].max(at.1)];
                        }
                    }
                }
                Covered {
                    bounds: [
                        b[0] as f64 * CHUNK_FT,
                        b[1] as f64 * CHUNK_FT,
                        (b[2] + 1) as f64 * CHUNK_FT,
                        (b[3] + 1) as f64 * CHUNK_FT,
                    ],
                    outline: None,
                    chunks,
                    biome: Some(biome),
                }
            }
        };
        let b = covered.bounds;
        if b[2] - b[0] > MOST_FT || b[3] - b[1] > MOST_FT {
            return Err("that's too big to fill at once: keep it within 4 miles across".into());
        }
        Ok(covered)
    }

    /// Each biome on the Land's list with its scatters, by its place there, and its package.
    fn scattering(&mut self) -> Result<Vec<(Biome, String)>, String> {
        let surface = self.surface()?;
        let mut out = Vec::new();
        for (id, name) in surface.list.iter().enumerate() {
            let Some(name) = name else { continue };
            let Some(asset) = surface.assets.iter().find(|a| &a.name == name) else {
                continue;
            };
            let scatters: Vec<Scatter> = match asset.definition.get("scatters") {
                Some(v) => {
                    serde_json::from_value(v.clone()).map_err(|e| format!("{name}'s scatters: {e}"))?
                }
                None => Vec::new(),
            };
            let from = wanderdelve_source::names::package_of(name)
                .unwrap_or_default()
                .to_string();
            out.push((Biome { id, scatters }, from));
        }
        Ok(out)
    }

    /// Fills the area `grow` covers with what its biomes grow, from `seed`, saying how far it's
    /// got, 0 to 1, as it goes: what the editor placed there before goes first. Gives how many it
    /// cleared and how many it placed.
    pub fn grow(
        &mut self,
        grow: &Grow,
        seed: i32,
        progress: &mut dyn FnMut(f64),
    ) -> Result<(usize, usize), String> {
        let grown = self.planting(grow, seed)?.work(progress);
        Ok(self.plant(grown))
    }

    /// The work of filling the area `grow` covers from `seed`, to do on another thread while the
    /// Land's left unchanged, then `plant`.
    pub fn planting(&mut self, grow: &Grow, seed: i32) -> Result<Planting, String> {
        Ok(Planting {
            covered: self.covered(grow)?,
            scattering: self.scattering()?,
            objects: self.objects()?,
            slug: self.slug().to_string(),
            terrain: self.terrain.clone(),
            keep_clear: KeepClear::of(self),
            seed,
        })
    }

    /// Places what a planting grew, in the stroke. Gives how many it cleared and how many it
    /// placed.
    pub fn plant(&mut self, grown: Grown) -> (usize, usize) {
        self.put(grown.changes);
        (grown.cleared, grown.placed)
    }
}

/// The work of filling an area with what its biomes grow, which reads the Land and changes nothing.
pub struct Planting {
    covered: Covered,
    scattering: Vec<(Biome, String)>,
    objects: Arc<Objects>,
    slug: String,
    terrain: Arc<Terrain>,
    keep_clear: KeepClear,
    seed: i32,
}

/// What a planting grew: each placement chunk it changes, with what stands there after, and how
/// many it cleared and placed.
pub struct Grown {
    changes: Vec<((i32, i32), Vec<Placement>)>,
    cleared: usize,
    placed: usize,
}

impl Planting {
    /// Works out what to place, saying how far it's got, 0 to 1, as it goes.
    pub fn work(&self, progress: &mut dyn FnMut(f64)) -> Grown {
        let Planting {
            covered,
            scattering,
            objects,
            slug,
            terrain,
            keep_clear,
            seed,
        } = self;
        let [x0, z0, x1, z1] = covered.bounds;
        let biome_of = |x: f64, z: f64| Ground(terrain).biome_at(x, z).0;
        let goes = |p: &Placement| {
            !p.by_hand
                && covered.holds(p.x(), p.z())
                && covered.biome.is_none_or(|b| biome_of(p.x(), p.z()) == b)
        };
        let key_of = |kind: &str| {
            let (s, id) = wanderdelve_source::names::split(slug, kind);
            format!("{s}:{id}")
        };
        // The placement chunks round the area, and what stands in them that stays.
        let chunk = |v: f64| (v / PLACEMENT_CHUNK_FT).floor() as i32;
        let (c0, c1) = (
            (chunk(x0 - MARGIN_FT), chunk(z0 - MARGIN_FT)),
            (chunk(x1 + MARGIN_FT), chunk(z1 + MARGIN_FT)),
        );
        let mut kept: BTreeMap<(i32, i32), Vec<Placement>> = BTreeMap::new();
        terrain.read_placed(|placed| {
            for cz in c0.1..=c1.1 {
                for cx in c0.0..=c1.0 {
                    let here = placed.chunk(cx, cz);
                    if !here.is_empty() {
                        kept.insert((cx, cz), here.to_vec());
                    }
                }
            }
        });
        let mut standing = Vec::new();
        let mut cleared = 0;
        for p in kept.values().flatten() {
            if goes(p) {
                cleared += 1;
            } else {
                let kind = key_of(&p.kind);
                let reach = objects.reach(&kind, objects.scale_of(&kind, p));
                standing.extend(reach.map(|reach| ([p.x(), p.z()], reach)));
            }
        }
        let grid = Grid::new(&Ground(terrain), covered.bounds);
        let inside = |x: f64, z: f64| covered.holds(x, z);
        let biomes: Vec<Biome> = scattering
            .iter()
            .map(|(b, _)| Biome {
                id: b.id,
                scatters: b.scatters.clone(),
            })
            .collect();
        let kinds = |name: &str| -> Vec<String> {
            // A scatter names objects in its biome's package's naming; any biome's will do to
            // find the set, as names with a package say it.
            let from = scattering
                .iter()
                .find(|(b, _)| b.scatters.iter().any(|s| s.objects.iter().any(|o| o == name)))
                .map_or(slug.as_str(), |(_, f)| f.as_str());
            objects.kinds(from, name)
        };
        let reach = |kind: &str, x: f64, z: f64, scale: f64| {
            let p = placed(kind, [x, z], 0.0, scale);
            objects.reach(kind, objects.scale_of(kind, &p)).unwrap_or(0.0)
        };
        // Nothing grows on a road or in a structure.
        let allowed = |kind: &str, x: f64, z: f64, scale: f64| {
            terrain.height_at(x, z).is_some() && !keep_clear.blocks(x, z, reach(kind, x, z, scale))
        };
        let fill = Fill {
            area: Area {
                bounds: covered.bounds,
                inside: &inside,
                biomes: covered.biome.map(|b| vec![b]),
            },
            grid: &grid,
            biomes: &biomes,
            kinds: &kinds,
            reach: &reach,
            standing,
            allowed: &allowed,
            seed: *seed,
        };
        let planned = plan(&fill, progress);
        let mut added: BTreeMap<(i32, i32), Vec<Placement>> = BTreeMap::new();
        for p in &planned {
            let placement = placed(&p.kind, p.at, p.yaw, p.scale);
            added.entry(placement.chunk()).or_default().push(placement);
        }
        let mut changes: Vec<((i32, i32), Vec<Placement>)> = Vec::new();
        for at in kept
            .keys()
            .chain(added.keys())
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            let before = kept.get(&at).map_or(&[][..], Vec::as_slice);
            let mut now: Vec<Placement> = before.iter().filter(|p| !goes(p)).cloned().collect();
            let more = added.remove(&at).unwrap_or_default();
            if now.len() == before.len() && more.is_empty() {
                continue;
            }
            now.extend(more);
            changes.push((at, now));
        }
        Grown {
            changes,
            cleared,
            placed: planned.len(),
        }
    }
}

impl Editing {
    /// Takes away what stands within `radius` ft of `at`, measured to its middle, or with 0 the
    /// nearest within 4 ft; trees, other objects or both. Gives how many it took.
    pub fn clear_scatter(
        &mut self,
        at: [f64; 2],
        radius: f64,
        trees: bool,
        others: bool,
    ) -> Result<usize, String> {
        if !(0.0..=MOST_FT).contains(&radius) {
            return Err("clearing's radius is 0 to 4 miles".into());
        }
        let slug = self.slug().to_string();
        let objects = self.objects()?;
        let reach = if radius > 0.0 { radius } else { NEAREST_FT };
        let chunk = |v: f64| (v / PLACEMENT_CHUNK_FT).floor() as i32;
        let mut picked: Vec<((i32, i32), usize, f64)> = Vec::new();
        self.terrain.read_placed(|placed| {
            for cz in chunk(at[1] - reach)..=chunk(at[1] + reach) {
                for cx in chunk(at[0] - reach)..=chunk(at[0] + reach) {
                    for (i, p) in placed.chunk(cx, cz).iter().enumerate() {
                        let d = (p.x() - at[0]).hypot(p.z() - at[1]);
                        let (s, id) = wanderdelve_source::names::split(&slug, &p.kind);
                        let tree = objects.is_tree(&format!("{s}:{id}"));
                        if d <= reach && p.y().is_none() && if tree { trees } else { others } {
                            picked.push(((cx, cz), i, d));
                        }
                    }
                }
            }
        });
        if radius == 0.0 {
            picked.sort_by(|a, b| a.2.total_cmp(&b.2));
            picked.truncate(1);
        }
        let mut gone: BTreeMap<(i32, i32), HashSet<usize>> = BTreeMap::new();
        for (c, i, _) in &picked {
            gone.entry(*c).or_default().insert(*i);
        }
        let left = self.terrain.read_placed(|placed| {
            let kept = |(c, out): ((i32, i32), HashSet<usize>)| {
                let all = placed.chunk(c.0, c.1).iter().enumerate();
                let left = all.filter(|(i, _)| !out.contains(i)).map(|(_, p)| p.clone());
                (c, left.collect::<Vec<_>>())
            };
            gone.into_iter().map(kept).collect::<Vec<_>>()
        });
        self.put(left);
        Ok(picked.len())
    }
}

/// A placement of `kind` the editor placed, its place in quarter feet, rounded down so it stays in
/// the cell it was planned in, its turn in 64ths of a turn and its scale in hundredths.
fn placed(kind: &str, at: [f64; 2], yaw: f64, scale: f64) -> Placement {
    let quarter = |v: f64| (v * 4.0).floor() / 4.0;
    let mut p = Placement::new(kind, quarter(at[0]), quarter(at[1]));
    p.turn = ((yaw.to_degrees() / TURN_STEP).round() as i64).rem_euclid(64) as f64 * TURN_STEP;
    p.scale = ((scale * 100.0).round() / 100.0).clamp(0.25, 5.0);
    p
}

/// A corner of each tile of placement chunk `c`, so they're drawn again.
pub(crate) fn chunk_tiles(c: (i32, i32)) -> impl Iterator<Item = (i64, i64)> {
    (0..64).map(move |t| {
        (
            i64::from(c.0) * 512 + (t % 8) * 64,
            i64::from(c.1) * 512 + (t / 8) * 64,
        )
    })
}
