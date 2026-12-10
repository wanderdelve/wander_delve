//! Gathering, stations and pools (worlds/gathering.go, stations.go, pools.go). Each continent's
//! gathering.json lists the points its gathering nodes spawn at, and how many of each
//! profession's nodes each zone keeps up at once. A point belongs to one profession that gathers
//! from nodes, and lists the kinds of node that can spawn there, or none for any of that
//! profession's that suit the zone's levels. Stations are placed objects recipes are made near,
//! by their tags, and pools are placed pool nodes, such as a school of fish, a line is cast into.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::professions::{Node, Profession};
use crate::source::Source;

/// How many points a zone has for each of its nodes up at once, by default: a node gathered
/// comes back at another free point.
pub const POINTS_PER_NODE: usize = 4;

/// How near a station's edge a recipe that needs it is made.
pub const STATION_FT: f64 = 30.0;

/// How near a pool's edge a cast has to land to fish it.
pub const POOL_FT: f64 = 12.0;

/// The tag that makes a placed object a mailbox, where you read and send mail.
pub const MAILBOX_TAG: &str = "mailbox";

/// A spot a gathering node can spawn at.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GatherPoint {
    pub id: String,
    pub profession: String,
    pub at: [f64; 2],
    /// The height it stands at, in a cave or on a slab; on the ground without one.
    pub y: Option<f64>,
    /// The kinds of node that spawn there, by id; any that suit the zone without.
    pub nodes: Vec<String>,
}

/// How many of a profession's nodes a zone keeps up at once.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GatherTarget {
    pub zone: String,
    pub profession: String,
    pub count: i64,
}

/// A continent's gathering.json.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Gathering {
    pub points: Vec<GatherPoint>,
    pub targets: Vec<GatherTarget>,
}

impl Gathering {
    /// How many of a profession's nodes a zone, by id ("" outside every zone), keeps up at once,
    /// with `points` of its points for them: the target the file sets, or a POINTS_PER_NODE'th of
    /// the points, at least 1; never more than the points.
    pub fn target(&self, zone: &str, profession: &str, points: usize) -> usize {
        if points == 0 {
            return 0;
        }
        if let Some(t) = self
            .targets
            .iter()
            .find(|t| !zone.is_empty() && t.zone == zone && t.profession == profession)
        {
            return (t.count.max(0) as usize).min(points);
        }
        (points / POINTS_PER_NODE).max(1)
    }
}

/// Each continent's gathering.json, leaving out points that aren't whole or whose profession the
/// world hasn't got or doesn't gather from nodes, and node kinds it hasn't got.
pub(crate) fn read_gathering(
    source: &Source,
    continents: &[String],
    professions: &BTreeMap<String, Profession>,
) -> BTreeMap<String, Gathering> {
    let mut out = BTreeMap::new();
    for c in continents {
        let path = format!("{c}'s gathering");
        let lists = source.land_lists(
            c,
            &[("points", "gathering-points"), ("targets", "gathering-targets")],
        );
        let file = match serde_json::from_value::<Gathering>(lists) {
            Ok(g) => g,
            Err(e) => {
                tracing::warn!("worlds: skipping {path}: {e}");
                continue;
            }
        };
        let mut g = Gathering {
            targets: file.targets,
            ..Gathering::default()
        };
        let mut seen = std::collections::BTreeSet::new();
        for mut pt in file.points {
            let pr = professions.get(&pt.profession).filter(|p| p.gathers_from("node"));
            let Some(pr) = pr.filter(|_| !pt.id.is_empty() && !seen.contains(&pt.id)) else {
                tracing::warn!(
                    "worlds: {path}: skipping point {:?}, of {:?}",
                    pt.id,
                    pt.profession
                );
                continue;
            };
            seen.insert(pt.id.clone());
            pt.nodes.retain(|id| pr.nodes.iter().any(|n| &n.id == id));
            g.points.push(pt);
        }
        out.insert(c.clone(), g);
    }
    out
}

impl Profession {
    /// The kinds of node a point can spawn in a zone of `levels` (none outside every zone, or for
    /// one without levels): those it lists, or else the profession's that suit the levels, or
    /// else those nearest them.
    pub fn nodes_for(&self, pt: &GatherPoint, levels: Option<[i64; 2]>) -> Vec<&Node> {
        let listed: Vec<&Node> = self.nodes.iter().filter(|n| pt.nodes.contains(&n.id)).collect();
        if !listed.is_empty() || self.nodes.is_empty() {
            return listed;
        }
        let Some(l) = levels else {
            return self.nodes.iter().collect();
        };
        let gap = |n: &Node| 0.max(l[0] - n.level).max(n.level - l[1]);
        let best = self.nodes.iter().map(gap).min().unwrap_or(0);
        self.nodes.iter().filter(|n| gap(n) == best).collect()
    }
}

/// A placed object some recipe is made at: the tags recipes need that it has, where it stands,
/// and how far its edge is from its middle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Station {
    pub tags: Vec<String>,
    pub x: f64,
    pub z: f64,
    pub edge: f64,
}

/// Whether a station with a tag stands within STATION_FT of (x, z).
pub fn station_near(stations: &[Station], tag: &str, x: f64, z: f64) -> bool {
    stations
        .iter()
        .any(|s| s.tags.iter().any(|t| t == tag) && (s.x - x).hypot(s.z - z) - s.edge <= STATION_FT)
}

/// A placed pool node: its profession and node, where it stands, and how far its edge is from its
/// middle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pool {
    pub profession: String,
    pub node: String,
    pub x: f64,
    pub z: f64,
    pub edge: f64,
}

/// The pool of a profession a cast landing at (x, z) fishes, of a continent's pools.
pub fn pool_at<'a>(pools: &'a [Pool], profession: &str, x: f64, z: f64) -> Option<&'a Pool> {
    pools
        .iter()
        .find(|p| p.profession == profession && (p.x - x).hypot(p.z - z) - p.edge <= POOL_FT)
}

/// The station tags each built-in object has, by its id (builtin-tags.json).
pub fn builtin_tags() -> &'static BTreeMap<String, Vec<String>> {
    static TAGS: std::sync::LazyLock<BTreeMap<String, Vec<String>>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../data/stock/builtin-tags.json"))
            .expect("builtin-tags.json")
    });
    &TAGS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, level: i64) -> Node {
        Node {
            id: id.into(),
            level,
            ..Node::default()
        }
    }

    #[test]
    fn a_point_spawns_its_own_nodes_or_those_that_suit_its_zone() {
        let pr = Profession {
            nodes: vec![node("copper", 1), node("tin", 10), node("iron", 25)],
            ..Profession::default()
        };
        let ids = |v: Vec<&Node>| v.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let listed = GatherPoint {
            nodes: vec!["iron".into()],
            ..GatherPoint::default()
        };
        assert_eq!(ids(pr.nodes_for(&listed, Some([1, 5]))), ["iron"]);
        let any = GatherPoint::default();
        assert_eq!(ids(pr.nodes_for(&any, None)), ["copper", "tin", "iron"]);
        assert_eq!(ids(pr.nodes_for(&any, Some([8, 12]))), ["tin"]);
        assert_eq!(ids(pr.nodes_for(&any, Some([40, 50]))), ["iron"], "the nearest");
    }

    #[test]
    fn a_zone_keeps_its_target_or_a_share_of_its_points() {
        let g = Gathering {
            targets: vec![GatherTarget {
                zone: "zone0001".into(),
                profession: "mining".into(),
                count: 9,
            }],
            ..Gathering::default()
        };
        assert_eq!(g.target("zone0001", "mining", 5), 5, "never more than the points");
        assert_eq!(g.target("zone0001", "herbalism", 9), 2);
        assert_eq!(g.target("", "mining", 3), 1);
        assert_eq!(g.target("", "mining", 0), 0);
    }

    #[test]
    fn stations_and_pools_count_from_their_edges() {
        let stations = [Station {
            tags: vec!["anvil".into()],
            x: 0.0,
            z: 0.0,
            edge: 5.0,
        }];
        assert!(station_near(&stations, "anvil", 34.0, 0.0));
        assert!(!station_near(&stations, "anvil", 36.0, 0.0));
        assert!(!station_near(&stations, "forge", 1.0, 0.0));
        let pools = [Pool {
            profession: "fishing".into(),
            node: "school".into(),
            x: 0.0,
            z: 0.0,
            edge: 3.0,
        }];
        assert!(pool_at(&pools, "fishing", 15.0, 0.0).is_some());
        assert!(pool_at(&pools, "fishing", 16.0, 0.0).is_none());
        assert_eq!(builtin_tags()["bfarm004"], ["cart", "hay"]);
    }
}
