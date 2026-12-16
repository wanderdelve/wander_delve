//! The plans for a zone's quests and NPCs, after the old editor's Flow view
//! (`create/questingTool.js`, `create/flowNpcTool.js`). They're notes (`finds.rs`):
//!
//! - a quest line is a `chains/<key>` note, with its protoquests' ids in order
//! - a protoquest is a `quests/<id>` note, keyed by the id the quest made from it gets
//! - an NPC not placed yet is an `npcs/<id>` note, keyed by the id it gets once it's placed
//!
//! So a plan is made once something has its id, and its note stays beside it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::Editing;
use crate::building::new_id;
use crate::catalog_quests::QUESTS;
use crate::outlines::inside;
use crate::review::{HUB_REACH_FT, pin_number};
use crate::sketch::Pin;
use crate::units::{Unit, Who};

const NOTES: &str = "notes";

type Fields = Map<String, Value>;

/// A zone's quest plans.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct QuestPlans {
    pub lines: Vec<QuestLine>,
    /// Every protoquest, those in lines first, in their lines' order.
    pub quests: Vec<Protoquest>,
}

/// A quest line, and the ids of its protoquests in order.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct QuestLine {
    pub key: String,
    pub name: String,
    pub quests: Vec<String>,
    /// Its summary, notes and the rest, as its note has them.
    pub note: Fields,
}

/// A plan for a quest.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Protoquest {
    pub id: String,
    pub name: String,
    pub level: Option<i64>,
    /// Whether there's a quest made from it.
    pub made: bool,
    /// The line it's in, by key.
    pub line: Option<String>,
    /// The ids of those it comes after, its plan's or else its quest's.
    pub after: Vec<String>,
    /// Where it goes on a map: by its giver's hub, or its giver out of any hub's reach. None when
    /// its giver isn't a hub, NPC or object there is.
    pub at: Option<[f64; 2]>,
    /// The hub it's given at, and the one it's handed in at when that's another, by id.
    pub hub: Option<String>,
    pub hand_in: Option<String>,
    /// Its plan, empty for a quest in a line with none.
    pub note: Fields,
}

/// An NPC a zone's plan has or needs.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NpcPlan {
    pub id: String,
    pub name: String,
    pub placed: bool,
    /// Where it stands, or its hub is.
    pub at: Option<[f64; 2]>,
    /// The hub its plan names.
    pub hub: Option<String>,
    pub note: Fields,
}

fn text<'a>(r: &'a Fields, key: &str) -> &'a str {
    r.get(key).and_then(Value::as_str).unwrap_or("")
}

fn words(r: &Fields, key: &str) -> Vec<String> {
    let list = r.get(key).and_then(Value::as_array);
    let list = list.into_iter().flatten();
    list.filter_map(|v| v.as_str().map(str::to_string)).collect()
}

/// The level a plan gives, which is words: "6", or "14, or so".
fn planned_level(note: &Fields) -> Option<i64> {
    let said = text(note, "level").trim_start();
    let digits = said.len() - said.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    said[..digits].parse().ok().filter(|l| *l > 0)
}

/// What a plan or quest can name as its giver, with where each is.
struct Places {
    hubs: Vec<Pin>,
    units: Vec<Unit>,
    /// The hubs of NPCs not placed yet, by their name in small letters.
    planned: BTreeMap<String, String>,
    objects: BTreeMap<String, [f64; 2]>,
}

/// Somewhere a quest's given or handed in: where, and the hub it's in reach of.
type Place = ([f64; 2], Option<String>);

impl Places {
    /// The hub whose reach `at` is in, the nearest of several.
    fn hub_near(&self, [x, z]: [f64; 2]) -> Option<String> {
        let far = |h: &Pin| (h.at[0] - x).hypot(h.at[1] - z);
        let reached = self.hubs.iter();
        let reached = reached.filter(|h| far(h) <= pin_number(h, "reach").unwrap_or(HUB_REACH_FT));
        let nearest = reached.min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.map(|h| h.id.clone())
    }

    fn hub(&self, id: &str) -> Option<Place> {
        let hub = self.hubs.iter().find(|h| h.id == id)?;
        Some((hub.at, Some(hub.id.clone())))
    }

    /// Where `name` is, a hub, a placed NPC or a planned one, or else the NPC or object a quest
    /// names by id.
    fn find(&self, name: &str, unit: &str, object: &str) -> Option<Place> {
        let name = name.trim().to_lowercase();
        let found = |at: [f64; 2]| (at, self.hub_near(at));
        let stands = |u: &Unit| found([u.at.0, u.at.2]);
        let called = |u: &&Unit| u.is_npc() && text(&u.settings, "name").to_lowercase() == name;
        if !name.is_empty() {
            if let Some(hub) = self.hubs.iter().find(|h| h.name.to_lowercase() == name) {
                return self.hub(&hub.id);
            }
            if let Some(npc) = self.units.iter().find(called) {
                return Some(stands(npc));
            }
            if let Some(place) = self.planned.get(&name).and_then(|hub| self.hub(hub)) {
                return Some(place);
            }
        }
        let unit = self.units.iter().find(|u| u.id == unit).map(stands);
        unit.or_else(|| self.objects.get(object).map(|at| found(*at)))
    }
}

impl Editing {
    fn note(&self, id: &str) -> Option<&Fields> {
        self.package.lands[&self.land].records.get(NOTES, id)
    }

    fn made_quest(&self, id: &str) -> Option<&Fields> {
        self.package.lands[&self.land].records.get(QUESTS, id)
    }

    /// The notes of kind `kind`, by key.
    fn notes_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a str, &'a Fields)> {
        self.land_rows(NOTES).filter_map(move |(id, r)| {
            let (of, key) = id.split_once('/')?;
            (of == kind).then_some((key, r))
        })
    }

    /// Sets fields of a note, null taking one away, whether it's there yet or not.
    fn plan_note(&mut self, kind: &str, key: &str, fields: Value) -> Result<(), String> {
        let Value::Object(fields) = fields else {
            unreachable!("fields are an object")
        };
        self.change_note(&format!("{kind}/{key}"), Some(&fields))
            .map(drop)
    }

    fn places(&self) -> Result<Places, String> {
        let named = |(_, r): (&str, &Fields)| {
            let (name, hub) = (text(r, "name").to_lowercase(), text(r, "hub").to_string());
            (!name.is_empty() && !hub.is_empty()).then_some((name, hub))
        };
        let spot = |p: &wanderdelve_source::placements::Placement| Some((p.id.clone()?, [p.x(), p.z()]));
        Ok(Places {
            hubs: self.pins("hubs")?,
            units: self.units(),
            planned: self.notes_of("npcs").filter_map(named).collect(),
            objects: self
                .terrain
                .read_placed(|all| all.all().filter_map(spot).collect()),
        })
    }

    /// Zone `id`'s quest lines and protoquests. A plan's in the zone its note names, or else its
    /// quest's.
    pub fn quest_plans(&self, id: &str) -> Result<QuestPlans, String> {
        self.zone(id)?;
        let places = self.places()?;
        let planned: Vec<&str> = self
            .notes_of("quests")
            .filter(|(key, note)| match text(note, "zone") {
                "" => self.made_quest(key).is_some_and(|q| text(q, "zone") == id),
                zone => zone == id,
            })
            .map(|(key, _)| key)
            .collect();
        let mut lines: Vec<QuestLine> = Vec::new();
        let mut line_of: BTreeMap<String, String> = BTreeMap::new();
        for (key, note) in self.notes_of("chains").filter(|(_, n)| text(n, "zone") == id) {
            let there =
                |q: &String| self.note(&format!("quests/{q}")).is_some() || self.made_quest(q).is_some();
            let mut quests: Vec<String> = Vec::new();
            // Its own list first, then any others that name it.
            let naming = planned.iter().filter(|q| {
                let note = self.note(&format!("quests/{q}"));
                note.is_some_and(|n| text(n, "chain") == key)
            });
            let listed = words(note, "quests").into_iter().filter(there);
            for q in listed.chain(naming.map(|q| q.to_string())) {
                if !quests.contains(&q) {
                    quests.push(q);
                }
            }
            for q in &quests {
                line_of.entry(q.clone()).or_insert_with(|| key.to_string());
            }
            lines.push(QuestLine {
                key: key.to_string(),
                name: text(note, "name").to_string(),
                quests,
                note: note.clone(),
            });
        }
        let mut quests: Vec<Protoquest> = Vec::new();
        let lined = lines.iter().flat_map(|l| l.quests.iter().map(String::as_str));
        for q in lined.chain(planned) {
            if !quests.iter().any(|p| p.id == q) {
                quests.push(self.protoquest(q, line_of.get(q).cloned(), &places));
            }
        }
        Ok(QuestPlans { lines, quests })
    }

    fn protoquest(&self, id: &str, line: Option<String>, places: &Places) -> Protoquest {
        let note = self.note(&format!("quests/{id}")).cloned().unwrap_or_default();
        let none = Fields::new();
        let made = self.made_quest(id);
        let quest = made.unwrap_or(&none);
        let place = |plan: &str, unit: &str, object: &str| {
            places.find(text(&note, plan), text(quest, unit), text(quest, object))
        };
        let given = place("giver", "giver", "giverObject");
        let hand_in = place("handIn", "turnIn", "turnInObject").and_then(|(_, hub)| hub);
        let hub = given.as_ref().and_then(|(_, hub)| hub.clone());
        let after = if note.contains_key("after") { &note } else { quest };
        let named = [text(&note, "name"), text(quest, "name"), id];
        let name = named
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or_default()
            .to_string();
        Protoquest {
            id: id.to_string(),
            name,
            level: planned_level(&note).or_else(|| quest.get("level").and_then(Value::as_i64)),
            made: made.is_some(),
            line,
            after: words(after, "after"),
            at: given.map(|(at, _)| hub.as_ref().and_then(|h| places.hub(h)).map_or(at, |(at, _)| at)),
            hand_in: hand_in.filter(|h| Some(h) != hub.as_ref()),
            hub,
            note,
        }
    }

    /// A new id for a note of kind `kind`, which nothing in `also` has.
    fn new_plan_id(&self, kind: &str, name: &str, also: &[&str]) -> String {
        let mut taken: BTreeSet<String> = self.notes_of(kind).map(|(key, _)| key.to_string()).collect();
        // Every Land's, as quests and units are named across them.
        for land in self.package.lands.values() {
            for kind in also {
                taken.extend(land.records.of(kind).map(|(id, _)| id.to_string()));
            }
        }
        new_id(name, [taken.len() as f64, 5.0, 0.0], &mut taken)
    }

    /// Adds a quest line named `name` to zone `zone`. Gives its key.
    pub fn add_quest_line(&mut self, zone: &str, name: &str) -> Result<String, String> {
        self.zone(zone)?;
        let key = self.new_plan_id("chains", name, &[]);
        self.plan_note(
            "chains",
            &key,
            json!({"name": name.trim(), "zone": zone, "quests": []}),
        )?;
        Ok(key)
    }

    /// Plans a quest named `name` in zone `zone`, at the end of line `line` if it's given. Gives
    /// the id its quest will have.
    pub fn add_protoquest(&mut self, zone: &str, name: &str, line: Option<&str>) -> Result<String, String> {
        self.zone(zone)?;
        if let Some(line) = line
            && !self.quest_plans(zone)?.lines.iter().any(|l| l.key == line)
        {
            return Err(format!("zone {zone} has no quest line {line}"));
        }
        let id = self.new_plan_id("quests", name, &[QUESTS]);
        self.plan_note("quests", &id, json!({"name": name.trim(), "zone": zone}))?;
        if line.is_some() {
            self.put_in_line(&id, line, None)?;
        }
        Ok(id)
    }

    /// The zone a protoquest's plan is in.
    fn plan_zone(&self, id: &str) -> Result<String, String> {
        let note = self.note(&format!("quests/{id}"));
        let quest = self.made_quest(id);
        let zones = [note, quest].into_iter().flatten().map(|r| text(r, "zone"));
        match (note.or(quest), zones.into_iter().find(|z| !z.is_empty())) {
            (None, _) => Err(format!("there's no protoquest {id}")),
            (_, None) => Err(format!("protoquest {id} says no zone")),
            (_, Some(zone)) => Ok(zone.to_string()),
        }
    }

    /// Moves protoquest `id` to line `line` of its zone, or out of every line for None. `index` is
    /// the place in the line it takes, counted before it's moved; None leaves it where it is in
    /// that line, or puts it at the end of another.
    pub fn put_in_line(&mut self, id: &str, line: Option<&str>, index: Option<usize>) -> Result<(), String> {
        let plans = self.quest_plans(&self.plan_zone(id)?)?;
        if let Some(line) = line
            && !plans.lines.iter().any(|l| l.key == line)
        {
            return Err(format!("its zone has no quest line {line}"));
        }
        for l in &plans.lines {
            let was = l.quests.iter().position(|q| q == id);
            let mut quests = l.quests.clone();
            quests.retain(|q| q != id);
            if Some(l.key.as_str()) == line {
                let at = match (index, was) {
                    (None, Some(_)) => continue,
                    (None, None) => quests.len(),
                    (Some(at), was) => at - usize::from(was.is_some_and(|was| was < at)),
                };
                quests.insert(at.min(quests.len()), id.to_string());
            } else if was.is_none() {
                continue;
            }
            self.plan_note("chains", &l.key, json!({ "quests": quests }))?;
        }
        if self.note(&format!("quests/{id}")).is_some() || line.is_some() {
            self.plan_note("quests", id, json!({ "chain": line }))?;
        }
        Ok(())
    }

    /// Takes away quest line `key`. Its protoquests stay, in no line.
    pub fn remove_quest_line(&mut self, key: &str) -> Result<(), String> {
        let id = format!("chains/{key}");
        if self.note(&id).is_none() {
            return Err(format!("there's no quest line {key}"));
        }
        let in_it: Vec<String> = self
            .notes_of("quests")
            .filter(|(_, n)| text(n, "chain") == key)
            .map(|(q, _)| q.to_string())
            .collect();
        for q in in_it {
            self.plan_note("quests", &q, json!({ "chain": null }))?;
        }
        self.change_note(&id, None).map(drop)
    }

    /// Takes away protoquest `id`'s plan, from its line and from what comes after it too. A quest
    /// made from it stays.
    pub fn remove_protoquest(&mut self, id: &str) -> Result<(), String> {
        let note = format!("quests/{id}");
        if self.note(&note).is_none() {
            return Err(format!("there's no protoquest {id}"));
        }
        for (kind, list) in [("chains", "quests"), ("quests", "after")] {
            let naming: Vec<(String, Vec<String>)> = self
                .notes_of(kind)
                .map(|(key, n)| (key.to_string(), words(n, list)))
                .filter(|(_, named)| named.iter().any(|q| q == id))
                .collect();
            for (key, mut named) in naming {
                named.retain(|q| q != id);
                self.plan_note(kind, &key, json!({ list: named }))?;
            }
        }
        self.change_note(&note, None).map(drop)
    }

    /// Makes a quest from protoquest `id`, with its id, name, level, zone and summary, and its
    /// giver when that's an NPC placed here. Gives the quest, which still needs the rest.
    pub fn make_quest(&mut self, id: &str) -> Result<Fields, String> {
        let plan = self.note(&format!("quests/{id}"));
        let plan = plan.ok_or_else(|| format!("there's no protoquest {id}"))?.clone();
        if self
            .package
            .lands
            .values()
            .any(|l| l.records.get(QUESTS, id).is_some())
        {
            return Err(format!("quest {id} is made already"));
        }
        let name = match text(&plan, "name") {
            "" => "New quest",
            name => name,
        };
        let mut quest = Fields::new();
        quest.insert("id".into(), json!(id));
        quest.insert("name".into(), json!(name));
        quest.insert("level".into(), json!(planned_level(&plan).unwrap_or(1)));
        for zone in [text(&plan, "zone")].into_iter().filter(|z| !z.is_empty()) {
            quest.insert("zone".into(), json!(zone));
        }
        let giver = text(&plan, "giver").trim().to_lowercase();
        let called = |u: &Unit| u.is_npc() && text(&u.settings, "name").to_lowercase() == giver;
        if !giver.is_empty()
            && let Some(npc) = self.units().into_iter().find(called)
        {
            quest.insert("giver".into(), json!(npc.id));
        }
        quest.insert("text".into(), json!({"summary": text(&plan, "summary")}));
        self.edit_quest(id, Some(quest))?;
        Ok(self.made_quest(id).expect("just made").clone())
    }

    /// Counts the quests with ids `ids` toward hub `hub`'s goal in place of the hub they counted
    /// toward, or toward none.
    pub fn link_quests(&mut self, ids: &[String], hub: Option<&str>) -> Result<(), String> {
        if let Some(hub) = hub {
            self.pin("hubs", hub)?;
        }
        let quest = |id: &String| {
            Ok((
                id.clone(),
                self.made_quest(id).ok_or(format!("no quest {id}"))?.clone(),
            ))
        };
        let quests: Vec<(String, Fields)> = ids.iter().map(quest).collect::<Result<_, String>>()?;
        for (id, mut quest) in quests {
            match hub {
                Some(hub) => drop(quest.insert("hub".into(), json!(hub))),
                None => drop(quest.remove("hub")),
            }
            self.edit_quest(&id, Some(quest))?;
        }
        Ok(())
    }

    /// The ids of the quests given in hub `hub`'s reach that don't count toward its goal.
    pub fn quests_near_hub(&self, hub: &str) -> Result<Vec<String>, String> {
        self.pin("hubs", hub)?;
        let places = self.places()?;
        let near = |q: &Fields| {
            let place = places.find("", text(q, "giver"), text(q, "giverObject"));
            place.is_some_and(|(_, near)| near.as_deref() == Some(hub))
        };
        let others = self
            .land_rows(QUESTS)
            .filter(|(_, q)| text(q, "hub") != hub && near(q));
        Ok(others.map(|(id, _)| id.to_string()).collect())
    }

    /// Zone `id`'s NPCs, those planned and then those placed, each by name. One placed is in the
    /// zone it stands in, and one planned in the zone its note names, or its hub is in.
    pub fn npc_plans(&mut self, id: &str) -> Result<Vec<NpcPlan>, String> {
        let zone = self.zone(id)?;
        let hubs = self.pins("hubs")?;
        let spot = |hub: &str| hubs.iter().find(|h| h.id == hub).map(|h| h.at);
        let units = self.units();
        let mut out = Vec::new();
        for u in units.iter().filter(|u| u.is_npc()) {
            let at = [u.at.0, u.at.2];
            if inside(&zone.points, at) {
                let name = self.unit_name(u);
                let note = self.note(&format!("npcs/{}", u.id)).cloned().unwrap_or_default();
                out.push(NpcPlan {
                    id: u.id.clone(),
                    name,
                    placed: true,
                    at: Some(at),
                    hub: Some(text(&note, "hub").to_string()).filter(|h| !h.is_empty()),
                    note,
                });
            }
        }
        for (key, note) in self.notes_of("npcs") {
            let at = spot(text(note, "hub"));
            let here = match text(note, "zone") {
                "" => at.is_some_and(|at| inside(&zone.points, at)),
                named => named == id,
            };
            if here && !units.iter().any(|u| u.id == key && u.is_npc()) {
                out.push(NpcPlan {
                    id: key.to_string(),
                    name: Some(text(note, "name"))
                        .filter(|n| !n.is_empty())
                        .unwrap_or(key)
                        .to_string(),
                    placed: false,
                    at,
                    hub: Some(text(note, "hub").to_string()).filter(|h| !h.is_empty()),
                    note: note.clone(),
                });
            }
        }
        out.sort_by(|a, b| (a.placed, &a.name, &a.id).cmp(&(b.placed, &b.name, &b.id)));
        Ok(out)
    }

    /// Plans an NPC named `name` in zone `zone`. Gives the id it'll have once it's placed.
    pub fn add_npc_plan(&mut self, zone: &str, name: &str) -> Result<String, String> {
        self.zone(zone)?;
        let id = self.new_plan_id("npcs", name, &["spawns"]);
        self.plan_note("npcs", &id, json!({"name": name.trim(), "zone": zone}))?;
        Ok(id)
    }

    /// Places planned NPC `id` as one of kind `npc`, with its id and name, as `place_unit` does.
    pub fn place_npc_plan(&mut self, id: &str, npc: &str, at: &[f64], yaw: f64) -> Result<Unit, String> {
        let note = self.note(&format!("npcs/{id}"));
        let name = text(
            note.ok_or_else(|| format!("there's no NPC planned as {id}"))?,
            "name",
        )
        .to_string();
        self.place_unit_as(Some((id, &name)), &Who::Npc(npc.to_string()), at, yaw)
    }
}

#[cfg(test)]
#[path = "questing_tests.rs"]
pub(crate) mod tests;
