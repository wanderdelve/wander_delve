//! A dungeon's graph, the first stage of designing it: its sections in order, each holding spaces in
//! order, the paths that join two spaces, and the routes an author draws through them. A space is
//! any place a group might stand: a room, a clearing, a ledge or a cavern. Each is a record of the
//! dungeon's own, kept as `graph-sections`, `graph-spaces`, `graph-paths` and `graph-routes`, and
//! each change is one in the stroke.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::ids::from_name;
use crate::ready::Found;

/// The records a graph's sections are.
pub const SECTIONS: &str = "graph-sections";
/// The records a graph's spaces are.
pub const SPACES: &str = "graph-spaces";
/// The records a graph's paths are.
pub const PATHS: &str = "graph-paths";
/// The records a graph's routes are.
pub const ROUTES: &str = "graph-routes";

/// What a space is for in the run.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SpaceKind {
    #[default]
    Plain,
    Boss,
    Rest,
    Event,
}

impl SpaceKind {
    pub const ALL: [(SpaceKind, &'static str); 4] = [
        (SpaceKind::Plain, "plain"),
        (SpaceKind::Boss, "boss"),
        (SpaceKind::Rest, "rest"),
        (SpaceKind::Event, "event"),
    ];

    /// Its name, as records and commands give it.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map(|(_, n)| *n)
            .unwrap_or_default()
    }

    /// The kind called `name`.
    pub fn named(name: &str) -> Result<SpaceKind, String> {
        let found = Self::ALL.iter().find(|(_, n)| *n == name.trim());
        found.map(|(k, _)| *k).ok_or_else(|| {
            let all: Vec<&str> = Self::ALL.iter().map(|(_, n)| *n).collect();
            format!("there's no kind of space {name}: they're {}", all.join(", "))
        })
    }
}

/// A section: a part of the dungeon, holding its spaces in order.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Section {
    pub id: String,
    pub name: String,
    /// Where it comes among the sections, from 1.
    #[serde(default)]
    pub order: u32,
    /// Its spaces' ids, in order.
    #[serde(default)]
    pub spaces: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A space: a room, a clearing, a ledge or a cavern, in one section.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Space {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: SpaceKind,
    /// How many groups it's to hold.
    #[serde(default)]
    pub encounters: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A path between two spaces, which you can go either way.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Path {
    pub id: String,
    /// The two spaces' ids.
    pub between: [String; 2],
    /// Whether it starts out not traversable, as behind a portcullis or a locked door.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gate: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Path {
    /// Whether it joins spaces `a` and `b`, either way round.
    pub fn joins(&self, a: &str, b: &str) -> bool {
        let [x, y] = &self.between;
        (x == a && y == b) || (x == b && y == a)
    }

    /// The space at its other end from `space`, when it has `space` at one end.
    pub fn other(&self, space: &str) -> Option<&str> {
        let [x, y] = &self.between;
        match (x == space, y == space) {
            (true, _) => Some(y),
            (_, true) => Some(x),
            _ => None,
        }
    }
}

/// A route: an intended way through a section or the dungeon, its spaces in order.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub spaces: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A dungeon's whole graph.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Graph {
    /// In order.
    pub sections: Vec<Section>,
    /// In id order.
    pub spaces: Vec<Space>,
    pub paths: Vec<Path>,
    pub routes: Vec<Route>,
}

impl Graph {
    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|s| s.id == id)
    }

    /// The section holding space `id`.
    pub fn section_of(&self, id: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.spaces.iter().any(|o| o == id))
    }

    /// The steps of `route` with no path between their two spaces.
    pub fn breaks(&self, route: &Route) -> Vec<[String; 2]> {
        let steps = route.spaces.windows(2);
        let broken = steps.filter(|w| !self.paths.iter().any(|p| p.joins(&w[0], &w[1])));
        broken.map(|w| [w[0].clone(), w[1].clone()]).collect()
    }

    /// The paths with a space at each end in a different section.
    pub fn between_sections(&self) -> Vec<&Path> {
        let section = |s: &str| self.section_of(s).map(|s| s.id.as_str());
        let apart = |p: &&Path| section(&p.between[0]) != section(&p.between[1]);
        self.paths.iter().filter(apart).collect()
    }
}

/// What to set of a space: each part given. An empty note takes it away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpaceChange {
    pub name: Option<String>,
    pub kind: Option<SpaceKind>,
    pub encounters: Option<u32>,
    pub note: Option<String>,
    /// The section it moves to, at its end unless `after` says.
    pub section: Option<String>,
    /// The space in its section it comes after, or an empty one for first.
    pub after: Option<String>,
}

/// What to set of a section: each part given. An empty note takes it away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionChange {
    pub name: Option<String>,
    pub note: Option<String>,
    /// Where it comes among the sections, from 1. Those after it move down one.
    pub order: Option<u32>,
}

/// What to set of a path or route: each part given. An empty note takes it away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathChange {
    pub gate: Option<bool>,
    pub note: Option<String>,
}

/// What to set of a route: each part given. An empty note takes it away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RouteChange {
    pub name: Option<String>,
    pub spaces: Option<Vec<String>>,
    pub note: Option<String>,
}

/// `note` trimmed, or None where it's empty.
fn noted(note: &str) -> Option<String> {
    Some(note.trim().to_string()).filter(|n| !n.is_empty())
}

/// `name` trimmed, refused where it's empty.
fn named(name: &str, what: &str) -> Result<String, String> {
    let name = name.trim();
    match name.is_empty() {
        true => Err(format!("A {what} needs a name.")),
        false => Ok(name.to_string()),
    }
}

impl Editing {
    /// Refuses a graph anywhere but in a dungeon.
    fn graph_here(&self) -> Result<(), String> {
        match self.dungeon() {
            Some(_) => Ok(()),
            None => Err("only a dungeon has a graph: open one with --dungeon".into()),
        }
    }

    /// A new id for a record of `kind` from `name`.
    fn graph_id(&self, kind: &str, name: &str, nameless: &str) -> String {
        let taken = self.taken(kind);
        let taken: BTreeSet<&str> = taken.iter().map(String::as_str).collect();
        from_name(name, nameless, &taken)
    }

    /// The open dungeon's graph, as it stands with what's been changed.
    pub fn graph(&self) -> Result<Graph, String> {
        self.graph_here()?;
        let mut sections: Vec<Section> = self.rows(SECTIONS);
        sections.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
        Ok(Graph {
            sections,
            spaces: self.rows(SPACES),
            paths: self.rows(PATHS),
            routes: self.rows(ROUTES),
        })
    }

    fn graph_section(&self, id: &str) -> Result<Section, String> {
        self.graph_here()?;
        self.row(SECTIONS, id)
            .ok_or_else(|| format!("there's no section {id}"))
    }

    fn graph_space(&self, id: &str) -> Result<Space, String> {
        self.graph_here()?;
        self.row(SPACES, id)
            .ok_or_else(|| format!("there's no space {id}"))
    }

    fn graph_path(&self, id: &str) -> Result<Path, String> {
        self.graph_here()?;
        self.row(PATHS, id).ok_or_else(|| format!("there's no path {id}"))
    }

    fn graph_route(&self, id: &str) -> Result<Route, String> {
        self.graph_here()?;
        self.row(ROUTES, id)
            .ok_or_else(|| format!("there's no route {id}"))
    }

    /// The sections numbered 1 and on in the order given, those whose number changed.
    fn graph_renumbered(sections: Vec<Section>) -> Vec<Section> {
        let mut changed = Vec::new();
        for (n, mut s) in sections.into_iter().enumerate() {
            let order = n as u32 + 1;
            if s.order != order {
                s.order = order;
                changed.push(s);
            }
        }
        changed
    }

    /// Adds a section named `name` after the others. Gives it as added.
    pub fn add_graph_section(&mut self, name: &str, change: &SectionChange) -> Result<Section, String> {
        self.graph_here()?;
        let name = named(name, "section")?;
        let last = self.graph()?.sections.iter().map(|s| s.order).max();
        let s = Section {
            id: self.graph_id(SECTIONS, &name, "section"),
            name,
            order: last.unwrap_or(0) + 1,
            spaces: Vec::new(),
            note: None,
            rest: Map::new(),
        };
        self.put_rows(SECTIONS, std::slice::from_ref(&s), &[])?;
        let change = SectionChange {
            name: None,
            ..change.clone()
        };
        self.change_graph_section(&s.id, &change)
    }

    /// Sets what `change` gives of section `id`. Gives it as changed.
    pub fn change_graph_section(&mut self, id: &str, change: &SectionChange) -> Result<Section, String> {
        let mut s = self.graph_section(id)?;
        if let Some(name) = &change.name {
            s.name = named(name, "section")?;
        }
        if let Some(note) = &change.note {
            s.note = noted(note);
        }
        let mut changed = vec![s.clone()];
        if let Some(order) = change.order {
            let mut all = self.graph()?.sections;
            all.retain(|o| o.id != s.id);
            if order == 0 {
                return Err("a section's order counts from 1".into());
            }
            let at = (order as usize - 1).min(all.len());
            all.insert(at, s.clone());
            let moved = Self::graph_renumbered(all);
            if let Some(me) = moved.iter().find(|o| o.id == s.id) {
                s.order = me.order;
            }
            changed = moved;
            changed.retain(|o| o.id != s.id);
            changed.push(s.clone());
        }
        self.put_rows(SECTIONS, &changed, &[])?;
        Ok(s)
    }

    /// Takes section `id` away, which has to hold no spaces. Those after it move up one.
    pub fn remove_graph_section(&mut self, id: &str) -> Result<(), String> {
        let s = self.graph_section(id)?;
        if !s.spaces.is_empty() {
            return Err(format!(
                "{} holds spaces: move them to another section, or remove them, first",
                s.name
            ));
        }
        let mut all = self.graph()?.sections;
        all.retain(|o| o.id != s.id);
        self.put_rows(SECTIONS, &Self::graph_renumbered(all), std::slice::from_ref(&s))
    }

    /// Puts space `id` into `section` after `after`, or first for an empty one, or last for None,
    /// taking it out of any other section. The sections changed.
    fn graph_placed_in(&self, id: &str, section: &str, after: Option<&str>) -> Result<Vec<Section>, String> {
        let mut changed = Vec::new();
        for mut other in self.graph()?.sections {
            if other.id != section && other.spaces.iter().any(|s| s == id) {
                other.spaces.retain(|s| s != id);
                changed.push(other);
            }
        }
        let mut s = self.graph_section(section)?;
        s.spaces.retain(|o| o != id);
        let at = match after {
            None => s.spaces.len(),
            Some("") => 0,
            Some(after) => {
                let i = s.spaces.iter().position(|o| o == after);
                i.ok_or_else(|| format!("{after} isn't a space in {}", s.name))? + 1
            }
        };
        s.spaces.insert(at, id.to_string());
        changed.push(s);
        Ok(changed)
    }

    /// Adds a space named `name` to `section`, at its end unless `change` says where. Gives it as
    /// added.
    pub fn add_graph_space(
        &mut self,
        section: &str,
        name: &str,
        change: &SpaceChange,
    ) -> Result<Space, String> {
        self.graph_section(section)?;
        let name = named(name, "space")?;
        let s = Space {
            id: self.graph_id(SPACES, &name, "space"),
            name,
            kind: SpaceKind::Plain,
            encounters: 0,
            note: None,
            rest: Map::new(),
        };
        let sections = self.graph_placed_in(&s.id, section, change.after.as_deref())?;
        self.put_rows(SPACES, std::slice::from_ref(&s), &[])?;
        self.put_rows(SECTIONS, &sections, &[])?;
        let change = SpaceChange {
            name: None,
            section: None,
            after: None,
            ..change.clone()
        };
        self.change_graph_space(&s.id, &change)
    }

    /// Sets what `change` gives of space `id`, moving it to another section or place in its own when
    /// it says. Gives it as changed.
    pub fn change_graph_space(&mut self, id: &str, change: &SpaceChange) -> Result<Space, String> {
        let mut s = self.graph_space(id)?;
        if let Some(name) = &change.name {
            s.name = named(name, "space")?;
        }
        if let Some(kind) = change.kind {
            s.kind = kind;
        }
        if let Some(encounters) = change.encounters {
            s.encounters = encounters;
        }
        if let Some(note) = &change.note {
            s.note = noted(note);
        }
        let graph = self.graph()?;
        let home = graph.section_of(id).map(|o| o.id.clone());
        let to = change.section.clone().or(home);
        let sections = match (to, change.section.is_some() || change.after.is_some()) {
            (Some(to), true) => self.graph_placed_in(id, &to, change.after.as_deref())?,
            (None, true) => return Err(format!("give {} a section to go in", s.name)),
            (_, false) => Vec::new(),
        };
        self.put_rows(SPACES, std::slice::from_ref(&s), &[])?;
        self.put_rows(SECTIONS, &sections, &[])?;
        Ok(s)
    }

    /// Takes space `id` away, with the paths to it, and takes it out of its section and routes.
    pub fn remove_graph_space(&mut self, id: &str) -> Result<(), String> {
        let s = self.graph_space(id)?;
        let graph = self.graph()?;
        let mut sections = Vec::new();
        for mut section in graph.sections {
            if section.spaces.iter().any(|o| o == id) {
                section.spaces.retain(|o| o != id);
                sections.push(section);
            }
        }
        let paths: Vec<Path> = graph
            .paths
            .into_iter()
            .filter(|p| p.other(id).is_some())
            .collect();
        let mut routes = Vec::new();
        for mut route in graph.routes {
            if route.spaces.iter().any(|o| o == id) {
                route.spaces.retain(|o| o != id);
                routes.push(route);
            }
        }
        self.put_rows(SECTIONS, &sections, &[])?;
        self.put_rows(PATHS, &[], &paths)?;
        self.put_rows(ROUTES, &routes, &[])?;
        self.put_rows(SPACES, &[], std::slice::from_ref(&s))
    }

    /// Adds a path between spaces `a` and `b`. Gives it as added.
    pub fn add_graph_path(&mut self, a: &str, b: &str, change: &PathChange) -> Result<Path, String> {
        let (a, b) = (self.graph_space(a.trim())?, self.graph_space(b.trim())?);
        if a.id == b.id {
            return Err("A path joins two different spaces.".into());
        }
        if let Some(p) = self.graph()?.paths.iter().find(|p| p.joins(&a.id, &b.id)) {
            return Err(format!(
                "{} and {} are joined already, by {}",
                a.name, b.name, p.id
            ));
        }
        let p = Path {
            id: self.graph_id(PATHS, &format!("{} {}", a.id, b.id), "path"),
            between: [a.id, b.id],
            gate: false,
            note: None,
            rest: Map::new(),
        };
        self.put_rows(PATHS, std::slice::from_ref(&p), &[])?;
        self.change_graph_path(&p.id, change)
    }

    /// Sets what `change` gives of path `id`. Gives it as changed.
    pub fn change_graph_path(&mut self, id: &str, change: &PathChange) -> Result<Path, String> {
        let mut p = self.graph_path(id)?;
        if let Some(gate) = change.gate {
            p.gate = gate;
        }
        if let Some(note) = &change.note {
            p.note = noted(note);
        }
        self.put_rows(PATHS, std::slice::from_ref(&p), &[])?;
        Ok(p)
    }

    /// Takes path `id` away. A route that went by it is left broken there, and not ready says so.
    pub fn remove_graph_path(&mut self, id: &str) -> Result<(), String> {
        let p = self.graph_path(id)?;
        self.put_rows(PATHS, &[], std::slice::from_ref(&p))
    }

    /// Refuses `spaces` as a route's: two at least, each a space, each step along a path.
    fn graph_route_refusal(&self, spaces: &[String]) -> Result<Vec<String>, String> {
        let spaces: Vec<String> = spaces.iter().map(|s| s.trim().to_string()).collect();
        if spaces.len() < 2 {
            return Err("A route goes through two spaces at least.".into());
        }
        let graph = self.graph()?;
        if let Some(gone) = spaces.iter().find(|s| graph.space(s).is_none()) {
            return Err(format!("there's no space {gone}"));
        }
        let route = Route {
            id: String::new(),
            name: String::new(),
            spaces: spaces.clone(),
            note: None,
            rest: Map::new(),
        };
        if let Some([a, b]) = graph.breaks(&route).first() {
            return Err(format!("there's no path from {a} to {b}: add one first"));
        }
        Ok(spaces)
    }

    /// Adds a route named `name` through `spaces`, in order. Gives it as added.
    pub fn add_graph_route(
        &mut self,
        name: &str,
        spaces: &[String],
        change: &RouteChange,
    ) -> Result<Route, String> {
        self.graph_here()?;
        let name = named(name, "route")?;
        let r = Route {
            id: self.graph_id(ROUTES, &name, "route"),
            name,
            spaces: self.graph_route_refusal(spaces)?,
            note: None,
            rest: Map::new(),
        };
        self.put_rows(ROUTES, std::slice::from_ref(&r), &[])?;
        let change = RouteChange {
            name: None,
            spaces: None,
            ..change.clone()
        };
        self.change_graph_route(&r.id, &change)
    }

    /// Sets what `change` gives of route `id`. Gives it as changed.
    pub fn change_graph_route(&mut self, id: &str, change: &RouteChange) -> Result<Route, String> {
        let mut r = self.graph_route(id)?;
        if let Some(name) = &change.name {
            r.name = named(name, "route")?;
        }
        if let Some(spaces) = &change.spaces {
            r.spaces = self.graph_route_refusal(spaces)?;
        }
        if let Some(note) = &change.note {
            r.note = noted(note);
        }
        self.put_rows(ROUTES, std::slice::from_ref(&r), &[])?;
        Ok(r)
    }

    /// Takes route `id` away.
    pub fn remove_graph_route(&mut self, id: &str) -> Result<(), String> {
        let r = self.graph_route(id)?;
        self.put_rows(ROUTES, &[], std::slice::from_ref(&r))
    }

    /// The open dungeon's routes broken where a path or space they went by was taken away.
    pub(crate) fn graph_not_ready(&self) -> Vec<Found> {
        let Ok(graph) = self.graph() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for route in &graph.routes {
            for [a, b] in graph.breaks(route) {
                out.push(Found {
                    kind: "route",
                    id: route.id.clone(),
                    name: format!("Route {}", route.name),
                    why: "broken".into(),
                    say: format!("it goes from {a} to {b}, and there's no path between them"),
                    fixes: vec!["add a path between them, or change the route's spaces".into()],
                    ..Found::default()
                });
            }
            if route.spaces.len() < 2 {
                out.push(Found {
                    kind: "route",
                    id: route.id.clone(),
                    name: format!("Route {}", route.name),
                    why: "short".into(),
                    say: "it goes through fewer than two spaces".into(),
                    fixes: vec!["give it more spaces, or remove it".into()],
                    ..Found::default()
                });
            }
        }
        out
    }
}

/// `n` and `one` or its plural, as "1 space" or "3 spaces".
fn counted(n: usize, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        _ => format!("{n} {one}s"),
    }
}

/// `graph` as an outline to read, for the dungeon called `name`: its sections in order, each space
/// with the paths that start from it, which are listed once, under the first of their two spaces,
/// and then its routes, with where each is broken. A space made into any of `masses` names them.
pub fn outline(graph: &Graph, name: &str, masses: &[crate::masses::Mass]) -> String {
    let mut out = format!(
        "{name}: {}, {}, {}, {}\n",
        counted(graph.sections.len(), "section"),
        counted(graph.spaces.len(), "space"),
        counted(graph.paths.len(), "path"),
        counted(graph.routes.len(), "route"),
    );
    let called = |id: &str| match graph.space(id) {
        Some(s) => format!("{} ({id})", s.name),
        None => format!("{id}, which isn't a space"),
    };
    let mut order: Vec<&str> = graph
        .sections
        .iter()
        .flat_map(|s| s.spaces.iter().map(String::as_str))
        .collect();
    let homeless = graph.spaces.iter().filter(|s| graph.section_of(&s.id).is_none());
    order.extend(homeless.map(|s| s.id.as_str()));
    let place = |id: &str| order.iter().position(|o| *o == id).unwrap_or(usize::MAX);
    let space_lines = |out: &mut String, id: &str| {
        let Some(s) = graph.space(id) else {
            out.push_str(&format!("   - {id}, which isn't a space\n"));
            return;
        };
        let mut line = format!("   - {} ({}), {}", s.name, s.id, s.kind.name());
        if s.encounters > 0 {
            line.push_str(&format!(", {}", counted(s.encounters as usize, "encounter")));
        }
        if let Some(note) = &s.note {
            line.push_str(&format!(": {note}"));
        }
        out.push_str(&line);
        out.push('\n');
        let made: Vec<String> = masses
            .iter()
            .filter(|m| m.space.as_deref() == Some(id))
            .map(|m| format!("{} ({})", m.name, m.id))
            .collect();
        if !made.is_empty() {
            out.push_str(&format!("       masses: {}\n", made.join(", ")));
        }
        let home = graph.section_of(id).map(|s| s.id.as_str());
        for p in &graph.paths {
            let Some(other) = p.other(id) else { continue };
            if place(other) < place(id) || (place(other) == place(id) && p.between[0] != id) {
                continue;
            }
            let mut line = format!("       to {}", called(other));
            let theirs = graph.section_of(other);
            if theirs.map(|s| s.id.as_str()) != home {
                let name = theirs.map(|s| s.name.as_str()).unwrap_or("no section");
                line.push_str(&format!(" in {name}"));
            }
            if p.gate {
                line.push_str(", gated");
            }
            if let Some(note) = &p.note {
                line.push_str(&format!(": {note}"));
            }
            out.push_str(&line);
            out.push('\n');
        }
    };
    for section in &graph.sections {
        out.push_str(&format!(
            "\n{}. {} ({})\n",
            section.order, section.name, section.id
        ));
        if let Some(note) = &section.note {
            out.push_str(&format!("   {note}\n"));
        }
        for id in &section.spaces {
            space_lines(&mut out, id);
        }
    }
    let homeless: Vec<&Space> = graph
        .spaces
        .iter()
        .filter(|s| graph.section_of(&s.id).is_none())
        .collect();
    if !homeless.is_empty() {
        out.push_str("\nIn no section\n");
        for s in homeless {
            space_lines(&mut out, &s.id);
        }
    }
    if !graph.routes.is_empty() {
        out.push_str("\nRoutes\n");
    }
    for route in &graph.routes {
        let names: Vec<String> = route
            .spaces
            .iter()
            .map(|id| graph.space(id).map_or(id.clone(), |s| s.name.clone()))
            .collect();
        out.push_str(&format!(
            "   - {} ({}): {}\n",
            route.name,
            route.id,
            names.join(" > ")
        ));
        if let Some(note) = &route.note {
            out.push_str(&format!("       {note}\n"));
        }
        for [a, b] in graph.breaks(route) {
            out.push_str(&format!("       broken: no path from {a} to {b}\n"));
        }
    }
    out
}
