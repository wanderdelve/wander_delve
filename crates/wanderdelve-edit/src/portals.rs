//! Portals' ends, each kept where it stands: a Land's and a dungeon's portals records, `{id, name,
//! at, yaw, width, height, pattern, color}`. Two of the same name are joined, and walking into one
//! brings you out at the other. Placing, moving, turning, sizing and removing one is each a change
//! in the stroke. Its yaw is in radians, as a character's is: 0 faces +z.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_source::Package;
use wanderdelve_source::names::qualify;
use wanderdelve_source::records::Records;
use wanderdelve_world::dungeons::{Color, Pattern, ground_name, usual_color};

use crate::Editing;
use crate::building::new_id;

/// The records portals' ends are.
pub const KIND: &str = wanderdelve_world::dungeons::PORTALS;

/// How wide and high an end is when nothing's said, ft.
pub const USUAL_SIZE: [f64; 2] = [8.0, 10.0];

/// An end of a portal, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Portal {
    pub id: String,
    /// The name it shares with the end it's joined to, another package's as `<package>:<name>`.
    #[serde(default)]
    pub name: String,
    /// The middle of its foot, [x, y, z] ft.
    pub at: [f64; 3],
    /// The way you face coming out of it, radians.
    #[serde(default)]
    pub yaw: f64,
    #[serde(default = "usual_width")]
    pub width: f64,
    #[serde(default = "usual_height")]
    pub height: f64,
    /// The pattern its light moves in, by name; none for the other end's, or the usual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Its light's color, `#rrggbb`; none for the other end's, or its dungeon's usual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Whether it's a slot the World joins to another package's end, so it's fine with nothing
    /// joined.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// Its notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

fn usual_width() -> f64 {
    USUAL_SIZE[0]
}

fn usual_height() -> f64 {
    USUAL_SIZE[1]
}

/// What to set of an end: each part given. An empty pattern or color goes back to the usual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortalChange {
    pub name: Option<String>,
    /// Where the middle of its foot goes, ft.
    pub at: Option<[f64; 2]>,
    /// Its foot's height, ft. An end moved without one stands on the ground, or stays at its height
    /// in a dungeon.
    pub y: Option<f64>,
    pub yaw: Option<f64>,
    pub size: Option<[f64; 2]>,
    pub pattern: Option<String>,
    pub color: Option<String>,
    /// Whether it's a slot the World joins to another package's end.
    pub open: Option<bool>,
}

/// An end among all a package's, and where it stands.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PackageEnd {
    /// The Land it's on, when it's on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<String>,
    /// The dungeon it's in, when it's in one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dungeon: Option<String>,
    /// How many of the package's other ends have its name: one, when it's joined.
    pub others: usize,
    #[serde(flatten)]
    pub portal: Portal,
}

/// Every end in `package`, on its Lands and then in its dungeons.
pub fn package_ends(package: &Package) -> Vec<PackageEnd> {
    let mut out = Vec::new();
    let mut read = |land: Option<&str>, dungeon: Option<&str>, records: &Records| {
        for (_, r) in records.of(KIND) {
            if let Ok(portal) = serde_json::from_value(Value::Object(r.clone())) {
                out.push(PackageEnd {
                    land: land.map(String::from),
                    dungeon: dungeon.map(String::from),
                    others: 0,
                    portal,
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
    let names: Vec<String> = out.iter().map(|e| seen(&e.portal.name)).collect();
    for (end, name) in out.iter_mut().zip(&names) {
        end.others = names.iter().filter(|n| *n == name).count() - 1;
    }
    out
}

/// An end of a portal as it looks in play.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub portal: Portal,
    pub pattern: Pattern,
    pub color: Color,
    /// Whether one other end has its name, and where it is: in a dungeon for one on a Land, and on a
    /// Land for one in a dungeon.
    pub joined: Option<PackageEnd>,
}

impl PackageEnd {
    /// The name of its place's key: its Land's or its dungeon's.
    pub fn place(&self) -> &str {
        let place = self.land.as_deref().or(self.dungeon.as_deref());
        place.unwrap_or_default()
    }
}

impl Editing {
    /// The ends in the Land or dungeon that's open, as they look in play.
    pub fn portals_seen(&self) -> Vec<Seen> {
        let all = self.package_portals();
        let mine = |e: &&PackageEnd| match self.dungeon() {
            Some(id) => e.dungeon.as_deref() == Some(id),
            None => e.land.as_deref() == Some(self.land()),
        };
        let seen = |e: &PackageEnd| {
            let other = all
                .iter()
                .find(|o| o.portal.name == e.portal.name && o.dungeon.is_some() != e.dungeon.is_some());
            let joined = other.filter(|_| e.others == 1);
            let dungeon = e.dungeon.as_deref().or(joined.and_then(|o| o.dungeon.as_deref()));
            let own = |of: fn(&Portal) -> &Option<String>| {
                of(&e.portal).clone().or_else(|| of(&joined?.portal).clone())
            };
            let pattern =
                own(|p| &p.pattern).and_then(|name| Pattern::ALL.into_iter().find(|(_, n)| *n == name));
            let color = own(|p| &p.color).and_then(|c| Color::try_from(c).ok());
            Seen {
                portal: e.portal.clone(),
                pattern: pattern.map(|(p, _)| p).unwrap_or_default(),
                color: color.unwrap_or_else(|| usual_color(self.players_of(dungeon))),
                joined: joined.cloned(),
            }
        };
        all.iter().filter(mine).map(seen).collect()
    }

    /// The ends with no other of their name that one in the Land or dungeon that's open can join:
    /// those in dungeons from a Land, and those on Lands from a dungeon.
    pub fn joinable_portals(&self) -> Vec<PackageEnd> {
        let mut all = self.package_portals();
        all.retain(|e| e.others == 0 && e.dungeon.is_some() != self.dungeon().is_some());
        all
    }

    /// The most characters in a copy of dungeon `id`, or 1 for none.
    fn players_of(&self, id: Option<&str>) -> i64 {
        let settings = id.and_then(|id| match self.dungeon() == Some(id) {
            true => Some(&self.package.lands[&self.land].settings),
            false => self.package.dungeons.get(id).map(|d| &d.settings),
        });
        settings.and_then(|s| s.get("players")?.as_i64()).unwrap_or(1)
    }

    /// The portals' ends in the Land or dungeon that's open, in id order.
    pub fn portals(&self) -> Vec<Portal> {
        self.rows(KIND)
    }

    /// The end with id `id`.
    pub fn portal(&self, id: &str) -> Result<Portal, String> {
        self.row(KIND, id)
            .ok_or_else(|| format!("there's no portal {id}"))
    }

    /// Every end in the package, as it stands with what's been changed.
    pub fn package_portals(&self) -> Vec<PackageEnd> {
        package_ends(&self.package)
    }

    /// Why end `p` can't be, if it can't.
    fn portal_refusal(&self, p: &Portal) -> Option<String> {
        if p.name.trim().is_empty() {
            return Some("A portal's end needs a name, the same as the end it's joined to.".into());
        }
        if !(p.width.is_finite() && p.height.is_finite() && p.width > 0.0 && p.height > 0.0) {
            return Some("A portal is over 0 ft wide and high.".into());
        }
        if !p.yaw.is_finite() {
            return Some("a yaw is a number of radians".into());
        }
        if let Some(pattern) = &p.pattern {
            let names = Pattern::ALL.map(|(_, name)| name);
            if !names.contains(&pattern.as_str()) {
                return Some(format!(
                    "there's no pattern {pattern}: they're {}",
                    names.join(", ")
                ));
            }
        }
        if let Some(color) = &p.color
            && let Err(why) = Color::try_from(color.clone())
        {
            return Some(why);
        }
        let [x, y, z] = p.at;
        self.stands_at([x, z], Some(y)).err()
    }

    /// `p` with `change` made to it.
    fn portal_with(&self, mut p: Portal, change: &PortalChange) -> Result<Portal, String> {
        if let Some(name) = &change.name {
            p.name = name.trim().to_string();
        }
        let [x, z] = change.at.unwrap_or([p.at[0], p.at[2]]);
        let y = match change.y {
            Some(y) => y,
            None if change.at.is_none() || self.dungeon().is_some() => p.at[1],
            None => self
                .terrain
                .height_at(x, z)
                .ok_or_else(|| format!("there's no ground at {x},{z}"))?,
        };
        p.at = [x, y, z];
        if let Some(yaw) = change.yaw {
            p.yaw = yaw.rem_euclid(std::f64::consts::TAU);
        }
        if let Some([width, height]) = change.size {
            (p.width, p.height) = (width, height);
        }
        if let Some(open) = change.open {
            p.open = open;
        }
        for (own, new) in [(&mut p.pattern, &change.pattern), (&mut p.color, &change.color)] {
            if let Some(new) = new {
                *own = Some(new.clone()).filter(|v| !v.is_empty());
            }
        }
        match self.portal_refusal(&p) {
            Some(why) => Err(why),
            None => Ok(p),
        }
    }

    /// Places an end of portal `name` at `at`, [x, z], standing on the ground unless `set` gives its
    /// height, which it has to in a dungeon, with the rest of `set`. Dropped near a doorway, unless
    /// `set` sizes it, it's fitted into it. Gives it as placed.
    pub fn add_portal(&mut self, name: &str, at: [f64; 2], set: &PortalChange) -> Result<Portal, String> {
        if set.y.is_none() {
            self.stands_at(at, None)?;
        }
        let mut taken = self.taken(KIND);
        let p = Portal {
            id: new_id("portal", [at[0], set.y.unwrap_or(0.0), at[1]], &mut taken),
            name: String::new(),
            at: [at[0], 0.0, at[1]],
            yaw: 0.0,
            width: USUAL_SIZE[0],
            height: USUAL_SIZE[1],
            pattern: None,
            color: None,
            open: false,
            rest: Map::new(),
        };
        let set = PortalChange {
            name: Some(name.into()),
            at: Some(at),
            ..set.clone()
        };
        let mut p = self.portal_with(p, &set)?;
        self.fit_doorway(&mut p, &set);
        self.put_rows(KIND, std::slice::from_ref(&p), &[])?;
        Ok(p)
    }

    /// Fits end `p`, put where `change` says, into the doorway it was dropped near, facing the way
    /// through it nearer its own, if any and if `change` doesn't size it itself.
    fn fit_doorway(&mut self, p: &mut Portal, change: &PortalChange) {
        if change.at.is_none() || change.size.is_some() {
            return;
        }
        if let Some(d) = self.doorway_near(p.at) {
            d.fit(p);
        }
    }

    /// Sets what `change` gives of end `id`. Moved near a doorway, unless `change` sizes it, it's
    /// fitted into it. Gives it as changed.
    pub fn change_portal(&mut self, id: &str, change: &PortalChange) -> Result<Portal, String> {
        let mut p = self.portal_with(self.portal(id)?, change)?;
        self.fit_doorway(&mut p, change);
        self.put_rows(KIND, std::slice::from_ref(&p), &[])?;
        Ok(p)
    }

    /// Takes end `id` away, leaving the one it was joined to.
    pub fn remove_portal(&mut self, id: &str) -> Result<(), String> {
        let p = self.portal(id)?;
        self.put_rows(KIND, &[], std::slice::from_ref(&p))
    }
}
