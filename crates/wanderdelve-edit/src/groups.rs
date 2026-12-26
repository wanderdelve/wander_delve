//! Making and changing a dungeon's groups and patrols: the stage after its floor plans, where each
//! fight will be before any unit is placed. A group keeps the masses it stands in, so nothing has to
//! work them out again, and is named for them till it's given a name. Each change is one in the
//! stroke.

use std::collections::BTreeSet;

use serde_json::Map;
pub use wanderdelve_world::groups::{
    Difficulty, FIGHTS, GROUPS, Group, MIXED, RADIUS_FT, ROLES, WIDE_PAST, name_stem,
};

use crate::Editing;
use crate::ids::from_name;
use crate::masses::Mass;
use crate::units::Unit;

/// How far apart a patrol's path is looked at for the masses it crosses, ft.
const CROSSING_STEP_FT: f64 = 1.0;

/// What to set of a group: each part given. An empty name goes back to one made from its masses,
/// an empty note takes it away, and an empty path makes a patrol a group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupChange {
    pub name: Option<String>,
    pub at: Option<[f64; 3]>,
    pub radius: Option<f64>,
    pub difficulty: Option<Difficulty>,
    pub tags: Option<Vec<String>>,
    pub path: Option<Vec<[f64; 3]>>,
    pub note: Option<String>,
}

/// The masses of `masses` that points `points` stand in: the one holding the first point for a
/// group, or every one a path through them crosses, in the order it crosses them. Where a point is
/// held by several, it stands in the one with the highest floor.
pub fn masses_under(points: &[[f64; 3]], masses: &[Mass]) -> Vec<String> {
    // A point on a floor touches the ceiling under it too: the mass it stands on is the highest
    // holding it.
    let holding = |p: [f64; 3]| {
        let holders = masses.iter().filter(|m| m.holds(p));
        let top = holders.fold(None::<&Mass>, |best, m| match best {
            Some(b) if b.at[1] >= m.at[1] => Some(b),
            _ => Some(m),
        });
        top.map(|m| m.id.clone())
    };
    let mut out: Vec<String> = Vec::new();
    let mut add = |p: [f64; 3]| {
        if let Some(id) = holding(p)
            && out.last() != Some(&id)
        {
            out.push(id);
        }
    };
    let Some(&first) = points.first() else {
        return out;
    };
    add(first);
    for leg in points.windows(2) {
        let [a, b] = [leg[0], leg[1]];
        let long = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let steps = (long / CROSSING_STEP_FT).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            add([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

impl Editing {
    /// Refuses groups anywhere but in a dungeon.
    fn groups_here(&self) -> Result<(), String> {
        match self.dungeon() {
            Some(_) => Ok(()),
            None => Err("only a dungeon has groups: open one with --dungeon".into()),
        }
    }

    /// The open dungeon's groups and patrols, in id order.
    pub fn groups(&self) -> Result<Vec<Group>, String> {
        self.groups_here()?;
        Ok(self.rows(GROUPS))
    }

    /// Puts units `ids` in group `group`, or in none for an empty one, saying what's changed.
    /// Refuses a group the dungeon doesn't have.
    pub fn group_units(&mut self, ids: &[String], group: &str) -> Result<Vec<Unit>, String> {
        let value = match group {
            "" => serde_json::Value::Null,
            id => serde_json::Value::from(self.group(id)?.id),
        };
        let changes = Map::from_iter([("group".to_string(), value)]);
        self.change_units(ids, &changes)
    }

    fn group(&self, id: &str) -> Result<Group, String> {
        self.groups_here()?;
        self.row(GROUPS, id)
            .ok_or_else(|| format!("there's no group {id}"))
    }

    /// The tags a group can have: the roles, the families of every creature that can be placed,
    /// and the kinds of fight.
    pub fn group_tags(&mut self) -> Vec<String> {
        let mut families = BTreeSet::new();
        self.among().each("creatures", |_, r| {
            if let Some(f) = r.get("family").and_then(|f| f.as_str())
                && !f.trim().is_empty()
            {
                families.insert(f.trim().to_string());
            }
        });
        let roles = ROLES.iter().map(|r| r.to_string());
        let fights = FIGHTS.iter().map(|f| f.to_string());
        roles.chain(families).chain(fights).collect()
    }

    /// Adds a group at `at` with what `change` gives, named for its mass unless it gives a name.
    /// Gives it as added.
    pub fn add_group(&mut self, at: [f64; 3], change: &GroupChange) -> Result<Group, String> {
        self.groups_here()?;
        let g = Group {
            id: String::new(),
            name: String::new(),
            named: false,
            masses: Vec::new(),
            at,
            radius: RADIUS_FT,
            difficulty: Difficulty::Normal,
            tags: Vec::new(),
            path: Vec::new(),
            note: None,
            rest: Map::new(),
        };
        self.set_group(g, change)
    }

    /// Sets what `change` gives of group `id`. Gives it as changed.
    pub fn change_group(&mut self, id: &str, change: &GroupChange) -> Result<Group, String> {
        let g = self.group(id)?;
        self.set_group(g, change)
    }

    fn set_group(&mut self, mut g: Group, change: &GroupChange) -> Result<Group, String> {
        if let Some(name) = &change.name {
            g.name = name.trim().to_string();
            g.named = !g.name.is_empty();
        }
        if let Some(at) = change.at {
            g.at = at;
        }
        if let Some(radius) = change.radius {
            g.radius = radius;
        }
        if let Some(difficulty) = change.difficulty {
            g.difficulty = difficulty;
        }
        if let Some(tags) = &change.tags {
            let known = self.group_tags();
            let mut kept: Vec<String> = Vec::new();
            for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
                if !known.iter().any(|k| k == tag) {
                    return Err(format!(
                        "{tag:?} isn't a group tag: a tag is a role ({}), a creature family or a kind of fight ({})",
                        ROLES.join(", "),
                        FIGHTS.join(", ")
                    ));
                }
                if !kept.iter().any(|k| k == tag) {
                    kept.push(tag.to_string());
                }
            }
            g.tags = kept;
        }
        if let Some(path) = &change.path {
            g.path = path.clone();
        }
        if let Some(note) = &change.note {
            g.note = Some(note.trim().to_string()).filter(|n| !n.is_empty());
        }
        let masses = self.masses()?;
        let others: Vec<Group> = self.groups()?.into_iter().filter(|o| o.id != g.id).collect();
        g.masses = masses_under(&g.points(), &masses);
        g.name = self.group_name(&g, &masses, &others);
        if g.id.is_empty() {
            let taken = self.taken(GROUPS);
            let taken: BTreeSet<&str> = taken.iter().map(String::as_str).collect();
            g.id = from_name(&g.name, "group", &taken);
        }
        if let Some(why) = g.refusal() {
            return Err(why);
        }
        self.put_rows(GROUPS, std::slice::from_ref(&g), &[])?;
        Ok(g)
    }

    /// The name `g` goes by: its own where it was given one, or else one made from its masses with
    /// the lowest number none of `others` has, keeping the one it has where that's still made from
    /// them.
    fn group_name(&self, g: &Group, masses: &[Mass], others: &[Group]) -> String {
        if g.named {
            return g.name.clone();
        }
        let names: Vec<&str> = g
            .masses
            .iter()
            .map(|id| match masses.iter().find(|m| &m.id == id) {
                Some(m) => m.name.as_str(),
                None => id.as_str(),
            })
            .collect();
        let stem = name_stem(g.is_patrol(), &names);
        let numbered = |name: &str| {
            let n = name.strip_prefix(&stem)?.strip_prefix(' ')?;
            n.parse::<u32>().ok().filter(|n| *n > 0)
        };
        let taken: BTreeSet<u32> = others.iter().filter_map(|o| numbered(&o.name)).collect();
        if let Some(n) = numbered(&g.name)
            && !taken.contains(&n)
        {
            return g.name.clone();
        }
        let n = (1..).find(|n| !taken.contains(n)).expect("a free number");
        format!("{stem} {n}")
    }

    /// Takes group `id` away.
    pub fn remove_group(&mut self, id: &str) -> Result<(), String> {
        let g = self.group(id)?;
        self.put_rows(GROUPS, &[], std::slice::from_ref(&g))
    }

    /// Sets each group's masses again from where the masses now stand, renaming those named for
    /// them, after a mass is moved, reshaped, renamed or taken away.
    pub(crate) fn rehome_groups(&mut self) -> Result<(), String> {
        let masses = self.masses()?;
        let mut groups = self.groups()?;
        let mut moved = Vec::new();
        for i in 0..groups.len() {
            let mut g = groups[i].clone();
            g.masses = masses_under(&g.points(), &masses);
            let others: Vec<Group> = groups.iter().filter(|o| o.id != g.id).cloned().collect();
            g.name = self.group_name(&g, &masses, &others);
            if g != groups[i] {
                groups[i] = g.clone();
                moved.push(g);
            }
        }
        match moved.is_empty() {
            true => Ok(()),
            false => self.put_rows(GROUPS, &moved, &[]),
        }
    }
}
