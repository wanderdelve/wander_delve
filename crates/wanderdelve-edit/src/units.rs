//! Mobs and NPCs placed by hand, as the old browser editor's unit tools placed them
//! (`client/src/create/units.js`, `mobPanel.js`, `npcPanel.js` and `patrols.js`): placing one,
//! moving and turning some together, changing their settings, patrols, stock, training and rest
//! areas, and taking them away, each a change to the Land's spawns records in the stroke. The old
//! checks come too: levels outside the creature's, NPC settings on a creature, a mob buried, on
//! ground too steep, or in the wrong water, an innkeeper outside its rest area, levels far from the
//! zone's, and patrol legs too steep to walk.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::records::Records;

use crate::Editing;
use crate::building::{Identified, new_id};
use crate::slab_shapes::{area, crosses, in_polygon};

/// The Land records placed mobs and NPCs are.
pub const KIND: &str = "spawns";
/// Seconds a mob placed takes to come back after it dies, unless it says.
pub const DEFAULT_RESPAWN: f64 = 300.0;
/// What only an NPC has, which a placed creature can't.
pub const NPC_OWN: [&str; 11] = [
    "name",
    "title",
    "lean",
    "dialogue",
    "vendor",
    "trains",
    "mail",
    "innkeeper",
    "restArea",
    "rest",
    "lore",
];
/// A unit higher than this over the ground stands on something else, and lower is in it.
const ON_GROUND_FT: f64 = 1.0;
const UNDER_FT: f64 = 1.0;
/// Water deeper than this is swum in.
const SWIM_FT: f64 = 4.0;
/// As steep as a character walks, which a unit should stand on.
const WALK_DEG: f64 = 50.0;
/// As steep as a mob walks, which a patrol's legs should be.
const MOB_WALK_DEG: f64 = 70.0;
/// How far apart a patrol's legs are looked at, ft.
const LEG_STEP_FT: f64 = 2.0;
/// How many levels under or over its zone's a unit can be before it's pointed out.
const ZONE_SLACK: i64 = 5;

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

impl Identified for Unit {
    fn id(&self) -> &str {
        &self.id
    }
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

    /// Its lowest and highest levels.
    pub fn levels(&self) -> [i64; 2] {
        match self.settings.get("levels") {
            Some(Value::Array(l)) => {
                let n: Vec<i64> = l.iter().filter_map(Value::as_i64).collect();
                [n.first().copied().unwrap_or(1), n.get(1).copied().unwrap_or(1)]
            }
            Some(v) => {
                let n = v.as_i64().unwrap_or(1);
                [n, n]
            }
            None => [1, 1],
        }
    }

    /// Its patrol's points, or none.
    pub fn patrol_points(&self) -> Vec<[f64; 2]> {
        self.settings
            .get("patrol")
            .and_then(|p| p.get("points"))
            .and_then(|p| serde_json::from_value(p.clone()).ok())
            .unwrap_or_default()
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
    /// The only levels it's put up at, if it says.
    pub levels: Option<[i64; 2]>,
    /// aquatic, amphibious or hydrophobic, if it says.
    pub water: Option<String>,
    pub rare: bool,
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
        }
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
}

/// What's wrong with a unit, a code and what to say.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnitProblem {
    /// kind, levels, npc-only, buried, landed, wet, steep, outside, zone-low, zone-high, patrol.
    pub code: &'static str,
    pub say: String,
}

fn problem(code: &'static str, say: impl Into<String>) -> UnitProblem {
    UnitProblem {
        code,
        say: say.into(),
    }
}

impl Editing {
    /// The Land's placed mobs and NPCs, in id order.
    pub fn units(&self) -> Vec<Unit> {
        self.package.lands[&self.land]
            .records
            .of(KIND)
            .filter_map(|(id, r)| {
                let mut u: Unit = serde_json::from_value(Value::Object(r.clone())).ok()?;
                u.id = id.to_string();
                Some(u)
            })
            .collect()
    }

    /// The unit with id `id`.
    pub fn unit(&self, id: &str) -> Option<Unit> {
        self.units().into_iter().find(|u| u.id == id)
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
        if from == self.slug() {
            return Ok(Some(&self.package.records));
        }
        let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
        let Some(member) = set.and_then(|set| set.get(from)) else {
            return Ok(None);
        };
        if !self.plans.others.contains_key(from) {
            let records = Records::read(&member.folder, "records").map_err(|e| format!("{from}: {e}"))?;
            self.plans.others.insert(from.to_string(), records);
        }
        Ok(self.plans.others.get(from))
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
        let slug = self.slug().to_string();
        let (from, own) = wanderdelve_source::names::split(&slug, id);
        let (from, own) = (from.to_string(), own.to_string());
        let kind = if npc { "npcs" } else { "creatures" };
        let r = self.package_records(&from).ok()??.get(kind, &own)?.clone();
        Some(UnitKind::read(id.to_string(), npc, &r))
    }

    /// Every creature and NPC kind that can be placed: the package's own, then those of the
    /// packages read among, by name.
    pub fn unit_kinds(&mut self) -> Vec<UnitKind> {
        let slug = self.slug().to_string();
        let mut froms = vec![slug.clone()];
        if let Some(set) = self.surface.as_ref().and_then(|s| s.set.as_ref()) {
            froms.extend(
                set.members()
                    .iter()
                    .map(|m| m.slug().to_string())
                    .filter(|s| *s != slug),
            );
        }
        let mut out = Vec::new();
        for from in froms {
            let Ok(Some(records)) = self.package_records(&from) else {
                continue;
            };
            for (kind, npc) in [("creatures", false), ("npcs", true)] {
                for (id, r) in records.of(kind) {
                    let id = if from == slug {
                        id.to_string()
                    } else {
                        wanderdelve_source::names::qualify(&from, id)
                    };
                    out.push(UnitKind::read(id, npc, r));
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Places `who` at `at`, [x, z] on the ground wherever that is or [x, y, z], facing `yaw`
    /// degrees: a creature at the lowest of its levels, an NPC at level 1, coming back
    /// DEFAULT_RESPAWN seconds after it dies. Gives it as placed.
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
        if self.terrain.height_at(x, z).is_none() {
            return Err(format!("there's no ground at {x},{z}"));
        }
        let (creature, npc, kind) = match who {
            Who::Creature(c) => (c.clone(), String::new(), self.unit_kind(false, c)),
            Who::Npc(n) => (String::new(), n.clone(), self.unit_kind(true, n)),
        };
        let kind =
            kind.ok_or_else(|| format!("there's no {}", if npc.is_empty() { &creature } else { &npc }))?;
        let mut settings = Map::new();
        let low = kind.levels.map_or(1, |l| l[0]).max(1);
        settings.insert("levels".into(), Value::from(low));
        settings.insert("respawn".into(), Value::from(DEFAULT_RESPAWN));
        let mut taken: BTreeSet<String> = self.units().into_iter().map(|u| u.id).collect();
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
        let all = self.units();
        ids.iter()
            .map(|id| {
                all.iter()
                    .find(|u| &u.id == id)
                    .cloned()
                    .ok_or_else(|| format!("there's no unit {id}"))
            })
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
        if !u.is_npc()
            && let Some(own) = NPC_OWN.iter().find(|k| u.settings.contains_key(**k))
        {
            return Some(format!("{} is a creature, so has no {own}", u.id));
        }
        let [lo, hi] = u.levels();
        if lo < 1 || hi < lo {
            return Some(format!("{} needs levels from 1 up, lowest first", u.id));
        }
        if let Some([a, b]) = kind.levels
            && (lo < a || hi > b)
        {
            return Some(format!(
                "{} has levels {lo}-{hi}, outside {}'s {a}-{b}",
                u.id, kind.name
            ));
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
        if u.settings.contains_key("rest") && (rest.len() < 3 || crosses(&rest) || area(&rest).abs() < 1.0) {
            return Some(format!(
                "{} has a rest area that isn't a shape: 3 corners or more, edges not crossing",
                u.id
            ));
        }
        if u.settings.contains_key("patrol") && u.patrol_points().len() < 2 {
            return Some(format!("{} has a patrol of fewer than 2 points", u.id));
        }
        None
    }

    /// Puts `now` in place of the units with their ids and takes `gone` away, in the stroke,
    /// refused where one of `now` can't be.
    fn put_units(&mut self, now: &[Unit], gone: &[Unit]) -> Result<(), String> {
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
        let looped = u
            .settings
            .get("patrol")
            .and_then(|p| p.get("loop"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let legs = if looped && points.len() >= 3 {
            points.len()
        } else {
            points.len().saturating_sub(1)
        };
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
        let kind = self.unit_kind(u.is_npc(), u.kind());
        if let Some(ground) = self.terrain.height_at(x, z) {
            let water = self.terrain.water_at(x, z);
            let swims = water.is_some_and(|w| w - ground > SWIM_FT);
            let off_ground = y.is_some_and(|y| y > ground + ON_GROUND_FT);
            if let Some(y) = y.filter(|y| *y < ground - UNDER_FT) {
                // On a cave's floor, it's where it should be.
                if !self.on_cave_floor([x, y, z]) {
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
            let [lo, hi] = u.levels();
            if hi < zlo - ZONE_SLACK {
                out.push(problem(
                    "zone-low",
                    format!("its levels {lo}-{hi} are far under its zone's {zlo}-{zhi}"),
                ));
            } else if lo > zhi + ZONE_SLACK {
                out.push(problem(
                    "zone-high",
                    format!("its levels {lo}-{hi} are far over its zone's {zlo}-{zhi}"),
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
                levels: u.levels(),
                roles,
                at: [u.at.0, u.at.2],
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
            {
                out.push(entry);
            }
        }
        out.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
        out
    }
}
