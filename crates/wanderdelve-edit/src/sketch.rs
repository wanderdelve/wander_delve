//! The layout sketch, as the old browser editor's layout tools kept it (`v2/layout.js`): the
//! Land's hubs, dungeons and camps records, each a pin with a name and a few fields of its kind,
//! and its routes records, the order players come to a zone's hubs in. Each pin says whether
//! play's map shows it: hubs and dungeons unless they say not, camps only when they say so.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::Editing;
use crate::building::new_id;
use crate::catalog_quests::QUESTS;
use crate::outlines::inside;

/// The kinds of pin, each with its records' kind, the field its sort's kept in and its sorts, and
/// whether play's map shows one that doesn't say.
pub const PINS: [PinKind; 3] = [
    PinKind {
        kind: "hubs",
        sort: Some(("type", &["town", "front", "outpost", "dwelling"])),
        shown: true,
    },
    PinKind {
        kind: "dungeons",
        sort: Some(("kind", &["dungeon", "raid"])),
        shown: true,
    },
    PinKind {
        kind: "camps",
        sort: None,
        shown: false,
    },
];

/// What a kind of pin is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinKind {
    pub kind: &'static str,
    /// The field its sort's kept in, and the sorts there are.
    pub sort: Option<(&'static str, &'static [&'static str])>,
    /// Whether play's map shows one that doesn't say.
    pub shown: bool,
}

/// The kind of pin whose records are `kind`.
pub fn pin_kind(kind: &str) -> Result<PinKind, String> {
    PINS.iter()
        .find(|p| p.kind == kind)
        .copied()
        .ok_or_else(|| format!("a pin is one of hubs, dungeons or camps, not {kind}"))
}

/// A hub, dungeon or camp, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pin {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// [x, z] ft.
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<bool>,
    /// Its sort, levels, theme, notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// What changes about a pin. `fields` sets its kind's own fields, such as a hub's `type`, `levels`,
/// `goal` and `reach`, a dungeon's `kind`, `levels` and `about`, or a camp's `theme`; null takes
/// one away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PinChange {
    pub name: Option<String>,
    pub at: Option<[f64; 2]>,
    pub shown: Option<bool>,
    pub fields: Map<String, Value>,
}

/// A leg of a route: bends in the way from one hub to the next.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Leg {
    pub from: String,
    pub to: String,
    pub points: Vec<[f64; 2]>,
}

/// A route, as its record holds it: a zone's hubs in the order players come to them.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Route {
    pub id: String,
    pub zone: String,
    pub hubs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<Leg>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// The Land records routes are.
pub const ROUTES: &str = "routes";

/// Why a pin's own field `key` can't be `value`.
fn field_refusal(kind: PinKind, key: &str, value: &Value) -> Option<String> {
    let levels_ok = |v: &Value| {
        v.as_array().is_some_and(|a| {
            a.len() == 2
                && a.iter().all(|n| n.as_u64().is_some_and(|n| n >= 1))
                && a[0].as_u64() <= a[1].as_u64()
        })
    };
    match (kind.kind, key) {
        (_, "id" | "name" | "at" | "shown") => Some(format!("{key} isn't set as a field")),
        (_, k) if kind.sort.is_some_and(|(f, _)| f == k) => {
            let (_, sorts) = kind.sort.expect("a sort");
            (!value.as_str().is_some_and(|v| sorts.contains(&v)))
                .then(|| format!("{k} is one of {}", sorts.join(", ")))
        }
        ("hubs" | "dungeons", "levels") => {
            (!levels_ok(value)).then(|| "levels are [lowest, highest], 1 or more".into())
        }
        ("hubs", "goal") => (!value.as_f64().is_some_and(|g| g > 0.0)).then(|| "goal is more than 0".into()),
        ("hubs", "reach") => {
            (!value.as_u64().is_some_and(|r| r >= 1)).then(|| "reach is 1 ft or more".into())
        }
        ("dungeons", "about") | ("camps", "theme") | (_, "note" | "notes") => {
            (!value.is_string()).then(|| format!("{key} is words"))
        }
        _ => Some(format!(
            "a {} has no field {key}",
            kind.kind.trim_end_matches('s')
        )),
    }
}

impl Editing {
    /// The Land's pins of a kind, in id order.
    pub fn pins(&self, kind: &str) -> Result<Vec<Pin>, String> {
        pin_kind(kind)?;
        Ok(self.rows(kind))
    }

    /// The pin of `kind` with id `id`.
    pub fn pin(&self, kind: &str, id: &str) -> Result<Pin, String> {
        pin_kind(kind)?;
        self.row(kind, id)
            .ok_or_else(|| format!("there's no {} {id}", kind.trim_end_matches('s')))
    }

    /// Whether play's map shows pin `p` of `kind`.
    pub fn pin_shown(&self, kind: &str, p: &Pin) -> bool {
        p.shown.unwrap_or_else(|| pin_kind(kind).is_ok_and(|k| k.shown))
    }

    fn put_pin(&mut self, kind: PinKind, pin: Pin) -> Result<Pin, String> {
        self.on_ground(pin.at)?;
        if let Some((field, _)) = kind.sort
            && !pin.rest.contains_key(field)
        {
            return Err(format!("a {} needs its {field}", kind.kind.trim_end_matches('s')));
        }
        self.put_rows(kind.kind, std::slice::from_ref(&pin), &[])?;
        Ok(pin)
    }

    /// Places a pin of `kind` named `name` at `at`, with its own `fields` (a hub's `type` or a
    /// dungeon's `kind` among them). Gives it as placed.
    pub fn add_pin(
        &mut self,
        kind: &str,
        name: &str,
        at: [f64; 2],
        fields: &Map<String, Value>,
    ) -> Result<Pin, String> {
        let k = pin_kind(kind)?;
        for (key, value) in fields {
            if let Some(why) = field_refusal(k, key, value) {
                return Err(why);
            }
        }
        let mut taken = self.taken(kind);
        let pin = Pin {
            id: new_id(name, [at[0], 0.0, at[1]], &mut taken),
            name: name.trim().to_string(),
            at,
            shown: None,
            rest: fields.clone(),
        };
        self.put_pin(k, pin)
    }

    /// Changes pin `id` of `kind`. Gives it as changed.
    pub fn change_pin(&mut self, kind: &str, id: &str, change: &PinChange) -> Result<Pin, String> {
        let k = pin_kind(kind)?;
        let mut pin = self.pin(kind, id)?;
        if let Some(name) = &change.name {
            pin.name = name.trim().to_string();
        }
        if let Some(at) = change.at {
            pin.at = at;
        }
        if let Some(shown) = change.shown {
            pin.shown = (shown != k.shown).then_some(shown);
        }
        for (key, value) in &change.fields {
            if value.is_null() {
                if k.sort.is_some_and(|(f, _)| f == key) {
                    return Err(format!("a {} needs its {key}", kind.trim_end_matches('s')));
                }
                pin.rest.remove(key);
                continue;
            }
            if let Some(why) = field_refusal(k, key, value) {
                return Err(why);
            }
            pin.rest.insert(key.clone(), value.clone());
        }
        self.put_pin(k, pin)
    }

    /// Takes away the pins of `kind` with ids `ids`. A hub leaves the routes it's on, quests stop
    /// counting toward it, and NPCs planned at it stay planned in its zone.
    pub fn remove_pins(&mut self, kind: &str, ids: &[String]) -> Result<(), String> {
        pin_kind(kind)?;
        if ids.is_empty() {
            return Err(format!("pick a {}", kind.trim_end_matches('s')));
        }
        let gone: Vec<Pin> = ids
            .iter()
            .map(|id| self.pin(kind, id))
            .collect::<Result<_, _>>()?;
        self.put_rows(kind, &[], &gone)?;
        if kind == "hubs" {
            let changed: Vec<Route> = self
                .routes()
                .into_iter()
                .filter(|r| r.hubs.iter().any(|h| ids.contains(h)))
                .map(|mut r| {
                    r.hubs.retain(|h| !ids.contains(h));
                    r.legs.retain(|l| !ids.contains(&l.from) && !ids.contains(&l.to));
                    r
                })
                .collect();
            self.put_rows(ROUTES, &changed, &[])?;
            for hub in &gone {
                self.forget_hub(hub)?;
            }
        }
        Ok(())
    }

    /// Takes hub `hub`, which is gone, out of the quests and NPC plans that name it.
    fn forget_hub(&mut self, hub: &Pin) -> Result<(), String> {
        let names = |r: &Map<String, Value>| r.get("hub").and_then(Value::as_str) == Some(&hub.id);
        let quests = self.land_rows(QUESTS).filter(|(_, q)| names(q));
        let quests: Vec<String> = quests.map(|(id, _)| id.to_string()).collect();
        self.link_quests(&quests, None)?;
        let zones = self.zones();
        let zone = zones.iter().find(|z| inside(&z.points, hub.at)).map(|z| &z.id);
        let notes = self.land_rows("notes");
        let notes: Vec<(String, bool)> = notes
            .filter(|(id, n)| id.starts_with("npcs/") && names(n))
            .map(|(id, n)| (id.to_string(), n.contains_key("zone")))
            .collect();
        for (id, placed_in) in notes {
            let mut fields = Map::from_iter([("hub".to_string(), Value::Null)]);
            if let (false, Some(zone)) = (placed_in, zone) {
                fields.insert("zone".into(), json!(zone));
            }
            self.change_note(&id, Some(&fields))?;
        }
        Ok(())
    }

    /// The Land's routes, in id order.
    pub fn routes(&self) -> Vec<Route> {
        self.rows(ROUTES)
    }

    /// The legs of zone `zone`'s route in order, each from hub to hub by its bends, with the two
    /// hubs' places as its ends.
    pub fn route_legs(&self, zone: &str) -> Vec<Leg> {
        let Some(route) = self.route_of(zone) else {
            return Vec::new();
        };
        let hubs: Vec<Pin> = self.rows("hubs");
        let there = route
            .hubs
            .iter()
            .filter_map(|id| hubs.iter().find(|h| h.id == *id));
        let there: Vec<&Pin> = there.collect();
        there
            .windows(2)
            .map(|w| {
                let bent = route.legs.iter().find(|l| l.from == w[0].id && l.to == w[1].id);
                let bends = bent.into_iter().flat_map(|l| l.points.iter().copied());
                Leg {
                    from: w[0].id.clone(),
                    to: w[1].id.clone(),
                    points: [w[0].at].into_iter().chain(bends).chain([w[1].at]).collect(),
                }
            })
            .collect()
    }

    /// Why a route can't be: its zone or a hub isn't there, a hub comes twice, or a leg isn't
    /// between hubs that follow each other on it.
    fn route_refusal(&self, r: &Route) -> Option<String> {
        if self.zone(&r.zone).is_err() {
            return Some(format!("there's no zone {}", r.zone));
        }
        let hubs: BTreeSet<String> = self.pins("hubs").ok()?.into_iter().map(|p| p.id).collect();
        let mut seen = BTreeSet::new();
        for h in &r.hubs {
            if !hubs.contains(h) {
                return Some(format!("there's no hub {h}"));
            }
            if !seen.insert(h) {
                return Some(format!("hub {h} comes twice"));
            }
        }
        for leg in &r.legs {
            let follows = r.hubs.windows(2).any(|w| w[0] == leg.from && w[1] == leg.to);
            if !follows {
                return Some(format!(
                    "a leg runs from one hub to the next: {} to {} doesn't",
                    leg.from, leg.to
                ));
            }
        }
        None
    }

    /// Sets zone `zone`'s route through `hubs`, in order, with `legs`, making it if there's none.
    /// Gives it as kept.
    pub fn set_route(&mut self, zone: &str, hubs: &[String], legs: &[Leg]) -> Result<Route, String> {
        let old = self.routes().into_iter().find(|r| r.zone == zone);
        let route = match old {
            Some(r) => Route {
                hubs: hubs.to_vec(),
                legs: legs.to_vec(),
                ..r
            },
            None => {
                let mut taken = self.taken(ROUTES);
                Route {
                    id: new_id(zone, [0.0; 3], &mut taken),
                    zone: zone.to_string(),
                    hubs: hubs.to_vec(),
                    legs: legs.to_vec(),
                    rest: Map::new(),
                }
            }
        };
        if let Some(why) = self.route_refusal(&route) {
            return Err(why);
        }
        self.put_rows(ROUTES, std::slice::from_ref(&route), &[])?;
        Ok(route)
    }

    fn route_of(&self, zone: &str) -> Option<Route> {
        self.routes().into_iter().find(|r| r.zone == zone)
    }

    /// Sets the order of zone `zone`'s route, keeping the bends between hubs that still follow each
    /// other on it. None of them takes the route away.
    pub fn reroute(&mut self, zone: &str, hubs: &[String]) -> Result<(), String> {
        self.zone(zone)?;
        let old = self.route_of(zone);
        if hubs.is_empty() {
            return old.map_or(Ok(()), |_| self.remove_route(zone));
        }
        let mut legs = old.map(|r| r.legs).unwrap_or_default();
        legs.retain(|l| hubs.windows(2).any(|w| w[0] == l.from && w[1] == l.to));
        self.set_route(zone, hubs, &legs).map(drop)
    }

    /// Puts hub `hub` right after `after` on zone `zone`'s route, or first for None, taking it from
    /// wherever on it it was.
    pub fn route_after(&mut self, zone: &str, hub: &str, after: Option<&str>) -> Result<(), String> {
        let mut hubs = self.route_of(zone).map(|r| r.hubs).unwrap_or_default();
        hubs.retain(|h| h != hub);
        let at = match after {
            None => 0,
            Some(after) => {
                let there = hubs.iter().position(|h| h == after);
                1 + there.ok_or_else(|| format!("hub {after} isn't on the route"))?
            }
        };
        hubs.insert(at, hub.to_string());
        self.reroute(zone, &hubs)
    }

    /// Takes hub `hub` off zone `zone`'s route.
    pub fn unroute(&mut self, zone: &str, hub: &str) -> Result<(), String> {
        let mut hubs = self.route_of(zone).map(|r| r.hubs).unwrap_or_default();
        if !hubs.iter().any(|h| h == hub) {
            return Err(format!("hub {hub} isn't on the route"));
        }
        hubs.retain(|h| h != hub);
        self.reroute(zone, &hubs)
    }

    /// Bends the way from hub `from` to the next on zone `zone`'s route through `points`, in place
    /// of the bends it had; none makes it straight.
    pub fn bend_route(&mut self, zone: &str, from: &str, points: &[[f64; 2]]) -> Result<(), String> {
        let mut route = self
            .route_of(zone)
            .ok_or_else(|| format!("zone {zone} has no route"))?;
        let next = route.hubs.windows(2).find(|w| w[0] == from).map(|w| w[1].clone());
        let to = next.ok_or_else(|| format!("no hub comes after {from} on the route"))?;
        route.legs.retain(|l| l.from != from);
        if !points.is_empty() {
            route.legs.push(Leg {
                from: from.to_string(),
                to,
                points: points.to_vec(),
            });
        }
        self.set_route(zone, &route.hubs, &route.legs).map(drop)
    }

    /// Takes away zone `zone`'s route.
    pub fn remove_route(&mut self, zone: &str) -> Result<(), String> {
        let route = self
            .routes()
            .into_iter()
            .find(|r| r.zone == zone)
            .ok_or_else(|| format!("zone {zone} has no route"))?;
        self.put_rows(ROUTES, &[], std::slice::from_ref(&route))
    }
}
