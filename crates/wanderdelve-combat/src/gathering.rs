//! Gathering nodes and skinning (game/gathering.go): each continent's gathering points hold a
//! zone's nodes, a profession's up to its target at once, each at a free point picked at random
//! and of a kind rolled from those the point allows. Nodes are shared: everyone near can gather
//! one once. The first gather leaves it up NODE_LINGER longer for the rest, then it goes, and
//! another comes at a free point in its zone NODE_BACK_MIN to NODE_BACK_MAX later. Skinning a
//! body works the same way, once a body, by anyone, looted or not.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use wanderdelve_protocol::messages::{
    GatherNode, NodesFromServer, ObjectUsingFromServer, ServerMessage, SkinnableFromServer,
};
use wanderdelve_rules::items::Entry;
use wanderdelve_world::gathering::GatherPoint;
use wanderdelve_world::professions::{Corpse, Gathered, Node, Profession, corpse_skill};

use crate::combat::Combat;
use crate::lore::Using;
use crate::minds::nearby;
use crate::quests::USE_REACH_FT;
use crate::state::CombatState;
use crate::time::{Duration, MINUTE, SECOND, Time, seconds};

/// Seconds a gather takes.
pub const GATHER_TIME: f64 = 1.5;
/// How near a node's middle you have to be to gather it.
pub const NODE_REACH_FT: f64 = USE_REACH_FT + 3.0;
/// How long a node stays after it's first gathered.
pub const NODE_LINGER: Duration = 60 * SECOND;
/// How soon a gone node comes back, at the soonest, and at the latest.
pub const NODE_BACK_MIN: Duration = 3 * MINUTE;
pub const NODE_BACK_MAX: Duration = 10 * MINUTE;
/// A node's key, in useObject, before its point's id.
pub const NODE_PREFIX: &str = "node:";
/// A body's key, in useObject, before its id.
pub const SKIN_PREFIX: &str = "skin:";
/// Skill over a node's need that still always gives skill.
pub const GATHER_ORANGE: i64 = 25;
/// How near a body you have to be to skin it.
const SKIN_REACH_FT: f64 = 10.0;

/// A zone's points for one profession, on a continent, and the nodes up at them.
#[derive(Debug, Clone, Default)]
pub struct GatherGroup {
    pub continent: String,
    pub zone: String,
    pub profession: Arc<Profession>,
    pub levels: Option<[i64; 2]>,
    pub points: Vec<GatherPoint>,
    pub target: usize,
    /// The nodes up, by the point's place in points.
    pub up: BTreeMap<usize, LiveNode>,
    /// When gone nodes come back, one each.
    pub back: Vec<Time>,
}

/// A node up at a point.
#[derive(Debug, Clone, Default)]
pub struct LiveNode {
    pub node: Node,
    /// The players who've gathered it.
    pub gathered: BTreeSet<i64>,
    /// When it goes, once someone's gathered it.
    pub goes_at: Option<Time>,
}

/// The nodes up in the world.
#[derive(Debug, Clone, Default)]
pub struct Nodes {
    pub groups: Vec<GatherGroup>,
}

fn node_key(group: &GatherGroup, point: usize) -> String {
    format!("{NODE_PREFIX}{}", group.points[point].id)
}

/// How likely a gather that needs `need` skill, and stops giving skill at `gray`, raises a skill.
pub fn gather_skill_chance(need: i64, gray: i64, skill: i64) -> f64 {
    let orange = need + GATHER_ORANGE;
    if skill >= gray {
        0.0
    } else if skill < orange || gray <= orange {
        1.0
    } else {
        (gray - skill) as f64 / (gray - orange) as f64
    }
}

impl<S: CombatState> Combat<S> {
    /// Puts up each zone's nodes, as the world's professions come.
    pub(crate) fn start_gathering(&mut self) {
        let w = self.crafts.world.clone();
        let mut groups = Vec::new();
        for (continent, g) in &w.gathering {
            let mut by: BTreeMap<(String, String), usize> = BTreeMap::new();
            let mut order: Vec<GatherGroup> = Vec::new();
            for pt in &g.points {
                let Some(pr) = w.professions.get(&pt.profession) else {
                    continue;
                };
                let zone = w.zone_at(continent, pt.at[0], pt.at[1]);
                let (zid, levels) = zone.map_or((String::new(), None), |z| (z.id.clone(), z.levels));
                let k = (zid.clone(), pt.profession.clone());
                let i = *by.entry(k).or_insert_with(|| {
                    order.push(GatherGroup {
                        continent: continent.clone(),
                        zone: zid,
                        profession: pr.clone(),
                        levels,
                        ..GatherGroup::default()
                    });
                    order.len() - 1
                });
                order[i].points.push(pt.clone());
            }
            for mut group in order {
                group.target = g.target(&group.zone, &group.profession.id, group.points.len());
                for _ in 0..group.target {
                    self.spawn_node(&mut group);
                }
                groups.push(group);
            }
        }
        self.crafts.nodes.groups = groups;
    }

    /// Puts a node up at a free point of a group, picked at random, of a kind rolled from those
    /// the point allows. It says whether there was a free point with a kind to put there.
    fn spawn_node(&mut self, group: &mut GatherGroup) -> bool {
        let free: Vec<usize> = (0..group.points.len())
            .filter(|i| !group.up.contains_key(i))
            .collect();
        if free.is_empty() {
            return false;
        }
        let i = free[(((self.roll)() * free.len() as f64) as usize).min(free.len() - 1)];
        let kinds = group.profession.nodes_for(&group.points[i], group.levels);
        if kinds.is_empty() {
            return false;
        }
        let node = kinds[(((self.roll)() * kinds.len() as f64) as usize).min(kinds.len() - 1)].clone();
        group.up.insert(
            i,
            LiveNode {
                node,
                ..LiveNode::default()
            },
        );
        true
    }

    /// The group and point of the node with a key.
    fn node_at(&self, key: &str) -> Option<(usize, usize)> {
        self.crafts
            .nodes
            .groups
            .iter()
            .enumerate()
            .find_map(|(g, group)| {
                group
                    .up
                    .keys()
                    .find(|p| node_key(group, **p) == key)
                    .map(|p| (g, *p))
            })
    }

    /// Takes away nodes whose time's up and brings back those due, as combat ticks, and tells the
    /// players near each.
    pub(crate) fn check_nodes(&mut self, now: Time) {
        let mut changed = Vec::new();
        let mut groups = std::mem::take(&mut self.crafts.nodes.groups);
        for group in &mut groups {
            let gone: Vec<usize> = group
                .up
                .iter()
                .filter(|(_, n)| n.goes_at.is_some_and(|t| !now.before(t)))
                .map(|(i, _)| *i)
                .collect();
            for i in gone {
                group.up.remove(&i);
                let back =
                    NODE_BACK_MIN + ((self.roll)() * (NODE_BACK_MAX - NODE_BACK_MIN) as f64) as Duration;
                group.back.push(now.add(back));
                changed.push((group.continent.clone(), group.points[i].at));
            }
            let mut kept = Vec::new();
            for at in std::mem::take(&mut group.back) {
                if now.before(at) || group.up.len() >= group.target {
                    kept.push(at);
                    continue;
                }
                let before: BTreeSet<usize> = group.up.keys().copied().collect();
                if self.spawn_node(group) {
                    for i in group.up.keys().filter(|i| !before.contains(i)) {
                        changed.push((group.continent.clone(), group.points[*i].at));
                    }
                }
            }
            group.back = kept;
        }
        self.crafts.nodes.groups = groups;
        for (continent, at) in changed {
            self.nodes_changed(&continent, at);
        }
    }

    /// Tells the players near a spot what nodes they see.
    fn nodes_changed(&mut self, continent: &str, at: [f64; 2]) {
        for id in self.player_ids() {
            let near = self
                .units
                .get(&id)
                .is_some_and(|u| u.body.continent == continent && nearby(u.body.at, [at[0], 0.0, at[1]]));
            if near {
                self.send_nodes(id);
            }
        }
    }

    /// How far off a player's statuses reveal each profession's nodes, by profession.
    fn revealed(&self, id: i64) -> BTreeMap<String, f64> {
        let mut out: BTreeMap<String, f64> = BTreeMap::new();
        let Some(u) = self.units.get(&id) else { return out };
        for held in u.statuses.values() {
            for e in held.def.effects.iter().filter(|e| e.r#type == "revealGathering") {
                let r = out.entry(e.profession.clone()).or_default();
                *r = r.max(e.radius);
            }
        }
        out
    }

    /// Whether any of a player's statuses reveals gathering nodes.
    pub fn reveals_nodes(&self, id: i64) -> bool {
        !self.revealed(id).is_empty()
    }

    /// Tells a player the nodes it sees again when a status that reveals them comes or goes.
    pub(crate) fn reveal_changed(&mut self, id: i64, def: &wanderdelve_rules::combat::Status) {
        if def.effects.iter().any(|e| e.r#type == "revealGathering") {
            self.send_nodes(id);
        }
    }

    /// Tells a player the nodes it sees, if they've changed since it was last told: those up
    /// near it, on its continent, that it hasn't gathered, and farther those its statuses reveal.
    pub fn send_nodes(&mut self, id: i64) {
        let Some(u) = self.units.get(&id) else { return };
        let (continent, at) = (u.body.continent.clone(), u.body.at);
        let reveal = self.revealed(id);
        let mut nodes = Vec::new();
        for group in self
            .crafts
            .nodes
            .groups
            .iter()
            .filter(|g| g.continent == continent)
        {
            for (i, n) in &group.up {
                let pt = &group.points[*i];
                let d = (pt.at[0] - at[0]).hypot(pt.at[1] - at[2]);
                let near = nearby([pt.at[0], 0.0, pt.at[1]], at);
                let revealed = reveal.get(&group.profession.id).is_some_and(|r| d <= *r);
                if n.gathered.contains(&id) || !(near || revealed) {
                    continue;
                }
                nodes.push(GatherNode {
                    key: node_key(group, *i),
                    node: n.node.id.clone(),
                    name: n.node.name.clone(),
                    profession: group.profession.id.clone(),
                    r#type: n.node.object.clone(),
                    at: pt.at,
                    y: pt.y,
                    reach: NODE_REACH_FT,
                    time: GATHER_TIME,
                    need: n.node.needs_skill(),
                    revealed,
                });
            }
        }
        nodes.sort_by(|a, b| a.key.cmp(&b.key));
        let sent = serde_json::to_string(&nodes).unwrap_or_default();
        let c = self.crafter_mut(id);
        if sent == c.nodes_sent || (c.nodes_sent.is_empty() && nodes.is_empty()) {
            return; // nothing's changed, or there's never been anything to see
        }
        c.nodes_sent = sent;
        self.send(id, &ServerMessage::Nodes(NodesFromServer { nodes }));
    }

    /// The most skill a profession's gathering tools in a player's bags add, and whether it has
    /// one at all: the profession's own tool or an item that's one of its tools.
    pub(crate) fn tool_bonus(&self, id: i64, pr: &Profession) -> (i64, bool) {
        let b = self.bags(id);
        let mut has = pr
            .gathers
            .as_ref()
            .is_some_and(|g| !g.tool.is_empty() && b.holding(&g.tool) > 0);
        let mut best = 0;
        for e in b.carried().flatten().filter(|e| e.rolled.is_none()) {
            let (it, ok) = self.loot.items.resolve(e);
            if let Some(t) = it.gather_tool.as_ref().filter(|t| ok && t.profession == pr.id) {
                best = best.max(t.bonus);
                has = true;
            }
        }
        (best, has)
    }

    /// A player's skill in a profession with what its knacks, tools and boosts add.
    pub(crate) fn gather_skill(&self, id: i64, pr: &Profession) -> i64 {
        let Some(c) = self.crafter(id) else { return 0 };
        let mut skill = self.skill_in(id, &pr.id) + self.tool_bonus(id, pr).0;
        if let Some((more, until)) = c.boosts.get(&pr.id)
            && until.after(self.now())
        {
            skill += more;
        }
        skill
    }

    /// Why a player can't gather from a node or a body for a profession now, or "". need is the
    /// skill it takes.
    fn gather_check(&self, id: i64, pr: &Profession, need: i64, what: &str) -> String {
        if !self.crafter(id).is_some_and(|c| c.known.contains_key(&pr.id)) {
            return format!("You need {} to gather from {what}.", pr.name);
        }
        let tool = pr.gathers.as_ref().map(|g| g.tool.as_str()).unwrap_or_default();
        if !tool.is_empty() && !self.tool_bonus(id, pr).1 {
            let name = self
                .loot
                .items
                .items
                .get(tool)
                .map_or(tool.to_string(), |it| it.name.clone());
            return format!("You need a {name}.");
        }
        if self.gather_skill(id, pr) < need {
            return format!("You need {need} {} skill to gather from {what}.", pr.name);
        }
        String::new()
    }

    /// Starts gathering from a node or skinning a body (useObject). It says whether the key was
    /// one of those.
    pub fn start_gather(&mut self, id: i64, key: &str) -> bool {
        let Some(u) = self.units.get(&id) else {
            return false;
        };
        let at = u.body.at;
        let (label, profession) = if key.starts_with(NODE_PREFIX) {
            let found = self.node_at(key).map(|(g, p)| {
                let group = &self.crafts.nodes.groups[g];
                (group.profession.clone(), group.points[p].at, group.up[&p].clone())
            });
            let Some((pr, spot, n)) = found.filter(|f| !f.2.gathered.contains(&id)) else {
                self.answer(id, "error", "There's nothing there to gather.");
                return true;
            };
            if (at[0] - spot[0]).hypot(at[2] - spot[1]) > NODE_REACH_FT {
                self.answer(id, "error", "You're too far away to gather that.");
                return true;
            }
            let why = self.gather_check(id, &pr, n.node.needs_skill(), &n.node.name);
            if !why.is_empty() {
                self.answer(id, "error", &why);
                return true;
            }
            (n.node.name.clone(), pr.id.clone())
        } else if key.starts_with(SKIN_PREFIX) {
            let Some((m, pr, _)) = self.skinnable_body(id, key) else {
                self.answer(id, "error", "You can't skin that.");
                return true;
            };
            let Some(body) = self.units.get(&m) else {
                return true;
            };
            let (name, level, there) = (body.body.name.clone(), body.body.level, body.body.at);
            if (at[0] - there[0]).hypot(at[2] - there[2]) > SKIN_REACH_FT {
                self.answer(id, "error", "You're too far away to skin that.");
                return true;
            }
            let why = self.gather_check(id, &pr, corpse_skill(level).0, &name);
            if !why.is_empty() {
                self.answer(id, "error", &why);
                return true;
            }
            (format!("Skinning {name}"), pr.id.clone())
        } else {
            return false;
        };
        let took = self.knack_time(id, &profession, GATHER_TIME);
        let health = self.units.get(&id).map_or(0.0, |u| u.health);
        self.lore_mut(id).using = Some(Using {
            key: key.to_string(),
            until: self.now().add(seconds(took)),
            gather: true,
            health,
            ..Using::default()
        });
        self.send(
            id,
            &ServerMessage::ObjectUsing(ObjectUsingFromServer { label, time: took }),
        );
        true
    }

    /// The body a skin key names, if a player could skin it: a dead mob not yet skinned, with the
    /// player's profession that gathers from corpses and what it gets from it.
    fn skinnable_body(&self, id: i64, key: &str) -> Option<(i64, Arc<Profession>, Corpse)> {
        let m: i64 = key.strip_prefix(SKIN_PREFIX)?.parse().ok()?;
        let continent = &self.units.get(&id)?.body.continent;
        let u = self.units.get(&m)?;
        let d = u.mob.as_ref()?;
        let c = d.creature.as_ref()?;
        if !u.body.dead || d.skinned || &u.body.continent != continent {
            return None;
        }
        let w = &self.crafts.world;
        for pid in self.crafter(id)?.known.keys() {
            let Some(pr) = w.professions.get(pid).filter(|p| p.gathers_from("corpse")) else {
                continue;
            };
            if let Some(k) = pr.corpse_of(c, u.body.level) {
                return Some((m, pr.clone(), k.clone()));
            }
        }
        None
    }

    /// Whether any of the world's professions gets something from a mob's body.
    pub fn can_be_skinned(&self, m: i64) -> bool {
        let Some(u) = self.units.get(&m) else { return false };
        let Some(d) = u.mob.as_ref() else { return false };
        let Some(c) = d.creature.as_ref() else {
            return false;
        };
        if d.skinned || !c.skinnable || d.yields() {
            return false;
        }
        self.crafts
            .world
            .professions
            .values()
            .any(|p| p.gathers_from("corpse") && p.corpse_of(c, u.body.level).is_some())
    }

    /// Stops a gather when its player's hurt, as combat ticks. A rise in health raises the mark,
    /// so only a fall below the best since it began counts. It says whether it stopped it.
    pub(crate) fn check_gather(&mut self, id: i64) -> bool {
        let health = self.units.get(&id).map_or(0.0, |u| u.health);
        let Some(u) = self
            .lore_mut(id)
            .using
            .as_mut()
            .filter(|u| u.gather || u.climb.is_some())
        else {
            return false;
        };
        if health > u.health {
            u.health = health;
        }
        if health < u.health - 0.5 {
            self.stop_using(id);
            self.answer(id, "error", "Interrupted.");
            return true;
        }
        false
    }

    /// Gives a player what a gather it's finished gets it.
    pub(crate) fn finish_gather(&mut self, id: i64, key: &str) {
        if key.starts_with(SKIN_PREFIX) {
            let Some((m, pr, corpse)) = self.skinnable_body(id, key) else {
                return;
            };
            let (need, gray) = corpse_skill(self.units.get(&m).map_or(1, |u| u.body.level));
            if !self.give_gathered(id, &corpse.loot) {
                return;
            }
            if let Some(d) = self.mob_mut(m) {
                d.skinned = true;
            }
            let msg = ServerMessage::Skinnable(SkinnableFromServer { id: m, has: false });
            self.tell_of(m, &msg);
            self.state.worked(id, "gather", &pr.id, "");
            self.gather_skill_up(id, &pr, need, gray);
            return;
        }
        let Some((g, p)) = self.node_at(key) else { return };
        let group = &self.crafts.nodes.groups[g];
        let (pr, n) = (group.profession.clone(), group.up[&p].clone());
        if n.gathered.contains(&id) || !self.give_gathered(id, &n.node.loot) {
            return;
        }
        let now = self.now();
        if let Some(live) = self.crafts.nodes.groups[g].up.get_mut(&p) {
            live.gathered.insert(id);
            live.goes_at.get_or_insert(now.add(NODE_LINGER));
        }
        self.send_nodes(id);
        self.state.worked(id, "gather", &pr.id, &n.node.id);
        self.gather_skill_up(id, &pr, n.node.needs_skill(), n.node.grays_at());
    }

    /// Gives a player what a node or body yields, each of its loot its chance of the time. It
    /// says whether it all went into the bags.
    fn give_gathered(&mut self, id: i64, loot: &[Gathered]) -> bool {
        for g in loot {
            if g.chance > 0.0 && (self.roll)() >= g.chance {
                continue;
            }
            let n = self.gathered_count(g.count);
            if n <= 0 {
                continue;
            }
            let e = Entry {
                item: g.item.clone(),
                ..Entry::default()
            };
            if let Err(why) = self.give(id, &e, n) {
                self.answer(id, "error", &why);
                return false;
            }
        }
        true
    }

    /// Raises a player's skill from a gather that needed `need` and stops giving skill at `gray`.
    fn gather_skill_up(&mut self, id: i64, pr: &Profession, need: i64, gray: i64) {
        let Some(skill) = self
            .crafter(id)
            .and_then(|c| c.known.get(&pr.id))
            .map(|k| k.skill)
        else {
            return;
        };
        self.raise_skill(id, pr, gather_skill_chance(need, gray, skill));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathering_raises_skill_less_often_toward_gray() {
        let got = [1, 25, 50, 75, 90].map(|skill| gather_skill_chance(1, 75, skill));
        assert_eq!(got[..2], [1.0, 1.0]);
        assert!((got[2] - 0.5).abs() < 0.02, "{got:?}");
        assert_eq!(got[3..], [0.0, 0.0]);
    }
}
