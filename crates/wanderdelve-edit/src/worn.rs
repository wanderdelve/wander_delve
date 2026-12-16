//! Worn ground: squares, yards and camp floors, outlines of packed earth, trodden grass or
//! cobbles, as the old browser editor's worn tool drew them (`create/worn.js`). They're the Land's
//! worn records, `{id, outline, surface, fray}`, and paint the cells whose middles they cover, over
//! a road's. They never move the ground. Where two overlap, the one whose id sorts later shows, so
//! what's drawn gets an id after those it overlaps.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wanderdelve_ground::road_cells::WORN_SURFACES;

use crate::Editing;
use crate::areas::outline;
use crate::ids;
use crate::outlines::{bounds, overlapping};
use crate::roads::WORN as KIND;

/// The most corners one has.
pub const MOST_CORNERS: usize = 64;

/// How many ids are tried for one that shows over the others.
const ID_TRIES: usize = 5000;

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

/// Whether two outlines overlap.
fn overlaps(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    let ([w, n, e, s], [bw, bn, be, bs]) = (bounds(a), bounds(b));
    w < be && bw < e && n < bs && bn < s && overlapping(a, &[b.to_vec()]).is_some()
}

impl Editing {
    /// The Land's worn ground, in id order.
    pub fn worn(&self) -> Vec<Worn> {
        self.rows(KIND)
    }

    /// The worn ground with id `id`.
    pub fn worn_ground(&self, id: &str) -> Result<Worn, String> {
        self.row(KIND, id)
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

    /// An id for worn ground round `outline` that shows over those of `others` it overlaps, or the
    /// nearest to that there is.
    fn id_over(&self, outline: &[[f64; 2]], others: &[Worn]) -> String {
        let top = others
            .iter()
            .filter(|o| overlaps(outline, &o.outline))
            .map(|o| o.id.as_str())
            .max()
            .unwrap_or_default();
        let mut taken = self.taken(KIND);
        let [x, z] = outline[0];
        // The seed goes on from the last id, so each is new.
        let mut seed = format!("{KIND}{:?}", [x, 0.0, z]);
        let mut best = String::new();
        for _ in 0..ID_TRIES {
            let id = ids::from_seed(&seed, "worn", 4, &mut taken);
            seed.clone_from(&id);
            if id > best {
                best = id;
            }
            if best.as_str() > top {
                break;
            }
        }
        best
    }

    /// Whether other worn ground shows over some of worn ground `id`.
    pub fn worn_under(&self, id: &str) -> bool {
        let all = self.worn();
        all.iter().find(|w| w.id == id).is_some_and(|w| {
            all.iter()
                .any(|o| o.id > w.id && overlaps(&w.outline, &o.outline))
        })
    }

    /// Puts worn ground `id` over what it overlaps, which gives it another id. Gives it as kept.
    pub fn raise_worn(&mut self, id: &str) -> Result<Worn, String> {
        let was = self.worn_ground(id)?;
        if !self.worn_under(id) {
            return Ok(was);
        }
        let mut now = was.clone();
        now.id = self.id_over(&was.outline, &self.worn());
        if self
            .worn()
            .iter()
            .any(|o| o.id > now.id && overlaps(&now.outline, &o.outline))
        {
            return Err("there's no room over what it overlaps: draw that again first".into());
        }
        self.put_rows(KIND, std::slice::from_ref(&now), std::slice::from_ref(&was))?;
        Ok(now)
    }

    /// Wears the ground inside `points` to `surface`. Gives it as drawn.
    pub fn add_worn(&mut self, points: &[[f64; 2]], surface: &str) -> Result<Worn, String> {
        let outline = outline(points, MOST_CORNERS)?;
        self.put_worn(&Worn {
            id: self.id_over(&outline, &self.worn()),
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
