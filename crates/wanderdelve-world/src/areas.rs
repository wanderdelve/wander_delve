//! Areas (worlds/areas.go): polygons on a continent that other things point at by id, from each
//! continent's regions.json, and the names of its zones, from its layout.json.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::files::Files;

/// A polygon on a continent: [x, z] corners in continent feet. Areas can overlap.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Area {
    pub id: String,
    pub points: Vec<[f64; 2]>,
}

impl Area {
    /// Whether a spot is inside the area.
    pub fn holds(&self, x: f64, z: f64) -> bool {
        in_polygon(&self.points, [x, z])
    }
}

/// Whether a point is inside a polygon, by the even-odd rule.
pub fn in_polygon(points: &[[f64; 2]], at: [f64; 2]) -> bool {
    let mut inside = false;
    let n = points.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (points[i], points[j]);
        if (a[1] > at[1]) != (b[1] > at[1]) && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Each continent's areas, from places/continents/<c>/regions.json, leaving out areas without an
/// id or three corners. A continent without one has none.
pub(crate) fn read_areas(files: &Files, continents: &[String]) -> BTreeMap<String, Vec<Area>> {
    #[derive(Deserialize)]
    struct Regions {
        #[serde(default)]
        areas: Vec<Area>,
    }
    let mut out = BTreeMap::new();
    for c in continents {
        let path = format!("places/continents/{c}/regions.json");
        match files.json::<Regions>(&path) {
            Ok(None) => {}
            Ok(Some(r)) => {
                let kept: Vec<Area> = r
                    .areas
                    .into_iter()
                    .filter(|a| {
                        let whole = !a.id.is_empty() && a.points.len() >= 3;
                        if !whole {
                            tracing::warn!("worlds: {path}: skipping an area without an id or three corners");
                        }
                        whole
                    })
                    .collect();
                out.insert(c.clone(), kept);
            }
            Err(e) => tracing::warn!("worlds: skipping {path}: {e}"),
        }
    }
    out
}

/// The names of a continent's zones, from its layout.json, by id.
pub(crate) fn read_zone_names(files: &Files, continent: &str) -> BTreeMap<String, String> {
    #[derive(Deserialize)]
    struct Zone {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
    }
    #[derive(Deserialize)]
    struct Layout {
        #[serde(default)]
        zones: Vec<Zone>,
    }
    let path = format!("places/continents/{continent}/layout.json");
    match files.json::<Layout>(&path) {
        Ok(Some(l)) => l.zones.into_iter().map(|z| (z.id, z.name)).collect(),
        Ok(None) => BTreeMap::new(),
        Err(e) => {
            tracing::warn!("worlds: skipping {path}: {e}");
            BTreeMap::new()
        }
    }
}
