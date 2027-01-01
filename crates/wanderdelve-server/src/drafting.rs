//! Drafting a dungeon's masses and markings into what the game walks, as the editor drafts them
//! (`wanderdelve_draft`): its structure masses into structure plans, each with the spot it's
//! placed at, and its cave masses into a new cave network of its Land. The dungeons the game makes
//! itself are drafted this way as they're made.

use serde_json::{Value, json};
use wanderdelve_draft::cave_dig::{Dig, Heights};
use wanderdelve_draft::floor_draft::{Draft, Unsettled};
use wanderdelve_source::{edit::Stroke, land::Land};
use wanderdelve_world::masses::{Mark, Mass, MassType};

/// How a dungeon's masses are drafted: the wall width between masses, what structures that name
/// none are called, and the new cave network's name, seed and density.
pub struct Asked<'a> {
    pub wall: f64,
    pub usual: &'a str,
    pub net: &'a str,
    pub seed: i64,
    pub density: f64,
}

/// What drafting made: the structure plans and where each stands, what they couldn't settle, what
/// the cave network's draft says of it (null with no cave masses), and the markings from a cave to
/// another kind of mass, left for whoever lays joins.
pub struct Drafted {
    pub plans: Vec<Draft>,
    pub unsettled: Vec<Unsettled>,
    pub caves: Value,
    pub joins: Vec<String>,
}

/// Drafts `masses` and `marks` into `land`, over ground `heights`, as `asked` says.
pub fn draft(
    land: &mut Land,
    heights: Heights<'_>,
    masses: &[Mass],
    marks: &[Mark],
    asked: &Asked<'_>,
) -> Result<Drafted, String> {
    let (plans, unsettled) = wanderdelve_draft::floor_draft::draft(masses, marks, asked.wall, asked.usual);
    let (mut caves, mut joins) = (Value::Null, Vec::new());
    if masses.iter().any(|m| m.kind == MassType::Cave) {
        let mut stroke = Stroke::default();
        let mut dig = Dig {
            land,
            stroke: &mut stroke,
        };
        let d = wanderdelve_draft::cave_draft::carve(
            &mut dig,
            heights,
            asked.net,
            asked.seed,
            asked.density,
            masses,
            marks,
        )?;
        caves = d.said;
        joins = d.joins.iter().map(|k| k.id.clone()).collect();
    }
    Ok(Drafted {
        plans,
        unsettled,
        caves,
        joins,
    })
}

impl Drafted {
    /// What it made, said as the editor says it.
    pub fn said(&self) -> Value {
        let plans: Vec<Value> = self
            .plans
            .iter()
            .map(|d| json!({"structure": d.structure, "at": d.at}))
            .collect();
        json!({"plans": plans, "caves": self.caves, "joins": self.joins})
    }
}

#[cfg(test)]
#[path = "drafting_tests.rs"]
mod tests;
