//! The dungeons a World has: its own instanced Lands and those of the packages it needs. A dungeon
//! is played in copies made per party.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::creatures::{Placed, read_placed};
use crate::source::{INSTANCED, Source};

/// A dungeon, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Dungeon {
    /// Its id as the World names it, another package's `<slug>:<id>`.
    pub id: String,
    pub name: String,
    /// The levels it's for, lowest and highest.
    pub levels: [i64; 2],
    /// The sizes it comes in, each the most characters in one copy of that size, smallest first.
    pub sizes: Vec<i64>,
    /// How far you see in it, in feet, where it's less than your own setting.
    pub sight_ft: Option<f64>,
    /// What's seen over it and round it.
    pub sky: DungeonSky,
    /// Whether a player can reset their copy of it, to have a fresh one the next time they go in.
    pub resettable: bool,
    /// How long its mobs stay dead, in seconds, where a mob's placing doesn't say.
    pub respawn: f64,
    /// The ways in and out of it.
    pub ways: Vec<Way>,
    /// The mobs and NPCs placed in it, each one's continent the dungeon's id.
    pub placed: Vec<Placed>,
    /// An instanced Land's boundary, which nothing gets past, if it has one.
    pub boundary: Option<crate::boundary::Boundary>,
    /// An instanced Land's switches, which each copy keeps.
    pub switches: Vec<crate::switches::Switch>,
    /// The light and fog over it where no zone, biome or place says.
    pub atmosphere: Option<crate::atmospheres::Atmosphere>,
}

/// A way into a dungeon and out of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    /// Walked through, each end bringing you out at the other.
    Portal {
        /// The name its two ends share.
        id: String,
        /// Its end in the dungeon.
        inside: End,
        /// Its end in the world.
        world: WorldEnd,
        /// The pattern its light moves in.
        pattern: Pattern,
        /// Its light's color, or None for its dungeon's usual one.
        color: Option<Color>,
    },
}

/// The pattern a portal's light moves in, by its name in kebab case.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pattern {
    WellingFog,
    OpeningClouds,
    PoolRings,
    SlowBreath,
    DrawnThreads,
    #[default]
    DeepWell,
    RisingMotes,
    InkVeins,
}

impl Pattern {
    /// Every pattern and its name.
    pub const ALL: [(Pattern, &str); 8] = [
        (Pattern::WellingFog, "welling-fog"),
        (Pattern::OpeningClouds, "opening-clouds"),
        (Pattern::PoolRings, "pool-rings"),
        (Pattern::SlowBreath, "slow-breath"),
        (Pattern::DrawnThreads, "drawn-threads"),
        (Pattern::DeepWell, "deep-well"),
        (Pattern::RisingMotes, "rising-motes"),
        (Pattern::InkVeins, "ink-veins"),
    ];
}

/// A color, red, green and blue, written `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Color(pub [u8; 3]);

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(text: String) -> Result<Color, String> {
        let digits = text
            .strip_prefix('#')
            .filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()));
        let number = digits.and_then(|d| u32::from_str_radix(d, 16).ok());
        let [_, r, g, b] = number
            .ok_or_else(|| format!("{text} isn't a color such as #1aada8"))?
            .to_be_bytes();
        Ok(Color([r, g, b]))
    }
}

impl Dungeon {
    /// The usual color of its portals, by its largest size: teal for one player, blue for up to 5
    /// and red for more.
    pub fn color(&self) -> Color {
        usual_color(self.players())
    }

    /// The most characters in one copy of it, in its largest size.
    pub fn players(&self) -> i64 {
        self.sizes.last().copied().unwrap_or(1)
    }

    /// The size a copy for a party of `party` is: the smallest that holds it, or the largest where
    /// none does.
    pub fn size_for(&self, party: i64) -> i64 {
        let fits = self.sizes.iter().copied().find(|&n| n >= party);
        fits.unwrap_or_else(|| self.players())
    }

    /// Its smallest size.
    pub fn smallest(&self) -> i64 {
        self.sizes.first().copied().unwrap_or(1)
    }

    /// Its units in a copy of size `size`: those of that size, and of none where it's its
    /// smallest.
    pub fn placed_in(&self, size: i64) -> Vec<Placed> {
        let smallest = self.smallest();
        self.placed
            .iter()
            .filter(|p| p.size == size || p.size == 0 && size == smallest)
            .cloned()
            .collect()
    }
}

/// The usual color of the portals of a dungeon for `players`.
pub fn usual_color(players: i64) -> Color {
    Color(match players {
        ..=1 => [26, 173, 168],
        2..=5 => [84, 125, 255],
        _ => [235, 41, 36],
    })
}

impl Way {
    pub fn id(&self) -> &str {
        match self {
            Way::Portal { id, .. } => id,
        }
    }
}

/// An end of a portal, an upright opening: where the middle of its foot is, `[x, y, z]` in feet,
/// the way you face coming out of it, in radians, and its size, in feet.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct End {
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default = "usual_width")]
    pub width: f64,
    #[serde(default = "usual_height")]
    pub height: f64,
}

fn usual_width() -> f64 {
    8.0
}

fn usual_height() -> f64 {
    10.0
}

/// How far in front of a portal you come out of it, in feet: clear of it, so you don't go
/// straight back.
pub const CLEAR_FT: f64 = 4.0;

/// How near a portal your middle comes as you go into it, in feet.
const INTO_FT: f64 = 1.0;

/// How near its surface a step coming up to a portal has to end to go into it, in feet: past
/// where walking into it stops you.
const TOUCH_FT: f64 = 0.25;

/// How far under a portal's foot or over its top you can be and still go through it, in feet, as
/// where the ground slopes or you jump.
const OVER_FT: f64 = 3.0;

impl End {
    /// An end at `at` facing `yaw`, of the usual size.
    pub fn new(at: [f64; 3], yaw: f64) -> End {
        End {
            at,
            yaw,
            width: usual_width(),
            height: usual_height(),
        }
    }

    /// Where you stand as you come out of it.
    pub fn clear(&self) -> [f64; 3] {
        let [x, y, z] = self.at;
        [x + CLEAR_FT * self.yaw.sin(), y, z + CLEAR_FT * self.yaw.cos()]
    }

    /// Where a step from `from` to `to` stops when it goes into this: at its surface, as far along
    /// it as the step went, so no one runs through it. None for a step that doesn't.
    pub fn stops(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
        if !self.goes_in(from, to) {
            return None;
        }
        // A little short, so the next step is from the same side of it too.
        const SHORT_FT: f64 = 0.05;
        let face = self.face_of(from);
        let (sin, cos) = self.yaw.sin_cos();
        let ahead = face * ((to[0] - self.at[0]) * sin + (to[2] - self.at[2]) * cos);
        let back = face * (INTO_FT + SHORT_FT - ahead);
        Some([to[0] + back * sin, to[1], to[2] + back * cos])
    }

    /// Whether a step to `to`, from in front of or behind it at `from`, comes up to its surface or
    /// goes into it, or stays at its surface: walking into it stops you there.
    pub fn touches(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let face = self.face_of(from);
        let (sin, cos) = self.yaw.sin_cos();
        let ahead = |p: [f64; 3]| face * ((p[0] - self.at[0]) * sin + (p[2] - self.at[2]) * cos) - INTO_FT;
        let (was, is) = (ahead(from), ahead(to));
        if was <= 0.0 {
            return false; // from within it
        }
        if is <= 0.0 {
            return self.goes_in(from, to);
        }
        let side = (to[0] - self.at[0]) * cos - (to[2] - self.at[2]) * sin;
        let up = to[1] - self.at[1];
        is <= TOUCH_FT && side.abs() <= self.width / 2.0 && (-OVER_FT..=self.height + OVER_FT).contains(&up)
    }

    /// Whether a step from `from` to `to`, the feet's places, goes into it, from its front or its
    /// back: it looks the same from both.
    pub fn goes_in(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let face = self.face_of(from);
        let (sin, cos) = self.yaw.sin_cos();
        // How far out from it on `from`'s side, and how far to its side.
        let place = |p: [f64; 3]| {
            let (x, z) = (p[0] - self.at[0], p[2] - self.at[2]);
            (face * (x * sin + z * cos) - INTO_FT, x * cos - z * sin)
        };
        let ((was, side), (is, to_side)) = (place(from), place(to));
        if was <= 0.0 || is > 0.0 {
            return false;
        }
        let along = was / (was - is);
        let side = side + (to_side - side) * along;
        let up = from[1] + (to[1] - from[1]) * along - self.at[1];
        side.abs() <= self.width / 2.0 && (-OVER_FT..=self.height + OVER_FT).contains(&up)
    }

    /// Which side of it `p` is on: 1 in front, -1 behind.
    fn face_of(&self, p: [f64; 3]) -> f64 {
        let (sin, cos) = self.yaw.sin_cos();
        if (p[0] - self.at[0]) * sin + (p[2] - self.at[2]) * cos < 0.0 {
            -1.0
        } else {
            1.0
        }
    }
}

/// A portal's end in the world, on a continent.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldEnd {
    pub land: String,
    pub end: End,
}

/// What's seen over a dungeon and round it: a kind of sky at a time of day, over scenery that
/// fades into it, or the dark. A plain sky in the afternoon over a plain unless its instanced
/// settings say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
pub struct DungeonSky {
    #[serde(default)]
    pub kind: SkyKind,
    #[serde(default)]
    pub time: SkyTime,
    #[serde(default)]
    pub scenery: Scenery,
}

/// What's seen round a dungeon under its sky, out to where it fades into it. None of it is walked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(from = "String", into = "&'static str")]
pub enum Scenery {
    /// Flat ground.
    #[default]
    Plain,
    /// Bare peaks rising round it.
    Mountains,
    /// Peaks with pines up their lower slopes.
    PineMountains,
    /// Hills under thick forest.
    DeepForest,
    /// A little island in the sea.
    TinyIsland,
    /// A rock adrift in space.
    SpaceRock,
}

impl Scenery {
    /// The sceneries, in order, and what a dungeon's file calls each.
    pub const ALL: [(Scenery, &str); 6] = [
        (Scenery::Plain, "plain"),
        (Scenery::Mountains, "mountains"),
        (Scenery::PineMountains, "pine-mountains"),
        (Scenery::DeepForest, "deep-forest"),
        (Scenery::TinyIsland, "tiny-island"),
        (Scenery::SpaceRock, "space-rock"),
    ];

    /// What a dungeon's file calls it.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("plain", |(_, n)| n)
    }
}

impl From<Scenery> for &'static str {
    fn from(s: Scenery) -> &'static str {
        s.name()
    }
}

impl From<String> for Scenery {
    fn from(name: String) -> Scenery {
        Self::ALL
            .iter()
            .find(|(_, n)| *n == name)
            .map_or_else(Scenery::default, |(k, _)| *k)
    }
}

/// A kind of sky over a dungeon. One this game doesn't know of, a newer one's, is a normal one, and
/// so is `plain`, as older packages call it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(from = "String", into = "&'static str")]
pub enum SkyKind {
    /// A Land's sky, over a plain fading into it.
    #[default]
    Normal,
    /// The same, all cloud: grey, with no sun to be seen and no hard light.
    Overcast,
    /// Nothing: the dark, past its structures.
    Black,
}

/// The time of day over a dungeon: one of a few, or the World's own as it runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(from = "String", into = "&'static str")]
pub enum SkyTime {
    World,
    Dawn,
    Morning,
    Noon,
    #[default]
    Afternoon,
    Dusk,
    Midnight,
}

impl SkyKind {
    /// The kinds, in order, and what a dungeon's file calls each.
    pub const ALL: [(SkyKind, &str); 3] = [
        (SkyKind::Normal, "normal"),
        (SkyKind::Overcast, "overcast"),
        (SkyKind::Black, "black"),
    ];

    /// What a dungeon's file calls it.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("normal", |(_, n)| n)
    }
}

impl From<SkyKind> for &'static str {
    fn from(k: SkyKind) -> &'static str {
        k.name()
    }
}

impl From<String> for SkyKind {
    fn from(name: String) -> SkyKind {
        Self::ALL
            .iter()
            .find(|(_, n)| *n == name)
            .map_or_else(SkyKind::default, |(k, _)| *k)
    }
}

impl SkyTime {
    /// The times, in order, and what a dungeon's file calls each.
    pub const ALL: [(SkyTime, &str); 7] = [
        (SkyTime::World, "world"),
        (SkyTime::Dawn, "dawn"),
        (SkyTime::Morning, "morning"),
        (SkyTime::Noon, "noon"),
        (SkyTime::Afternoon, "afternoon"),
        (SkyTime::Dusk, "dusk"),
        (SkyTime::Midnight, "midnight"),
    ];

    /// What a dungeon's file calls it.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(t, _)| *t == self)
            .map_or("afternoon", |(_, n)| n)
    }
}

impl From<SkyTime> for &'static str {
    fn from(t: SkyTime) -> &'static str {
        t.name()
    }
}

impl From<String> for SkyTime {
    fn from(name: String) -> SkyTime {
        Self::ALL
            .iter()
            .find(|(_, n)| *n == name)
            .map_or_else(SkyTime::default, |(t, _)| *t)
    }
}

/// An instanced Land's `instanced` settings in its `land.json`, which takes its name from the
/// Land's.
#[derive(Deserialize)]
struct Kept {
    #[serde(default)]
    name: String,
    levels: [i64; 2],
    sizes: Vec<i64>,
    sight: Option<f64>,
    #[serde(default)]
    sky: DungeonSky,
    #[serde(default = "resettable")]
    resettable: bool,
    #[serde(default = "respawn")]
    respawn: f64,
    #[serde(default)]
    boundary: Vec<[f64; 2]>,
    atmosphere: Option<crate::atmospheres::Atmosphere>,
}

/// Reads a dungeon's settings, or says why they don't read.
fn read_kept(settings: serde_json::Map<String, serde_json::Value>) -> Result<Kept, serde_json::Error> {
    serde_json::from_value(settings.into())
}

/// Why an instanced Land's `instanced` settings, `settings`, don't read, if they don't.
pub fn instanced_problem(settings: &serde_json::Value) -> Option<String> {
    let settings = settings.as_object()?.clone();
    match read_kept(settings) {
        Err(e) => Some(e.to_string()),
        Ok(kept) => kept.atmosphere.and_then(|a| a.problem()),
    }
}

/// A dungeon's copies can be reset unless it says.
fn resettable() -> bool {
    true
}

/// How long a dungeon's mobs stay dead unless it says, in seconds: about four times the run a
/// competent group makes without wiping, so only a lot of wipes brings them back.
pub const RESPAWN: f64 = 2.0 * 3600.0;

fn respawn() -> f64 {
    RESPAWN
}

/// The kind of records a Land's and a dungeon's portals are, each one end.
pub const PORTALS: &str = "portals";

/// Where an end of a portal stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// On a continent.
    Land(String),
    /// In a dungeon, an instanced Land, by its continent's key.
    Dungeon(String),
}

impl Place {
    /// Where what's on the World's Land `continent` stands: in a dungeon where it's instanced.
    pub fn of_land(source: &Source, continent: &str) -> Place {
        match source.land(continent).is_some_and(|l| l.instanced()) {
            true => Place::Dungeon(continent.to_string()),
            false => Place::Land(continent.to_string()),
        }
    }
}

/// An end of a portal, as it's kept where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct PortalEnd {
    pub place: Place,
    /// The package that holds it.
    pub slug: String,
    pub id: String,
    /// The name it shares with the end it's joined to, as the World names things.
    pub name: String,
    pub end: End,
    pub pattern: Option<Pattern>,
    pub color: Option<Color>,
    /// Whether it's a slot, for the World to join to another package's end: one with nothing
    /// joined is drawn but goes nowhere.
    pub open: bool,
}

/// A `portals` record.
#[derive(Deserialize)]
struct KeptEnd {
    name: String,
    #[serde(flatten)]
    end: End,
    pattern: Option<Pattern>,
    color: Option<Color>,
    #[serde(default)]
    open: bool,
}

/// Every end of a portal in the World, on its Lands and then in its dungeons, named as the World's
/// joins join them. One that doesn't read is left out, with a warning.
pub fn portal_ends(source: &Source) -> Vec<PortalEnd> {
    let stones = crate::linkstones::kept_linkstones(source);
    crate::joins::join_ends(source, kept_portal_ends(source), &stones)
}

/// Every end of a portal in the World, as its package keeps it, without the World's joins.
pub fn kept_portal_ends(source: &Source) -> Vec<PortalEnd> {
    let ends = records_everywhere::<KeptEnd>(source, PORTALS).into_iter();
    ends.map(|(place, slug, id, kept)| PortalEnd {
        name: source.as_seen(&slug, &kept.name),
        place,
        slug,
        id,
        end: kept.end,
        pattern: kept.pattern,
        color: kept.color,
        open: kept.open,
    })
    .collect()
}

/// The records of kind `kind` on the World's Lands and then in its dungeons, each with where it is
/// (an instanced Land's in it as a dungeon),
/// the package that holds it and its id. One that doesn't read is left out, with a warning.
pub(crate) fn records_everywhere<T: serde::de::DeserializeOwned>(
    source: &Source,
    kind: &str,
) -> Vec<(Place, String, String, T)> {
    let lands = source.lands.iter().map(|l| {
        let place = Place::of_land(source, &l.continent);
        (place, &l.slug, source.land_records(&l.continent, kind))
    });
    let mut out = Vec::new();
    for (place, slug, records) in lands {
        for (id, record) in records {
            match serde_json::from_value(record) {
                Ok(kept) => out.push((place.clone(), slug.clone(), id, kept)),
                Err(e) => tracing::warn!("worlds: skipping {kind} {id} in {place:?}: {e}"),
            }
        }
    }
    out
}

/// The ends in `ends` by the name they share.
pub fn by_name(ends: &[PortalEnd]) -> BTreeMap<&str, Vec<&PortalEnd>> {
    let mut out: BTreeMap<&str, Vec<&PortalEnd>> = BTreeMap::new();
    for end in ends {
        out.entry(&end.name).or_default().push(end);
    }
    out
}

/// The open ends of portals with nothing joined to them, neither another end nor a stone: slots the
/// World hasn't filled.
pub fn dormant_ends(source: &Source) -> Vec<PortalEnd> {
    let ends = portal_ends(source);
    let shared = by_name(&ends);
    let to_stones = crate::joins::stone_portals(source);
    let to_stone = |e: &PortalEnd| to_stones.iter().any(|j| j.end.name == e.name);
    let alone = |e: &&PortalEnd| e.open && shared[e.name.as_str()].len() == 1 && !to_stone(e);
    ends.iter().filter(alone).cloned().collect()
}

impl PortalEnd {
    /// Whether it stands in the place `key`, a continent or a copy of a dungeon.
    pub fn is_in(&self, key: &str) -> bool {
        match &self.place {
            Place::Land(land) => land == key,
            Place::Dungeon(id) => key.split_once(COPY_MARK).is_some_and(|(d, _)| d == id),
        }
    }
}

/// The portal two ends make, and the dungeon it goes into: one end has to be on a Land and the other
/// in a dungeon. An end without a pattern or color of its own takes the other's.
fn joined(ends: &[&PortalEnd]) -> Option<(String, Way)> {
    let [a, b] = ends else { return None };
    let (out, land, inside, dungeon) = match (&a.place, &b.place) {
        (Place::Land(land), Place::Dungeon(dungeon)) => (a, land, b, dungeon),
        (Place::Dungeon(dungeon), Place::Land(land)) => (b, land, a, dungeon),
        _ => return None,
    };
    let way = Way::Portal {
        id: out.name.clone(),
        inside: inside.end,
        world: WorldEnd {
            land: land.clone(),
            end: out.end,
        },
        pattern: out.pattern.or(inside.pattern).unwrap_or_default(),
        color: out.color.or(inside.color),
    };
    Some((dungeon.clone(), way))
}

/// Between a dungeon's id and its copy's number in the key of a copy of it, which the game gives
/// where it gives a continent's. No id has one.
pub const COPY_MARK: char = '~';

/// The place a key means: a copy's dungeon, or the continent itself.
pub fn place_of(key: &str) -> &str {
    key.split_once(COPY_MARK).map_or(key, |(dungeon, _)| dungeon)
}

/// The key a placed object's reading or finding is kept by, the same in every copy of a dungeon.
pub fn object_key(continent: &str, object: &str) -> String {
    format!("object:{}:{object}", place_of(continent))
}

/// The key of dungeon `id`'s copy for trying it out. The game's own copies are numbered from 1.
pub fn test_copy(id: &str) -> String {
    format!("{id}{COPY_MARK}0")
}

/// The World's dungeons, by id, without who stands in them: its instanced Lands. One that doesn't
/// read is left out, with a warning. Its ways are the portals joined to it.
pub fn dungeons_in(source: &Source) -> BTreeMap<String, Dungeon> {
    let mut out = BTreeMap::new();
    let lands = source.lands.iter().filter(|l| l.instanced()).map(|l| {
        let mut settings = l.settings[INSTANCED].as_object().cloned().unwrap_or_default();
        if let Some(name) = l.settings.get("name") {
            settings.insert("name".into(), name.clone());
        }
        (&l.continent, settings)
    });
    for (id, settings) in lands {
        let kept = match read_kept(settings) {
            Ok(kept) => kept,
            Err(e) => {
                tracing::warn!("worlds: skipping dungeon {id}: {e}");
                continue;
            }
        };
        out.insert(
            id.clone(),
            Dungeon {
                id: id.clone(),
                name: kept.name,
                levels: [
                    kept.levels[0].min(kept.levels[1]),
                    kept.levels[0].max(kept.levels[1]),
                ],
                sizes: {
                    let mut sizes = kept.sizes;
                    sizes.sort_unstable();
                    sizes.dedup();
                    sizes
                },
                sight_ft: kept.sight,
                sky: kept.sky,
                resettable: kept.resettable,
                respawn: kept.respawn,
                ways: Vec::new(),
                placed: Vec::new(),
                boundary: crate::boundary::Boundary::of(kept.boundary),
                switches: Vec::new(),
                atmosphere: kept.atmosphere,
            },
        );
    }
    for (id, way) in by_name(&portal_ends(source)).values().filter_map(|e| joined(e)) {
        if let Some(dungeon) = out.get_mut(&id) {
            dungeon.ways.push(way);
        }
    }
    out
}

/// The World's dungeons, by id, with the mobs and NPCs in them.
pub(crate) fn read_dungeons(
    source: &Source,
    creatures: &dyn Fn(&str) -> bool,
    npcs: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, Dungeon> {
    let mut out = dungeons_in(source);
    for (id, dungeon) in &mut out {
        dungeon.placed = read_placed(id, source.land_records(id, "spawns"), creatures, npcs);
        dungeon.switches =
            crate::switches::read_switches(id, source.land_records(id, crate::switches::SWITCHES));
    }
    out
}
