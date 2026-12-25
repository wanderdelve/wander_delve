//! Linkstones, each kept where it stands: a Land's and a dungeon's linkstones records, `{id, name, at,
//! yaw, title, arrive, holder, pattern, color, flow, links}`. `links` are the names of stones it's connected to, on
//! any Land or in any dungeon, and either of two naming the other connects both. Each change is one in
//! the stroke. Its yaw is in radians, as a character's is: 0 faces +z.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_source::Package;
use wanderdelve_source::names::qualify;
use wanderdelve_source::records::Records;
use wanderdelve_world::dungeons::{Color, Pattern, ground_name};
use wanderdelve_world::linkstones::{Flow, Holder, LINKSTONES, USUAL_COLOR};

use crate::Editing;
use crate::building::new_id;
use crate::ready::Found;

/// The records Linkstones are.
pub const KIND: &str = LINKSTONES;

/// A Linkstone, as its record holds it. What it leaves out is as usual.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Linkstone {
    pub id: String,
    /// What other stones connect to it by, one no other in the package has.
    #[serde(default)]
    pub name: String,
    /// The middle of its foot, [x, y, z] ft.
    pub at: [f64; 3],
    /// The way it faces, radians.
    #[serde(default)]
    pub yaw: f64,
    /// What players choosing where to go see it called. Without one, they see its place's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The way those who arrive at it face, radians. Without one, they face the way they did before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrive: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Its light's color, `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Which way its fog runs, `up` or `down`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    /// The names of those it says it's connected to, another package's as `<package>:<name>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// Whether it's a slot the World joins to another package's stone, so it's fine with nothing
    /// connected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// Its notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Linkstone {
    /// How it looks in play: its holder, and its light's pattern, color and flow.
    pub fn look(&self) -> (Holder, Pattern, Color, Flow) {
        let holder = named(&Holder::ALL, self.holder.as_deref());
        let pattern = named(&Pattern::ALL, self.pattern.as_deref());
        let color = self.color.clone().and_then(|c| Color::try_from(c).ok());
        let flow = named(&Flow::ALL, self.flow.as_deref());
        (
            holder.unwrap_or_default(),
            pattern.unwrap_or_default(),
            color.unwrap_or(USUAL_COLOR),
            flow.unwrap_or_default(),
        )
    }
}

/// The one of `all` called `name`.
fn named<T: Copy>(all: &[(T, &str)], name: Option<&str>) -> Option<T> {
    let name = name?;
    all.iter().find(|(_, n)| *n == name).map(|(t, _)| *t)
}

/// What to set of a stone: each part given. An empty title, holder, pattern, color or flow goes back
/// to the usual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkstoneChange {
    pub name: Option<String>,
    /// Where the middle of its foot goes, ft.
    pub at: Option<[f64; 2]>,
    /// Its foot's height, ft. A stone moved without one stands on the ground, or stays at its height
    /// in a dungeon.
    pub y: Option<f64>,
    pub yaw: Option<f64>,
    pub title: Option<String>,
    /// The way those who arrive at it face, or `Some(None)` for the way they did before.
    pub arrive: Option<Option<f64>>,
    pub holder: Option<String>,
    pub pattern: Option<String>,
    pub color: Option<String>,
    pub flow: Option<String>,
    /// Whether it's a slot the World joins to another package's stone.
    pub open: Option<bool>,
}

/// A stone among all a package's, and where it stands.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PackageStone {
    /// The Land it's on, when it's on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<String>,
    /// The dungeon it's in, when it's in one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dungeon: Option<String>,
    /// The names of the package's stones it's connected to, whichever of the two says so.
    pub connected: Vec<String>,
    /// The names it's connected to that no stone in the package has.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// How many other stones in the package have its name.
    #[serde(skip_serializing_if = "is_none")]
    pub same_name: usize,
    #[serde(flatten)]
    pub stone: Linkstone,
}

fn is_none(n: &usize) -> bool {
    *n == 0
}

impl PackageStone {
    /// The name of its place's key: its Land's or its dungeon's.
    pub fn place(&self) -> &str {
        let place = self.land.as_deref().or(self.dungeon.as_deref());
        place.unwrap_or_default()
    }
}

/// Every Linkstone in `package`, on its Lands and then in its dungeons.
pub fn package_stones(package: &Package) -> Vec<PackageStone> {
    let mut out = Vec::new();
    let mut read = |land: Option<&str>, dungeon: Option<&str>, records: &Records| {
        for (_, r) in records.of(KIND) {
            if let Ok(stone) = serde_json::from_value(Value::Object(r.clone())) {
                out.push(PackageStone {
                    land: land.map(String::from),
                    dungeon: dungeon.map(String::from),
                    connected: Vec::new(),
                    missing: Vec::new(),
                    same_name: 0,
                    stone,
                });
            }
        }
    };
    for (key, land) in &package.lands {
        // The editor holds an open dungeon among the Lands.
        match key.strip_prefix(&ground_name("")) {
            Some(id) => read(None, Some(id), &land.records),
            None => read(Some(key), None, &land.records),
        }
    }
    for (id, dungeon) in &package.dungeons {
        read(None, Some(id), &dungeon.records);
    }
    let slug = &package.manifest.slug;
    let seen = |name: &str| match name.contains(':') {
        true => name.to_string(),
        false => qualify(slug, name),
    };
    let names: Vec<String> = out.iter().map(|s| seen(&s.stone.name)).collect();
    let says: Vec<Vec<String>> = out
        .iter()
        .map(|s| s.stone.links.iter().map(|l| seen(l)).collect())
        .collect();
    let others: Vec<String> = out.iter().map(|s| s.stone.name.clone()).collect();
    let own = qualify(slug, "");
    for (i, stone) in out.iter_mut().enumerate() {
        let joined = |j: &usize| *j != i && (says[i].contains(&names[*j]) || says[*j].contains(&names[i]));
        stone.connected = (0..names.len())
            .filter(joined)
            .map(|j| others[j].clone())
            .collect();
        stone.connected.sort();
        stone.connected.dedup();
        stone.same_name = names.iter().filter(|n| **n == names[i]).count() - 1;
        // Another package's can't be looked up from here.
        let gone = |l: &&String| seen(l).starts_with(&own) && !names.contains(&seen(l));
        stone.missing = stone.stone.links.iter().filter(gone).cloned().collect();
    }
    out
}

impl Editing {
    /// The Linkstones on the Land or in the dungeon that's open, in id order.
    pub fn linkstones(&self) -> Vec<Linkstone> {
        self.rows(KIND)
    }

    /// The stone with id `id`.
    pub fn linkstone(&self, id: &str) -> Result<Linkstone, String> {
        self.row(KIND, id)
            .ok_or_else(|| format!("there's no Linkstone {id}"))
    }

    /// Every Linkstone in the package, as it stands with what's been changed.
    pub fn package_linkstones(&self) -> Vec<PackageStone> {
        package_stones(&self.package)
    }

    /// Whether `stone` is on the Land or in the dungeon that's open.
    pub fn linkstone_here(&self, stone: &PackageStone) -> bool {
        match self.dungeon() {
            Some(id) => stone.dungeon.as_deref() == Some(id),
            None => stone.land.as_deref() == Some(self.land()),
        }
    }

    /// Why stone `s` can't be, if it can't.
    fn linkstone_refusal(&self, s: &Linkstone) -> Option<String> {
        if s.name.is_empty() {
            return Some("A Linkstone needs a name, for others to connect to.".into());
        }
        if s.name.contains(':') {
            return Some("A Linkstone's name can't have a : in it.".into());
        }
        let same =
            |o: &PackageStone| o.stone.name == s.name && !(self.linkstone_here(o) && o.stone.id == s.id);
        if let Some(other) = self.package_linkstones().iter().find(|o| same(o)) {
            return Some(format!(
                "There's already a Linkstone named {} in {}.",
                s.name,
                other.place()
            ));
        }
        if !s.yaw.is_finite() || s.arrive.is_some_and(|a| !a.is_finite()) {
            return Some("a yaw is a number of radians".into());
        }
        let known = [
            ("holder", &s.holder, Holder::ALL.map(|(_, n)| n).to_vec()),
            ("pattern", &s.pattern, Pattern::ALL.map(|(_, n)| n).to_vec()),
            ("flow", &s.flow, Flow::ALL.map(|(_, n)| n).to_vec()),
        ];
        for (what, value, names) in known {
            if let Some(value) = value
                && !names.contains(&value.as_str())
            {
                return Some(format!("there's no {what} {value}: they're {}", names.join(", ")));
            }
        }
        if let Some(color) = &s.color
            && let Err(why) = Color::try_from(color.clone())
        {
            return Some(why);
        }
        let [x, y, z] = s.at;
        self.stands_at([x, z], Some(y)).err()
    }

    /// `s` with `change` made to it.
    fn linkstone_with(&self, mut s: Linkstone, change: &LinkstoneChange) -> Result<Linkstone, String> {
        if let Some(name) = &change.name {
            s.name = name.trim().to_string();
        }
        let [x, z] = change.at.unwrap_or([s.at[0], s.at[2]]);
        let y = match change.y {
            Some(y) => y,
            None if change.at.is_none() || self.dungeon().is_some() => s.at[1],
            None => self
                .terrain
                .height_at(x, z)
                .ok_or_else(|| format!("there's no ground at {x},{z}"))?,
        };
        s.at = [x, y, z];
        if let Some(yaw) = change.yaw {
            s.yaw = yaw.rem_euclid(std::f64::consts::TAU);
        }
        if let Some(arrive) = change.arrive {
            s.arrive = arrive.map(|a| a.rem_euclid(std::f64::consts::TAU));
        }
        if let Some(title) = &change.title {
            s.title = Some(title.trim().to_string()).filter(|t| !t.is_empty());
        }
        if let Some(open) = change.open {
            s.open = open;
        }
        for (own, new) in [
            (&mut s.holder, &change.holder),
            (&mut s.pattern, &change.pattern),
            (&mut s.color, &change.color),
            (&mut s.flow, &change.flow),
        ] {
            if let Some(new) = new {
                *own = Some(new.clone()).filter(|v| !v.is_empty());
            }
        }
        match self.linkstone_refusal(&s) {
            Some(why) => Err(why),
            None => Ok(s),
        }
    }

    /// Places a stone named `name` at `at`, [x, z], standing on the ground unless `set` gives its
    /// height, which it has to in a dungeon, with the rest of `set`. Gives it as placed.
    pub fn add_linkstone(
        &mut self,
        name: &str,
        at: [f64; 2],
        set: &LinkstoneChange,
    ) -> Result<Linkstone, String> {
        if set.y.is_none() {
            self.stands_at(at, None)?;
        }
        let mut taken = self.taken(KIND);
        let s = Linkstone {
            id: new_id("linkstone", [at[0], set.y.unwrap_or(0.0), at[1]], &mut taken),
            name: String::new(),
            at: [at[0], 0.0, at[1]],
            yaw: 0.0,
            title: None,
            arrive: None,
            holder: None,
            pattern: None,
            color: None,
            flow: None,
            links: Vec::new(),
            open: false,
            rest: Map::new(),
        };
        let set = LinkstoneChange {
            name: Some(name.into()),
            at: Some(at),
            ..set.clone()
        };
        let s = self.linkstone_with(s, &set)?;
        self.put_rows(KIND, std::slice::from_ref(&s), &[])?;
        Ok(s)
    }

    /// Sets what `change` gives of stone `id`. Those here that name it go by its new name. Gives it as
    /// changed.
    pub fn change_linkstone(&mut self, id: &str, change: &LinkstoneChange) -> Result<Linkstone, String> {
        let was = self.linkstone(id)?;
        let s = self.linkstone_with(was.clone(), change)?;
        let mut changed = vec![s.clone()];
        if s.name != was.name {
            for mut other in self.linkstones() {
                if other.id != s.id && other.links.contains(&was.name) {
                    for link in other.links.iter_mut().filter(|l| **l == was.name) {
                        link.clone_from(&s.name);
                    }
                    changed.push(other);
                }
            }
        }
        self.put_rows(KIND, &changed, &[])?;
        Ok(s)
    }

    /// Connects stone `id` to the one named `to`, which may be on another Land or in a dungeon. You can
    /// go either way. Gives it as changed.
    pub fn connect_linkstone(&mut self, id: &str, to: &str) -> Result<Linkstone, String> {
        let mut s = self.linkstone(id)?;
        let to = to.trim();
        if to == s.name {
            return Err("A Linkstone can't connect to itself.".into());
        }
        let all = self.package_linkstones();
        if !to.contains(':') && !all.iter().any(|o| o.stone.name == to) {
            return Err(format!("there's no Linkstone named {to}"));
        }
        let mine = all.iter().find(|o| self.linkstone_here(o) && o.stone.id == id);
        if s.links.iter().any(|l| l == to) || mine.is_some_and(|o| o.connected.iter().any(|n| n == to)) {
            return Ok(s);
        }
        s.links.push(to.to_string());
        self.put_rows(KIND, std::slice::from_ref(&s), &[])?;
        Ok(s)
    }

    /// Takes away the connection between stone `id` and the one named `from`, whichever of them says
    /// so. One kept on another Land or in another dungeon has to be opened there. Gives it as changed.
    pub fn disconnect_linkstone(&mut self, id: &str, from: &str) -> Result<Linkstone, String> {
        let mut s = self.linkstone(id)?;
        let all = self.package_linkstones();
        let says = |o: &&PackageStone| o.stone.name == from && o.stone.links.contains(&s.name);
        let other = all.iter().find(says);
        if let Some(other) = other.filter(|o| !self.linkstone_here(o)) {
            return Err(format!(
                "That connection is kept on {from}: open {} and take it away there.",
                other.place()
            ));
        }
        if other.is_none() && !s.links.iter().any(|l| l == from) {
            return Err(format!("{} isn't connected to {from}", s.name));
        }
        let mut changed = Vec::new();
        if let Some(other) = other {
            let mut other = other.stone.clone();
            other.links.retain(|l| *l != s.name);
            changed.push(other);
        }
        s.links.retain(|l| l != from);
        changed.push(s.clone());
        self.put_rows(KIND, &changed, &[])?;
        Ok(s)
    }

    /// Takes stone `id` away, and what those here say of it.
    pub fn remove_linkstone(&mut self, id: &str) -> Result<(), String> {
        let s = self.linkstone(id)?;
        let mut left = self.linkstones();
        left.retain(|o| o.id != s.id && o.links.contains(&s.name));
        for other in &mut left {
            other.links.retain(|l| *l != s.name);
        }
        self.put_rows(KIND, &left, std::slice::from_ref(&s))
    }

    /// The stones here that bring you in from somewhere else: those connected to one on another Land,
    /// in another dungeon or in another package, and those open for a World to join.
    pub(crate) fn linkstones_in(&self) -> Vec<Linkstone> {
        let all = self.package_linkstones();
        let away = |s: &PackageStone| {
            let other = |o: &PackageStone| !self.linkstone_here(o) && s.connected.contains(&o.stone.name);
            s.stone.open || s.stone.links.iter().any(|l| l.contains(':')) || all.iter().any(other)
        };
        let here = all.iter().filter(|s| self.linkstone_here(s) && away(s));
        here.map(|s| s.stone.clone()).collect()
    }

    /// The stones here that bring you to them: those connected to another that's there.
    pub(crate) fn stones_arrived_at(&self) -> Vec<Linkstone> {
        let mut all = self.package_linkstones();
        all.retain(|s| self.linkstone_here(s));
        let joined =
            |s: &PackageStone| !s.connected.is_empty() || s.stone.links.iter().any(|l| l.contains(':'));
        all.into_iter().filter(joined).map(|s| s.stone).collect()
    }

    /// The stones here that go nowhere, name one that isn't there, or share a name.
    pub(crate) fn linkstones_not_ready(&self) -> Vec<Found> {
        let mut out = Vec::new();
        let mut all = self.package_linkstones();
        all.retain(|s| self.linkstone_here(s));
        for s in all {
            let [x, y, z] = s.stone.at;
            let mut say = |why: &str, say: String, fix: &str| {
                out.push(Found {
                    kind: "linkstone",
                    id: s.stone.id.clone(),
                    name: format!("Linkstone {}", s.stone.name),
                    why: why.into(),
                    say,
                    fixes: vec![fix.into()],
                    at: Some([x, z]),
                    spots: vec![[x, y, z]],
                    ..Found::default()
                });
            };
            for name in &s.missing {
                say(
                    "missing",
                    format!("it's connected to {name}, and there's no Linkstone of that name"),
                    "disconnect it, or add one with that name",
                );
            }
            if s.connected.is_empty() && s.stone.links.is_empty() && !s.stone.open {
                say(
                    "unjoined",
                    "it isn't connected to another".into(),
                    "connect it to another Linkstone",
                );
            }
            if s.same_name > 0 {
                say(
                    "crowded",
                    "another Linkstone has its name".into(),
                    "give each a name of its own",
                );
            }
        }
        out
    }
}
