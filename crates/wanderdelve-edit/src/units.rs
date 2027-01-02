//! Mobs and NPCs placed by hand, as the old browser editor's unit tools placed them
//! (`client/src/create/units.js`, `mobPanel.js`, `npcPanel.js` and `patrols.js`): placing one,
//! moving and turning some together, changing their settings, patrols, stock, training and rest
//! areas, and taking them away, each a change to the Land's spawns records in the stroke. The old
//! checks come too: levels outside the creature's, NPC settings on a creature, a mob buried, on
//! ground too steep, or in the wrong water, an innkeeper outside its rest area, levels far from the
//! zone's, and patrol legs too steep to walk. A boss's phases need the spots they name inside its
//! leash, and a way out of any phase that has it out of reach.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::records::Records;

use crate::Editing;
use crate::building::new_id;
use crate::naming::Among;
use crate::slab_shapes::{in_polygon, is_shape};
use crate::walking::{SWIM_FT, WALK_DEG};

/// The Land records placed mobs and NPCs are.
pub const KIND: &str = "spawns";
/// Seconds a mob placed takes to come back after it dies, unless it says.
pub const DEFAULT_RESPAWN: f64 = 300.0;
/// What only an NPC has, which a placed creature can't. Either can have its own name.
pub const NPC_OWN: [&str; 11] = [
    "title",
    "lean",
    "dialogue",
    "vendor",
    "trains",
    "mail",
    "innkeeper",
    "hirelings",
    "restArea",
    "rest",
    "lore",
];
/// A unit higher than this over the ground stands on something else, and lower is in it.
const ON_GROUND_FT: f64 = 1.0;
const UNDER_FT: f64 = 1.0;
/// As steep as a mob walks, which a patrol's legs should be.
const MOB_WALK_DEG: f64 = 70.0;
/// How far apart a patrol's legs are looked at, ft.
const LEG_STEP_FT: f64 = 2.0;
/// How many levels its lowest can be under its zone's lowest, or its highest over its zone's
/// highest, before it's pointed out.
pub const ZONE_SLACK: i64 = 2;

/// A mob or NPC placed, as a spawns record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Unit {
    pub id: String,
    /// The creature, or "" for an NPC.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub creature: String,
    /// The kind of NPC, or "" for a creature.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub npc: String,
    /// [x, y, z] ft; y None stands it on the ground wherever that is.
    pub at: (f64, Option<f64>, f64),
    /// Degrees.
    #[serde(default)]
    pub yaw: f64,
    /// Its levels, respawn, wander, patrol, pack, faction, NPC settings and the rest, as they are.
    #[serde(flatten)]
    pub settings: Map<String, Value>,
}

impl Unit {
    /// Whether it's an NPC rather than a creature.
    pub fn is_npc(&self) -> bool {
        self.creature.is_empty()
    }

    /// Its creature or NPC kind.
    pub fn kind(&self) -> &str {
        if self.is_npc() { &self.npc } else { &self.creature }
    }

    /// Its own lowest and highest levels, or None where it sets none and takes its kind's.
    pub fn own_levels(&self) -> Option<[i64; 2]> {
        match self.settings.get("levels") {
            None | Some(Value::Null) => None,
            Some(Value::Array(l)) => {
                let n: Vec<i64> = l.iter().filter_map(Value::as_i64).collect();
                Some([n.first().copied().unwrap_or(1), n.get(1).copied().unwrap_or(1)])
            }
            Some(v) => {
                let n = v.as_i64().unwrap_or(1);
                Some([n, n])
            }
        }
    }

    /// The levels it's put up at: its own, or else those `kind` suggests, or else 1.
    pub fn levels_with(&self, kind: Option<&UnitKind>) -> [i64; 2] {
        self.own_levels()
            .or_else(|| kind.and_then(|k| k.levels))
            .unwrap_or([1, 1])
    }

    /// Its patrol's points, or none.
    pub fn patrol_points(&self) -> Vec<[f64; 2]> {
        self.settings
            .get("patrol")
            .and_then(|p| p.get("points"))
            .and_then(|p| serde_json::from_value(p.clone()).ok())
            .unwrap_or_default()
    }

    /// How many legs its patrol has: a looped one of 3 points or more runs back to its first.
    pub fn patrol_legs(&self) -> usize {
        let n = self.patrol_points().len();
        let looped = self
            .settings
            .get("patrol")
            .and_then(|p| p.get("loop"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if looped && n >= 3 { n } else { n.saturating_sub(1) }
    }

    /// Where it may fight, or None when it has no leash or one that isn't an outline and
    /// heights.
    pub fn leash(&self) -> Option<wanderdelve_world::Leash> {
        serde_json::from_value(self.settings.get("leash")?.clone()).ok()
    }

    /// Its named spots, which its creature's phases send it to.
    pub fn spots(&self) -> BTreeMap<String, [f64; 3]> {
        self.settings
            .get("spots")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    /// The size of its dungeon it's in, or 0 where it gives none: the dungeon's smallest.
    pub fn size(&self) -> i64 {
        self.settings.get("size").and_then(Value::as_i64).unwrap_or(0)
    }

    /// Its classification: its own, or else `kind`'s, or else normal.
    pub fn classification<'a>(&'a self, kind: &'a UnitKind) -> &'a str {
        let own = self.settings.get("classification").and_then(Value::as_str);
        match own.unwrap_or(&kind.classification) {
            "" => "normal",
            c => c,
        }
    }

    /// Whether it's meant to be fought alone, not in a pull.
    pub fn solo_pull(&self) -> bool {
        self.settings
            .get("soloPull")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// Whether it sees through stealth, by its placement or else `kind`.
    pub fn sees_stealth(&self, kind: &UnitKind) -> bool {
        self.settings
            .get("seesStealth")
            .and_then(Value::as_bool)
            .unwrap_or(kind.sees_stealth)
    }

    /// Its rest area's corners, an innkeeper's, or none.
    pub fn rest(&self) -> Vec<[f64; 2]> {
        self.settings
            .get("rest")
            .and_then(|p| serde_json::from_value(p.clone()).ok())
            .unwrap_or_default()
    }
}

/// A creature or NPC kind that can be placed.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnitKind {
    /// The package's own by bare id, another's `<package>:<id>`.
    pub id: String,
    pub name: String,
    pub npc: bool,
    /// The levels it suggests, if it says: those a unit of it that sets none is put up at.
    pub levels: Option<[i64; 2]>,
    /// aquatic, amphibious or hydrophobic, if it says.
    pub water: Option<String>,
    pub rare: bool,
    /// A creature's classification, "" for a normal one.
    pub classification: String,
    /// How near a creature notices a player of its own level, ft: 0 for an NPC, or one that
    /// doesn't come for players.
    pub aggro: f64,
    /// A creature that sees through stealth.
    pub sees_stealth: bool,
}

impl UnitKind {
    fn read(id: String, npc: bool, r: &Map<String, Value>) -> UnitKind {
        let levels = r
            .get("levels")
            .and_then(|l| serde_json::from_value::<[i64; 2]>(l.clone()).ok());
        UnitKind {
            name: r.get("name").and_then(Value::as_str).unwrap_or(&id).to_string(),
            id,
            npc,
            levels,
            water: r.get("water").and_then(Value::as_str).map(String::from),
            rare: r.get("rare").and_then(Value::as_bool).unwrap_or(false),
            classification: r
                .get("classification")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            aggro: aggro_of(npc, r),
            sees_stealth: r.get("seesStealth").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}

/// How near a creature with record `r` notices a player of its own level, as the game has it: 0
/// for an NPC, or a neutral creature.
fn aggro_of(npc: bool, r: &Map<String, Value>) -> f64 {
    if npc {
        return 0.0;
    }
    match serde_json::from_value::<wanderdelve_world::Creature>(Value::Object(r.clone())) {
        Ok(c) if c.reaction != "neutral" => wanderdelve_combat::creature_aggro(&c),
        _ => 0.0,
    }
}

/// What a unit's placed as: a creature or a kind of NPC, by id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    Creature(String),
    Npc(String),
}

/// One line of the list of units.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnitEntry {
    pub id: String,
    /// Its own name, or its kind's.
    pub label: String,
    pub kind: String,
    pub npc: bool,
    pub levels: [i64; 2],
    /// What it does: vendor, trainer, innkeeper, mail, gives quests, takes quests.
    pub roles: Vec<String>,
    pub at: [f64; 2],
    /// The dungeon group it's in, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The size of its dungeon it's in; 1 for a unit of a Land that isn't a dungeon.
    pub size: i64,
}

/// Which units the list shows: those matching every part given.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct UnitFilter {
    /// Words in its label, kind or id, any case.
    #[serde(default)]
    pub text: Option<String>,
    /// NPCs alone, or creatures alone.
    #[serde(default)]
    pub npc: Option<bool>,
    /// One of its roles.
    #[serde(default)]
    pub role: Option<String>,
    /// The dungeon group it's in.
    #[serde(default)]
    pub group: Option<String>,
    /// The size of its dungeon it's in.
    #[serde(default)]
    pub size: Option<i64>,
}

/// What's wrong with a unit, a code and what to say.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnitProblem {
    /// kind, levels, npc-only, buried, landed, wet, steep, outside, zone-low, zone-high, patrol.
    pub code: &'static str,
    pub say: String,
}

/// Whether a placed NPC with settings `settings` is a Tavern: its `hirelings` is true or a list.
pub fn is_tavern(settings: &Map<String, Value>) -> bool {
    match settings.get("hirelings") {
        Some(Value::Bool(on)) => *on,
        Some(Value::Array(_)) => true,
        _ => false,
    }
}

fn problem(code: &'static str, say: impl Into<String>) -> UnitProblem {
    UnitProblem {
        code,
        say: say.into(),
    }
}

/// Adds to `out` the spots each summon in ability or effect `v` brings adds at, nested ones too.
fn spots_summoned_at(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if m.get("type").and_then(Value::as_str) == Some("summon")
                && let Some(at) = m.get("at").and_then(Value::as_array)
            {
                out.extend(at.iter().filter_map(Value::as_str).map(str::to_string));
            }
            m.values().for_each(|v| spots_summoned_at(v, out));
        }
        Value::Array(list) => list.iter().for_each(|v| spots_summoned_at(v, out)),
        _ => {}
    }
}

/// How far from a boss what its room gives it is looked for, in feet: about a boss room's reach.
pub const ROOM_REACH_FT: f64 = 45.0;
/// The least an object stands to hide a player, in feet.
pub const COVER_FT: f64 = 5.0;
/// How far a platform stands over a boss's floor, at least, in feet.
pub const PLATFORM_FT: f64 = 6.0;

/// Creature `c` with every ability its layers bring among its own, whatever its level.
fn every_ability(c: &wanderdelve_world::Creature) -> wanderdelve_world::Creature {
    let mut every = c.clone();
    every
        .abilities
        .extend(c.layers.iter().flat_map(|l| l.abilities.iter().cloned()));
    every
}

/// What's wrong with how a placed creature's phases would play out from its placement: a spot
/// they name that it lacks, or that lies outside its leash, and a phase that has it out of reach
/// with only its health to end it, which nothing can bring down then.
fn phase_problems(
    c: &wanderdelve_world::Creature,
    spots: &BTreeMap<String, [f64; 3]>,
    leash: Option<&wanderdelve_world::Leash>,
) -> Vec<UnitProblem> {
    let mut out = Vec::new();
    let lists = [("phase", &c.phases), ("intermission", &c.intermissions)];
    for (kind, list) in lists {
        for (i, p) in list.iter().enumerate() {
            let named = match p.name.as_str() {
                "" => format!("{kind} {}", i + 1),
                n => format!("{kind} {n}"),
            };
            if !p.spot.is_empty() && !wanderdelve_world::is_spot_family(&p.spot) {
                match spots.get(&p.spot) {
                    None => out.push(problem(
                        "spot",
                        format!("its {named} goes to spot {}, which it hasn't", p.spot),
                    )),
                    Some(&at) if leash.is_some_and(|l| !l.holds(at)) => out.push(problem(
                        "spot",
                        format!("its spot {} is outside its leash", p.spot),
                    )),
                    Some(_) => {}
                }
            }
            if !p.away {
                continue;
            }
            let ends = match kind {
                "intermission" => p.ends.without_harm(),
                _ => c.phases.get(i + 1).is_some_and(|next| next.starts.without_harm()),
            };
            if !ends {
                out.push(problem(
                    "away",
                    format!("its {named} has it out of reach, with nothing but its health to end it"),
                ));
            }
        }
    }
    out
}

impl Editing {
    /// The Land's placed mobs and NPCs, in id order.
    pub fn units(&self) -> Vec<Unit> {
        self.rows(KIND)
    }

    /// The unit with id `id`.
    pub fn unit(&self, id: &str) -> Option<Unit> {
        self.row(KIND, id)
    }

    /// The units within `radius` ft of (x, z) across the ground, nearest first.
    pub fn units_near(&self, at: [f64; 2], radius: f64) -> Vec<Unit> {
        let mut near: Vec<(f64, Unit)> = self
            .units()
            .into_iter()
            .map(|u| ((u.at.0 - at[0]).hypot(u.at.2 - at[1]), u))
            .filter(|(d, _)| *d <= radius)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
        near.into_iter().map(|(_, u)| u).collect()
    }

    /// The records of kind `kind` in package `from`, the Land's own package or one read among.
    pub(crate) fn package_records(&mut self, from: &str) -> Result<Option<&Records>, String> {
        self.among().records(from)
    }

    /// What the Land's package can name, its own and what's in the packages read among.
    pub(crate) fn among(&mut self) -> Among<'_> {
        Among {
            slug: &self.package.manifest.slug,
            own: &self.package.records,
            set: self.surface.as_ref().and_then(|s| s.set.as_ref()),
            others: &mut self.plans.others,
        }
    }

    /// The package's dialogues a placed NPC can say, by id, each with the start of what it first
    /// says.
    pub fn dialogue_choices(&self) -> Vec<(String, String)> {
        self.package
            .records
            .of("dialogues")
            .map(|(id, d)| {
                let start = d.get("start").and_then(Value::as_str).unwrap_or_default();
                let says = d
                    .get("lines")
                    .and_then(|l| l.get(start))
                    .and_then(|l| l.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let says: String = says.chars().take(40).collect();
                (id.to_string(), says)
            })
            .collect()
    }

    /// The creature (or with `npc`, the NPC kind) `id`, the package's own by bare id or another's
    /// `<package>:<id>` among those read, or None where there's none.
    pub fn unit_kind(&mut self, npc: bool, id: &str) -> Option<UnitKind> {
        let kind = if npc { "npcs" } else { "creatures" };
        let r = self.among().named(kind, id)?;
        Some(UnitKind::read(id.to_string(), npc, r))
    }

    /// How `u` looks in play: its kind's look, leaning the way `u` says if it does, as the game
    /// puts it up, and how many variants its kind has. None where there's no such kind.
    pub fn unit_look(&mut self, u: &Unit) -> Option<(Value, i64)> {
        let kind = if u.is_npc() { "npcs" } else { "creatures" };
        let r = self.among().named(kind, u.kind())?;
        let mut look = r.get("look").cloned().unwrap_or(Value::Null);
        let variants = r.get("variants").and_then(Value::as_i64).unwrap_or(0);
        if let Some(lean) = u
            .settings
            .get("lean")
            .and_then(Value::as_str)
            .filter(|l| !l.is_empty())
        {
            if look.is_null() {
                look = Value::Object(Map::new());
            }
            if let Value::Object(m) = &mut look {
                m.insert("lean".into(), lean.into());
            }
        }
        Some((look, variants))
    }

    /// The levels `u` is put up at: its own, or else those its kind suggests, or else 1.
    pub fn unit_levels(&mut self, u: &Unit) -> [i64; 2] {
        let kind = self.unit_kind(u.is_npc(), u.kind());
        u.levels_with(kind.as_ref())
    }

    /// Every creature and NPC kind that can be placed: the package's own, then those of the
    /// packages read among, by name.
    pub fn unit_kinds(&mut self) -> Vec<UnitKind> {
        let mut out = Vec::new();
        for (kind, npc) in [("creatures", false), ("npcs", true)] {
            self.among()
                .each(kind, |id, r| out.push(UnitKind::read(id, npc, r)));
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Places `who` at `at`, [x, z] on the ground wherever that is or [x, y, z], facing `yaw`
    /// degrees: at the levels its kind suggests, with none of its own, coming back
    /// DEFAULT_RESPAWN seconds after it dies, or when its dungeon says on an
    /// instanced Land. Gives it as placed.
    pub fn place_unit(&mut self, who: &Who, at: &[f64], yaw: f64) -> Result<Unit, String> {
        self.place_unit_as(None, who, at, yaw)
    }

    /// The same, with the id and name in `planned` when they're given.
    pub(crate) fn place_unit_as(
        &mut self,
        planned: Option<(&str, &str)>,
        who: &Who,
        at: &[f64],
        yaw: f64,
    ) -> Result<Unit, String> {
        let (x, y, z) = match at {
            [x, z] => (*x, None, *z),
            [x, y, z] => (*x, Some(*y), *z),
            _ => return Err("at is [x, z] or [x, y, z]".into()),
        };
        self.on_ground([x, z])?;
        let (creature, npc, kind) = match who {
            Who::Creature(c) => (c.clone(), String::new(), self.unit_kind(false, c)),
            Who::Npc(n) => (String::new(), n.clone(), self.unit_kind(true, n)),
        };
        let kind =
            kind.ok_or_else(|| format!("there's no {}", if npc.is_empty() { &creature } else { &npc }))?;
        let mut settings = Map::new();
        // A dungeon's mobs stay dead as long as its copies say, unless given their own.
        if !self.in_copies() {
            settings.insert("respawn".into(), Value::from(DEFAULT_RESPAWN));
        }
        let mut taken = self.taken(KIND);
        let id = match planned {
            Some((id, _)) if taken.contains(id) => return Err(format!("unit {id} is placed already")),
            Some((id, _)) => id.to_string(),
            None => new_id(kind.id.as_str(), [x, y.unwrap_or(0.0), z], &mut taken),
        };
        for (_, name) in planned.iter().filter(|(_, name)| !name.is_empty()) {
            settings.insert("name".into(), Value::from(*name));
        }
        let unit = Unit {
            id,
            creature,
            npc,
            at: (x, y, z),
            yaw: yaw.rem_euclid(360.0),
            settings,
        };
        self.put_units(std::slice::from_ref(&unit), &[])?;
        Ok(unit)
    }

    /// The units with ids `ids`, in that order.
    fn picked_units(&self, ids: &[String]) -> Result<Vec<Unit>, String> {
        ids.iter()
            .map(|id| self.unit(id).ok_or_else(|| format!("there's no unit {id}")))
            .collect()
    }

    /// Why unit `u` can't be as it is: its record won't read, its creature or NPC isn't there, a
    /// creature has an NPC's settings, its levels are outside its creature's, or its rest area or
    /// patrol isn't a shape. None when it can.
    pub fn unit_refusal(&mut self, u: &Unit) -> Option<String> {
        let value = serde_json::to_value(u).expect("a unit is JSON");
        if let Err(e) = serde_json::from_value::<wanderdelve_world::creatures::Placed>(value) {
            return Some(format!("{} can't be read: {e}", u.id));
        }
        if u.creature.is_empty() == u.npc.is_empty() {
            return Some(format!("{} needs a creature or an NPC, not both", u.id));
        }
        let Some(kind) = self.unit_kind(u.is_npc(), u.kind()) else {
            return Some(format!("{} places {}, which there isn't", u.id, u.kind()));
        };
        if u.solo_pull() && u.classification(&kind) == "boss" {
            return Some(format!("{} is a boss, which can't be a solo pull", u.id));
        }
        if !u.is_npc()
            && let Some(own) = NPC_OWN.iter().find(|k| u.settings.contains_key(**k))
        {
            return Some(format!("{} is a creature, so has no {own}", u.id));
        }
        if let Some([lo, hi]) = u.own_levels()
            && (lo < 1 || hi < lo)
        {
            return Some(format!("{} needs levels from 1 up, lowest first", u.id));
        }
        if u.settings
            .get("respawn")
            .is_some_and(|r| r.as_f64().is_none_or(|r| r <= 0.0))
        {
            return Some(format!("{} needs a respawn of more than 0 seconds", u.id));
        }
        if let Some(area) = u.settings.get("spawnArea").and_then(Value::as_str)
            && self.package.lands[&self.land]
                .records
                .get(crate::spawn_areas::KIND, area)
                .is_none()
        {
            return Some(format!("{} is in spawn area {area}, which there isn't", u.id));
        }
        let rest = u.rest();
        if u.settings.contains_key("rest") && !is_shape(&rest) {
            return Some(format!(
                "{} has a rest area that isn't a shape: 3 corners or more, edges not crossing",
                u.id
            ));
        }
        if u.settings.contains_key("leash") {
            let leash = u.leash().unwrap_or_default();
            if !is_shape(&leash.corners) {
                return Some(format!(
                    "{} has a leash that isn't a shape: 3 corners or more, edges not crossing",
                    u.id
                ));
            }
            if leash.heights.is_some_and(|[lo, hi]| lo > hi) {
                return Some(format!(
                    "{} has a leash whose lowest height is over its highest",
                    u.id
                ));
            }
        }
        if u.settings.contains_key("patrol") && u.patrol_points().len() < 2 {
            return Some(format!("{} has a patrol of fewer than 2 points", u.id));
        }
        None
    }

    /// Puts `now` in place of the units with their ids and takes `gone` away, in the stroke,
    /// refused where one of `now` can't be.
    pub(crate) fn put_units(&mut self, now: &[Unit], gone: &[Unit]) -> Result<(), String> {
        for u in now {
            if let Some(why) = self.unit_refusal(u) {
                return Err(why);
            }
        }
        self.put_rows(KIND, now, gone)
    }

    /// Changes the units with ids `ids`: each key of `changes` set to its value, or taken away for
    /// null. `creature` and `npc` swap what it is, `at` moves it, and `levels`, `respawn`, `wander`,
    /// `patrol`, `pack`, `faction`, `name`, `title`, `vendor`, `trains`, `innkeeper`, `rest` and the
    /// rest set what the schema says. Refused, changing nothing, where one can't be. Gives them as
    /// changed.
    pub fn change_units(
        &mut self,
        ids: &[String],
        changes: &Map<String, Value>,
    ) -> Result<Vec<Unit>, String> {
        if changes.contains_key("id") {
            return Err("a unit's id doesn't change".into());
        }
        let mut changed = Vec::new();
        for u in self.picked_units(ids)? {
            let Value::Object(mut r) = serde_json::to_value(&u).expect("a unit is JSON") else {
                unreachable!("a unit is an object")
            };
            for (k, v) in changes {
                if v.is_null() {
                    r.remove(k);
                } else {
                    r.insert(k.clone(), v.clone());
                }
            }
            // Swapping what it is leaves the other out.
            if changes.get("creature").is_some_and(|v| !v.is_null()) {
                r.remove("npc");
            }
            if changes.get("npc").is_some_and(|v| !v.is_null()) {
                r.remove("creature");
            }
            let unit: Unit =
                serde_json::from_value(Value::Object(r)).map_err(|e| format!("{}: {e}", u.id))?;
            changed.push(unit);
        }
        self.put_units(&changed, &[])?;
        Ok(changed)
    }

    /// Moves the units with ids `ids` by `by`, [dx, dy, dz], turning them `turn` degrees together
    /// about the middle of where they stand. Their patrols go with them. One on the ground stays on
    /// it however far up it's moved. Gives them as moved.
    pub fn move_units(&mut self, ids: &[String], by: [f64; 3], turn: f64) -> Result<Vec<Unit>, String> {
        let picked = self.picked_units(ids)?;
        let n = picked.len().max(1) as f64;
        let (cx, cz) = (
            picked.iter().map(|u| u.at.0).sum::<f64>() / n,
            picked.iter().map(|u| u.at.2).sum::<f64>() / n,
        );
        let (s, c) = turn.to_radians().sin_cos();
        let tidy = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
        // As the game turns a unit by its yaw: x cos + z sin, -x sin + z cos.
        let place = |x: f64, z: f64| {
            let (ox, oz) = (x - cx, z - cz);
            [
                tidy(cx + ox * c + oz * s + by[0]),
                tidy(cz - ox * s + oz * c + by[2]),
            ]
        };
        let mut moved = Vec::new();
        for mut u in picked {
            let [x, z] = place(u.at.0, u.at.2);
            u.at = (x, u.at.1.map(|y| tidy(y + by[1])), z);
            u.yaw = tidy((u.yaw + turn).rem_euclid(360.0));
            let points = u.patrol_points();
            if !points.is_empty()
                && let Some(Value::Object(p)) = u.settings.get_mut("patrol")
            {
                let points: Vec<[f64; 2]> = points.iter().map(|q| place(q[0], q[1])).collect();
                p.insert(
                    "points".into(),
                    serde_json::to_value(points).expect("points are JSON"),
                );
            }
            if self.terrain.height_at(x, z).is_none() {
                return Err(format!("{} would be off the ground at {x},{z}", u.id));
            }
            moved.push(u);
        }
        self.put_units(&moved, &[])?;
        Ok(moved)
    }

    /// Takes away the units with ids `ids`.
    pub fn remove_units(&mut self, ids: &[String]) -> Result<(), String> {
        let gone = self.picked_units(ids)?;
        self.put_rows(KIND, &[], &gone)
    }

    /// The levels of the zone over (x, z), its own or its hubs', or None outside every zone or
    /// for a zone without any.
    pub fn zone_levels_at(&self, x: f64, z: f64) -> Option<[i64; 2]> {
        let records = &self.package.lands[&self.land].records;
        let points = |r: &Map<String, Value>, key: &str| -> Option<Vec<[f64; 2]>> {
            serde_json::from_value(r.get(key)?.clone()).ok()
        };
        let levels = |r: &Map<String, Value>| -> Option<[i64; 2]> {
            serde_json::from_value(r.get("levels")?.clone()).ok()
        };
        let (_, zone) = records
            .of("zones")
            .find(|(_, r)| points(r, "points").is_some_and(|p| p.len() >= 3 && in_polygon(&p, [x, z])))?;
        if let Some(l) = levels(zone) {
            return Some(l);
        }
        self.hub_levels_in(&points(zone, "points")?)
    }

    /// The lowest and highest levels of the hubs in `outline`, or None where none has any.
    pub(crate) fn hub_levels_in(&self, outline: &[[f64; 2]]) -> Option<[i64; 2]> {
        let hubs = self.package.lands[&self.land].records.of("hubs");
        hubs.filter_map(|(_, h)| {
            let at: [f64; 2] = serde_json::from_value(h.get("at")?.clone()).ok()?;
            let levels: [i64; 2] = serde_json::from_value(h.get("levels")?.clone()).ok()?;
            in_polygon(outline, at).then_some(levels)
        })
        .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
    }

    /// The legs of unit `u`'s patrol too steep or off the ground for a mob to walk, by the place
    /// of the point each starts from. A looped patrol's last leg runs back to its first point.
    pub fn blocked_legs(&self, u: &Unit) -> Vec<usize> {
        let points = u.patrol_points();
        let legs = u.patrol_legs();
        let steepest = MOB_WALK_DEG.to_radians().tan();
        (0..legs)
            .filter(|&k| {
                let (a, b) = (points[k], points[(k + 1) % points.len()]);
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                let steps = (length / LEG_STEP_FT).ceil().max(1.0) as usize;
                let at = |t: f64| {
                    self.terrain
                        .height_at(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
                };
                let mut last = at(0.0);
                for i in 1..=steps {
                    let here = at(i as f64 / steps as f64);
                    match (last, here) {
                        (Some(p), Some(q)) if (q - p).abs() <= steepest * length / steps as f64 => {}
                        _ => return true,
                    }
                    last = here;
                }
                false
            })
            .collect()
    }

    /// What's wrong with unit `u` where it stands, as the old editor pointed out: none for one
    /// that's fine.
    pub fn unit_problems(&mut self, u: &Unit) -> Vec<UnitProblem> {
        let mut out = Vec::new();
        if let Some(why) = self.unit_refusal(u) {
            let code = if why.contains("which there isn't") {
                "kind"
            } else if why.contains("outside") {
                "levels"
            } else if why.contains("is a creature") {
                "npc-only"
            } else {
                "record"
            };
            out.push(problem(code, why));
        }
        let (x, y, z) = u.at;
        if let Some(leash) = u.leash().filter(|l| is_shape(&l.corners)) {
            let height = y.or_else(|| self.terrain.height_at(x, z));
            let held = match height {
                Some(y) => leash.holds([x, y, z]),
                None => wanderdelve_world::areas::in_polygon(&leash.corners, [x, z]),
            };
            if !held {
                out.push(problem(
                    "leash",
                    "it stands where its own leash would send it home",
                ));
            }
        }
        let kind = self.unit_kind(u.is_npc(), u.kind());
        if !u.is_npc()
            && let Some(r) = self.among().named("creatures", u.kind())
            && let Ok(c) = serde_json::from_value::<wanderdelve_world::Creature>(Value::Object(r.clone()))
        {
            // As it fights at each level where its layers change, across the levels it's put up at.
            let [lo, hi] = u.levels_with(kind.as_ref());
            let c = std::sync::Arc::new(c);
            let spots = u.spots();
            let mut found: Vec<UnitProblem> = Vec::new();
            for level in c.layer_levels(lo, hi) {
                let at = c.at_level(level);
                let mut these = phase_problems(&at, &spots, u.leash().as_ref());
                for name in self.summon_spots(&at) {
                    if !spots.contains_key(&name) && !wanderdelve_world::is_spot_family(&name) {
                        these.push(problem(
                            "spot",
                            format!("its summon brings adds at spot {name}, which it hasn't"),
                        ));
                    }
                }
                // One its layers bring only from a later level says from when.
                for mut p in these {
                    if found.iter().any(|f| f.say.starts_with(&p.say)) {
                        continue;
                    }
                    if level > lo {
                        p.say = format!("{} from level {level}", p.say);
                    }
                    found.push(p);
                }
            }
            out.extend(found);
            out.extend(self.room_problems(u, &c.room));
        }
        if let Some(ground) = self.terrain.height_at(x, z) {
            let water = self.terrain.water_at(x, z);
            let swims = water.is_some_and(|w| w - ground > SWIM_FT);
            let off_ground = y.is_some_and(|y| y > ground + ON_GROUND_FT);
            if let Some(y) = y.filter(|y| *y < ground - UNDER_FT) {
                // On a cave's floor or a structure's, as in a cellar, it's where it should be.
                if !self.on_cave_floor([x, y, z]) && !self.on_structure_floor([x, y, z]) {
                    out.push(problem("buried", "it's under the ground"));
                }
            } else if kind.as_ref().and_then(|k| k.water.as_deref()) == Some("aquatic") && !swims {
                out.push(problem("landed", "it lives in water, but stands out of it"));
            } else if kind.as_ref().and_then(|k| k.water.as_deref()) == Some("hydrophobic") && swims {
                out.push(problem("wet", "it keeps out of water, but stands in it"));
            } else if !off_ground
                && let Some(deg) = self
                    .terrain
                    .steepness((x / CELL_FT).floor() as i64, (z / CELL_FT).floor() as i64)
                && deg > WALK_DEG
            {
                out.push(problem("steep", format!("it stands on ground {deg:.0}° steep")));
            }
        }
        let innkeeper = u
            .settings
            .get("innkeeper")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let rest = u.rest();
        if innkeeper && rest.len() >= 3 && !in_polygon(&rest, [x, z]) {
            out.push(problem("outside", "it's an innkeeper outside its rest area"));
        }
        if let Some([zlo, zhi]) = self.zone_levels_at(x, z) {
            let [lo, hi] = u.levels_with(kind.as_ref());
            if lo < zlo - ZONE_SLACK {
                out.push(problem(
                    "zone-low",
                    format!("its lowest level, {lo}, is under its zone's {zlo}-{zhi}"),
                ));
            }
            if hi > zhi + ZONE_SLACK {
                out.push(problem(
                    "zone-high",
                    format!("its highest level, {hi}, is over its zone's {zlo}-{zhi}"),
                ));
            }
        }
        let blocked = self.blocked_legs(u);
        if !blocked.is_empty() {
            out.push(problem(
                "patrol",
                format!("its patrol can't walk legs from points {blocked:?}"),
            ));
        }
        out
    }

    /// What a boss placed as `u` asks of its room (ROOM_FEATURES) that it lacks there: `cover`, two
    /// objects that block fully and stand 5 ft tall or more, or structures, within ROOM_REACH_FT;
    /// a `platform`, a spot named `platform` on its placement, or ground PLATFORM_FT or more over
    /// its own within ROOM_REACH_FT; `openSky`, not in a cave or on a structure's floor; and
    /// `water`, water deep enough to swim in within ROOM_REACH_FT.
    fn room_problems(&mut self, u: &Unit, asks: &[String]) -> Vec<UnitProblem> {
        let (x, y, z) = u.at;
        let Some(y) = y.or_else(|| self.terrain.height_at(x, z)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for ask in asks {
            let lacks = match ask.as_str() {
                "cover" => self.cover_near([x, z]) < 2,
                "platform" => !u.spots().contains_key("platform") && !self.raised_near([x, y, z]),
                "openSky" => self.roofed([x, y, z]),
                "water" => !self.deep_water_near([x, z]),
                _ => false,
            };
            if lacks {
                let say = match ask.as_str() {
                    "cover" => format!("it asks for cover, and there's none within {ROOM_REACH_FT} ft of it"),
                    "platform" => format!(
                        "it asks for a platform: raised ground within {ROOM_REACH_FT} ft of it, or a spot named platform"
                    ),
                    "water" => format!(
                        "it asks for water, and there's none deep enough to swim in within {ROOM_REACH_FT} ft of it"
                    ),
                    _ => "it asks for open sky, and there's a roof over it".to_string(),
                };
                out.push(problem("room", say));
            }
        }
        out
    }

    /// How many things round (x, z) a player could hide behind: objects blocking fully at least
    /// COVER_FT tall, and structures.
    fn cover_near(&self, at: [f64; 2]) -> usize {
        use wanderdelve_source::placements::Blocking;
        let mut kinds: BTreeMap<String, Option<(Blocking, f64)>> = BTreeMap::new();
        let mut n = 0;
        for p in self.objects_near(at, ROOM_REACH_FT) {
            let kind = kinds.entry(p.kind.clone()).or_insert_with(|| {
                let r = self.object_recipe(&p.kind).ok()?;
                let solid = &r["solid"];
                let blocking = if solid["walkThrough"] == true {
                    Blocking::None
                } else if solid["lowBlocking"] == true {
                    Blocking::Low
                } else {
                    Blocking::Full
                };
                Some((blocking, r["height"].as_f64().unwrap_or(0.0)))
            });
            let Some((blocking, height)) = *kind else {
                continue;
            };
            if p.blocking.unwrap_or(blocking) == Blocking::Full && height * p.scale >= COVER_FT {
                n += 1;
            }
        }
        n + self.structures_near(at, ROOM_REACH_FT).len()
    }

    /// Whether there's ground PLATFORM_FT or more over `at` within ROOM_REACH_FT.
    fn raised_near(&self, [x, y, z]: [f64; 3]) -> bool {
        let r = ROOM_REACH_FT;
        let steps = (r / 5.0) as i64;
        (-steps..=steps).any(|i| {
            (-steps..=steps).any(|j| {
                let (px, pz) = (x + i as f64 * 5.0, z + j as f64 * 5.0);
                (px - x).hypot(pz - z) <= r
                    && self
                        .terrain
                        .height_at(px, pz)
                        .is_some_and(|h| h >= y + PLATFORM_FT)
            })
        })
    }

    /// Whether there's water deep enough to swim in within ROOM_REACH_FT of (x, z).
    fn deep_water_near(&self, [x, z]: [f64; 2]) -> bool {
        let r = ROOM_REACH_FT;
        let steps = (r / 5.0) as i64;
        (-steps..=steps).any(|i| {
            (-steps..=steps).any(|j| {
                let (px, pz) = (x + i as f64 * 5.0, z + j as f64 * 5.0);
                let deep = match (self.terrain.water_at(px, pz), self.terrain.height_at(px, pz)) {
                    (Some(w), Some(g)) => w - g > SWIM_FT,
                    _ => false,
                };
                (px - x).hypot(pz - z) <= r && deep
            })
        })
    }

    /// Whether it stands under a roof: in a cave, or on a structure's floor.
    fn roofed(&self, at: [f64; 3]) -> bool {
        self.on_cave_floor(at) || self.on_structure_floor(at)
    }

    /// What's worth a look about unit `u` but doesn't keep it from being ready: each family of
    /// spots its creature's summons or phases use, at any of its levels, that its placement has
    /// none of, so they make do without.
    pub fn unit_notes(&mut self, u: &Unit) -> Vec<UnitProblem> {
        if u.is_npc() {
            return Vec::new();
        }
        let Some(r) = self.among().named("creatures", u.kind()) else {
            return Vec::new();
        };
        let Ok(c) = serde_json::from_value::<wanderdelve_world::Creature>(Value::Object(r.clone())) else {
            return Vec::new();
        };
        let summoned = self.summon_spots(&every_ability(&c));
        let layered = c
            .layers
            .iter()
            .flat_map(|l| l.phases.iter().chain(&l.intermissions));
        let all = c.phases.iter().chain(&c.intermissions).chain(layered);
        let phased: Vec<&str> = all.map(|p| p.spot.as_str()).collect();
        let spots = u.spots();
        let mut out = Vec::new();
        for family in wanderdelve_world::SPOT_FAMILIES {
            if !wanderdelve_world::spot_family(&spots, family).is_empty() {
                continue;
            }
            let by_summon = summoned.iter().any(|n| n == family);
            let by_phase = phased.contains(&family);
            let instead = match (by_summon, by_phase) {
                (false, false) => continue,
                (true, false) => "its adds come spread round it",
                (false, true) => "it stays where it is",
                (true, true) => "its adds come spread round it, and it stays where it is",
            };
            out.push(problem(
                "spot-family",
                format!("it uses {family} spots, and its placement has no {family}-1: {instead}"),
            ));
        }
        out
    }

    /// The spots creature `c`'s summons bring adds at, by name, from the abilities it picks: the
    /// world's own, or a kit's as <kit>/<name>.
    fn summon_spots(&mut self, c: &wanderdelve_world::Creature) -> Vec<String> {
        let mut out = Vec::new();
        for pick in &c.abilities {
            let ability = match pick.id.split_once('/') {
                Some((kit, name)) => self.among().named("kits", kit).and_then(|k| {
                    let list = k.get("abilities")?.as_array()?;
                    let s = list.iter().find(|s| s["id"] == name)?;
                    Some(s["ability"].clone())
                }),
                None => self
                    .among()
                    .named("abilities", &pick.id)
                    .map(|r| Value::Object(r.clone())),
            };
            if let Some(a) = ability {
                spots_summoned_at(&a, &mut out);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// The spots unit `u` has or its creature's phases and summons name, by name, each where it is
    /// or None where it has none.
    pub fn unit_spots(&mut self, u: &Unit) -> Vec<(String, Option<[f64; 3]>)> {
        let mut out: Vec<(String, Option<[f64; 3]>)> =
            u.spots().into_iter().map(|(name, at)| (name, Some(at))).collect();
        if u.is_npc() {
            return out;
        }
        let Some(r) = self.among().named("creatures", u.kind()) else {
            return out;
        };
        let Ok(c) = serde_json::from_value::<wanderdelve_world::Creature>(Value::Object(r.clone())) else {
            return out;
        };
        let mut named: Vec<String> = Vec::new();
        let layered = c
            .layers
            .iter()
            .flat_map(|l| l.phases.iter().chain(&l.intermissions));
        for p in c.phases.iter().chain(&c.intermissions).chain(layered) {
            if !p.spot.is_empty() {
                named.push(p.spot.clone());
            }
        }
        named.extend(self.summon_spots(&every_ability(&c)));
        let spots = u.spots();
        for name in named {
            // A family the placement has none of is offered by its first member's name.
            let name = match wanderdelve_world::is_spot_family(&name) {
                true if !wanderdelve_world::spot_family(&spots, &name).is_empty() => continue,
                true => format!("{name}-1"),
                false => name,
            };
            if !out.iter().any(|(n, _)| *n == name) {
                out.push((name, None));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// The names of unit `u`'s creature's phases and intermissions, which a switch can wait for;
    /// those with no name are left out.
    pub fn unit_phase_names(&mut self, u: &Unit) -> Vec<String> {
        let Some(r) = self.among().named("creatures", u.kind()) else {
            return Vec::new();
        };
        let Ok(c) = serde_json::from_value::<wanderdelve_world::Creature>(Value::Object(r.clone())) else {
            return Vec::new();
        };
        let layered = c
            .layers
            .iter()
            .flat_map(|l| l.phases.iter().chain(&l.intermissions));
        let all = c.phases.iter().chain(&c.intermissions).chain(layered);
        let mut names: Vec<String> = all.map(|p| p.name.clone()).filter(|n| !n.is_empty()).collect();
        names.dedup();
        names
    }

    /// What unit `u` is called: its own name, or its kind's.
    pub fn unit_name(&mut self, u: &Unit) -> String {
        let own = u.settings.get("name").and_then(Value::as_str);
        own.filter(|n| !n.is_empty())
            .map(String::from)
            .or_else(|| self.unit_kind(u.is_npc(), u.kind()).map(|k| k.name))
            .unwrap_or_else(|| u.kind().to_string())
    }

    /// The units as a list, by label: those `filter` lets through, with what each does.
    pub fn unit_list(&mut self, filter: &UnitFilter) -> Vec<UnitEntry> {
        let quests: Vec<Map<String, Value>> = self.package.lands[&self.land]
            .records
            .of("quests")
            .map(|(_, r)| r.clone())
            .collect();
        let names = |q: &Map<String, Value>, key: &str| q.get(key).and_then(Value::as_str).map(String::from);
        let mut out = Vec::new();
        for u in self.units() {
            let label = self.unit_name(&u);
            let mut roles = Vec::new();
            for (key, role) in [("vendor", "vendor"), ("trains", "trainer")] {
                if u.settings.get(key).is_some_and(|v| !v.is_null()) {
                    roles.push(role.to_string());
                }
            }
            for (key, role) in [("innkeeper", "innkeeper"), ("mail", "mail")] {
                if u.settings.get(key).and_then(Value::as_bool).unwrap_or(false) {
                    roles.push(role.to_string());
                }
            }
            if is_tavern(&u.settings) {
                roles.push("tavern".into());
            }
            if quests.iter().any(|q| names(q, "giver").as_deref() == Some(&u.id)) {
                roles.push("gives quests".into());
            }
            if quests
                .iter()
                .any(|q| names(q, "turnIn").as_deref() == Some(&u.id))
            {
                roles.push("takes quests".into());
            }
            let entry = UnitEntry {
                id: u.id.clone(),
                label,
                kind: u.kind().to_string(),
                npc: u.is_npc(),
                levels: self.unit_levels(&u),
                roles,
                at: [u.at.0, u.at.2],
                group: u.settings.get("group").and_then(Value::as_str).map(String::from),
                size: self.size_of(&u),
            };
            let text = filter.text.as_deref().map(str::to_lowercase);
            let matches = text.is_none_or(|t| {
                [&entry.label, &entry.kind, &entry.id]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&t))
            });
            if matches
                && filter.npc.is_none_or(|n| n == entry.npc)
                && filter.role.as_ref().is_none_or(|r| entry.roles.contains(r))
                && filter
                    .group
                    .as_ref()
                    .is_none_or(|g| entry.group.as_ref() == Some(g))
                && filter.size.is_none_or(|s| s == entry.size)
            {
                out.push(entry);
            }
        }
        out.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
        out
    }
}
