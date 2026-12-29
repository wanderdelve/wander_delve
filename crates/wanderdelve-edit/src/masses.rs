//! Making and changing a flow's masses and the markings between them, and what
//! isn't ready of them: the second stage of designing a dungeon, after its graph. Each change is one
//! in the stroke.

use std::collections::BTreeSet;

use serde_json::Map;
pub use wanderdelve_world::masses::{Cut, MARKS, MASSES, Mark, MarkEnd, MarkKind, Mass, MassType, Shape};

use crate::Editing;
use crate::ids::from_name;
use crate::ready::Found;

/// What to set of a mass: each part given. An empty space or note takes it away. A radius makes it
/// a round, and a size a box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MassChange {
    pub name: Option<String>,
    pub kind: Option<MassType>,
    pub space: Option<String>,
    pub structure: Option<String>,
    /// The cavern kit's shape a cave mass drafts as; empty picks one for its size.
    pub cavern: Option<String>,
    /// The middle of its floor: [x, z] on the ground there, or [x, y, z], which lifts a surface
    /// mass to y.
    pub at: Option<Vec<f64>>,
    pub size: Option<[f64; 2]>,
    pub radius: Option<f64>,
    pub height: Option<f64>,
    pub turn: Option<f64>,
    /// Some(None) takes its cut away.
    pub cut: Option<Option<Cut>>,
    pub note: Option<String>,
}

/// What to set of a marking: each part given. An empty path or note takes it away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkChange {
    pub kind: Option<MarkKind>,
    pub path: Option<String>,
    pub from: Option<MarkEnd>,
    pub to: Option<MarkEnd>,
    pub note: Option<String>,
}

/// How far the ground under a lifted surface mass can be from where it's lifted to, ft: a mass is
/// flat, and the ground under it can slope.
pub const UNSHAPED_FT: f64 = 20.0;

/// `text` trimmed, or None where it's empty.
fn given(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|n| !n.is_empty())
}

impl Editing {
    /// Refuses masses anywhere but in a flow.
    fn masses_here(&self) -> Result<(), String> {
        self.stages_here("masses")
    }

    /// The flow's masses, in id order.
    pub fn masses(&self) -> Result<Vec<Mass>, String> {
        self.masses_here()?;
        Ok(self.rows(MASSES))
    }

    /// The flow's markings, in id order.
    pub fn marks(&self) -> Result<Vec<Mark>, String> {
        self.masses_here()?;
        Ok(self.rows(MARKS))
    }

    fn mass(&self, id: &str) -> Result<Mass, String> {
        self.masses_here()?;
        self.row(MASSES, id)
            .ok_or_else(|| format!("there's no mass {id}"))
    }

    fn mark(&self, id: &str) -> Result<Mark, String> {
        self.masses_here()?;
        self.row(MARKS, id)
            .ok_or_else(|| format!("there's no marking {id}"))
    }

    fn masses_id(&self, kind: &str, name: &str, nameless: &str) -> String {
        let taken = self.taken(kind);
        let taken: BTreeSet<&str> = taken.iter().map(String::as_str).collect();
        from_name(name, nameless, &taken)
    }

    /// Adds a mass named `name` with what `change` gives, which needs its place, a size for a box
    /// or a radius for a round, and a height unless it's a surface mass. Gives it as added.
    pub fn add_mass(&mut self, name: &str, change: &MassChange) -> Result<Mass, String> {
        self.masses_here()?;
        if change.at.is_none() {
            return Err("give a mass's place, X,Z on the ground or X,Y,Z: the middle of its floor".into());
        }
        let kind = change.kind.unwrap_or_default();
        let height = match kind {
            MassType::Surface => 0.0,
            _ => change
                .height
                .ok_or("give a mass's height, from its floor to its ceiling")?,
        };
        let m = Mass {
            id: self.masses_id(MASSES, name, "mass"),
            name: name.trim().to_string(),
            kind,
            space: None,
            structure: None,
            cavern: None,
            shape: Shape::Box,
            at: [0.0; 3],
            lifted: false,
            size: None,
            radius: None,
            height,
            turn: 0.0,
            cut: None,
            note: None,
            rest: Map::new(),
        };
        let change = MassChange {
            name: None,
            ..change.clone()
        };
        self.set_mass(m, &change)
    }

    /// Sets what `change` gives of mass `id`. Gives it as changed.
    pub fn change_mass(&mut self, id: &str, change: &MassChange) -> Result<Mass, String> {
        let m = self.mass(id)?;
        self.set_mass(m, change)
    }

    fn set_mass(&mut self, mut m: Mass, change: &MassChange) -> Result<Mass, String> {
        if let Some(name) = &change.name {
            m.name = name.trim().to_string();
        }
        if let Some(kind) = change.kind {
            if kind == MassType::Surface && m.kind != MassType::Surface && change.height.is_none() {
                m.height = 0.0;
            }
            if kind != MassType::Surface {
                m.lifted = false;
            }
            m.kind = kind;
        }
        if let Some(space) = &change.space {
            m.space = given(space);
            if let Some(space) = &m.space
                && self.graph()?.space(space).is_none()
            {
                return Err(format!("there's no space {space} in the graph"));
            }
        }
        if let Some(structure) = &change.structure {
            m.structure = given(structure);
        }
        if let Some(cavern) = &change.cavern {
            m.cavern = given(cavern);
            if let Some(c) = &m.cavern
                && !crate::cave_caverns::KINDS.iter().any(|k| k.name == c)
            {
                let all: Vec<&str> = crate::cave_caverns::KINDS.iter().map(|k| k.name).collect();
                return Err(format!("there's no cavern shape {c}: they're {}", all.join(", ")));
            }
        }
        if let Some(at) = &change.at {
            let (x, y, z) = match at[..] {
                [x, z] => (x, None, z),
                [x, y, z] => (x, Some(y), z),
                _ => return Err("a mass's place is X,Z or X,Y,Z".into()),
            };
            self.on_ground([x, z])?;
            m.at = [x, y.unwrap_or(m.at[1]), z];
            m.lifted = m.is_surface() && y.is_some();
            if y.is_none() {
                m.at[1] = self.terrain.height_at(x, z).unwrap_or(m.at[1]);
            }
        }
        // A surface mass on the ground stands where the ground does now.
        if m.is_surface() && !m.lifted {
            m.at[1] = self.terrain.height_at(m.at[0], m.at[2]).unwrap_or(m.at[1]);
        }
        match (change.size, change.radius) {
            (Some(_), Some(_)) => return Err("give a box's size or a round's radius, not both".into()),
            (Some(size), None) => {
                m.shape = Shape::Box;
                m.size = Some(size);
                m.radius = None;
            }
            (None, Some(radius)) => {
                m.shape = Shape::Round;
                m.radius = Some(radius);
                m.size = None;
            }
            (None, None) => {}
        }
        if let Some(height) = change.height {
            m.height = height;
        }
        if let Some(turn) = change.turn {
            m.turn = turn;
        }
        if let Some(cut) = change.cut {
            m.cut = cut;
        }
        if let Some(note) = &change.note {
            m.note = given(note);
        }
        if let Some(why) = m.refusal() {
            return Err(why);
        }
        self.put_rows(MASSES, std::slice::from_ref(&m), &[])?;
        self.rehome_groups()?;
        // As saved, with the flow it's in.
        Ok(self.row(MASSES, &m.id).unwrap_or(m))
    }

    /// Takes mass `id` away, with the markings to or from it.
    pub fn remove_mass(&mut self, id: &str) -> Result<(), String> {
        let m = self.mass(id)?;
        let mut marks = self.marks()?;
        marks.retain(|k| k.from.mass == id || k.to.mass == id);
        self.put_rows(MARKS, &[], &marks)?;
        self.put_rows(MASSES, &[], std::slice::from_ref(&m))?;
        self.rehome_groups()
    }

    /// Refuses `end` of a marking where its mass isn't there or doesn't hold its point.
    fn mark_end_refusal(&self, end: &MarkEnd) -> Result<(), String> {
        let m = self.mass(end.mass.trim())?;
        if !end.at.iter().all(|n| n.is_finite()) {
            return Err("A marking's ends are at numbers.".into());
        }
        match m.holds(end.at) {
            true => Ok(()),
            false => Err(format!(
                "{:?} isn't in {}: put the end inside it, or on its wall, floor or ceiling",
                end.at, m.name
            )),
        }
    }

    /// Adds a marking from `from` to `to`, each a point in a mass, with what `change` gives. Gives
    /// it as added.
    pub fn add_mark(&mut self, from: MarkEnd, to: MarkEnd, change: &MarkChange) -> Result<Mark, String> {
        self.masses_here()?;
        let k = Mark {
            id: self.masses_id(MARKS, &format!("{} {}", from.mass, to.mass), "mark"),
            kind: MarkKind::Door,
            path: None,
            from,
            to,
            note: None,
            rest: Map::new(),
        };
        self.set_mark(k, change)
    }

    /// Sets what `change` gives of marking `id`. Gives it as changed.
    pub fn change_mark(&mut self, id: &str, change: &MarkChange) -> Result<Mark, String> {
        let k = self.mark(id)?;
        self.set_mark(k, change)
    }

    fn set_mark(&mut self, mut k: Mark, change: &MarkChange) -> Result<Mark, String> {
        if let Some(kind) = change.kind {
            k.kind = kind;
        }
        if let Some(path) = &change.path {
            k.path = given(path);
            if let Some(path) = &k.path
                && !self.graph()?.paths.iter().any(|p| &p.id == path)
            {
                return Err(format!("there's no path {path} in the graph"));
            }
        }
        if let Some(from) = &change.from {
            k.from = from.clone();
        }
        if let Some(to) = &change.to {
            k.to = to.clone();
        }
        if let Some(note) = &change.note {
            k.note = given(note);
        }
        k.from.mass = k.from.mass.trim().to_string();
        k.to.mass = k.to.mass.trim().to_string();
        if k.from.mass == k.to.mass {
            return Err("A marking goes between two different masses.".into());
        }
        self.mark_end_refusal(&k.from)?;
        self.mark_end_refusal(&k.to)?;
        let (from, to) = (self.mass(&k.from.mass)?, self.mass(&k.to.mass)?);
        if let Some(why) = unstacked(&k, &from, &to) {
            return Err(why);
        }
        self.put_rows(MARKS, std::slice::from_ref(&k), &[])?;
        Ok(self.row(MARKS, &k.id).unwrap_or(k))
    }

    /// Takes marking `id` away.
    pub fn remove_mark(&mut self, id: &str) -> Result<(), String> {
        let k = self.mark(id)?;
        self.put_rows(MARKS, &[], std::slice::from_ref(&k))
    }

    /// How far the ground under lifted surface mass `m` is from where it's lifted to, ft, at worst,
    /// where that's more than UNSHAPED_FT: the ground isn't shaped to it yet. None for any other
    /// mass, or where there's no ground.
    fn unshaped_by(&self, m: &Mass) -> Option<f64> {
        if !(m.is_surface() && m.lifted) {
            return None;
        }
        let mut under = m.outline();
        under.push([m.at[0], m.at[2]]);
        let off = under
            .iter()
            .filter_map(|&[x, z]| self.terrain.height_at(x, z))
            .map(|y| (y - m.at[1]).abs())
            .fold(0.0, f64::max);
        (off > UNSHAPED_FT).then_some(off)
    }

    /// What isn't ready of the flow's masses, once it has any: graph spaces with
    /// no mass, masses with no space, lifted surface masses the ground isn't shaped to, graph paths
    /// with no marking, and markings whose ends aren't in their masses or whose path isn't there.
    pub(crate) fn masses_not_ready(&self) -> Vec<Found> {
        let (Ok(masses), Ok(marks), Ok(graph)) = (self.masses(), self.marks(), self.graph()) else {
            return Vec::new();
        };
        if masses.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for space in &graph.spaces {
            if !masses.iter().any(|m| m.space.as_deref() == Some(&space.id)) {
                out.push(Found {
                    kind: "space",
                    id: space.id.clone(),
                    name: format!("Space {}", space.name),
                    why: "unmassed".into(),
                    say: "no mass is made from it".into(),
                    fixes: vec!["add a mass with --space, or set one's space to it".into()],
                    ..Found::default()
                });
            }
        }
        for m in &masses {
            let spot = |m: &Mass| Found {
                kind: "mass",
                id: m.id.clone(),
                name: format!("Mass {}", m.name),
                at: Some([m.at[0], m.at[2]]),
                spots: vec![m.at],
                ..Found::default()
            };
            if let Some(off) = self.unshaped_by(m) {
                out.push(Found {
                    why: "unshaped".into(),
                    say: format!(
                        "it's lifted to {:.0} ft, and the ground under it is {off:.0} ft from that",
                        m.at[1]
                    ),
                    fixes: vec!["shape the ground up to it, or lower it".into()],
                    ..spot(m)
                });
            }
            // A mass with no space is a spare room, found while massing.
            match &m.space {
                Some(space) if graph.space(space).is_none() => out.push(Found {
                    why: "unknown-space".into(),
                    say: format!("its space {space} isn't in the graph"),
                    fixes: vec!["set its space to one in the graph".into()],
                    ..spot(m)
                }),
                _ => {}
            }
        }
        for path in &graph.paths {
            if !marks.iter().any(|k| k.path.as_deref() == Some(&path.id)) {
                let [a, b] = &path.between;
                out.push(Found {
                    kind: "path",
                    id: path.id.clone(),
                    name: format!("The path from {a} to {b}"),
                    why: "unmarked".into(),
                    say: "no marking shows where it goes between masses".into(),
                    fixes: vec!["add a marking with --path".into()],
                    ..Found::default()
                });
            }
        }
        for k in &marks {
            let name = format!("Marking {}", k.id);
            let mut say = Vec::new();
            for end in [&k.from, &k.to] {
                match masses.iter().find(|m| m.id == end.mass) {
                    None => say.push(format!("its mass {} isn't there", end.mass)),
                    Some(m) if !m.holds(end.at) => say.push(format!("{:?} isn't in {}", end.at, m.name)),
                    Some(_) => {}
                }
            }
            if let Some(path) = &k.path
                && !graph.paths.iter().any(|p| &p.id == path)
            {
                say.push(format!("its path {path} isn't in the graph"));
            }
            let find = |id: &str| masses.iter().find(|m| m.id == id);
            if let (Some(a), Some(b)) = (find(&k.from.mass), find(&k.to.mass))
                && let Some(why) = unstacked(k, a, b)
            {
                say.push(why);
            }
            if !say.is_empty() {
                let [x, y, z] = k.from.at;
                out.push(Found {
                    kind: "mark",
                    id: k.id.clone(),
                    name,
                    why: "loose".into(),
                    say: say.join("; "),
                    fixes: vec!["move its ends into its masses, or set its path".into()],
                    at: Some([x, z]),
                    spots: vec![[x, y, z]],
                    ..Found::default()
                });
            }
        }
        out
    }
}

/// Why marking `k` from `from` to `to` can't be. From a surface mass, a door leads only into a
/// structure mass and a hole only into a cave mass. Stairs, ladders and holes go between a mass and
/// one under it, but stairs and ladders from a surface mass climb a cliff to wherever.
pub fn unstacked(k: &Mark, from: &Mass, to: &Mass) -> Option<String> {
    let names = format!("{} and {}", from.name, to.name);
    let surface = from.is_surface() || to.is_surface();
    let both = |kind: MassType| from.kind == kind || to.kind == kind;
    match k.kind {
        MarkKind::Door if surface && !both(MassType::Structure) => {
            return Some(format!(
                "a door from a surface mass leads into a structure mass, and neither of {names} is one"
            ));
        }
        MarkKind::Hole if surface && !both(MassType::Cave) => {
            return Some(format!(
                "a hole from a surface mass leads into a cave mass, and neither of {names} is one"
            ));
        }
        MarkKind::Stairs | MarkKind::Ladder if surface => return None,
        MarkKind::Stairs | MarkKind::Ladder | MarkKind::Hole => {}
        MarkKind::Door | MarkKind::Gap => return None,
    }
    let rule = match k.kind {
        MarkKind::Stairs => "stairs go",
        MarkKind::Ladder => "a ladder goes",
        _ => "a hole goes",
    };
    if (from.at[1] - to.at[1]).abs() < 0.01 {
        return Some(format!(
            "{rule} between a mass and one under it, and {names} stand at one height"
        ));
    }
    (!crate::floor_draft::overlap(from, to))
        .then(|| format!("{rule} between a mass and one under it, and {names} aren't one over the other"))
}
