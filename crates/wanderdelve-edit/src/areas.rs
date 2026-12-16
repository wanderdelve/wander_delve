//! Areas: outlines on the ground that other things name by id, such as a quest objective's, its
//! marks on the map, and an innkeeper's rest area. They're the Land's regions records,
//! `{id, points, notes}`, and may overlap. Not the regions of locations, which are part of those.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::building::new_id;
use crate::slab_shapes::{area, crosses};

/// The Land records areas are.
pub const KIND: &str = "regions";

/// An area, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Area {
    pub id: String,
    /// Its corners, [x, z] ft.
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
    /// What it's for. The game never reads them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Anything else, as it is.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Area {
    /// What to call it where one's picked: what it's for, or else its id, with how far across it is.
    pub fn label(&self) -> String {
        let across = |i: usize| {
            let along = self.points.iter().map(|p| p[i]);
            along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
        };
        let notes = self.notes.as_deref().unwrap_or_default();
        let said = notes.lines().next().unwrap_or_default().trim();
        let name = match said.chars().count() {
            0 => format!("Area {}", self.id),
            n if n > 40 => format!("{}…", said.chars().take(39).collect::<String>()),
            _ => said.to_owned(),
        };
        if self.points.is_empty() {
            return name;
        }
        format!("{name} ({:.0} ft across)", across(0).max(across(1)))
    }
}

/// An outline to a tenth of a foot, as they're kept, or why it isn't one: 3 corners or more, at
/// most `most`, its edges not crossing.
pub(crate) fn outline(points: &[[f64; 2]], most: usize) -> Result<Vec<[f64; 2]>, String> {
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err("an outline's corners are X,Z in feet".into());
    }
    let kept: Vec<[f64; 2]> = points
        .iter()
        .map(|p| p.map(|v| (v * 10.0).round() / 10.0))
        .collect();
    if kept.len() < 3 || crosses(&kept) || area(&kept).abs() < 1.0 {
        return Err("it needs an outline: 3 corners or more, edges not crossing".into());
    }
    if kept.len() > most {
        return Err(format!("its outline has {most} corners at most"));
    }
    Ok(kept)
}

/// Adds to `found` each area `v` names, under the fields that name them.
fn named<'a>(v: &'a Value, found: &mut Vec<&'a str>) {
    match v {
        Value::Object(o) => {
            for (key, v) in o {
                match (key.as_str(), v) {
                    ("area" | "reach" | "restArea", Value::String(s)) => found.push(s),
                    ("mapAreas", Value::Array(list)) => found.extend(list.iter().filter_map(Value::as_str)),
                    _ => named(v, found),
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|v| named(v, found)),
        _ => {}
    }
}

impl Editing {
    /// The Land's areas, in id order.
    pub fn areas(&self) -> Vec<Area> {
        self.land_rows(KIND)
            .filter_map(|(id, r)| {
                let mut a: Area = serde_json::from_value(Value::Object(r.clone())).ok()?;
                a.id = id.to_string();
                Some(a)
            })
            .collect()
    }

    /// The area with id `id`.
    pub fn area(&self, id: &str) -> Result<Area, String> {
        let mut all = self.areas().into_iter();
        all.find(|a| a.id == id)
            .ok_or_else(|| format!("there's no area {id}"))
    }

    /// What in the package names each of the Land's areas, by the area's id: quests, placed
    /// units and spawn areas as `<kind>/<id>`, another Land's quests as `<land>/<kind>/<id>`, and
    /// factions that close one as `factions/<id>`.
    pub fn area_uses(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (land, l) in &self.package.lands {
            for kind in ["quests", "spawns", "spawn-areas"] {
                for (id, r) in l.records.of(kind) {
                    let record = Value::Object(r.clone());
                    let mut found = Vec::new();
                    named(&record, &mut found);
                    for name in found {
                        // One on another Land is <land>/<id>.
                        let (on, area) = name.split_once('/').unwrap_or((land, name));
                        if on == self.land {
                            let by = if *land == self.land {
                                format!("{kind}/{id}")
                            } else {
                                format!("{land}/{kind}/{id}")
                            };
                            uses.entry(area.to_string()).or_default().insert(by);
                        }
                    }
                }
            }
        }
        for (id, f) in self.package.records.of("factions") {
            for c in f.get("closes").and_then(Value::as_array).into_iter().flatten() {
                let s = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("");
                if s("continent") == self.land {
                    let by = uses.entry(s("area").to_string()).or_default();
                    by.insert(format!("factions/{id}"));
                }
            }
        }
        uses
    }

    /// Keeps `a` in place of the area with its id. Gives it as kept.
    pub fn put_area(&mut self, a: &Area) -> Result<Area, String> {
        let mut a = a.clone();
        a.points = outline(&a.points, usize::MAX)?;
        a.notes = a.notes.filter(|n| !n.trim().is_empty());
        let Ok(Value::Object(row)) = serde_json::to_value(&a) else {
            unreachable!("a record is an object")
        };
        self.put_row(KIND, &a.id, Some(row))?;
        Ok(a)
    }

    /// Draws an area round `points`. Gives it as drawn.
    pub fn add_area(&mut self, points: &[[f64; 2]], notes: Option<&str>) -> Result<Area, String> {
        let points = outline(points, usize::MAX)?;
        let mut taken: BTreeSet<String> = self.land_rows(KIND).map(|(id, _)| id.to_string()).collect();
        let [x, z] = points[0];
        self.put_area(&Area {
            id: new_id("area", [x, points.len() as f64, z], &mut taken),
            points,
            notes: notes.map(str::to_string),
            rest: Map::new(),
        })
    }

    /// Takes area `id` away. One something names stays unless `anyway`.
    pub fn remove_area(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        self.area(id)?;
        if !anyway && let Some(by) = self.area_uses().get(id) {
            let by: Vec<&str> = by.iter().map(String::as_str).collect();
            return Err(format!("area {id} is named by {}", by.join(", ")));
        }
        self.put_row(KIND, id, None)
    }
}

#[cfg(test)]
#[path = "areas_tests.rs"]
mod tests;
