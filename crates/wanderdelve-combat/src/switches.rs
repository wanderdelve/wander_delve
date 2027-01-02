//! What each place keeps of its own switches and fights: what's happened in an instanced Land's
//! copy that its switches' conditions ask about, which of them are on, the units held back till one
//! turns on, and on any place, which of its groups are fighting.
//!
//! A player there has a flag for each, `@<switch>` and `@fight/<group>` (`Present`), so what's
//! present by them comes and goes for movement, sight and drawing as flags do. A switch, once on,
//! stays on: for the run, or with its `fight` till that fight resets.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use wanderdelve_protocol::messages::QuestObject as ShownObject;
use wanderdelve_world::quests::QuestObject;
use wanderdelve_world::switches::{Facts, Switch, fight_flag, switch_flag};
use wanderdelve_world::{Creature, Placed};

use crate::ZoneGroup;
use crate::combat::Combat;
use crate::state::CombatState;

/// A unit kept back till its switch turns on.
#[derive(Debug, Clone)]
pub struct Held {
    pub id: i64,
    pub placing: Placed,
    pub creature: Arc<Creature>,
    pub zone: Option<ZoneGroup>,
}

/// What a place keeps of its switches and fights.
#[derive(Debug, Clone, Default)]
pub struct PlaceSwitches {
    pub switches: Arc<Vec<Switch>>,
    pub on: BTreeSet<String>,
    /// Its placed units by the groups they stand in.
    groups: BTreeMap<String, BTreeSet<String>>,
    died: BTreeSet<String>,
    used: BTreeSet<String>,
    /// The areas stood in, by how they're written.
    entered: BTreeSet<String>,
    phases: BTreeSet<(String, String)>,
    /// Its groups fighting now, each with those of its placed units fighting.
    pub fighting: BTreeMap<String, BTreeSet<String>>,
    held: Vec<Held>,
    /// The objects its switches ask to be used.
    pub levers: Vec<QuestObject>,
}

/// What a lever's key in `questObjects` starts with.
pub const LEVER: &str = "switch:";

/// One thing that's happened in a place.
#[derive(Debug, Clone)]
pub enum Fact {
    Died(String),
    Used(String),
    Entered(String),
    Phase(String, String),
}

/// How an area is kept among those stood in.
pub fn area_key(area: &[[f64; 2]]) -> String {
    format!("{area:?}")
}

impl Facts for PlaceSwitches {
    fn group_dead(&self, group: &str) -> bool {
        self.groups
            .get(group)
            .is_some_and(|all| !all.is_empty() && all.iter().all(|u| self.died.contains(u)))
    }
    fn used(&self, object: &str) -> bool {
        self.used.contains(object)
    }
    fn entered(&self, area: &[[f64; 2]]) -> bool {
        self.entered.contains(&area_key(area))
    }
    fn phase(&self, group: &str, phase: &str) -> bool {
        self.phases.contains(&(group.to_string(), phase.to_string()))
    }
    fn on(&self, switch: &str) -> bool {
        self.on.contains(switch)
    }
}

impl PlaceSwitches {
    /// Keeps `fact`, saying whether it's new.
    fn keep(&mut self, fact: Fact) -> bool {
        match fact {
            Fact::Died(u) => self.died.insert(u),
            Fact::Used(o) => self.used.insert(o),
            Fact::Entered(a) => self.entered.insert(a),
            Fact::Phase(g, p) => self.phases.insert((g, p)),
        }
    }

    /// Turns on every switch whose condition now holds, those that go by others among them, and
    /// gives those that came on.
    fn settle(&mut self) -> Vec<String> {
        let switches = self.switches.clone();
        let mut came = Vec::new();
        loop {
            let now: Vec<String> = switches
                .iter()
                .filter(|s| !self.on.contains(&s.id) && s.when.holds(self))
                .map(|s| s.id.clone())
                .collect();
            if now.is_empty() {
                return came;
            }
            self.on.extend(now.iter().cloned());
            came.extend(now);
        }
    }

    /// Its flags for a player there.
    fn flags(&self) -> impl Iterator<Item = String> + '_ {
        let on = self.on.iter().map(|s| switch_flag(s));
        on.chain(self.fighting.keys().map(|g| fight_flag(g)))
    }

    /// The areas its switches ask about that no one's stood in yet.
    fn areas_left(&self) -> Vec<Vec<[f64; 2]>> {
        let mut out = Vec::new();
        for s in self.switches.iter().filter(|s| !self.on.contains(&s.id)) {
            for area in s.when.named().areas {
                if !self.entered.contains(&area_key(area)) {
                    out.push(area.to_vec());
                }
            }
        }
        out
    }

    /// Sets the switches of `group`'s fight off, forgetting what's happened in it that they ask
    /// about but deaths. Says whether any was on.
    fn fight_resets(&mut self, group: &str) -> bool {
        let switches = self.switches.clone();
        let mut any = false;
        for s in switches.iter().filter(|s| s.fight == group) {
            any |= self.on.remove(&s.id);
            let named = s.when.named();
            for o in named.objects {
                self.used.remove(o);
            }
            for a in named.areas {
                self.entered.remove(&area_key(a));
            }
        }
        self.phases.retain(|(g, _)| g != group);
        any
    }
}

/// Every unit placed on a place with a group, by its group.
fn groups_of(placed: &[Placed]) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in placed.iter().filter(|p| !p.group.is_empty()) {
        out.entry(p.group.clone()).or_default().insert(p.id.clone());
    }
    out
}

impl<S: CombatState> Combat<S> {
    /// Gives place `key`, a copy of an instanced Land, its switches, all off, and the groups its
    /// units, `placed`, stand in.
    pub fn add_switches(&mut self, key: &str, switches: &[Switch], placed: &[Placed]) {
        let kept = self.switches.entry(key.to_string()).or_default();
        kept.switches = Arc::new(switches.to_vec());
        kept.groups = groups_of(placed);
    }

    /// Keeps a placed mob back, to come in under `id` when the switch its placing `appears` by
    /// turns on.
    pub fn hold_placed(&mut self, id: i64, p: &Placed, c: Arc<Creature>, zone: Option<ZoneGroup>) {
        let held = Held {
            id,
            placing: p.clone(),
            creature: c,
            zone,
        };
        self.switches
            .entry(p.continent.clone())
            .or_default()
            .held
            .push(held);
    }

    /// Whether switch `name` is on at place `key`.
    pub fn switch_on(&self, key: &str, name: &str) -> bool {
        self.switches.get(key).is_some_and(|k| k.on.contains(name))
    }

    /// The flags place `key` gives a player there: its switches on and its units fighting.
    pub fn place_flags(&self, key: &str) -> Vec<String> {
        self.switches
            .get(key)
            .map(|k| k.flags().collect())
            .unwrap_or_default()
    }

    /// Keeps `fact` at place `key`, a copy with switches, and turns on what it turns on.
    pub fn switch_fact(&mut self, key: &str, fact: Fact) {
        let Some(kept) = self.switches.get_mut(key) else {
            return;
        };
        if kept.switches.is_empty() || !kept.keep(fact) {
            return;
        }
        let came = kept.settle();
        if came.is_empty() {
            return;
        }
        let held = std::mem::take(&mut kept.held);
        let (now, later): (Vec<Held>, Vec<Held>) =
            held.into_iter().partition(|h| came.contains(&h.placing.appears));
        kept.held = later;
        for h in now {
            self.add_placed(h.id, &h.placing, h.creature, h.zone);
        }
        self.tell_place_flags(key);
    }

    /// A player having moved: the areas of its place's switches it's come into.
    pub fn entered_areas(&mut self, id: i64) {
        let Some(u) = self.units.get(&id) else {
            return;
        };
        let (key, at) = (u.body.continent.clone(), [u.body.at[0], u.body.at[2]]);
        let Some(kept) = self.switches.get(&key) else {
            return;
        };
        let into: Vec<String> = kept
            .areas_left()
            .iter()
            .filter(|a| wanderdelve_world::areas::in_polygon(a, at))
            .map(|a| area_key(a))
            .collect();
        for area in into {
            self.switch_fact(&key, Fact::Entered(area));
        }
    }

    /// A placed mob starting or stopping its fight, which its place's players see by its group's
    /// flag; one whose fight resets sets its group's fight's switches off.
    pub(crate) fn fight_changes(&mut self, m: i64, fighting: bool, resets: bool) {
        let Some((key, unit)) = self.placed_id(m) else {
            return;
        };
        let Some(group) = self.placed_group(m) else {
            return;
        };
        let kept = self.switches.entry(key.clone()).or_default();
        let mut changed = match fighting {
            true => {
                let was = kept.fighting.contains_key(&group);
                kept.fighting.entry(group.clone()).or_default().insert(unit);
                !was
            }
            false => match kept.fighting.get_mut(&group) {
                Some(units) => {
                    units.remove(&unit);
                    let over = units.is_empty();
                    if over {
                        kept.fighting.remove(&group);
                    }
                    over
                }
                None => false,
            },
        };
        if resets {
            changed |= kept.fight_resets(&group);
        }
        // What's used for its switches can be used again.
        changed |= resets && !kept.levers.is_empty();
        if changed {
            self.tell_place_flags(&key);
        }
    }

    /// Where a mob placed by hand stands, and its placing's id; None for an add or a summon.
    pub(crate) fn placed_id(&self, m: i64) -> Option<(String, String)> {
        let u = self.units.get(&m)?;
        let d = u.mob.as_ref()?;
        if d.placing.id.is_empty() || d.add.is_some() || d.summon.is_some() {
            return None;
        }
        Some((u.body.continent.clone(), d.placing.id.clone()))
    }

    /// The group a mob placed by hand stands in; None for one in none, an add or a summon.
    pub(crate) fn placed_group(&self, m: i64) -> Option<String> {
        self.placed_id(m)?;
        let group = &self.units.get(&m)?.mob.as_ref()?.placing.group;
        (!group.is_empty()).then(|| group.clone())
    }

    /// Tells everyone at place `key` the flags they have now, and what they can use.
    fn tell_place_flags(&mut self, key: &str) {
        for p in self.player_ids() {
            if self.units.get(&p).is_some_and(|u| u.body.continent == key) {
                self.send_flags(p);
                self.send_quest_objects(p);
            }
        }
    }

    /// The levers a player can use where it is: those of its place's switches not yet used and
    /// there for it, as `questObjects` shows them.
    pub(crate) fn levers_for(&self, id: i64) -> Vec<ShownObject> {
        let Some(key) = self.units.get(&id).map(|u| u.body.continent.clone()) else {
            return Vec::new();
        };
        let Some(kept) = self.switches.get(&key) else {
            return Vec::new();
        };
        kept.levers
            .iter()
            .filter(|o| !kept.used.contains(&o.id) && self.object_there(id, &o.id, [o.x, o.z]))
            .map(|o| ShownObject {
                key: format!("{LEVER}{}", o.id),
                r#type: o.r#type.clone(),
                at: [o.x, o.z],
                label: "Use".into(),
                reach: crate::quests::object_reach(o),
                ..ShownObject::default()
            })
            .collect()
    }

    /// A player using lever `id` at its place, in reach and there for it: what it turns on comes on.
    /// Says whether `key` was a lever's.
    pub(crate) fn use_lever(&mut self, id: i64, key: &str) -> bool {
        let Some(lever) = key.strip_prefix(LEVER) else {
            return false;
        };
        let Some(u) = self.units.get(&id) else {
            return true;
        };
        let (place, at) = (u.body.continent.clone(), u.body.at);
        let Some(o) = self
            .switches
            .get(&place)
            .and_then(|k| k.levers.iter().find(|o| o.id == lever && !k.used.contains(&o.id)))
            .cloned()
        else {
            self.answer(id, "error", "You can't use that.");
            return true;
        };
        if !self.object_there(id, &o.id, [o.x, o.z]) {
            self.answer(id, "error", "You can't use that.");
            return true;
        }
        if crate::quests::from_object(at, &o) > crate::quests::object_reach(&o) {
            self.answer(id, "error", "You're too far away to use that.");
            return true;
        }
        self.switch_fact(&place, Fact::Used(o.id.clone()));
        self.tell_place_flags(&place);
        true
    }
}
