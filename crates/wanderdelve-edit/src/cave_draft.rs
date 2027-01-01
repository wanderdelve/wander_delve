//! The editor's side of drafting a flow's cave masses into a cave network
//! (`wanderdelve_draft::cave_draft`): it carves the network as part of the stroke being made, then
//! lays a join for each marking from a cave mass to a structure's or a surface mass.

use serde_json::{Value, json};

use crate::Editing;
use crate::cave_joins::{Make, Start, Way, lay, next_id};
use crate::cave_ops::{only, slug};
use crate::masses::{Mark, MarkKind, MassType};
pub use wanderdelve_draft::cave_draft::*;

impl Editing {
    /// Drafts the open flow's cave masses into new network `net`, as `caveDraft` asks: what it made,
    /// and what it couldn't.
    pub(crate) fn draft_caves(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net", "seed", "density"])?;
        let net = op["net"]
            .as_str()
            .ok_or("give net, a new network's name")?
            .to_string();
        slug(&net)?;
        let seed = op
            .get("seed")
            .map_or(Some(1), Value::as_i64)
            .ok_or("give seed, a whole number")?;
        let density = op
            .get("density")
            .map_or(Some(0.3), Value::as_f64)
            .filter(|d| (0.0..=1.0).contains(d))
            .ok_or("give density, 0 to 1")?;
        let masses = self.masses()?;
        let marks = self.marks()?;
        let mut joins = Vec::new();
        let mut made = self.dig(|dig, t| {
            let d = carve(dig, &t.heights(), &net, seed, density, &masses, &marks)?;
            joins = d.joins;
            Ok(d.said)
        })?;
        let kind_of = |id: &str| masses.iter().find(|m| m.id == id).map(|m| m.kind);
        let mut unsettled = Vec::new();
        let mut joined = Vec::new();
        for k in joins {
            match self.draft_join(k, &kind_of) {
                Ok(id) => joined.push(json!({"mark": k.id, "join": id})),
                Err(why) => unsettled.push(json!({"mark": k.id, "why": why})),
            }
        }
        made["joins"] = json!(joined);
        made["unsettled"] = json!(unsettled);
        Ok(made)
    }

    /// Lays a join for marking `k` between a cave mass and another kind: from the doorway of the
    /// structure standing where its structure end is, or opening onto its surface end. Its id.
    fn draft_join(&mut self, k: &Mark, kind_of: &dyn Fn(&str) -> Option<MassType>) -> Result<String, String> {
        let cave_first = kind_of(&k.from.mass) == Some(MassType::Cave);
        let (cave, other) = if cave_first {
            (&k.from, &k.to)
        } else {
            (&k.to, &k.from)
        };
        let start = match kind_of(&other.mass) {
            Some(MassType::Surface) if matches!(k.kind, MarkKind::Hole | MarkKind::Ladder) => {
                return Err("a shaft up to the open isn't drafted: cut it with caveBrush".into());
            }
            Some(MassType::Surface) => (Start::Open { at: other.at }, Way::To(cave.at)),
            _ => {
                let [x, _, z] = other.at;
                let standing = self.terrain.structures().into_iter().find(|(p, plan)| {
                    let placed = wanderdelve_ground::place(
                        std::sync::Arc::new(wanderdelve_ground::prepare(plan)),
                        p.at,
                        p.turn,
                    );
                    placed.in_footprint(x, z)
                        || placed
                            .doorways()
                            .iter()
                            .any(|d| (d.at[0] - x).hypot(d.at[2] - z) < 4.0)
                });
                let (p, _) = standing.ok_or_else(|| {
                    format!(
                        "no structure stands at {}'s end in {}: draft the structures first",
                        k.id, other.mass
                    )
                })?;
                let door = Start::Door {
                    id: p.id.clone(),
                    at: Some(other.at),
                };
                (door, Way::Out)
            }
        };
        self.dig(|dig, t| {
            let id = next_id(dig.land);
            let join = lay(dig.land, t, &id, &start.0, start.1, &Make::default())?;
            dig.keep_join(t, &join)?;
            Ok(json!(id))
        })
        .map(|v| v.as_str().unwrap_or_default().to_string())
    }
}
