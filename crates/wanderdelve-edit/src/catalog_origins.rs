//! The origins editor, as the old browser editor had it (`origins/originEditor.js` and the spawn
//! tool's origin panel): a package's own origins, each a name, the description character making
//! shows and the body its characters' looks are built on, and the origins a World offers, in the
//! order character making shows them, each with the classes it opens and the arrivals its
//! characters start at. Its look, abilities, statuses and passives are other editors' work.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::catalog::Catalog;
use crate::ready::Found;

pub const ORIGINS: &str = "origins";
/// An origin the World offers: the classes its characters can take, every class the World has
/// when it doesn't say, and where they start.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Offer {
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classes: Option<Vec<String>>,
    pub arrivals: Vec<String>,
}

/// An origin as the list shows it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct OriginRow {
    pub id: String,
    pub name: String,
    pub body: String,
    pub offered: bool,
}

impl Catalog {
    /// The origins the World offers, in order; none in a package that isn't a World.
    pub fn offers(&self) -> Vec<Offer> {
        self.world()
            .and_then(|w| w.get("origins"))
            .and_then(|o| serde_json::from_value(o.clone()).ok())
            .unwrap_or_default()
    }

    fn put_offers(&mut self, offers: &[Offer]) -> Result<(), String> {
        self.change_world(|world| {
            world.insert("origins".into(), json!(offers));
            Ok(())
        })
    }

    /// The package's own origins, by name, each saying whether the World offers it.
    pub fn origins(&self) -> Vec<OriginRow> {
        let offered: BTreeSet<String> = self.offers().into_iter().map(|o| o.origin).collect();
        let mut out: Vec<OriginRow> = self
            .of(ORIGINS)
            .map(|(id, o)| {
                let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                OriginRow {
                    id: id.to_string(),
                    name: s("name"),
                    body: s("body"),
                    offered: offered.contains(id),
                }
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Origin `id`, the package's own.
    pub fn origin(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(ORIGINS, id)
            .cloned()
            .ok_or_else(|| format!("there's no origin {id}"))
    }

    /// The bodies an origin can be built on: humanoid, those the packages read give sizes for, and
    /// the package's own.
    pub fn bodies(&self) -> Vec<String> {
        let mut out: BTreeSet<String> = BTreeSet::from(["humanoid".to_string()]);
        if let Some(set) = self.set() {
            for m in set.members() {
                if let Ok(Some(a)) = wanderdelve_source::assets::read_one(&m.folder, "sizes", "bodies")
                    && let Ok(Value::Object(sizes)) = serde_json::from_slice::<Value>(&a.bytes)
                {
                    out.extend(sizes.keys().cloned());
                }
            }
        }
        out.extend(self.of("bodies").map(|(id, _)| id.to_string()));
        out.into_iter().collect()
    }

    /// The boss tracks a creature can name, each with its name: the package's own by its id, others'
    /// as `<package>:<id>`, by name.
    pub fn boss_tracks(&self) -> Vec<crate::naming::Named> {
        let mut out = Vec::new();
        let own = self.slug().to_string();
        for m in self.set().into_iter().flat_map(|s| s.members()) {
            for a in wanderdelve_source::assets::list_top(&m.folder, "bosses").unwrap_or_default() {
                let name = a
                    .meta
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&a.id)
                    .to_string();
                let id = match m.slug() == own {
                    true => a.id.clone(),
                    false => format!("{}:{}", m.slug(), a.id),
                };
                out.push(crate::naming::Named { id, name });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out.dedup_by(|a, b| a.id == b.id);
        out
    }

    /// Adds an origin named `name`, built on the humanoid body. Gives its id, eight letters and
    /// digits.
    pub fn add_origin(&mut self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("an origin needs a name".into());
        }
        let mut taken: BTreeSet<String> = self.of(ORIGINS).map(|(id, _)| id.to_string()).collect();
        let n = taken.len() as f64;
        let id = crate::building::new_id(name, [n, 0.0, 0.0], &mut taken);
        let o = json!({"id": id, "name": name.trim(), "description": "", "body": "humanoid"});
        let Value::Object(o) = o else { unreachable!() };
        self.set_record(ORIGINS, &id, Some(o))?;
        Ok(id)
    }

    /// Changes origin `id`'s name, description, body or notes. Gives it as changed.
    pub fn change_origin(
        &mut self,
        id: &str,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let mut o = self.origin(id)?;
        for (key, value) in fields {
            match key.as_str() {
                "name" if value.as_str().is_none_or(|n| n.trim().is_empty()) => {
                    return Err("an origin needs a name".into());
                }
                "body" => {
                    let body = value.as_str().unwrap_or("");
                    if self.set().is_some() && !self.bodies().iter().any(|b| b == body) {
                        return Err(format!(
                            "there's no body {body}: one of {}",
                            self.bodies().join(", ")
                        ));
                    }
                }
                "name" | "description" | "notes" => {}
                _ => {
                    return Err(format!(
                        "{key} isn't set here: an origin's name, description, body or notes"
                    ));
                }
            }
            if value.is_null() || (key == "notes" && value.as_str() == Some("")) {
                o.remove(key);
            } else {
                o.insert(key.clone(), value.clone());
            }
        }
        self.set_record(ORIGINS, id, Some(o.clone()))?;
        Ok(o)
    }

    /// Takes origin `id` away. One the World offers stays, unless `anyway`, which takes the offer
    /// away too.
    pub fn remove_origin(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        self.origin(id)?;
        let mut offers = self.offers();
        if offers.iter().any(|o| o.origin == id) {
            if !anyway {
                return Err(format!("the World offers {id}"));
            }
            offers.retain(|o| o.origin != id);
            self.put_offers(&offers)?;
        }
        self.set_record(ORIGINS, id, None)
    }

    /// The World's origins that can't be played as they're offered, and none where it isn't a World.
    pub(crate) fn origins_not_ready(&mut self) -> Result<Vec<Found>, String> {
        if self.world().is_none() {
            return Ok(Vec::new());
        }
        let offers = self.offers();
        if offers.is_empty() {
            return Ok(vec![Found {
                kind: "origin",
                name: "the World".into(),
                why: "none".into(),
                say: "it offers no origins, so no character can be made for it".into(),
                fixes: vec!["offer one".into()],
                ..Found::default()
            }]);
        }
        let mut out = Vec::new();
        for offer in &offers {
            let problems = self.offer_problems(offer)?;
            if problems.is_empty() {
                continue;
            }
            let origin = self.named(ORIGINS, &offer.origin);
            let name = origin
                .as_ref()
                .and_then(|o| o.get("name"))
                .and_then(Value::as_str);
            out.push(Found {
                kind: "origin",
                id: offer.origin.clone(),
                name: name.unwrap_or(&offer.origin).into(),
                why: "offer".into(),
                say: problems.join("; "),
                ..Found::default()
            });
        }
        Ok(out)
    }

    /// What's wrong with an offer, as sentences.
    fn offer_problems(&mut self, offer: &Offer) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        if self.named(ORIGINS, &offer.origin).is_none()
            && (self.set().is_some() || !offer.origin.contains(':'))
        {
            out.push(format!("there's no origin {}", offer.origin));
        }
        for class in offer.classes.iter().flatten() {
            if self.named("classes", class).is_none() && (self.set().is_some() || !class.contains(':')) {
                out.push(format!("there's no class {class}"));
            }
        }
        if offer.classes.as_ref().is_some_and(Vec::is_empty) {
            out.push("it opens no classes: leave them out for every class".into());
        }
        if offer.arrivals.is_empty() {
            out.push("its characters start nowhere: it needs an arrival".into());
        }
        let own: BTreeSet<String> = self
            .land_records("arrivals")?
            .into_iter()
            .map(|(_, id, _)| id)
            .collect();
        for a in &offer.arrivals {
            if !a.contains(':') && !own.contains(a) {
                out.push(format!("there's no arrival {a} on the package's Lands"));
            }
        }
        let unique: BTreeSet<&String> = offer.arrivals.iter().collect();
        if unique.len() < offer.arrivals.len() {
            out.push("an arrival comes twice".into());
        }
        Ok(out)
    }

    /// Offers origin `offer.origin` in the World, or changes its offer, keeping its place; a new
    /// one goes last.
    pub fn set_offer(&mut self, offer: &Offer) -> Result<(), String> {
        let problems = self.offer_problems(offer)?;
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        let mut offers = self.offers();
        match offers.iter_mut().find(|o| o.origin == offer.origin) {
            Some(o) => *o = offer.clone(),
            None => offers.push(offer.clone()),
        }
        self.put_offers(&offers)
    }

    /// Moves the offer of origin `origin` to place `to` in the order character making shows them.
    pub fn move_offer(&mut self, origin: &str, to: usize) -> Result<(), String> {
        let mut offers = self.offers();
        let at = offers
            .iter()
            .position(|o| o.origin == origin)
            .ok_or_else(|| format!("the World doesn't offer {origin}"))?;
        let o = offers.remove(at);
        offers.insert(to.min(offers.len()), o);
        self.put_offers(&offers)
    }

    /// Stops offering origin `origin`. A World keeps at least one.
    pub fn withdraw_offer(&mut self, origin: &str) -> Result<(), String> {
        let mut offers = self.offers();
        let before = offers.len();
        offers.retain(|o| o.origin != origin);
        if offers.len() == before {
            return Err(format!("the World doesn't offer {origin}"));
        }
        if offers.is_empty() {
            return Err("a World offers at least one origin".into());
        }
        self.put_offers(&offers)
    }
}
