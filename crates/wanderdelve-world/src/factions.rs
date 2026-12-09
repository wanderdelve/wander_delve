//! Reputation factions (worlds/factions.go): groups a character earns standing with, from
//! factions.json. A character's standing with one is a count of points, 0 at the bottom of
//! Neutral, and which standing that is follows from the points.

use serde::{Deserialize, Deserializer};

use crate::files::Files;

/// The world's file of factions, a list.
pub const FACTIONS_PATH: &str = "factions.json";

/// One step of how a faction sees a character, from Hated to Exalted, each from its `from`
/// points on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standing {
    pub id: &'static str,
    pub name: &'static str,
    pub from: i64,
}

/// The steps, lowest first. Each is wider than the one below it, and Exalted's 1000 points are
/// only the cap.
pub const STANDINGS: [Standing; 8] = [
    Standing {
        id: "hated",
        name: "Hated",
        from: -42000,
    },
    Standing {
        id: "hostile",
        name: "Hostile",
        from: -6000,
    },
    Standing {
        id: "unfriendly",
        name: "Unfriendly",
        from: -3000,
    },
    Standing {
        id: "neutral",
        name: "Neutral",
        from: 0,
    },
    Standing {
        id: "friendly",
        name: "Friendly",
        from: 3000,
    },
    Standing {
        id: "honored",
        name: "Honored",
        from: 9000,
    },
    Standing {
        id: "revered",
        name: "Revered",
        from: 21000,
    },
    Standing {
        id: "exalted",
        name: "Exalted",
        from: 42000,
    },
];

/// As low and high as a character's points with a faction go.
pub const MIN_POINTS: i64 = -42000;
pub const MAX_POINTS: i64 = 42999;

/// The index in STANDINGS of the standing `points` are in.
pub fn standing_at(points: i64) -> usize {
    STANDINGS.iter().rposition(|s| points >= s.from).unwrap_or(0)
}

/// The index in STANDINGS of the standing with that id, or None.
pub fn standing_index(id: &str) -> Option<usize> {
    STANDINGS.iter().position(|s| s.id == id)
}

/// Points kept between MIN_POINTS and MAX_POINTS.
pub fn clamp_points(points: i64) -> i64 {
    points.clamp(MIN_POINTS, MAX_POINTS)
}

/// A group a character earns standing with.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Faction {
    pub id: String,
    pub name: String,
    pub text: String,
    /// The heading it's under in the reputation panel, or "".
    pub group: String,
    /// The points a character starts with: the bottom of the standing it names, or a count, 0
    /// (Neutral) when it says neither.
    #[serde(deserialize_with = "start_points")]
    pub start: i64,
    /// One that can't be set at war: its NPCs can only be fought by those Hostile or worse.
    pub peaceful: bool,
    /// The factions that share in what's gained with this one.
    pub links: Vec<FactionLink>,
    /// Areas it keeps characters out of, under a standing.
    pub closes: Vec<ClosedArea>,
}

/// An area of a continent's regions.json that characters under `below`'s standing with a
/// faction can't go into.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ClosedArea {
    pub continent: String,
    pub area: String,
    pub below: String,
}

/// A faction that gets `share` of each gain with another, below 0 for a rival that loses by it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FactionLink {
    pub faction: String,
    pub share: f64,
}

fn start_points<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(id) => standing_index(&id)
            .map(|i| STANDINGS[i].from)
            .ok_or_else(|| serde::de::Error::custom(format!("there's no standing {id:?}"))),
        serde_json::Value::Number(n) => Ok(clamp_points(n.as_f64().unwrap_or(0.0) as i64)),
        serde_json::Value::Null => Ok(0),
        _ => Err(serde::de::Error::custom(
            "a start is a standing or a count of points",
        )),
    }
}

fn faction_id(id: &str) -> bool {
    id.len() == 8 && id.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// factions.json's factions in order, leaving out what it can't read. A world with no file has
/// none.
pub(crate) fn read_factions(files: &Files) -> Vec<Faction> {
    let raws = match files.json::<Vec<serde_json::Value>>(FACTIONS_PATH) {
        Ok(Some(raws)) => raws,
        Ok(None) => return Vec::new(),
        Err(e) => {
            tracing::warn!("worlds: skipping {FACTIONS_PATH}: {e}");
            return Vec::new();
        }
    };
    let mut out: Vec<Faction> = Vec::new();
    for raw in raws {
        match serde_json::from_value::<Faction>(raw) {
            Ok(f) if faction_id(&f.id) && !f.name.is_empty() && !out.iter().any(|o| o.id == f.id) => {
                out.push(f)
            }
            Ok(f) => tracing::warn!(
                "worlds: skipping faction {:?} in {FACTIONS_PATH}: it needs a new id and a name",
                f.id
            ),
            Err(e) => tracing::warn!("worlds: skipping a faction in {FACTIONS_PATH}: {e}"),
        }
    }
    out
}
