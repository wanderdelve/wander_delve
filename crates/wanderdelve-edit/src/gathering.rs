//! Gathering points, as the old browser editor's gathering tool kept them (`create/gatherTool.js`
//! and `gathering/fillWorld.js`): the Land's gathering-points records, where the nodes of
//! professions that gather from nodes spawn, and its gathering-targets records, how many of a
//! profession's nodes a zone keeps up. A point is placed by hand, spawning the kinds of node it
//! names or any that suit its zone, or by a fill (`gather_fill.rs`), which makes its zone's again,
//! keeping those placed by hand. Coverage says how a zone's skill bands are served.
//!
//! A fill looks at spots across the zone on a STEP_FT grid, each moved a little at random, and
//! beside the trunks of its trees. There's no spot off the ground, under water, on ground too steep
//! to walk, on or by a slab, or where an object stands.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wanderdelve_world::professions::Node;

use crate::Editing;
use crate::building::{Identified, new_id};
use crate::gather_fill::{
    Band, FAR, FillZone, POINTS_PER_NODE, Random, Sample, fill_zone, needed, suiting, target_for, zone_bands,
};
use crate::outlines::{area_of, inside};
use crate::terrain::Terrain;
use crate::zones::Zone;

/// The Land records points and targets are.
pub const POINTS: &str = "gathering-points";
pub const TARGETS: &str = "gathering-targets";

/// How far apart spots are looked at, ft.
pub const STEP_FT: f64 = 40.0;
/// How near a tagged object has to be, ft.
const NEAR_FT: f64 = 60.0;
/// How far a spot keeps from an object's footprint, ft.
const CLEAR_OF_FT: f64 = 2.0;
/// How far a spot has to be from a slab, ft.
const SLAB_CLEAR_FT: f64 = 5.0;
/// How far off the sea and running water, lakes and ponds are looked for, ft.
const SHORE_LOOKS: [f64; 2] = [10.0, 20.0];
const WATER_LOOKS: [f64; 3] = [4.0, 10.0, 20.0];
/// The walkable slope limit, and the steepest a slope's foot can be, degrees.
const STEEPEST_DEG: f64 = 50.0;
const FOOT_FLAT_DEG: f64 = 25.0;
/// How far off the rise over a slope's foot is looked for, and how much higher it has to be, ft.
const FOOT_LOOK_FT: f64 = 24.0;
const FOOT_RISE_FT: f64 = 10.0;
/// How far from a trunk's footprint a spot by it is, ft.
const TRUNK_GAP_FT: f64 = 3.0;
/// The most trees spots by trunks are looked for beside.
const MOST_TRUNKS: usize = 4000;
/// Water types (`WATER_TYPES`) by index.
const SEA: usize = 0;
const LAKE: usize = 1;
const POND: usize = 2;
const RIVER: usize = 4;

/// A spot a node can spawn at, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GatherPoint {
    pub id: String,
    pub profession: String,
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    /// The kinds of node that spawn there; any that suit its zone without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<String>,
    /// Made by a fill, which makes its zone's again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub filled: bool,
}

impl Identified for GatherPoint {
    fn id(&self) -> &str {
        &self.id
    }
}

/// How many of a profession's nodes a zone keeps up at once, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GatherTarget {
    pub id: String,
    pub zone: String,
    pub profession: String,
    pub count: usize,
}

impl Identified for GatherTarget {
    fn id(&self) -> &str {
        &self.id
    }
}

/// A profession that gathers from nodes: its name in the World, its own name, and its nodes.
#[derive(Clone, Debug, Serialize)]
pub struct NodeProfession {
    pub id: String,
    pub name: String,
    #[serde(serialize_with = "node_ids")]
    pub nodes: Vec<Node>,
}

fn node_ids<S: serde::Serializer>(nodes: &[Node], s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeSeq;
    let mut seq = s.serialize_seq(Some(nodes.len()))?;
    for n in nodes {
        seq.serialize_element(&serde_json::json!({
            "id": n.id, "name": n.name, "level": n.level, "skill": n.needs_skill(), "themes": n.themes,
        }))?;
    }
    seq.end()
}

/// What a fill did to a zone for a profession.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FillReport {
    pub zone: String,
    pub name: String,
    pub profession: String,
    /// The nodes the zone keeps up now.
    pub target: usize,
    /// Its points now, and those of them placed by hand.
    pub points: usize,
    pub kept: usize,
    pub bands: Vec<Band>,
}

/// How a zone's covered for a profession: the nodes it keeps up, the points that calls for, its
/// points and those placed by hand, and each skill band its levels call for.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Coverage {
    pub target: usize,
    pub wanted: usize,
    pub points: usize,
    pub hand: usize,
    pub bands: Vec<BandCoverage>,
}

/// A skill band's share of the points a zone wants, its points, and the kinds it needs.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BandCoverage {
    pub skills: [i64; 2],
    pub wanted: usize,
    pub points: usize,
    pub hand: usize,
    pub kinds: Vec<KindCoverage>,
}

/// A kind of node a band needs, and the points that spawn it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct KindCoverage {
    pub id: String,
    pub name: String,
    pub points: usize,
    pub hand: usize,
}

/// An object near the zone, as spots look at it.
struct Near {
    x: f64,
    z: f64,
    reach: f64,
    tree: bool,
    tags: Vec<String>,
}

const BUCKET_FT: f64 = 64.0;

/// The objects round a zone, in BUCKET_FT squares.
struct Nearby {
    buckets: HashMap<(i64, i64), Vec<usize>>,
    all: Vec<Near>,
}

impl Nearby {
    fn around(&self, x: f64, z: f64, by: f64) -> impl Iterator<Item = &Near> {
        let b = |v: f64| (v / BUCKET_FT).floor() as i64;
        let (x0, x1, z0, z1) = (b(x - by), b(x + by), b(z - by), b(z + by));
        (x0..=x1)
            .flat_map(move |i| (z0..=z1).map(move |j| (i, j)))
            .filter_map(|k| self.buckets.get(&k))
            .flatten()
            .map(|&k| &self.all[k])
            .filter(move |n| (n.x - x).hypot(n.z - z) <= by + n.reach)
    }
}

fn tally<'a>(points: impl Iterator<Item = &'a GatherPoint>) -> (usize, usize) {
    points.fold((0, 0), |(n, hand), p| (n + 1, hand + usize::from(!p.filled)))
}

impl Editing {
    /// The professions that gather from nodes, as the World has them, read the first time they're
    /// asked for.
    pub fn node_professions(&mut self) -> Result<Arc<Vec<NodeProfession>>, String> {
        if let Some(p) = &self.plans.professions {
            return Ok(p.clone());
        }
        let set = self
            .surface
            .as_ref()
            .and_then(|s| s.set.clone())
            .ok_or("the packages haven't been read")?;
        let world =
            wanderdelve_world::World::read_package(Arc::new(set), self.slug()).map_err(|e| e.to_string())?;
        let professions: Vec<NodeProfession> = world
            .professions
            .values()
            .filter(|p| p.gathers_from("node") && !p.nodes.is_empty())
            .map(|p| NodeProfession {
                id: p.id.clone(),
                name: p.name.clone(),
                nodes: p.nodes.clone(),
            })
            .collect();
        let professions = Arc::new(professions);
        self.plans.professions = Some(professions.clone());
        Ok(professions)
    }

    /// The profession that gathers from nodes called `id`.
    pub fn node_profession(&mut self, id: &str) -> Result<NodeProfession, String> {
        self.node_professions()?
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| format!("there's no profession {id} that gathers from nodes"))
    }

    /// The Land's gathering points, in id order.
    pub fn gather_points(&self) -> Vec<GatherPoint> {
        self.records_of(POINTS)
    }

    /// The Land's gathering targets, in id order.
    pub fn gather_targets(&self) -> Vec<GatherTarget> {
        self.records_of(TARGETS)
    }

    fn records_of<T: for<'de> Deserialize<'de>>(&self, kind: &str) -> Vec<T> {
        self.package.lands[&self.land]
            .records
            .of(kind)
            .filter_map(|(id, r)| {
                let mut r = r.clone();
                r.insert("id".into(), Value::String(id.to_string()));
                serde_json::from_value(Value::Object(r)).ok()
            })
            .collect()
    }

    /// Places a point of `profession` at `at`, spawning `nodes`, or any that suit its zone with
    /// none. Gives it as placed.
    pub fn add_gather_point(
        &mut self,
        profession: &str,
        at: [f64; 2],
        nodes: &[String],
    ) -> Result<GatherPoint, String> {
        let p = self.node_profession(profession)?;
        if let Some(n) = nodes.iter().find(|n| !p.nodes.iter().any(|k| &k.id == *n)) {
            return Err(format!("{profession} has no node {n}"));
        }
        let [x, z] = at;
        if !x.is_finite() || !z.is_finite() || self.terrain.height_at(x, z).is_none() {
            return Err(format!("there's no ground at {x},{z}"));
        }
        let mut taken: BTreeSet<String> = self.gather_points().into_iter().map(|p| p.id).collect();
        let point = GatherPoint {
            id: new_id(profession, [x, 0.0, z], &mut taken),
            profession: profession.to_string(),
            at,
            y: None,
            nodes: nodes.to_vec(),
            filled: false,
        };
        self.put_rows(POINTS, std::slice::from_ref(&point), &[])?;
        Ok(point)
    }

    /// Takes away the gathering points with ids `ids`.
    pub fn remove_gather_points(&mut self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() {
            return Err("pick a point".into());
        }
        let all = self.gather_points();
        let gone: Vec<GatherPoint> = ids
            .iter()
            .map(|id| {
                all.iter()
                    .find(|p| &p.id == id)
                    .cloned()
                    .ok_or_else(|| format!("there's no gathering point {id}"))
            })
            .collect::<Result<_, _>>()?;
        self.put_rows(POINTS, &[], &gone)
    }

    /// Zone `id`, which has to have levels.
    fn levelled_zone(&self, id: &str) -> Result<(Zone, [u32; 2]), String> {
        let zone = self.zone(id)?;
        let levels = zone.levels.ok_or_else(|| format!("zone {id} has no levels"))?;
        Ok((zone, levels))
    }

    /// `profession`'s points in `zone`.
    fn zone_points(&self, profession: &str, zone: &Zone) -> Vec<GatherPoint> {
        self.gather_points()
            .into_iter()
            .filter(|p| p.profession == profession && inside(&zone.points, p.at))
            .collect()
    }

    /// Sets `zone`'s target for `profession` to `count`, or takes it away at 0.
    fn set_target(&mut self, profession: &str, zone: &str, count: usize) -> Result<(), String> {
        let had = self
            .gather_targets()
            .into_iter()
            .find(|t| t.zone == zone && t.profession == profession);
        match (had, count) {
            (Some(t), 0) => self.put_rows(TARGETS, &[], std::slice::from_ref(&t)),
            (Some(t), count) => self.put_rows(TARGETS, &[GatherTarget { count, ..t }], &[]),
            (None, 0) => Ok(()),
            (None, count) => {
                let mut taken: BTreeSet<String> = self.gather_targets().into_iter().map(|t| t.id).collect();
                let t = GatherTarget {
                    id: new_id(&format!("{zone}{profession}"), [0.0; 3], &mut taken),
                    zone: zone.to_string(),
                    profession: profession.to_string(),
                    count,
                };
                self.put_rows(TARGETS, &[t], &[])
            }
        }
    }

    /// Each biome's name and tags, by its place in the Land's list.
    pub(crate) fn biome_tags(&self) -> Vec<Vec<String>> {
        self.surface.as_ref().map_or_else(Vec::new, |surface| {
            surface
                .list
                .iter()
                .map(|name| {
                    let Some(name) = name else {
                        return Vec::new();
                    };
                    let mut out = vec![name.clone()];
                    if let Some(asset) = surface.assets.iter().find(|a| &a.name == name) {
                        let tags = asset.definition.get("tags").and_then(Value::as_array);
                        out.extend(
                            tags.into_iter()
                                .flatten()
                                .filter_map(|t| t.as_str().map(str::to_string)),
                        );
                    }
                    out
                })
                .collect()
        })
    }

    /// Fills zone `zone` for `profession`, the same `seed` giving the same points: its filled
    /// points go, those placed by hand stay, new ones come, and its target's set. A zone short of
    /// places keeps up only as many nodes as its points hold, and none without points.
    pub fn fill_gathering(&mut self, profession: &str, zone: &str, seed: u64) -> Result<FillReport, String> {
        let filling = self.filling(profession, zone, seed)?;
        self.fill_with(filling.work())
    }

    /// What a fill of zone `zone` for `profession` needs, to work out on another thread with
    /// `Filling::work` and place with `fill_with`, as `fill_gathering` does.
    pub fn filling(&mut self, profession: &str, zone: &str, seed: u64) -> Result<Filling, String> {
        let p = self.node_profession(profession)?;
        let (zone, levels) = self.levelled_zone(zone)?;
        let mine = self.zone_points(profession, &zone);
        let (filled, kept): (Vec<GatherPoint>, Vec<GatherPoint>) = mine.into_iter().partition(|p| p.filled);
        let sampler = self.sampler(&zone);
        Ok(Filling {
            profession: profession.to_string(),
            nodes: p.nodes.clone(),
            zone,
            levels,
            filled,
            kept,
            seed,
            sampler,
        })
    }

    /// Places a fill worked out: the zone's filled points go, the new ones come, and its target's
    /// set.
    pub fn fill_with(&mut self, done: FillDone) -> Result<FillReport, String> {
        let FillDone { filling, plan } = done;
        let Filling {
            profession,
            zone,
            filled,
            kept,
            ..
        } = filling;
        let profession = profession.as_str();
        let mut taken: BTreeSet<String> = self
            .gather_points()
            .into_iter()
            .map(|p| p.id)
            .filter(|id| !filled.iter().any(|f| &f.id == id))
            .collect();
        let made: Vec<GatherPoint> = plan
            .points
            .iter()
            .map(|f| GatherPoint {
                id: new_id(profession, [f.at[0], 0.0, f.at[1]], &mut taken),
                profession: profession.to_string(),
                at: f.at,
                y: None,
                nodes: f.nodes.clone(),
                filled: true,
            })
            .collect();
        self.put_rows(POINTS, &[], &filled)?;
        self.put_rows(POINTS, &made, &[])?;
        let count = kept.len() + made.len();
        let target = match count {
            0 => 0,
            n => plan.target.min((n / POINTS_PER_NODE).max(1)),
        };
        self.set_target(profession, &zone.id, target)?;
        Ok(FillReport {
            zone: zone.id,
            name: zone.name,
            profession: profession.to_string(),
            target,
            points: count,
            kept: kept.len(),
            bands: plan.bands,
        })
    }

    /// Takes away `profession`'s points in zone `zone`, or with `only_filled` those a fill placed,
    /// and sets its target to what's left. Gives how many went.
    pub fn clear_gathering(
        &mut self,
        profession: &str,
        zone: &str,
        only_filled: bool,
    ) -> Result<usize, String> {
        let zone = self.zone(zone)?;
        let mine = self.zone_points(profession, &zone);
        let (going, left): (Vec<GatherPoint>, Vec<GatherPoint>) =
            mine.into_iter().partition(|p| !only_filled || p.filled);
        self.put_rows(POINTS, &[], &going)?;
        let had = self
            .gather_targets()
            .into_iter()
            .find(|t| t.zone == zone.id && t.profession == profession);
        if let Some(t) = had {
            let count = match left.len() {
                0 => 0,
                n => t.count.min((n / POINTS_PER_NODE).max(1)),
            };
            self.set_target(profession, &zone.id, count)?;
        }
        Ok(going.len())
    }

    /// How zone `zone` is covered for `profession` now. Each skill band its levels call for wants
    /// an even share of the points its target calls for, and lists the kinds it needs. A point
    /// counts for each kind it can spawn, and for its band once.
    pub fn gather_coverage(&mut self, profession: &str, zone: &str) -> Result<Coverage, String> {
        let p = self.node_profession(profession)?;
        let (zone, levels) = self.levelled_zone(zone)?;
        let mine = self.zone_points(profession, &zone);
        let target = self
            .gather_targets()
            .into_iter()
            .find(|t| t.zone == zone.id && t.profession == profession)
            .map_or_else(|| target_for(profession, area_of(&zone.points)), |t| t.count);
        let wanted = target * POINTS_PER_NODE;
        let suits: BTreeSet<&str> = suiting(&p.nodes, levels).iter().map(|n| n.id.as_str()).collect();
        let spawns = |pt: &GatherPoint, id: &str| {
            if pt.nodes.is_empty() {
                suits.contains(id)
            } else {
                pt.nodes.iter().any(|n| n == id)
            }
        };
        let bands = zone_bands(levels);
        let share = (wanted as f64 / bands.len().max(1) as f64).round() as usize;
        let (points, hand) = tally(mine.iter());
        let bands = bands
            .into_iter()
            .map(|band| {
                let from = band * crate::gather_fill::BAND_SKILL;
                let needs = needed(&p.nodes, band);
                let kinds = needs
                    .iter()
                    .map(|n| {
                        let (points, hand) = tally(mine.iter().filter(|pt| spawns(pt, &n.id)));
                        KindCoverage {
                            id: n.id.clone(),
                            name: if n.name.is_empty() {
                                n.id.clone()
                            } else {
                                n.name.clone()
                            },
                            points,
                            hand,
                        }
                    })
                    .collect();
                let (points, hand) = tally(mine.iter().filter(|pt| needs.iter().any(|n| spawns(pt, &n.id))));
                BandCoverage {
                    skills: [from, from + crate::gather_fill::BAND_SKILL - 1],
                    wanted: share,
                    points,
                    hand,
                    kinds,
                }
            })
            .collect();
        Ok(Coverage {
            target,
            wanted,
            points,
            hand,
            bands,
        })
    }

    /// The objects in and round `bounds` ([west, north, east, south]), by what spots ask of them.
    fn nearby(&mut self, [x0, z0, x1, z1]: [f64; 4]) -> Nearby {
        let objects = self.objects().ok();
        let slug = self.slug().to_string();
        let pad = NEAR_FT + 50.0;
        let placed: Vec<(String, f64, f64, f64)> = self.terrain.read_placed(|all| {
            all.all()
                .filter(|p| p.x() >= x0 - pad && p.x() <= x1 + pad && p.z() >= z0 - pad && p.z() <= z1 + pad)
                .map(|p| (p.kind.clone(), p.x(), p.z(), p.scale))
                .collect()
        });
        let mut out = Nearby {
            buckets: HashMap::new(),
            all: Vec::new(),
        };
        for (kind, x, z, scale) in placed {
            let kind = if kind.contains(':') {
                kind
            } else {
                format!("{slug}:{kind}")
            };
            let (reach, tree, tags) = match &objects {
                Some(o) => (
                    o.reach(&kind, scale).unwrap_or(1.0),
                    o.is_tree(&kind),
                    o.tags(&kind).to_vec(),
                ),
                None => (1.0, false, Vec::new()),
            };
            let b = ((x / BUCKET_FT).floor() as i64, (z / BUCKET_FT).floor() as i64);
            out.buckets.entry(b).or_default().push(out.all.len());
            out.all.push(Near {
                x,
                z,
                reach,
                tree,
                tags,
            });
        }
        out
    }

    /// What spots across `zone` are looked at with: the ground, the objects and roads round it,
    /// and each biome's name and tags by its place in the Land's list.
    fn sampler(&mut self, zone: &Zone) -> Sampler {
        let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &zone.points {
            (x0, z0, x1, z1) = (x0.min(p[0]), z0.min(p[1]), x1.max(p[0]), z1.max(p[1]));
        }
        let near = self.nearby([x0, z0, x1, z1]);
        let roads: Vec<Vec<[f64; 3]>> = self
            .roads()
            .iter()
            .filter_map(|r| r.track())
            .filter(|t| {
                let [a, b, c, d] = t.bounds();
                c >= x0 - NEAR_FT && a <= x1 + NEAR_FT && d >= z0 - NEAR_FT && b <= z1 + NEAR_FT
            })
            .map(|t| t.points())
            .collect();
        let places = self.biome_tags();
        Sampler {
            terrain: self.terrain.clone(),
            places,
            near,
            roads,
            bounds: [x0, z0, x1, z1],
        }
    }

    /// Spots across `zone` on a STEP_FT grid, each moved a little at random, and spots beside the
    /// trunks of its trees.
    pub fn zone_samples(&mut self, zone: &Zone, random: &mut Random) -> Vec<Sample> {
        self.sampler(zone).samples(zone, random)
    }
}

/// A fill made ready to work out away from the editor: what it fills, and what spots are looked
/// at with.
pub struct Filling {
    profession: String,
    nodes: Vec<Node>,
    zone: Zone,
    levels: [u32; 2],
    /// The zone's points a fill made, which go, and those placed by hand, which stay.
    filled: Vec<GatherPoint>,
    kept: Vec<GatherPoint>,
    seed: u64,
    sampler: Sampler,
}

/// A fill worked out, for `Editing::fill_with` to place.
pub struct FillDone {
    filling: Filling,
    plan: crate::gather_fill::FillPlan,
}

impl Filling {
    /// Looks at the zone's spots and works out where its points go. It takes a while on a large
    /// zone, and needs no editor.
    pub fn work(self) -> FillDone {
        let mut random = Random::new(self.seed);
        let samples = self.sampler.samples(&self.zone, &mut random);
        let kept_at: Vec<[f64; 2]> = self.kept.iter().map(|p| p.at).collect();
        let plan = fill_zone(
            &FillZone {
                profession: &self.profession,
                nodes: &self.nodes,
                levels: self.levels,
                area: area_of(&self.zone.points),
                samples: &samples,
                kept: &kept_at,
                spare: 0,
            },
            &mut random,
        );
        FillDone { filling: self, plan }
    }
}

/// What spots are looked at with.
struct Sampler {
    terrain: Arc<Terrain>,
    /// Each biome's name and tags, by its place in the Land's list.
    places: Vec<Vec<String>>,
    near: Nearby,
    roads: Vec<Vec<[f64; 3]>>,
    /// The zone's [west, north, east, south].
    bounds: [f64; 4],
}

impl Sampler {
    /// The biome's name and tags at (x, z), by its cell's terrain code.
    fn biome_tags_at(&self, x: f64, z: f64) -> Vec<String> {
        let cell = ((x / 8.0).floor() as i64, (z / 8.0).floor() as i64);
        let Some(code) = self.terrain.read(|g| g.terrain(cell.0, cell.1)) else {
            return Vec::new();
        };
        self.places
            .get(usize::from(code / 16))
            .cloned()
            .unwrap_or_default()
    }

    /// The spot at (x, z), or None where a node can't stand.
    fn look(&self, x: f64, z: f64) -> Option<Sample> {
        let (t, near, roads) = (&self.terrain, &self.near, &self.roads);
        let ground = t.height_at(x, z)?;
        let cell = ((x / 8.0).floor() as i64, (z / 8.0).floor() as i64);
        let steep = t.steepness(cell.0, cell.1)?;
        if steep > STEEPEST_DEG || t.water_kind_at(x, z).is_some() {
            return None;
        }
        if near.around(x, z, CLEAR_OF_FT).next().is_some() || t.on_slab(x, z, SLAB_CLEAR_FT) {
            return None;
        }
        let round = |d: f64, k: usize| {
            (
                x + d * (k as f64 * std::f64::consts::FRAC_PI_4).cos(),
                z + d * (k as f64 * std::f64::consts::FRAC_PI_4).sin(),
            )
        };
        let first = |looks: &[f64], hit: &dyn Fn(f64, f64) -> bool| {
            looks
                .iter()
                .find(|&&d| {
                    (0..8).any(|k| {
                        let (a, b) = round(d, k);
                        hit(a, b)
                    })
                })
                .copied()
                .unwrap_or(FAR)
        };
        let running = first(&WATER_LOOKS, &|a, b| t.water_kind_at(a, b) == Some(RIVER));
        let lake = first(&WATER_LOOKS, &|a, b| {
            matches!(t.water_kind_at(a, b), Some(LAKE | POND))
        });
        let sea = first(&SHORE_LOOKS, &|a, b| {
            t.height_at(a, b).is_none_or(|h| h <= 0.0) || t.water_kind_at(a, b) == Some(SEA)
        });
        let foot = steep <= FOOT_FLAT_DEG
            && (0..8).any(|k| {
                let (a, b) = round(FOOT_LOOK_FT, k);
                t.height_at(a, b).is_some_and(|h| h - ground >= FOOT_RISE_FT)
            });
        let mut tags = BTreeSet::new();
        for n in near.around(x, z, NEAR_FT) {
            tags.extend(n.tags.iter().cloned());
        }
        Some(Sample {
            x,
            z,
            biome: self.biome_tags_at(x, z),
            running,
            shore: lake.min(sea),
            road: road_gap(roads, x, z),
            trunk: FAR,
            foot,
            tags,
        })
    }

    /// Spots across `zone` on a STEP_FT grid, each moved a little at random, and spots beside the
    /// trunks of its trees.
    fn samples(&self, zone: &Zone, random: &mut Random) -> Vec<Sample> {
        let pts = &zone.points;
        let [x0, z0, x1, z1] = self.bounds;
        let near = &self.near;
        let mut out = Vec::new();
        let mut z = z0 + STEP_FT / 2.0;
        while z < z1 {
            let mut x = x0 + STEP_FT / 2.0;
            while x < x1 {
                let sx = x + (random.unit() - 0.5) * STEP_FT * 0.8;
                let sz = z + (random.unit() - 0.5) * STEP_FT * 0.8;
                if inside(pts, [sx, sz])
                    && let Some(s) = self.look(sx, sz)
                {
                    out.push(s);
                }
                x += STEP_FT;
            }
            z += STEP_FT;
        }
        let mut trees: Vec<&Near> = near
            .all
            .iter()
            .filter(|n| n.tree && inside(pts, [n.x, n.z]))
            .collect();
        for i in (1..trees.len()).rev() {
            let j = ((random.unit() * (i + 1) as f64) as usize).min(i);
            trees.swap(i, j);
        }
        for tree in trees.into_iter().take(MOST_TRUNKS) {
            let a = random.unit() * std::f64::consts::TAU;
            let away = tree.reach + TRUNK_GAP_FT;
            let (x, z) = (tree.x + away * a.cos(), tree.z + away * a.sin());
            if inside(pts, [x, z])
                && let Some(mut s) = self.look(x, z)
            {
                s.trunk = TRUNK_GAP_FT;
                out.push(s);
            }
        }
        out
    }
}

/// How far (x, z) is outside the nearest road's width, ft; 0 or less on it; FAR with none.
fn road_gap(roads: &[Vec<[f64; 3]>], x: f64, z: f64) -> f64 {
    let mut best = FAR;
    for points in roads {
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let length = dx * dx + dz * dz;
            let t = if length > 0.0 {
                (((x - a[0]) * dx + (z - a[1]) * dz) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let width = a[2] + (b[2] - a[2]) * t;
            best = best.min((a[0] + dx * t - x).hypot(a[1] + dz * t - z) - width / 2.0);
        }
    }
    best
}
