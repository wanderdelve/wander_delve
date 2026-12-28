//! Linkstones: glowing spheres you travel between, each in a holder. They're kept as records of their
//! own on the Land or in the dungeon they stand in.

use serde::Deserialize;

use crate::dungeons::{Color, Pattern, Place, records_everywhere};
use crate::source::Source;

/// The kind of records a Land's and a dungeon's Linkstones are.
pub const LINKSTONES: &str = "linkstones";

/// The color of a stone that doesn't say: violet, which no portal has unless it says.
pub const USUAL_COLOR: Color = Color([150, 84, 255]);

/// How far over a stone's foot its middle is, and how big it is, in feet.
pub const MIDDLE_FT: f64 = 3.9;
pub const RADIUS_FT: f64 = 1.25;

/// What a Linkstone stands or hangs in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holder {
    #[default]
    StonePlinth,
    IronClaws,
    GraspingRoots,
    BrassRings,
    StandingStone,
    Chains,
}

impl Holder {
    /// Every holder and its name.
    pub const ALL: [(Holder, &str); 6] = [
        (Holder::StonePlinth, "stone-plinth"),
        (Holder::IronClaws, "iron-claws"),
        (Holder::GraspingRoots, "grasping-roots"),
        (Holder::BrassRings, "brass-rings"),
        (Holder::StandingStone, "standing-stone"),
        (Holder::Chains, "chains"),
    ];

    /// The object kind it's drawn and walked into as, one built into the game. No package's slug has
    /// a space, so none is ever a package's.
    pub fn kind(self) -> &'static str {
        match self {
            Holder::StonePlinth => "linkstone holder:stone-plinth",
            Holder::IronClaws => "linkstone holder:iron-claws",
            Holder::GraspingRoots => "linkstone holder:grasping-roots",
            Holder::BrassRings => "linkstone holder:brass-rings",
            Holder::StandingStone => "linkstone holder:standing-stone",
            Holder::Chains => "linkstone holder:chains",
        }
    }

    /// The holder that's object kind `kind`, if one is.
    pub fn of_kind(kind: &str) -> Option<Holder> {
        let mut all = Holder::ALL.into_iter();
        all.find(|(h, _)| h.kind() == kind).map(|(h, _)| h)
    }

    /// Its object definition (`schema/object.schema.json`), with its solid and the stone's. It's
    /// built at four times its size, so its tubes' points, which go by tenths of a foot, are fine
    /// enough to fit the stone.
    pub fn definition(self) -> &'static str {
        match self {
            Holder::StonePlinth => include_str!("holders/plinth.json"),
            Holder::IronClaws => include_str!("holders/claws.json"),
            Holder::GraspingRoots => include_str!("holders/roots.json"),
            Holder::BrassRings => include_str!("holders/brass.json"),
            Holder::StandingStone => include_str!("holders/standing.json"),
            Holder::Chains => include_str!("holders/chains.json"),
        }
    }
}

/// A length of the chain that runs from the top of a `Holder::Chains` up to the ceiling, an object kind
/// built into the game as the holders are, and how long it is and how far over the stone's foot it
/// starts, in feet.
pub const CHAIN: &str = "linkstone holder:chain";
pub const CHAIN_FT: f64 = 1.4;
pub const CHAIN_FROM_FT: f64 = 8.5;

/// The object kinds built into the game: the holders, and their chain.
pub fn built_in_kinds() -> impl Iterator<Item = &'static str> {
    Holder::ALL.into_iter().map(|(h, _)| h.kind()).chain([CHAIN])
}

/// The object definition of kind `kind`, if it's built into the game.
pub fn built_in(kind: &str) -> Option<&'static str> {
    match kind {
        CHAIN => Some(include_str!("holders/chain.json")),
        _ => Holder::of_kind(kind).map(Holder::definition),
    }
}

/// Which way the fog runs over a stone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    #[default]
    Up,
    Down,
}

impl Flow {
    /// Each way and its name.
    pub const ALL: [(Flow, &str); 2] = [(Flow::Up, "up"), (Flow::Down, "down")];
}

/// A Linkstone, as it's kept where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Linkstone {
    pub place: Place,
    /// The package that holds it.
    pub slug: String,
    pub id: String,
    /// What other stones connect to it by, as the World names things.
    pub name: String,
    /// What those choosing where to go see it called, or None for its place's name.
    pub title: Option<String>,
    /// Where its foot is, `[x, y, z]` in feet, and which way it faces, in radians.
    pub at: [f64; 3],
    pub yaw: f64,
    /// The way those who arrive at it face, in radians, or None for the way they did before.
    pub arrive: Option<f64>,
    pub holder: Holder,
    pub pattern: Pattern,
    pub color: Color,
    pub flow: Flow,
    /// The names of the stones it says it's connected to. Either of two saying so joins both.
    pub links: Vec<String>,
    /// Whether it's a slot, for the World to join to another package's stone: one with nothing
    /// joined is unlit and goes nowhere.
    pub open: bool,
    /// Whether it's open and connected to nothing, no stone or portal end, so it's unlit and can't
    /// be used.
    pub dormant: bool,
}

/// A `linkstones` record.
#[derive(Deserialize)]
struct Kept {
    name: String,
    title: Option<String>,
    at: [f64; 3],
    #[serde(default)]
    yaw: f64,
    arrive: Option<f64>,
    #[serde(default)]
    holder: Holder,
    #[serde(default)]
    pattern: Pattern,
    color: Option<Color>,
    #[serde(default)]
    flow: Flow,
    #[serde(default)]
    links: Vec<String>,
    #[serde(default)]
    open: bool,
}

/// Every Linkstone in the World, on its Lands and then in its dungeons, connected as the World's
/// joins say too. One that doesn't read is left out, with a warning.
pub fn linkstones(source: &Source) -> Vec<Linkstone> {
    let mut all = crate::joins::join_stones(source, kept_linkstones(source));
    let to_portals = crate::joins::stone_portals(source);
    let to_portal = |s: &Linkstone| to_portals.iter().any(|j| j.stone == s.name);
    let dormant: Vec<bool> = all
        .iter()
        .map(|s| s.open && !all.iter().any(|o| s.connects_to(o)) && !to_portal(s))
        .collect();
    for (s, dormant) in all.iter_mut().zip(dormant) {
        s.dormant = dormant;
    }
    all
}

/// Every Linkstone in the World, as its package keeps it, without the World's joins.
pub fn kept_linkstones(source: &Source) -> Vec<Linkstone> {
    let kept = records_everywhere::<Kept>(source, LINKSTONES).into_iter();
    kept.map(|(place, slug, id, kept)| Linkstone {
        name: source.as_seen(&slug, &kept.name),
        links: kept.links.iter().map(|n| source.as_seen(&slug, n)).collect(),
        place,
        slug,
        id,
        at: kept.at,
        yaw: kept.yaw,
        title: kept.title.filter(|t| !t.trim().is_empty()),
        arrive: kept.arrive,
        holder: kept.holder,
        pattern: kept.pattern,
        color: kept.color.unwrap_or(USUAL_COLOR),
        flow: kept.flow,
        open: kept.open,
        dormant: false,
    })
    .collect()
}

impl Linkstone {
    /// Whether you can go between this and `other`: either of them says so.
    pub fn connects_to(&self, other: &Linkstone) -> bool {
        self.name != other.name && (self.links.contains(&other.name) || other.links.contains(&self.name))
    }

    /// Where one standing at `at` by `from`, facing `yaw`, comes out by this, and the way it faces: as it
    /// stood by that, and turned with its place round the stone if this says which way to face.
    pub fn arrival(&self, from: &Linkstone, at: [f64; 3], yaw: f64) -> ([f64; 3], f64) {
        let facing = self.arrive.unwrap_or(yaw);
        let (sin, cos) = (facing - yaw).sin_cos();
        let (x, z) = (at[0] - from.at[0], at[2] - from.at[2]);
        let [sx, sy, sz] = self.at;
        ([sx + x * cos + z * sin, sy, sz + z * cos - x * sin], facing)
    }

    /// Where one put by it stands, with it in front, and the way it faces: the way those who arrive do,
    /// or toward its face.
    pub fn beside(&self) -> ([f64; 3], f64) {
        const BY_FT: f64 = 4.0;
        let facing = self.arrive.unwrap_or(self.yaw + std::f64::consts::PI);
        let [x, y, z] = self.at;
        ([x - BY_FT * facing.sin(), y, z - BY_FT * facing.cos()], facing)
    }

    /// Where the middle of its sphere is.
    pub fn middle(&self) -> [f64; 3] {
        [self.at[0], self.at[1] + MIDDLE_FT, self.at[2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linkstones_are_read_from_lands_and_dungeons_with_what_they_leave_out_filled_in() {
        use wanderdelve_source::testing::{DUNGEON, dungeon_world};
        let mut package = dungeon_world();
        let mut put = |land: bool, id: &str, record: serde_json::Value| {
            let key = if land { "main" } else { DUNGEON };
            let records = &mut package.lands.get_mut(key).unwrap().records;
            let record = record.as_object().unwrap().clone();
            records.insert(LINKSTONES, id, record).unwrap();
        };
        put(
            true,
            "a",
            serde_json::json!({"id": "a", "name": "town", "at": [10.0, 10.0, 20.0]}),
        );
        put(true, "b", serde_json::json!({"id": "b", "name": "nowhere"}));
        put(
            false,
            "c",
            serde_json::json!({"id": "c", "name": "cellar", "at": [110.0, 10.0, 110.0], "yaw": 1.5,
                "title": "The Deeps", "arrive": 0.5,
                "holder": "iron-claws", "pattern": "ink-veins", "color": "#102030", "flow": "down",
                "links": ["town"]}),
        );
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let found = linkstones(&source);
        assert_eq!(found.len(), 2, "the one with no place is left out");
        // In order of Land: the cellar comes before main.
        let (cellar, town) = (&found[0], &found[1]);
        assert_eq!(town.place, Place::Land("main".into()));
        assert_eq!(
            (town.holder, town.pattern),
            (Holder::StonePlinth, Pattern::DeepWell)
        );
        assert_eq!((town.color, town.flow), (USUAL_COLOR, Flow::Up));
        assert_eq!(town.middle(), [10.0, 13.9, 20.0]);
        assert!(town.links.is_empty());
        assert_eq!((&town.title, town.arrive), (&None, None));
        assert_eq!(
            (cellar.title.as_deref(), cellar.arrive),
            (Some("The Deeps"), Some(0.5))
        );
        assert!(matches!(cellar.place, Place::Dungeon(_)));
        assert_eq!(
            (cellar.holder, cellar.pattern),
            (Holder::IronClaws, Pattern::InkVeins)
        );
        assert_eq!((cellar.color, cellar.flow), (Color([16, 32, 48]), Flow::Down));
        assert_eq!(
            (cellar.yaw, cellar.links.as_slice()),
            (1.5, &["town".to_string()][..])
        );
    }

    #[test]
    fn each_holder_is_a_kind_of_its_own_that_no_package_can_have() {
        for (holder, name) in Holder::ALL {
            assert_eq!(Holder::of_kind(holder.kind()), Some(holder));
            assert!(holder.kind().ends_with(name));
            let slug = wanderdelve_source::names::package_of(holder.kind()).unwrap();
            assert!(!wanderdelve_source::manifest::is_slug(slug), "{slug}");
        }
        assert!(built_in_kinds().all(|k| built_in(k).is_some()));
        assert_eq!(built_in("stock-objects:barrel"), None);
        assert_eq!(Holder::of_kind("stock-objects:barrel"), None);
    }
}
