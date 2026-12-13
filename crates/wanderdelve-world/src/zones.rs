//! Zones (worlds/zones.go): each zone of a continent's sketch (layout.json) is its own closed
//! outline, and zones never overlap. A zone without levels of its own takes its hubs': the lowest
//! and highest of the hubs in its outline that have levels.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::areas::in_polygon;
use crate::source::Source;

/// A zone of a continent and the land it covers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Zone {
    pub id: String,
    /// Its name, or "Unnamed zone" till it has one.
    pub name: String,
    /// Its outline, [x, z] in continent feet.
    pub points: Vec<[f64; 2]>,
    /// Its lowest and highest levels, its own or its hubs', or none till either's set.
    pub levels: Option<[i64; 2]>,
    /// How many players its mobs are built for, 1 when it doesn't say, and whether they grow for
    /// a bigger group: defaults its mobs can override.
    pub group_size: i64,
    pub scales_to_group: bool,
}

impl Zone {
    pub fn holds(&self, x: f64, z: f64) -> bool {
        in_polygon(&self.points, [x, z])
    }
}

/// The zone a spot is in, of a continent's zones, by their outlines.
pub fn zone_at(zones: &[Zone], x: f64, z: f64) -> Option<&Zone> {
    zones.iter().find(|zone| zone.holds(x, z))
}

/// Each continent's zones, from its layout.json: those with an id and an outline.
pub(crate) fn read_zones(source: &Source, continents: &[String]) -> BTreeMap<String, Vec<Zone>> {
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct OwnZone {
        id: String,
        name: String,
        points: Vec<[f64; 2]>,
        levels: Option<[i64; 2]>,
        group_size: i64,
        scales_to_group: bool,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Hub {
        at: [f64; 2],
        levels: Option<[i64; 2]>,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Layout {
        zones: Vec<OwnZone>,
        hubs: Vec<Hub>,
    }
    let mut out = BTreeMap::new();
    for c in continents {
        let path = format!("{c}'s layout");
        let lists = source.land_lists(c, &[("zones", "zones"), ("hubs", "hubs")]);
        let layout = match serde_json::from_value::<Layout>(lists) {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!("worlds: skipping {path}: {e}");
                continue;
            }
        };
        let mut zones = Vec::new();
        for z in layout.zones {
            if z.id.is_empty() || z.points.len() < 3 {
                continue;
            }
            let mut levels = z.levels;
            if levels.is_none() {
                for hub in &layout.hubs {
                    let Some(h) = hub.levels.filter(|_| in_polygon(&z.points, hub.at)) else {
                        continue;
                    };
                    levels = Some(match levels {
                        None => h,
                        Some(l) => [l[0].min(h[0]), l[1].max(h[1])],
                    });
                }
            }
            zones.push(Zone {
                id: z.id,
                name: if z.name.is_empty() {
                    "Unnamed zone".into()
                } else {
                    z.name
                },
                points: z.points,
                levels,
                group_size: z.group_size.max(1),
                scales_to_group: z.scales_to_group,
            });
        }
        out.insert(c.clone(), zones);
    }
    out
}

/// A named place in a zone, the heart of one of its regions. Locations never overlap. Its outline
/// and its region's are areas in the continent's regions.json.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Location {
    pub id: String,
    pub name: String,
    pub points: Vec<[f64; 2]>,
    /// The land round it it stands for, or none before it's grown.
    pub region: Vec<[f64; 2]>,
}

/// The location a spot is in, of a continent's.
pub fn location_at(locations: &[Location], x: f64, z: f64) -> Option<&Location> {
    locations.iter().find(|l| in_polygon(&l.points, [x, z]))
}

/// Each continent's named locations, from its locations records, each with its outline and its
/// region's, leaving out any without a name or an outline.
pub(crate) fn read_locations(source: &Source, continents: &[String]) -> BTreeMap<String, Vec<Location>> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Own {
        id: String,
        name: String,
        points: Vec<[f64; 2]>,
        region: Vec<[f64; 2]>,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Layout {
        locations: Vec<Own>,
    }
    let mut out = BTreeMap::new();
    for c in continents {
        let lists = source.land_lists(c, &[("locations", "locations")]);
        let Ok(layout) = serde_json::from_value::<Layout>(lists) else {
            continue;
        };
        let list: Vec<Location> = layout
            .locations
            .into_iter()
            .filter(|l| !l.id.is_empty() && !l.name.is_empty() && l.points.len() >= 3)
            .map(|l| Location {
                id: l.id,
                name: l.name,
                points: l.points,
                region: l.region,
            })
            .collect();
        if !list.is_empty() {
            out.insert(c.clone(), list);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testworld::TestWorld;

    #[test]
    fn zones_take_their_hubs_levels_when_they_have_none() {
        let (_dir, files) = TestWorld::new("{}", &["main"])
            .land(
                "main",
                "zones",
                r#"[
                {"id": "zone0001", "name": "Glen", "points": [[0,0],[100,0],[100,100],[0,100]], "groupSize": 2},
                {"id": "zone0002", "points": [[100,0],[200,0],[200,100],[100,100]], "levels": [9, 12]},
                {"id": "zone0003", "points": [[0,0],[1,1]]}]"#,
            )
            .land(
                "main",
                "hubs",
                r#"[{"id": "hub1", "at": [10, 10], "levels": [3, 5]}, {"id": "hub2", "at": [50, 50], "levels": [1, 4]},
                {"id": "hub3", "at": [150, 50]}]"#,
            )
            .source();
        let zones = read_zones(&files, &["main".to_string()]);
        let main = &zones["main"];
        assert_eq!(main.len(), 2, "an outline needs three corners");
        assert_eq!(main[0].levels, Some([1, 5]));
        assert_eq!(main[0].group_size, 2);
        assert_eq!(main[1].name, "Unnamed zone");
        assert_eq!(main[1].levels, Some([9, 12]));
        assert_eq!(
            zone_at(main, 150.0, 50.0).map(|z| z.id.as_str()),
            Some("zone0002")
        );
        assert!(zone_at(main, 500.0, 50.0).is_none());
    }

    #[test]
    fn locations_hold_their_own_outlines_and_regions() {
        let (_dir, files) = TestWorld::new("{}", &["main"])
            .land(
                "main",
                "locations",
                r#"[
                {"id": "inn", "name": "Inn", "points": [[10,10],[20,10],[20,20]], "region": [[0,0],[50,0],[50,50]]},
                {"id": "mill", "points": [[60,60],[70,60],[70,70]]},
                {"id": "well", "name": "Well", "points": [[0,0],[1,1]]}]"#,
            )
            .source();
        let locations = read_locations(&files, &["main".to_string()]);
        let main = &locations["main"];
        assert_eq!(main.len(), 1, "a name and an outline of three corners");
        assert_eq!(main[0].region.len(), 3);
        assert_eq!(location_at(main, 18.0, 12.0).map(|l| l.id.as_str()), Some("inn"));
        assert!(
            location_at(main, 40.0, 5.0).is_none(),
            "in its region, not its outline"
        );
    }
}
