//! Filling a zone with gathering points, as the old browser editor did (`gathering/fill.js`):
//! where a profession's nodes spawn, and how many the zone keeps up. Each node's `themes` say
//! where it grows or lies: a biome's name or tag, or a kind of place, which `fits_theme` checks the
//! ground for. Fill makes sure every 25 points of skill the zone's levels call for has a node to
//! gather: one of that band's kinds that fits the zone, or else a fitting one from up to 100 skill
//! below, since a node gives skill that long. When nothing within reach fits, the band is left
//! short, and the author is told what places to add. Rarer places go first to the kinds that need
//! them.

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;
use wanderdelve_world::professions::Node;

/// The side of the square densities are counted over, ft.
pub const SQUARE_FT: f64 = 512.0;
/// Nodes up at once for each SQUARE_FT square, for a profession DENSITY doesn't name.
pub const DENSITY_DEFAULT: f64 = 0.4;
/// The points a zone keeps for each node it keeps up, as the game server has it.
pub const POINTS_PER_NODE: usize = 4;
/// The skill in a band.
pub const BAND_SKILL: i64 = 25;
/// How far over a node's need it still gives skill.
pub const REACH_SKILL: i64 = 100;
/// The nearest points come, as a share of the even spacing for their number.
const SPACING: f64 = 0.5;
/// Ground this far or nearer counts as by a riverbank, a shore, a road or a trunk, ft.
const RIVERBANK_FT: f64 = 20.0;
const SHORE_FT: f64 = 20.0;
const ROADSIDE_FT: f64 = 25.0;
const TRUNK_FT: f64 = 6.0;
/// How far off something is when it isn't near at all.
pub const FAR: f64 = f64::INFINITY;

/// Nodes up at once for each SQUARE_FT square, by profession: from a starting zone's herb and ore
/// spawns.
pub fn density(profession: &str) -> f64 {
    match profession {
        "herbalism" => 0.5,
        "mining" => 0.35,
        _ => DENSITY_DEFAULT,
    }
}

/// A spot a node could stand on, and what's round it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub z: f64,
    /// Its biome's name and tags.
    pub biome: Vec<String>,
    /// How far off running water, a shore, a road and a tree's trunk are, ft, or FAR.
    pub running: f64,
    pub shore: f64,
    pub road: f64,
    pub trunk: f64,
    /// Whether it's gentle ground at the foot of a slope.
    pub foot: bool,
    /// The tags of the objects near it.
    pub tags: BTreeSet<String>,
}

impl Sample {
    /// A spot at (x, z) with nothing near it.
    pub fn at(x: f64, z: f64) -> Sample {
        Sample {
            x,
            z,
            running: FAR,
            shore: FAR,
            road: FAR,
            trunk: FAR,
            ..Sample::default()
        }
    }
}

/// The kinds of place a theme can be, besides a biome.
pub const PLACES: [&str; 9] = [
    "riverbank",
    "shore",
    "roadside",
    "graveyard",
    "ruins",
    "farmland",
    "trunk",
    "hillfoot",
    "caves",
];

/// Whether `sample` fits `theme`: a kind of place in PLACES, or else a biome's name or tag.
pub fn fits_theme(theme: &str, s: &Sample) -> bool {
    let any = |words: &[&str]| words.iter().any(|w| s.tags.contains(*w));
    match theme {
        "riverbank" => s.running <= RIVERBANK_FT,
        "shore" => s.shore <= SHORE_FT,
        "roadside" => s.road <= ROADSIDE_FT,
        "graveyard" => any(&["graveyard", "grave", "tomb"]),
        "ruins" => any(&["ruin", "ruins"]),
        "farmland" => any(&["farm", "crops", "crop"]),
        "trunk" => s.trunk <= TRUNK_FT,
        "hillfoot" => s.foot,
        // Cave floors aren't sampled: cave nodes are placed by hand.
        "caves" => false,
        biome => s.biome.iter().any(|b| b == biome),
    }
}

/// Whether `sample` fits one of `themes`. A node with none fits anywhere.
pub fn fits_themes(themes: &[String], s: &Sample) -> bool {
    themes.is_empty() || themes.iter().any(|t| fits_theme(t, s))
}

/// The skill band `skill` is in.
pub fn band_of(skill: i64) -> i64 {
    skill.max(1) / BAND_SKILL
}

/// The skill bands a zone of `levels` calls for: from what its lowest level's nodes need to its
/// highest's.
pub fn zone_bands([lo, hi]: [u32; 2]) -> Vec<i64> {
    (band_of(5 * i64::from(lo))..=band_of(5 * i64::from(hi))).collect()
}

/// How many of a profession's nodes a zone of `area` square feet keeps up.
pub fn target_for(profession: &str, area: f64) -> usize {
    ((area / (SQUARE_FT * SQUARE_FT)) * density(profession))
        .round()
        .max(1.0) as usize
}

/// A band's own kinds.
pub fn band_kinds(nodes: &[Node], band: i64) -> Vec<&Node> {
    nodes
        .iter()
        .filter(|n| band_of(n.needs_skill()) == band)
        .collect()
}

/// The kinds from up to REACH_SKILL below band `band`.
pub fn reaching(nodes: &[Node], band: i64) -> Vec<&Node> {
    let from = band * BAND_SKILL;
    nodes
        .iter()
        .filter(|n| n.needs_skill() < from && n.needs_skill() >= from - REACH_SKILL)
        .collect()
}

/// The kinds a band needs: its own, or with none, those within reach below.
pub fn needed(nodes: &[Node], band: i64) -> Vec<&Node> {
    let own = band_kinds(nodes, band);
    if own.is_empty() {
        reaching(nodes, band)
    } else {
        own
    }
}

/// How a band's kinds were found.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum How {
    /// Some of the band's own kinds fit the zone.
    Fits,
    /// Kinds from up to REACH_SKILL below fit.
    Nearby,
    /// None within reach fits.
    Short,
}

/// A kind of node a place could be added for.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Want {
    pub id: String,
    pub name: String,
    pub themes: Vec<String>,
}

/// A skill band a zone calls for, and the kinds it gets.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Band {
    pub skills: [i64; 2],
    pub kinds: Vec<String>,
    pub how: How,
    /// For a short band, the kinds a place could be added for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wants: Vec<Want>,
    /// For a short band, what to tell the author.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
}

/// Which kinds of node a zone of `levels` gets for each skill band, and how. `fit_count(node)` is
/// how many of the zone's samples fit it. Gives the kinds picked, and the bands.
pub fn pick_kinds<'a>(
    nodes: &'a [Node],
    levels: [u32; 2],
    fit_count: &dyn Fn(&Node) -> usize,
) -> (Vec<&'a Node>, Vec<Band>) {
    let mut kinds: Vec<&Node> = Vec::new();
    let mut bands = Vec::new();
    for band in zone_bands(levels) {
        let from = band * BAND_SKILL;
        let skills = [from, from + BAND_SKILL - 1];
        let mut how = How::Fits;
        let mut picked: Vec<&Node> = band_kinds(nodes, band)
            .into_iter()
            .filter(|n| fit_count(n) > 0)
            .collect();
        if picked.is_empty() {
            picked = reaching(nodes, band)
                .into_iter()
                .filter(|n| fit_count(n) > 0)
                .collect();
            how = How::Nearby;
        }
        if picked.is_empty() {
            let wants: Vec<Want> = needed(nodes, band)
                .into_iter()
                .map(|n| Want {
                    id: n.id.clone(),
                    name: if n.name.is_empty() {
                        n.id.clone()
                    } else {
                        n.name.clone()
                    },
                    themes: n.themes.clone(),
                })
                .collect();
            let advice = Some(short_advice(skills, &wants));
            bands.push(Band {
                skills,
                kinds: Vec::new(),
                how: How::Short,
                wants,
                advice,
            });
            continue;
        }
        for n in &picked {
            if !kinds.iter().any(|k| k.id == n.id) {
                kinds.push(n);
            }
        }
        bands.push(Band {
            skills,
            kinds: picked.iter().map(|n| n.id.clone()).collect(),
            how,
            wants: Vec::new(),
            advice: None,
        });
    }
    (kinds, bands)
}

/// What to tell the author about a short band: the places that would give it something to gather.
pub fn short_advice(skills: [i64; 2], wants: &[Want]) -> String {
    let [from, to] = skills;
    if wants.is_empty() {
        return format!("skill {from}-{to}: the profession has no kind of node for it");
    }
    let mut themes: Vec<&str> = Vec::new();
    for t in wants.iter().flat_map(|w| &w.themes) {
        if !themes.contains(&t.as_str()) {
            themes.push(t);
        }
    }
    let places: Vec<&str> = themes
        .iter()
        .filter(|t| **t != "caves")
        .map(|t| place_words(t))
        .collect();
    let mut ways = Vec::new();
    if !places.is_empty() {
        ways.push(format!("add at least one place like {}", or_list(&places)));
    }
    if themes.contains(&"caves") {
        ways.push("place a point by hand in a cave".to_string());
    }
    let names: Vec<&str> = wants.iter().map(|w| w.name.as_str()).collect();
    format!(
        "skill {from}-{to}: nowhere in the zone suits {}; {}",
        or_list(&names),
        ways.join(", or ")
    )
}

fn place_words(theme: &str) -> &str {
    match theme {
        "riverbank" => "a riverbank",
        "shore" => "a shore",
        "roadside" => "a road",
        "graveyard" => "a graveyard",
        "ruins" => "ruins",
        "farmland" => "farmland",
        "trunk" => "trees",
        "hillfoot" => "the foot of a slope",
        other => other,
    }
}

fn or_list(list: &[&str]) -> String {
    match list {
        [] => String::new(),
        [one] => one.to_string(),
        [a, b] => format!("{a} or {b}"),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// Numbers from 0 up to 1, the same for the same seed (SplitMix64).
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed)
    }

    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }

    fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            let j = (self.unit() * (i + 1) as f64) as usize;
            list.swap(i, j.min(i));
        }
    }
}

/// What a fill is given: the profession, its nodes, the zone's levels and area, the spots across it,
/// the points there to keep, placed by hand, and how many points more than its target to give, the
/// best first, for those a later check turns away.
pub struct FillZone<'a> {
    pub profession: &'a str,
    pub nodes: &'a [Node],
    pub levels: [u32; 2],
    pub area: f64,
    pub samples: &'a [Sample],
    pub kept: &'a [[f64; 2]],
    pub spare: usize,
}

/// A point a fill places: where, and the kinds that spawn there.
#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    pub at: [f64; 2],
    /// The sample it's at.
    pub sample: usize,
    pub nodes: Vec<String>,
}

/// What a fill gives: its points, the nodes the zone keeps up, its bands, and how many points it
/// called for, besides those kept.
#[derive(Clone, Debug, PartialEq)]
pub struct FillPlan {
    pub points: Vec<Filled>,
    pub target: usize,
    pub bands: Vec<Band>,
    pub wanted: usize,
}

/// Fills a zone for a profession.
pub fn fill_zone(f: &FillZone<'_>, random: &mut Random) -> FillPlan {
    let target = target_for(f.profession, f.area);
    let fits: HashMap<&str, Vec<usize>> = f
        .nodes
        .iter()
        .map(|n| {
            let at: Vec<usize> = (0..f.samples.len())
                .filter(|&k| fits_themes(&n.themes, &f.samples[k]))
                .collect();
            (n.id.as_str(), at)
        })
        .collect();
    let (kinds, bands) = pick_kinds(f.nodes, f.levels, &|n| fits[n.id.as_str()].len());
    let need = (target * POINTS_PER_NODE).saturating_sub(f.kept.len());
    let wanted = if need == 0 { 0 } else { need + f.spare };
    if wanted == 0 || f.samples.is_empty() || kinds.is_empty() {
        return FillPlan {
            points: Vec::new(),
            target,
            bands,
            wanted: need,
        };
    }
    let spacing = (SPACING * (f.area / need as f64).sqrt()).floor().max(0.0);
    let mut taken = SpotGrid::new(spacing.max(1.0));
    for p in f.kept {
        taken.add(p[0], p[1]);
    }
    let mut points: Vec<usize> = Vec::new();
    let mut take = |k: usize, gap: f64, points: &mut Vec<usize>| {
        let s = &f.samples[k];
        if !taken.clear(s.x, s.z, gap) {
            return false;
        }
        taken.add(s.x, s.z);
        points.push(k);
        true
    };
    // A point for each kind first, the rarest first, so each gets its places.
    let mut rarest = kinds.clone();
    rarest.sort_by_key(|k| fits[k.id.as_str()].len());
    for k in &rarest {
        let mut own = fits[k.id.as_str()].clone();
        random.shuffle(&mut own);
        if !own.iter().any(|&s| take(s, spacing, &mut points)) {
            own.iter().any(|&s| take(s, 0.0, &mut points));
        }
    }
    // Then the rest, each spot weighted by how rare the kinds it fits are, closer as room runs out.
    let scarcity: Vec<f64> = kinds
        .iter()
        .map(|k| 1.0 / fits[k.id.as_str()].len().max(1) as f64)
        .collect();
    let mut weighted: Vec<(f64, usize)> = (0..f.samples.len())
        .filter_map(|k| {
            let w: f64 = kinds
                .iter()
                .zip(&scarcity)
                .filter(|(n, _)| fits_themes(&n.themes, &f.samples[k]))
                .map(|(_, s)| s)
                .sum();
            // A weighted order without repeats: random^(1/w), the biggest first.
            (w > 0.0).then(|| (random.unit().powf(1.0 / w), k))
        })
        .collect();
    weighted.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut gap = spacing;
    while points.len() < wanted && gap >= 1.0 {
        for &(_, k) in &weighted {
            if points.len() >= wanted {
                break;
            }
            take(k, gap, &mut points);
        }
        gap = (gap / 2.0).floor();
    }
    points.truncate(wanted);
    let round = |v: f64| (v * 10.0).round() / 10.0;
    FillPlan {
        points: points
            .into_iter()
            .map(|k| {
                let s = &f.samples[k];
                Filled {
                    at: [round(s.x), round(s.z)],
                    sample: k,
                    nodes: kinds
                        .iter()
                        .filter(|n| fits_themes(&n.themes, s))
                        .map(|n| n.id.clone())
                        .collect(),
                }
            })
            .collect(),
        target,
        bands,
        wanted: need,
    }
}

/// The kinds of node that suit a zone of `levels`, as the game server picks them for a point that
/// lists none: those of its levels, or else the nearest.
pub fn suiting(nodes: &[Node], [lo, hi]: [u32; 2]) -> Vec<&Node> {
    let (lo, hi) = (i64::from(lo), i64::from(hi));
    let own: Vec<&Node> = nodes.iter().filter(|n| n.level >= lo && n.level <= hi).collect();
    if !own.is_empty() {
        return own;
    }
    let gap = |n: &Node| (lo - n.level).max(n.level - hi).max(0);
    let best = nodes.iter().map(gap).min().unwrap_or(0);
    nodes.iter().filter(|n| gap(n) == best).collect()
}

/// Spots on a grid of `size` ft cells, to find the near ones fast.
struct SpotGrid {
    size: f64,
    cells: HashMap<(i64, i64), Vec<[f64; 2]>>,
}

impl SpotGrid {
    fn new(size: f64) -> SpotGrid {
        SpotGrid {
            size,
            cells: HashMap::new(),
        }
    }

    fn key(&self, x: f64, z: f64) -> (i64, i64) {
        ((x / self.size).floor() as i64, (z / self.size).floor() as i64)
    }

    fn add(&mut self, x: f64, z: f64) {
        let key = self.key(x, z);
        self.cells.entry(key).or_default().push([x, z]);
    }

    /// Whether no spot's within `gap` of (x, z), or with no gap, whether there's none there.
    fn clear(&self, x: f64, z: f64, gap: f64) -> bool {
        let (cx, cz) = self.key(x, z);
        if gap <= 0.0 {
            return !self
                .cells
                .get(&(cx, cz))
                .is_some_and(|c| c.iter().any(|s| s[0] == x && s[1] == z));
        }
        let r = (gap / self.size).ceil() as i64;
        for i in cx - r..=cx + r {
            for j in cz - r..=cz + r {
                for s in self.cells.get(&(i, j)).into_iter().flatten() {
                    if (s[0] - x).hypot(s[1] - z) < gap {
                        return false;
                    }
                }
            }
        }
        true
    }
}
