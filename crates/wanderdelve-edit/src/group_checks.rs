//! What isn't ready of a dungeon's groups and patrols, and the units placed in them that don't
//! match their group's tags, which are listed without keeping it from being ready.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::Editing;
use crate::groups::{FIGHTS, Group, MIXED, ROLES, masses_under};
use crate::ready::Found;
use crate::units::Unit;

/// Where `g` is gone to and ringed.
fn spot(g: &Group) -> Found {
    Found {
        kind: "group",
        id: g.id.clone(),
        name: g.name.clone(),
        at: Some([g.at[0], g.at[2]]),
        spots: g.points(),
        ..Found::default()
    }
}

/// The group unit `u` is in, if any.
fn group_of(u: &Unit) -> Option<String> {
    u.settings.get("group").and_then(Value::as_str).map(String::from)
}

/// Unit `u`, wrong for `why`, said as `say`, with one fix.
fn unit_found(u: &Unit, why: &str, say: String, fix: &str) -> Found {
    Found {
        kind: "unit",
        id: u.id.clone(),
        name: format!("Unit {}", u.kind()),
        why: why.into(),
        say,
        fixes: vec![fix.into()],
        at: Some([u.at.0, u.at.2]),
        ..Found::default()
    }
}

impl Editing {
    /// What isn't ready of the flow's groups and patrols, once it has any: groups whose kept masses
    /// aren't where they stand, groups in no mass, patrols walking out of every mass, tags that
    /// aren't group tags, and graph spaces holding more or fewer groups than their encounters. Once
    /// a unit is in a group, groups with no units and the flow's creatures in no group too; NPCs
    /// need none. In a dungeon of more than one size, each group needs units in each, and a group
    /// with a boss in one size needs one in every size. Units naming a group there isn't are the
    /// Land's to find (`units_in_no_group`).
    pub(crate) fn groups_not_ready(&mut self) -> Vec<Found> {
        let (Ok(groups), Ok(masses), Ok(graph)) = (self.groups(), self.masses(), self.graph()) else {
            return Vec::new();
        };
        if groups.is_empty() {
            return Vec::new();
        }
        let known = self.group_tags();
        let mut out = Vec::new();
        for g in &groups {
            if masses_under(&g.points(), &masses) != g.masses {
                out.push(Found {
                    why: "stale".into(),
                    say: "the masses it keeps aren't the ones it stands in".into(),
                    fixes: vec!["change it, or the mass, with delvedit to set them again".into()],
                    ..spot(g)
                });
            }
            let outside = g
                .points()
                .into_iter()
                .filter(|&p| !masses.iter().any(|m| m.holds(p)));
            let outside: Vec<[f64; 3]> = outside.collect();
            if !outside.is_empty() {
                let say = match g.is_patrol() {
                    true => "its path goes out of every mass",
                    false => "it stands in no mass",
                };
                out.push(Found {
                    why: "massless".into(),
                    say: say.into(),
                    fixes: vec!["move it into a mass".into()],
                    spots: outside,
                    ..spot(g)
                });
            }
            let unknown: Vec<&str> = g
                .tags
                .iter()
                .filter(|t| !known.contains(t))
                .map(String::as_str)
                .collect();
            if !unknown.is_empty() {
                out.push(Found {
                    why: "unknown-tag".into(),
                    say: format!("{} isn't a group tag", unknown.join(", ")),
                    fixes: vec!["take it away, or use one `group tags` lists".into()],
                    ..spot(g)
                });
            }
        }
        for space in &graph.spaces {
            let held = groups.iter().filter(|g| {
                let first = g.masses.first();
                let m = first.and_then(|id| masses.iter().find(|m| &m.id == id));
                !g.is_patrol() && m.is_some_and(|m| m.space.as_deref() == Some(space.id.as_str()))
            });
            let held = held.count() as u32;
            if held != space.encounters {
                out.push(Found {
                    kind: "space",
                    id: space.id.clone(),
                    name: format!("Space {}", space.name),
                    why: "encounters".into(),
                    say: format!(
                        "it's to hold {} group{} and its masses hold {held}",
                        space.encounters,
                        if space.encounters == 1 { "" } else { "s" }
                    ),
                    fixes: vec!["add or take away groups in its masses, or change its encounters".into()],
                    ..Found::default()
                });
            }
        }
        let ids: BTreeSet<&str> = groups.iter().map(|g| g.id.as_str()).collect();
        let units = self.units();
        // Units are the last stage: till one is put in a group, none is looked for.
        let started = units
            .iter()
            .any(|u| group_of(u).is_some_and(|g| ids.contains(g.as_str())));
        for u in &units {
            // Only a flow's own creatures need its groups: those standing in its masses.
            let at = match u.at.1 {
                Some(y) => vec![u.at.0, y, u.at.2],
                None => vec![u.at.0, u.at.2],
            };
            let here = self.point_at(&at).ok();
            let ours = here.is_some_and(|p| masses.iter().any(|m| m.holds(p)));
            if started && ours && !u.is_npc() && group_of(u).is_none() {
                out.push(unit_found(
                    u,
                    "ungrouped",
                    "it's in no group".into(),
                    "put it in a group with unit change --group ID",
                ));
            }
        }
        if started {
            let sizes = self.sizes();
            for g in &groups {
                let inside: Vec<&Unit> = units
                    .iter()
                    .filter(|u| group_of(u).as_deref() == Some(g.id.as_str()))
                    .collect();
                if inside.is_empty() {
                    out.push(Found {
                        why: "empty".into(),
                        say: "no unit is in it".into(),
                        fixes: vec!["place units in it, or take it away".into()],
                        ..spot(g)
                    });
                    continue;
                }
                out.extend(self.sizes_not_ready(g, &inside, &sizes));
            }
        }
        out
    }

    /// What group `g`, with units `inside`, lacks in a dungeon of sizes `sizes`: units in each
    /// size, and where it has a boss in one size, a boss in each.
    fn sizes_not_ready(&mut self, g: &Group, inside: &[&Unit], sizes: &[i64]) -> Vec<Found> {
        if sizes.len() < 2 {
            return Vec::new();
        }
        let mut with_units = BTreeSet::new();
        let mut with_boss = BTreeSet::new();
        for u in inside {
            let size = self.size_of(u);
            with_units.insert(size);
            let boss = self
                .unit_kind(u.is_npc(), u.kind())
                .is_some_and(|k| u.classification(&k) == "boss");
            if boss {
                with_boss.insert(size);
            }
        }
        let missing = |has: &BTreeSet<i64>| -> Vec<String> {
            sizes
                .iter()
                .filter(|s| !has.contains(s))
                .map(i64::to_string)
                .collect()
        };
        let mut out = Vec::new();
        let empty = missing(&with_units);
        if !empty.is_empty() {
            out.push(Found {
                why: "empty-size".into(),
                say: format!("no unit is in it in size {}", empty.join(", ")),
                fixes: vec!["place units in it in that size, or copy them from another size".into()],
                ..spot(g)
            });
        }
        let bossless = missing(&with_boss);
        if !with_boss.is_empty() && !bossless.is_empty() {
            out.push(Found {
                why: "bossless-size".into(),
                say: format!("its boss has no unit in size {}", bossless.join(", ")),
                fixes: vec!["place its boss in that size, with a creature of its own for it".into()],
                ..spot(g)
            });
        }
        out
    }

    /// The units naming a group that isn't one of `groups`, and those in a size the Land doesn't
    /// come in.
    pub(crate) fn units_in_no_group(&self, groups: &BTreeSet<String>) -> Vec<Found> {
        let mut out = Vec::new();
        let sizes = self.sizes();
        for u in self.units() {
            if u.size() != 0 && !sizes.contains(&u.size()) {
                let listed: Vec<String> = sizes.iter().map(i64::to_string).collect();
                out.push(unit_found(
                    &u,
                    "no-size",
                    format!(
                        "it's in size {}, which the dungeon doesn't come in ({})",
                        u.size(),
                        listed.join(", ")
                    ),
                    "set its size to one the dungeon has, or add that size to it",
                ));
            }
            match group_of(&u) {
                Some(group) if !groups.contains(&group) => out.push(unit_found(
                    &u,
                    "no-group",
                    format!("its group {group} isn't there"),
                    "set its group to one there is, or take it away",
                )),
                _ => {}
            }
        }
        out
    }

    /// The open dungeon's creatures whose family or roles their group's tags leave out, where the
    /// group names any families or roles and isn't tagged mixed. Listed, but they don't keep it from
    /// being ready.
    pub(crate) fn groups_noted(&mut self) -> Vec<Found> {
        let Ok(groups) = self.groups() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for u in self.units() {
            let Some(group) = u.settings.get("group").and_then(Value::as_str) else {
                continue;
            };
            let Some(g) = groups.iter().find(|g| g.id == group) else {
                continue;
            };
            if u.is_npc() || g.tags.iter().any(|t| t == MIXED) {
                continue;
            }
            let roles: Vec<&str> = g
                .tags
                .iter()
                .map(String::as_str)
                .filter(|t| ROLES.contains(t))
                .collect();
            let families: Vec<&str> = g
                .tags
                .iter()
                .map(String::as_str)
                .filter(|t| !ROLES.contains(t) && !FIGHTS.contains(t))
                .collect();
            let Some(c) = self.among().named("creatures", &u.creature).cloned() else {
                continue;
            };
            let family = c.get("family").and_then(Value::as_str).unwrap_or("");
            let tags: Vec<&str> = match c.get("tags").and_then(Value::as_array) {
                Some(tags) => tags.iter().filter_map(Value::as_str).collect(),
                None => Vec::new(),
            };
            let mut say = Vec::new();
            if !families.is_empty() && !families.contains(&family) {
                say.push(format!(
                    "its family {family:?} isn't one of {}",
                    families.join(", ")
                ));
            }
            if !roles.is_empty() && !tags.iter().any(|t| roles.contains(t)) {
                say.push(format!("it isn't a {}", roles.join(" or ")));
            }
            if !say.is_empty() {
                out.push(Found {
                    kind: "unit",
                    id: u.id.clone(),
                    name: format!("Unit {} in {}", u.kind(), g.name),
                    why: "off-tags".into(),
                    say: say.join("; "),
                    fixes: vec![
                        "place a creature its tags name, add its family or role to them, or tag it mixed"
                            .into(),
                    ],
                    at: Some([u.at.0, u.at.2]),
                    ..Found::default()
                });
            }
        }
        out
    }
}
