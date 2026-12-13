//! Graveyards, as the old browser editor's graveyard tool placed them: where a character that
//! lets go of its body goes as a ghost and its spirit healer stands. They're the Land's
//! graveyards records, `{id, name, at}`, the only place the game reads them from; placing,
//! renaming, moving and removing one is each a change in the stroke.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::building::{Identified, new_id};

/// The Land records graveyards are.
pub const KIND: &str = "graveyards";

/// A graveyard, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Graveyard {
    pub id: String,
    /// What players see, such as "Hillside Graveyard".
    #[serde(default)]
    pub name: String,
    /// [x, z] ft.
    pub at: [f64; 2],
    /// Its notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Identified for Graveyard {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Editing {
    /// The Land's graveyards, in id order.
    pub fn graveyards(&self) -> Vec<Graveyard> {
        self.package.lands[&self.land]
            .records
            .of(KIND)
            .filter_map(|(id, r)| {
                let mut g: Graveyard = serde_json::from_value(Value::Object(r.clone())).ok()?;
                g.id = id.to_string();
                Some(g)
            })
            .collect()
    }

    /// The graveyard with id `id`.
    pub fn graveyard(&self, id: &str) -> Result<Graveyard, String> {
        self.graveyards()
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| format!("there's no graveyard {id}"))
    }

    /// Why graveyard `g` can't be: no name, or off the ground.
    fn graveyard_refusal(&self, g: &Graveyard) -> Option<String> {
        if g.name.trim().is_empty() {
            return Some(format!("{} needs a name for players to see", g.id));
        }
        let [x, z] = g.at;
        if !x.is_finite() || !z.is_finite() || self.terrain.height_at(x, z).is_none() {
            return Some(format!("there's no ground at {x},{z}"));
        }
        None
    }

    fn put_graveyard(&mut self, g: Graveyard) -> Result<Graveyard, String> {
        if let Some(why) = self.graveyard_refusal(&g) {
            return Err(why);
        }
        self.put_rows(KIND, std::slice::from_ref(&g), &[])?;
        Ok(g)
    }

    /// Places a graveyard named `name` at `at`. Gives it as placed.
    pub fn add_graveyard(&mut self, name: &str, at: [f64; 2]) -> Result<Graveyard, String> {
        let mut taken: BTreeSet<String> = self.graveyards().into_iter().map(|g| g.id).collect();
        let g = Graveyard {
            id: new_id("graveyard", [at[0], 0.0, at[1]], &mut taken),
            name: name.to_string(),
            at,
            rest: Map::new(),
        };
        self.put_graveyard(g)
    }

    /// Moves graveyard `id` to `at`, and with `name`, renames it. Gives it as changed.
    pub fn change_graveyard(
        &mut self,
        id: &str,
        at: Option<[f64; 2]>,
        name: Option<&str>,
    ) -> Result<Graveyard, String> {
        let mut g = self.graveyard(id)?;
        if let Some(at) = at {
            g.at = at;
        }
        if let Some(name) = name {
            g.name = name.to_string();
        }
        self.put_graveyard(g)
    }

    /// Takes graveyard `id` away.
    pub fn remove_graveyard(&mut self, id: &str) -> Result<(), String> {
        let g = self.graveyard(id)?;
        self.put_rows(KIND, &[], std::slice::from_ref(&g))
    }
}
