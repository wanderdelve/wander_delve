//! Worn ground: squares, yards and camp floors, outlines of packed earth, trodden grass or
//! cobbles, as the old browser editor's worn tool drew them (`create/worn.js`). They're the Land's
//! worn records, `{id, outline, surface, fray}`, and paint the cells whose middles they cover, over
//! a road's. They never move the ground. Where two overlap, the one whose id sorts later shows.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::road_cells::WORN_SURFACES;

use crate::Editing;
use crate::areas::outline;
use crate::building::{Identified, new_id};
use crate::roads::WORN as KIND;

/// The most corners one has.
pub const MOST_CORNERS: usize = 64;

/// Worn ground, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Worn {
    /// `worn` and four letters or digits.
    pub id: String,
    /// Its corners, [x, z] ft.
    pub outline: Vec<[f64; 2]>,
    /// One of WORN_SURFACES.
    pub surface: String,
    /// How far its edge wanders and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Identified for Worn {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Editing {
    /// The Land's worn ground, in id order.
    pub fn worn(&self) -> Vec<Worn> {
        self.land_rows(KIND)
            .filter_map(|(id, r)| {
                let mut w: Worn = serde_json::from_value(Value::Object(r.clone())).ok()?;
                w.id = id.to_string();
                Some(w)
            })
            .collect()
    }

    /// The worn ground with id `id`.
    pub fn worn_ground(&self, id: &str) -> Result<Worn, String> {
        let mut all = self.worn().into_iter();
        all.find(|w| w.id == id)
            .ok_or_else(|| format!("there's no worn ground {id}"))
    }

    /// Keeps `w` in place of the worn ground with its id, drawing the ground there again. Gives it
    /// as kept.
    pub fn put_worn(&mut self, w: &Worn) -> Result<Worn, String> {
        let mut w = w.clone();
        w.outline = outline(&w.outline, MOST_CORNERS)?;
        if !WORN_SURFACES.contains(&w.surface.as_str()) {
            return Err(format!("its surface is one of {}", WORN_SURFACES.join(", ")));
        }
        self.put_rows(KIND, std::slice::from_ref(&w), &[])?;
        Ok(w)
    }

    /// Wears the ground inside `points` to `surface`. Gives it as drawn.
    pub fn add_worn(&mut self, points: &[[f64; 2]], surface: &str) -> Result<Worn, String> {
        let outline = outline(points, MOST_CORNERS)?;
        let have: BTreeSet<String> = self.land_rows(KIND).map(|(id, _)| id.to_string()).collect();
        let ([x, z], mut tried) = (outline[0], BTreeSet::new());
        let id = loop {
            let id = format!("worn{}", &new_id(KIND, [x, 0.0, z], &mut tried)[..4]);
            if !have.contains(&id) {
                break id;
            }
        };
        self.put_worn(&Worn {
            id,
            outline,
            surface: surface.to_string(),
            rest: Map::new(),
        })
    }

    /// Takes worn ground `id` away.
    pub fn remove_worn(&mut self, id: &str) -> Result<(), String> {
        let w = self.worn_ground(id)?;
        self.put_rows(KIND, &[], std::slice::from_ref(&w))
    }
}

#[cfg(test)]
#[path = "worn_tests.rs"]
mod tests;
