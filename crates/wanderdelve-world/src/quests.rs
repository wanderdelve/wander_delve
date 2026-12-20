//! Quests (worlds/quests.go), from each continent's quests.json, and what follows from them:
//! where each is given and handed in, the items they start from or define, and the placed
//! objects they use (read with the ground, `QuestObject`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use wanderdelve_rules::items::ProfessionNeed;

use crate::areas::read_zone_names;
use crate::creatures::StandingChange;
use crate::factions::standing_index;
use crate::source::Source;

/// A quest from a continent's quests.json.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub level: i64,
    /// A zone's id in the continent's layout.json, or "" when that's not a zone there.
    pub zone: String,
    pub required_level: i64,
    pub classes: Vec<String>,
    /// Offered only to characters with this skill in a profession.
    pub requires_profession: Option<ProfessionNeed>,
    /// Offered only to characters whose standing with a faction is in a range.
    pub requires_standing: Option<StandingNeed>,
    pub after: Vec<String>,
    pub next: String,
    pub breadcrumb_for: String,
    pub repeatable: bool,
    /// Repeatable once a day, from the daily reset.
    pub daily: bool,
    /// Quests that close each other off.
    #[serde(rename = "exclusiveGroup")]
    pub group: String,
    /// A placed NPC that offers it; or
    pub giver: String,
    /// a placed object that does; or
    pub giver_object: String,
    /// an item that does, used from the bags.
    pub start_item: String,
    /// The placed NPC it's handed in to, or
    pub turn_in: String,
    /// the placed object; where it's given by default.
    pub turn_in_object: String,
    pub text: QuestText,
    pub given: Vec<QuestItem>,
    pub objectives: Vec<Objective>,
    pub rewards: Rewards,
    pub flags: QuestFlags,
    pub fail_on_death: bool,
    /// Seconds from taking it to handing it in, or it fails; none when 0.
    pub time_limit: f64,
    /// Copper handing it in takes.
    pub cost: i64,
    /// Seconds till a used object comes back; none means not during the quest.
    pub objects_return: f64,
    /// Its own objects, which only those on it see.
    pub object_pools: Vec<ObjectPool>,
    /// Items that drop only while you're on it, taken away as it ends.
    pub source_items: Vec<SourceItem>,

    /// The continent whose file it's in, where its giver stands.
    #[serde(skip)]
    pub continent: String,
    /// The name its zone has in layout.json.
    #[serde(skip)]
    pub zone_name: String,
    /// The quests whose next it is, one of which must be finished first.
    #[serde(skip)]
    pub led_by: Vec<String>,
    /// The other quests in its exclusive group.
    #[serde(skip)]
    pub others: Vec<String>,
}

/// The flags a quest gives a character, by id.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QuestFlags {
    /// As it's accepted.
    pub accept: Vec<String>,
    /// As it's handed in.
    pub finish: Vec<String>,
}

/// A range of standing with a faction, each end a standing's id, or "" for none.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StandingNeed {
    pub faction: String,
    pub min: String,
    pub max: String,
}

impl StandingNeed {
    /// Whether a standing, an index in STANDINGS, is in the range.
    pub fn holds(&self, standing: usize) -> bool {
        if standing_index(&self.min).is_some_and(|lo| standing < lo) {
            return false;
        }
        !standing_index(&self.max).is_some_and(|hi| standing > hi)
    }
}

/// What's said about a quest.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QuestText {
    pub offer: String,
    pub summary: String,
    pub waiting: String,
    pub done: String,
}

/// A number of an item.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(default)]
pub struct QuestItem {
    pub item: String,
    pub count: i64,
}

impl QuestItem {
    /// How many, 1 when it isn't said.
    pub fn amount(&self) -> i64 {
        self.count.max(1)
    }
}

/// One thing a quest needs done. One of kill, bring, talk, reach, use, standing and act is set.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Objective {
    pub id: String,
    pub text: String,
    /// A moment shown in a window as it's done. Only credited objectives show it, not bring or
    /// standing, whose counts can go back down.
    pub done_text: String,
    pub kill: String,
    pub bring: String,
    pub talk: String,
    pub reach: String,
    pub r#use: String,
    /// A faction, done while the character's standing with it is `at_least` or better.
    pub standing: String,
    pub at_least: String,
    pub count: i64,
    pub area: String,
    /// Seconds a `use` takes, none for instant.
    pub time: f64,
    /// A `use` lights its objects, drawn out until each is used.
    pub lights: bool,
    /// Where a `bring`'s item drops, only for those on the quest.
    pub drops: Vec<Drop>,
    /// The ways of adding to a counted act, named by `text`.
    pub act: Vec<Act>,
    /// Areas of interest the map shows until it's done, on the quest's continent.
    pub map_areas: Vec<serde_json::Value>,
}

impl Objective {
    /// How many it takes.
    pub fn need(&self) -> i64 {
        self.count.max(1)
    }

    /// What it's aimed at.
    pub fn target(&self) -> String {
        if !self.act.is_empty() {
            return "act".into();
        }
        [
            &self.kill,
            &self.bring,
            &self.talk,
            &self.reach,
            &self.r#use,
            &self.standing,
        ]
        .into_iter()
        .map(String::as_str)
        .collect()
    }

    /// Names it for its progress, so progress is kept across releases only while its id and
    /// target are the same.
    pub fn key(&self) -> String {
        format!("{}:{}", self.id, self.target())
    }
}

/// One way of adding to an act objective: an ability or item on a creature, or an item at an
/// object.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Act {
    pub ability: String,
    pub item: String,
    pub creature: String,
    pub area: String,
    pub object: String,
    /// Or one of the quest's object pools, by id.
    pub pool: String,
    pub time: f64,
}

/// Where a quest's item comes from: one of creature, object and object_kind is set.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Drop {
    pub creature: String,
    pub object: String,
    pub object_kind: String,
    pub area: String,
    /// One of the quest's object pools, by id.
    pub pool: String,
    pub chance: f64,
    /// Seconds using an object takes, none for instant.
    pub time: f64,
}

/// An item a quest has you get to make what you bring: it drops only for those on the quest
/// holding fewer than `count`, and is taken away as the quest ends.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SourceItem {
    pub item: String,
    pub count: i64,
    pub drops: Vec<Drop>,
}

impl SourceItem {
    /// How many you can hold that it still drops for.
    pub fn need(&self) -> i64 {
        self.count.max(1)
    }
}

/// A quest's own objects of one type, at spots of which each player on it sees `show` at a time,
/// at random.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ObjectPool {
    pub id: String,
    pub r#type: String,
    /// All when 0.
    pub show: usize,
    pub spots: Vec<PoolSpot>,
}

/// Where a pool's object stands, as a placed object's are kept.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct PoolSpot {
    pub at: [f64; 2],
    pub y: Option<f64>,
    pub yaw: f64,
    /// 1 where it doesn't say.
    pub scale: f64,
    pub colors: Option<serde_json::Value>,
}

/// How far a pool's outline stays out from its spots, in feet.
const POOL_PAD_FT: f64 = 30.0;

impl ObjectPool {
    /// The outline round its spots, as the map shows it: the hull of 8 points POOL_PAD_FT out
    /// round each, counterclockwise from the lowest x, to a tenth of a foot. None with no spots.
    pub fn outline(&self) -> Vec<[f64; 2]> {
        let mut points: Vec<[f64; 2]> = self
            .spots
            .iter()
            .flat_map(|spot| {
                (0..8).map(|k| {
                    let (z, x) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                    [spot.at[0] + x * POOL_PAD_FT, spot.at[1] + z * POOL_PAD_FT]
                })
            })
            .collect();
        points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
            (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
        };
        let half = |points: &mut dyn Iterator<Item = &[f64; 2]>| {
            let mut out: Vec<[f64; 2]> = Vec::new();
            for &p in points {
                while out.len() >= 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                    out.pop();
                }
                out.push(p);
            }
            out.pop();
            out
        };
        let mut hull = half(&mut points.iter());
        hull.extend(half(&mut points.iter().rev()));
        hull.iter()
            .map(|p| p.map(|v| (v * 10.0).round() / 10.0))
            .collect()
    }
}

impl Default for PoolSpot {
    fn default() -> Self {
        PoolSpot {
            at: [0.0, 0.0],
            y: None,
            yaw: 0.0,
            scale: 1.0,
            colors: None,
        }
    }
}

/// What handing in a quest gives. `xp` and `money` set the numbers; `xp_scale` and `money_scale`
/// multiply what the quest's level gives. Each is unset when None or 0.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rewards {
    pub xp: Option<i64>,
    pub xp_scale: f64,
    pub money: Option<i64>,
    pub money_scale: f64,
    pub items: Vec<QuestItem>,
    pub choice: Vec<QuestItem>,
    /// A byQuest ability of the character's class.
    pub teach: String,
    /// An item whose use is cast on you.
    pub cast: String,
    pub mail: Option<RewardMail>,
    /// What handing it in does to the character's standing with factions.
    pub reputation: Vec<StandingChange>,
}

/// A letter handing a quest in sends you, from an NPC by name, `delay` seconds later.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RewardMail {
    pub from: String,
    pub subject: String,
    pub body: String,
    pub money: i64,
    pub items: Vec<QuestItem>,
    pub delay: i64,
}

impl Rewards {
    /// Every item the rewards can give: its items, its choice and what it mails.
    pub fn given(&self) -> Vec<QuestItem> {
        let mut out = self.items.clone();
        out.extend(self.choice.iter().cloned());
        if let Some(m) = &self.mail {
            out.extend(m.items.iter().cloned());
        }
        out
    }
}

/// Marks an objective's use of a pool, "pool:<id>", where a placed object's id goes.
pub const POOL_PREFIX: &str = "pool:";

/// Starts a `use` that takes any placed object of a type in the objective's area.
pub const KIND_PREFIX: &str = "kind:";

/// Splits a reference to something placed, <continent>/<id> or an id on `here`.
pub fn there<'a>(here: &'a str, r: &'a str) -> (&'a str, &'a str) {
    r.split_once('/').unwrap_or((here, r))
}

/// The key quests_at keeps an NPC's quests under.
pub fn placed_ref(continent: &str, id: &str) -> String {
    format!("{continent}/{id}")
}

/// A placed NPC or object that a quest is given or handed in at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestPlace {
    pub continent: String,
    pub id: String,
    pub object: bool,
}

impl QuestPlace {
    /// The key quests_at keeps its quests under.
    pub fn key(&self) -> String {
        if self.object {
            format!("object:{}", placed_ref(&self.continent, &self.id))
        } else {
            placed_ref(&self.continent, &self.id)
        }
    }
}

impl Quest {
    /// Names one of its pools across the world.
    pub fn pool_ref(&self, id: &str) -> String {
        format!("{}/{id}", self.id)
    }

    /// One of its pools by id.
    pub fn object_pool(&self, id: &str) -> Option<&ObjectPool> {
        self.object_pools.iter().find(|p| p.id == id)
    }

    fn place(&self, r: &str, object: bool) -> QuestPlace {
        let (c, id) = there(&self.continent, r);
        QuestPlace {
            continent: c.into(),
            id: id.into(),
            object,
        }
    }

    /// Where it's offered, or None for one an item starts.
    pub fn given_at(&self) -> Option<QuestPlace> {
        if !self.giver.is_empty() {
            Some(self.place(&self.giver, false))
        } else if !self.giver_object.is_empty() {
            Some(self.place(&self.giver_object, true))
        } else {
            None
        }
    }

    /// Where it's handed in.
    pub fn taken_at(&self) -> Option<QuestPlace> {
        if !self.turn_in.is_empty() {
            Some(self.place(&self.turn_in, false))
        } else if !self.turn_in_object.is_empty() {
            Some(self.place(&self.turn_in_object, true))
        } else {
            self.given_at()
        }
    }
}

/// A world's quests and what follows from them.
#[derive(Debug, Clone, Default)]
pub struct Quests {
    pub by_id: BTreeMap<String, Quest>,
    /// What each placed NPC or object gives or takes, by QuestPlace::key, in order of id.
    pub at: BTreeMap<String, Vec<String>>,
    /// What each item starts, by its id.
    pub items_start: BTreeMap<String, Vec<String>>,
    /// The items quests define: those one starts from, gives, or drops only for those on it, as
    /// a source item or for a bring objective with drops. An item a quest only asks you to bring,
    /// such as cloth, isn't one.
    pub items: BTreeSet<String>,
    /// Whether any quest is offered only from a profession's skill.
    pub skill_quests: bool,
    /// Whether any quest is offered only in a range of standing, or has a standing objective.
    pub standing_quests: bool,
}

impl Quests {
    pub fn get(&self, id: &str) -> Option<&Quest> {
        self.by_id.get(id)
    }

    /// The quests a placed NPC or object gives or takes.
    pub fn at(&self, place: &QuestPlace) -> impl Iterator<Item = &Quest> {
        self.at
            .get(&place.key())
            .into_iter()
            .flatten()
            .filter_map(|id| self.by_id.get(id))
    }

    /// A world's quests from a list, each with its continent set, and what follows from them.
    pub fn new(quests: Vec<Quest>) -> Self {
        Self::settle(quests.into_iter().map(|q| (q.id.clone(), q)).collect())
    }

    fn settle(mut by_id: BTreeMap<String, Quest>) -> Self {
        let mut led: Vec<(String, String)> = Vec::new();
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for q in by_id.values() {
            if by_id.contains_key(&q.next) {
                led.push((q.next.clone(), q.id.clone()));
            }
            if !q.group.is_empty() {
                groups.entry(q.group.clone()).or_default().push(q.id.clone());
            }
        }
        for (next, by) in led {
            by_id.get_mut(&next).unwrap().led_by.push(by);
        }
        for q in by_id.values_mut() {
            if let Some(g) = groups.get(&q.group) {
                q.others = g.iter().filter(|id| **id != q.id).cloned().collect();
            }
        }
        let mut out = Quests::default();
        for q in by_id.values() {
            let giver = q.given_at().map(|p| p.key());
            if let Some(g) = &giver {
                out.at.entry(g.clone()).or_default().push(q.id.clone());
            }
            if let Some(t) = q.taken_at().map(|p| p.key())
                && Some(&t) != giver.as_ref()
            {
                out.at.entry(t).or_default().push(q.id.clone());
            }
            if !q.start_item.is_empty() {
                out.items_start
                    .entry(q.start_item.clone())
                    .or_default()
                    .push(q.id.clone());
                out.items.insert(q.start_item.clone());
            }
            out.items.extend(q.given.iter().map(|g| g.item.clone()));
            for o in &q.objectives {
                if !o.bring.is_empty() && !o.drops.is_empty() {
                    out.items.insert(o.bring.clone());
                }
            }
            out.items.extend(q.source_items.iter().map(|s| s.item.clone()));
            out.skill_quests |= q.requires_profession.is_some();
            out.standing_quests |=
                q.requires_standing.is_some() || q.objectives.iter().any(|o| !o.standing.is_empty());
        }
        out.by_id = by_id;
        out
    }
}

fn only_one(refs: &[&str]) -> bool {
    refs.iter().filter(|r| !r.is_empty()).count() == 1
}

/// What a quest lacks to be whole, or None where it's whole.
fn not_whole(q: &Quest) -> Option<&'static str> {
    if q.id.is_empty() {
        Some("it has no id")
    } else if q.name.is_empty() {
        Some("it has no name")
    } else if !only_one(&[&q.giver, &q.giver_object, &q.start_item]) {
        Some("it needs exactly one of giver, giverObject and startItem")
    } else if !q.turn_in.is_empty() && !q.turn_in_object.is_empty() {
        Some("it has both turnIn and turnInObject")
    } else {
        None
    }
}

/// Each continent's quests, leaving out any that aren't whole.
pub(crate) fn read_quests(source: &Source, continents: &[String]) -> Quests {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        quests: Vec<Option<Quest>>,
    }
    let mut by_id = BTreeMap::new();
    for c in continents {
        let path = format!("{c}'s quests");
        let file = match serde_json::from_value::<File>(source.land_lists(c, &[("quests", "quests")])) {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("worlds: skipping {path}: {e}");
                continue;
            }
        };
        let zones = read_zone_names(source, c);
        for q in file.quests {
            let Some(mut q) = q else {
                tracing::warn!("worlds: skipping a quest in {path} that isn't an object");
                continue;
            };
            if let Some(why) = not_whole(&q) {
                let named = if q.id.is_empty() {
                    "a quest".to_string()
                } else {
                    format!("quest {}", q.id)
                };
                tracing::warn!("worlds: skipping {named} in {path}: {why}");
                continue;
            }
            if !q.start_item.is_empty() && q.turn_in.is_empty() && q.turn_in_object.is_empty() {
                tracing::warn!(
                    "worlds: skipping quest {} in {path}, which an item starts but nothing takes",
                    q.id
                );
                continue;
            }
            q.continent = c.clone();
            match zones.get(&q.zone) {
                Some(name) => q.zone_name = name.clone(),
                None if !q.zone.is_empty() => {
                    tracing::warn!(
                        "worlds: quest {} is in zone {:?}, which isn't in {c}'s layout.json",
                        q.id,
                        q.zone
                    );
                    q.zone.clear();
                }
                None => {}
            }
            by_id.insert(q.id.clone(), q);
        }
    }
    Quests::settle(by_id)
}

/// A placed object that some quest can use, or one of a quest's pool's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuestObject {
    pub id: String,
    pub r#type: String,
    pub x: f64,
    pub z: f64,
    /// How far its edge is from its middle, ft.
    pub edge: f64,
    /// pool_ref of the pool it's in, or "" for a placed one.
    pub pool: String,
    /// Where a pool's stands.
    pub spot: Option<PoolSpot>,
}

impl QuestObject {
    /// Names it in the protocol. Two objects of a type never stand at one spot.
    pub fn key(&self) -> String {
        format!("{}@{},{}", self.r#type, fmt_g(self.x), fmt_g(self.z))
    }
}

/// A number as Go's %g writes it, for the plain numbers placements hold.
fn fmt_g(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e21 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// What quests ask of placed objects, for the ground to find them: ids and types.
pub fn object_needs(
    quests: &Quests,
    makes_near: impl Iterator<Item = String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut ids, mut kinds) = (BTreeSet::new(), BTreeSet::<String>::new());
    kinds.extend(makes_near);
    for q in quests.by_id.values() {
        let mut refs = vec![q.giver_object.clone(), q.turn_in_object.clone()];
        for o in &q.objectives {
            if let Some(kind) = o.r#use.strip_prefix(KIND_PREFIX) {
                kinds.insert(kind.to_string());
            } else if !o.r#use.starts_with(POOL_PREFIX) {
                refs.push(o.r#use.clone());
            }
            refs.extend(o.act.iter().map(|a| a.object.clone()));
            for d in &o.drops {
                ids.insert(d.object.clone());
                kinds.insert(d.object_kind.clone());
            }
        }
        for s in &q.source_items {
            for d in &s.drops {
                ids.insert(d.object.clone());
                kinds.insert(d.object_kind.clone());
            }
        }
        for r in refs.iter().filter(|r| !r.is_empty()) {
            ids.insert(there(&q.continent, r).1.to_string());
        }
    }
    ids.remove("");
    kinds.remove("");
    (ids, kinds)
}

/// A quest's pools' objects.
pub fn pool_objects(q: &Quest, edge: impl Fn(&str, f64) -> f64) -> Vec<QuestObject> {
    let mut out = Vec::new();
    for pool in &q.object_pools {
        for spot in &pool.spots {
            out.push(QuestObject {
                id: String::new(),
                r#type: pool.r#type.clone(),
                x: spot.at[0],
                z: spot.at[1],
                edge: edge(&pool.r#type, spot.scale),
                pool: q.pool_ref(&pool.id),
                spot: Some(spot.clone()),
            });
        }
    }
    out
}
