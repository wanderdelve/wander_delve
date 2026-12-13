//! Zones, as the old browser editor's Zones tool drew them (`create/zoneTool.js`,
//! `v2/zonePieces.js`, `v2/zoneSizes.js`): the Land's zones records, each its own closed outline,
//! never overlapping another. One drawn or reshaped over its neighbours is cut back to where they
//! end, and its points snap onto theirs. A zone holds its name, levels (or its hubs'), group size,
//! and labels for what lies beyond stretches of its edge; a stretch along a neighbour names it by
//! itself. Drawing or changing one grows its locations' regions again (`locations.rs`). Its size is judged against the guidance in docs/zones.md. Changing an outline moves
//! nothing: hubs, camps, dungeons, locations, NPCs and spawn areas left outside every zone stay
//! where they are, for the window to mark red.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::building::{Identified, new_id};
use crate::outlines::{Outline, along_others, area_of, clip_outline, inside, overlapping, snap_outline};

/// The Land records zones are.
pub const KIND: &str = "zones";

/// What lies beyond a stretch of a zone's edge.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Beyond {
    /// Where it starts on the edge, [x, z] ft.
    pub from: [f64; 2],
    /// Where it ends, going round the way the outline's points run.
    pub to: [f64; 2],
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The lowest level of what's beyond.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A zone, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Its outline's corners, [x, z] ft.
    pub points: Outline,
    /// Its lowest and highest levels, or None for its hubs'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<[u32; 2]>,
    /// How many players its mobs are built for, or None for 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beyond: Vec<Beyond>,
    /// Its theme, score, notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Identified for Zone {
    fn id(&self) -> &str {
        &self.id
    }
}

/// What changes about a zone. `points` is clipped and snapped as a new outline is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZoneChange {
    pub name: Option<String>,
    pub points: Option<Outline>,
    /// Some(None) takes its own levels away, so it takes its hubs'.
    pub levels: Option<Option<[u32; 2]>>,
    pub group_size: Option<Option<u32>>,
    pub beyond: Option<Vec<Beyond>>,
}

/// Something that ought to be in a zone and isn't: its kind of record, id and where it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stray {
    pub kind: String,
    pub id: String,
    pub at: [f64; 2],
}

/// A zone, made or changed, with what's no longer in it that was.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ZoneDone {
    pub zone: Zone,
    /// The outline was cut in two by its neighbours, and only the largest part kept.
    pub cut: bool,
    pub left_out: Vec<Stray>,
}

/// A stretch of a zone's edge along a neighbour.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Neighbour {
    pub zone: String,
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// The whole edge runs along it.
    pub whole: bool,
}

/// One number of a zone's guidance, and whether it's outside the range for its size.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measure {
    pub label: &'static str,
    pub value: Option<f64>,
    pub unit: &'static str,
    /// The range for its size, where there's one.
    pub range: Option<[f64; 2]>,
    pub outside: bool,
}

/// How a zone compares with the guidance for its size.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Guidance {
    /// passage, small, medium, large or enormous.
    pub word: &'static str,
    /// As its label shows it, such as "large, 3.4 sq mi".
    pub text: String,
    pub numbers: Vec<Measure>,
}

/// Size words, each for land under so many acres.
const WORDS: [(&str, f64); 5] = [
    ("passage", 400.0),
    ("small", 800.0),
    ("medium", 1250.0),
    ("large", 2400.0),
    ("enormous", f64::INFINITY),
];
const SQFT_PER_ACRE: f64 = 43_560.0;
const ACRES_PER_SQ_MI: f64 = 640.0;

/// The ranges for a size word: land, walkable acres, hubs, widest hub gap ft, camps.
fn ranges(word: &str) -> [Option<[f64; 2]>; 5] {
    match word {
        "passage" => [None, Some([100.0, 200.0]), None, None, None],
        "small" => [
            Some([580.0, 720.0]),
            Some([390.0, 480.0]),
            Some([2.0, 4.0]),
            Some([800.0, 2600.0]),
            Some([45.0, 80.0]),
        ],
        "medium" => [
            Some([960.0, 1060.0]),
            Some([580.0, 720.0]),
            Some([3.0, 4.0]),
            Some([1000.0, 2000.0]),
            Some([65.0, 95.0]),
        ],
        "large" => [
            Some([1440.0, 2200.0]),
            Some([960.0, 2200.0]),
            Some([4.0, 6.0]),
            Some([1800.0, 2700.0]),
            Some([100.0, 135.0]),
        ],
        _ => [None; 5],
    }
}

/// A zone's size as its label shows it, from its land in acres: "enormous, 3.4 sq mi".
pub fn size_text(acres: f64) -> String {
    let word = WORDS.iter().find(|(_, under)| acres < *under).expect("a word").0;
    let miles = acres / ACRES_PER_SQ_MI;
    if miles < 10.0 {
        format!("{word}, {:.1} sq mi", (miles * 10.0).round() / 10.0)
    } else {
        format!("{word}, {} sq mi", miles.round())
    }
}

/// The widest gap between spots: the longest any has to go to the nearest other, or None with
/// fewer than two.
fn widest_gap(spots: &[[f64; 2]]) -> Option<f64> {
    (spots.len() >= 2).then(|| {
        spots
            .iter()
            .enumerate()
            .map(|(i, a)| {
                spots
                    .iter()
                    .enumerate()
                    .filter(|&(j, _)| j != i)
                    .map(|(_, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(0.0, f64::max)
    })
}

/// The kinds of record kept in a zone, and how each says where it is.
const MEMBERS: [&str; 6] = ["hubs", "camps", "dungeons", "locations", "spawn-areas", "spawns"];

/// Where a record of a kind in MEMBERS is: its `at`, or the middle of its outline's corners. Only
/// NPCs count of the placed units.
fn spot_of(kind: &str, r: &Map<String, Value>) -> Option<[f64; 2]> {
    if kind == "spawns" && r.get("npc").is_none() {
        return None;
    }
    if let Some(at) = r.get("at").and_then(Value::as_array) {
        let x = at.first()?.as_f64()?;
        let z = at.get(if at.len() >= 3 { 2 } else { 1 })?.as_f64()?;
        return Some([x, z]);
    }
    let points: Vec<[f64; 2]> = r
        .get("points")?
        .as_array()?
        .iter()
        .filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]))
        .collect();
    (!points.is_empty()).then(|| {
        let n = points.len() as f64;
        [
            points.iter().map(|p| p[0]).sum::<f64>() / n,
            points.iter().map(|p| p[1]).sum::<f64>() / n,
        ]
    })
}

impl Editing {
    /// The Land's zones, in id order.
    pub fn zones(&self) -> Vec<Zone> {
        self.package.lands[&self.land]
            .records
            .of(KIND)
            .filter_map(|(id, r)| {
                let mut z: Zone = serde_json::from_value(Value::Object(r.clone())).ok()?;
                z.id = id.to_string();
                Some(z)
            })
            .collect()
    }

    /// The zone with id `id`.
    pub fn zone(&self, id: &str) -> Result<Zone, String> {
        self.zones()
            .into_iter()
            .find(|z| z.id == id)
            .ok_or_else(|| format!("there's no zone {id}"))
    }

    /// The outline `points` fitted among the zones but `except`: snapped onto theirs, then cut back
    /// to where they end. Refused under three corners, or where they cover it or it'd close round one.
    fn fit_zone(&self, points: &[[f64; 2]], except: Option<&str>) -> Result<(Outline, bool), String> {
        if points.len() < 3 || points.iter().flatten().any(|v| !v.is_finite()) {
            return Err("a zone's outline needs three corners or more, [x, z] each".into());
        }
        let others: Vec<Outline> = self
            .zones()
            .into_iter()
            .filter(|z| Some(z.id.as_str()) != except && z.points.len() >= 3)
            .map(|z| z.points)
            .collect();
        let snapped = snap_outline(points, &others);
        let (fitted, cut) = clip_outline(&snapped, &others, "zone")?;
        if fitted.len() < 3 || area_of(&fitted) < 1.0 {
            return Err("the zones next to it cover it all".into());
        }
        Ok((fitted, cut))
    }

    /// What of the Land's hubs, camps, dungeons, locations, NPCs and spawn areas is in no zone.
    /// None while the Land has no zones.
    pub fn strays(&self) -> Vec<Stray> {
        let zones = self.zones();
        if zones.is_empty() {
            return Vec::new();
        }
        let records = &self.package.lands[&self.land].records;
        MEMBERS
            .iter()
            .flat_map(|kind| {
                records.of(kind).filter_map(|(id, r)| {
                    let at = spot_of(kind, r)?;
                    (!zones.iter().any(|z| inside(&z.points, at))).then(|| Stray {
                        kind: kind.to_string(),
                        id: id.to_string(),
                        at,
                    })
                })
            })
            .collect()
    }

    /// Keeps `zone`, and gives what was inside `was` and is now in no zone.
    fn zone_done(&mut self, zone: Zone, cut: bool, was: &[[f64; 2]]) -> Result<ZoneDone, String> {
        self.put_rows(KIND, std::slice::from_ref(&zone), &[])?;
        self.grow_regions(std::slice::from_ref(&zone.id))?;
        let left_out = self.left_out(&[was.to_vec()]);
        Ok(ZoneDone { zone, cut, left_out })
    }

    /// What's in no zone and was inside one of the outlines `was`.
    fn left_out(&self, was: &[Outline]) -> Vec<Stray> {
        self.strays()
            .into_iter()
            .filter(|s| was.iter().any(|w| w.len() >= 3 && inside(w, s.at)))
            .collect()
    }

    /// Draws a zone named `name` round `points`, fitted among the zones there. Gives it as drawn.
    pub fn add_zone(&mut self, name: &str, points: &[[f64; 2]]) -> Result<ZoneDone, String> {
        let (points, cut) = self.fit_zone(points, None)?;
        let mut taken: BTreeSet<String> = self.zones().into_iter().map(|z| z.id).collect();
        let n = points.len() as f64;
        let middle = [
            points.iter().map(|p| p[0]).sum::<f64>() / n,
            0.0,
            points.iter().map(|p| p[1]).sum::<f64>() / n,
        ];
        let zone = Zone {
            id: new_id(name, middle, &mut taken),
            name: name.trim().to_string(),
            points,
            levels: None,
            group_size: None,
            beyond: Vec::new(),
            rest: Map::new(),
        };
        self.zone_done(zone, cut, &[])
    }

    /// Changes zone `id`. A new outline's fitted among the other zones. Gives it as changed, with
    /// what the change left outside every zone.
    pub fn change_zone(&mut self, id: &str, change: &ZoneChange) -> Result<ZoneDone, String> {
        let mut zone = self.zone(id)?;
        let was = zone.points.clone();
        let mut cut = false;
        if let Some(points) = &change.points {
            (zone.points, cut) = self.fit_zone(points, Some(id))?;
        }
        if let Some(name) = &change.name {
            zone.name = name.trim().to_string();
        }
        if let Some(levels) = change.levels {
            if let Some([low, high]) = levels
                && (low < 1 || high < low)
            {
                return Err("a zone's levels are the lowest, 1 or more, then the highest".into());
            }
            zone.levels = levels;
        }
        if let Some(size) = change.group_size {
            if size == Some(0) {
                return Err("a zone's group size is 1 or more".into());
            }
            zone.group_size = size;
        }
        if let Some(beyond) = &change.beyond {
            zone.beyond.clone_from(beyond);
        }
        self.zone_done(zone, cut, &was)
    }

    /// Takes away the zones with ids `ids`. Gives what that left outside every zone.
    pub fn remove_zones(&mut self, ids: &[String]) -> Result<Vec<Stray>, String> {
        if ids.is_empty() {
            return Err("pick a zone".into());
        }
        let gone: Vec<Zone> = ids.iter().map(|id| self.zone(id)).collect::<Result<_, _>>()?;
        self.put_rows(KIND, &[], &gone)?;
        self.grow_regions(&[])?;
        let was: Vec<Outline> = gone.into_iter().map(|z| z.points).collect();
        Ok(self.left_out(&was))
    }

    /// The stretches of zone `id`'s edge that run along its neighbours.
    pub fn zone_neighbours(&self, id: &str) -> Result<Vec<Neighbour>, String> {
        let zone = self.zone(id)?;
        let others: Vec<Zone> = self.zones().into_iter().filter(|z| z.id != id).collect();
        let outlines: Vec<Outline> = others.iter().map(|z| z.points.clone()).collect();
        Ok(along_others(&zone.points, &outlines)
            .into_iter()
            .map(|a| Neighbour {
                zone: others[a.other].id.clone(),
                from: a.from,
                to: a.to,
                whole: a.whole,
            })
            .collect())
    }

    /// Which zone, if any, the outline `points` overlaps, but `except`.
    pub fn zone_overlapping(&self, points: &[[f64; 2]], except: Option<&str>) -> Option<String> {
        let others: Vec<Zone> = self
            .zones()
            .into_iter()
            .filter(|z| Some(z.id.as_str()) != except)
            .collect();
        let outlines: Vec<Outline> = others.iter().map(|z| z.points.clone()).collect();
        overlapping(points, &outlines).map(|k| others[k].id.clone())
    }

    /// How zone `id` compares with the guidance for its size: its land, walkable land guessed at
    /// two thirds, its hubs, the widest gap between them, its camps and its dungeons.
    pub fn zone_guidance(&self, id: &str) -> Result<Guidance, String> {
        let zone = self.zone(id)?;
        let acres = area_of(&zone.points) / SQFT_PER_ACRE;
        let word = WORDS.iter().find(|(_, under)| acres < *under).expect("a word").0;
        let records = &self.package.lands[&self.land].records;
        let spots = |kind: &str| -> Vec<[f64; 2]> {
            records
                .of(kind)
                .filter_map(|(_, r)| spot_of(kind, r))
                .filter(|&at| inside(&zone.points, at))
                .collect()
        };
        let (hubs, camps, dungeons) = (spots("hubs"), spots("camps"), spots("dungeons"));
        let [land, walkable, hub_range, gap_range, camp_range] = ranges(word);
        let entry = |label, value: Option<f64>, unit, range: Option<[f64; 2]>| Measure {
            label,
            value,
            unit,
            outside: matches!((value, range), (Some(v), Some([lo, hi])) if v < lo || v > hi),
            range,
        };
        Ok(Guidance {
            word,
            text: size_text(acres),
            numbers: vec![
                entry("land", Some(acres.round()), "acres", land),
                entry(
                    "walkable, estimated",
                    Some((acres * 2.0 / 3.0).round()),
                    "acres",
                    walkable,
                ),
                entry("hubs", Some(hubs.len() as f64), "", hub_range),
                entry(
                    "widest hub gap",
                    widest_gap(&hubs).map(f64::round),
                    "ft",
                    gap_range,
                ),
                entry("camps", Some(camps.len() as f64), "", camp_range),
                entry("dungeons", Some(dungeons.len() as f64), "", None),
            ],
        })
    }
}
