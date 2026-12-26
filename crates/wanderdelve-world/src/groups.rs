//! A dungeon's groups and patrols, the stage after its floor plans: where each fight will be, how
//! hard it is and what kind it is, before any unit is placed. A group is an aggro radius standing in
//! a mass, with a difficulty, tags and a note. A patrol is a group with a path, and crosses masses.
//! Each is a record of the dungeon's own, kept as `groups`. Play never shows them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The records a dungeon's groups and patrols are.
pub const GROUPS: &str = "groups";
/// A group's aggro radius, ft, unless it's given.
pub const RADIUS_FT: f64 = 40.0;
/// A patrol crossing more masses than this is named a wide patrol, not by its ends.
pub const WIDE_PAST: usize = 3;
/// The roles a group's tags can name, as creatures' role tags do.
pub const ROLES: [&str; 4] = ["melee", "caster", "archer", "healer"];
/// The kinds of fight a group's tags can name.
pub const FIGHTS: [&str; 8] = [
    "solo",
    "large",
    "tough",
    "varied",
    "swarm",
    "dangerous",
    "healing",
    "mixed",
];
/// The tag that lets a group hold units of any family or role.
pub const MIXED: &str = "mixed";

/// How hard a group is for one player at the dungeon's level.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    /// A breather.
    Easy,
    /// Most packs.
    #[default]
    Normal,
    /// Needs cooldowns or care.
    Hard,
    /// Likely to kill a careless player.
    Deadly,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::Deadly,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
            Difficulty::Deadly => "deadly",
        }
    }

    pub fn named(name: &str) -> Result<Difficulty, String> {
        let name = name.trim();
        Difficulty::ALL
            .into_iter()
            .find(|d| d.name() == name)
            .ok_or_else(|| format!("a difficulty is easy, normal, hard or deadly, not {name:?}"))
    }
}

/// A group, or with a path a patrol.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Whether its name was given, rather than made from its masses.
    #[serde(default, skip_serializing_if = "is_false")]
    pub named: bool,
    /// The masses it stands in: a group's one, or every mass a patrol's path crosses, in the
    /// order it crosses them.
    #[serde(default)]
    pub masses: Vec<String>,
    /// Where it stands, [x, y, z] in feet: a group's middle, or where a patrol starts.
    pub at: [f64; 3],
    /// How near it a player draws it, ft.
    pub radius: f64,
    #[serde(default)]
    pub difficulty: Difficulty,
    /// Roles, families and kinds of fight.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Where a patrol walks to from `at`, in order, and back; empty for a group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Group {
    /// Whether it walks a path.
    pub fn is_patrol(&self) -> bool {
        !self.path.is_empty()
    }

    /// Every point it stands at or walks to: `at`, then its path.
    pub fn points(&self) -> Vec<[f64; 3]> {
        std::iter::once(self.at)
            .chain(self.path.iter().copied())
            .collect()
    }

    /// Why it can't be, if it can't: it needs a name, numbers for its place and path, and a radius
    /// over 0.
    pub fn refusal(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("A group needs a name.".into());
        }
        if !self.points().iter().flatten().all(|n| n.is_finite()) {
            return Some("A group's place and path are numbers.".into());
        }
        if !(self.radius.is_finite() && self.radius > 0.0) {
            return Some("A group's aggro radius is over 0 ft.".into());
        }
        None
    }
}

/// The name a group in masses named `masses` gets before its number: a group's mass's name, a
/// patrol's two end masses' names joined, or one's alone where it ends where it starts, or "Wide
/// patrol" past WIDE_PAST masses.
pub fn name_stem(patrol: bool, masses: &[&str]) -> String {
    match (patrol, masses) {
        (_, []) if patrol => "Patrol".into(),
        (_, []) => "Group".into(),
        (false, [first, ..]) => first.to_string(),
        (true, all) if all.len() > WIDE_PAST => "Wide patrol".into(),
        (true, [only]) => format!("{only} patrol"),
        (true, [first, .., last]) if first == last => format!("{first} patrol"),
        (true, [first, .., last]) => {
            let last = last.to_lowercase();
            format!("{first}-{last} patrol")
        }
    }
}
