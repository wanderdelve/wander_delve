//! A Land's flows: each a dungeon's stages (its graph, masses, groups and the rest), tied to a point
//! in the Land rather than to a dungeon. A Land can hold several, and a flow takes up whatever space
//! its contents do. Each is a record of the Land's own, kept as `flows`, and every stage record
//! names the flow it's in by its `flow` field.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::ids::from_name;

/// The records flows are.
pub const KIND: &str = "flows";
/// The field a stage record names its flow by.
pub const FIELD: &str = "flow";

/// The kinds of records that are a flow's stages, each kept within one flow.
pub const STAGES: [&str; 7] = [
    crate::graph::SECTIONS,
    crate::graph::SPACES,
    crate::graph::PATHS,
    crate::graph::ROUTES,
    crate::masses::MASSES,
    crate::masses::MARKS,
    crate::groups::GROUPS,
];

/// The stages that fit the ground where they stand, so a flow holding any can't move its point.
const CONCRETE: [&str; 3] = [crate::masses::MASSES, crate::masses::MARKS, crate::groups::GROUPS];

/// Whether records of `kind` are a flow's stages.
pub fn is_stage(kind: &str) -> bool {
    STAGES.contains(&kind)
}

/// A flow: a name, and the point in the Land it's at.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Flow {
    pub id: String,
    pub name: String,
    /// Where it is, [x, y, z] in feet.
    pub at: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Editing {
    /// The flow being worked in, by id, when one's picked.
    pub fn flow(&self) -> Option<&str> {
        self.flow.as_deref()
    }

    /// Works in flow `id` from now on, or in none. Refuses a flow the Land hasn't got.
    pub fn pick_flow(&mut self, id: Option<&str>) -> Result<(), String> {
        if let Some(id) = id {
            self.flow_named(id)?;
        }
        self.flow = id.map(str::to_string);
        Ok(())
    }

    /// Refuses a flow's stage, `what`, unless a flow's picked.
    pub(crate) fn stages_here(&self, what: &str) -> Result<(), String> {
        match self.flow() {
            Some(_) => Ok(()),
            None => Err(format!("{what} is in a flow: pick one with --flow")),
        }
    }

    /// The name of the flow picked, or of the Land with none picked.
    pub fn flow_name(&self) -> String {
        let picked = self
            .flow()
            .and_then(|id| self.flows().into_iter().find(|f| f.id == id));
        picked.map_or_else(|| self.place_name().to_string(), |f| f.name)
    }

    /// The Land's flows, in id order.
    pub fn flows(&self) -> Vec<Flow> {
        self.rows(KIND)
    }

    fn flow_named(&self, id: &str) -> Result<Flow, String> {
        self.row(KIND, id).ok_or_else(|| format!("there's no flow {id}"))
    }

    /// The stage records of `kinds` in flow `id`, by kind and record id.
    fn flow_holds(&self, id: &str, kinds: &[&str]) -> Vec<(String, String)> {
        let land = &self.package.lands[&self.land];
        let mut out = Vec::new();
        for kind in kinds {
            for (rid, r) in land.records.of(kind) {
                if r.get(FIELD).and_then(Value::as_str) == Some(id) {
                    out.push((kind.to_string(), rid.to_string()));
                }
            }
        }
        out
    }

    /// The point at `at`: [x, z] on the ground there, or [x, y, z].
    pub(crate) fn point_at(&self, at: &[f64]) -> Result<[f64; 3], String> {
        let (x, y, z) = match at {
            [x, z] => (*x, None, *z),
            [x, y, z] => (*x, Some(*y), *z),
            _ => return Err("at is [x, z] or [x, y, z]".into()),
        };
        self.on_ground([x, z])?;
        let y = y.or_else(|| self.terrain.height_at(x, z));
        Ok([x, y.unwrap_or(0.0), z])
    }

    /// Adds a flow named `name` at `at`, [x, z] on the ground or [x, y, z]. Gives it as added.
    pub fn add_flow(&mut self, name: &str, at: &[f64]) -> Result<Flow, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A flow needs a name.".into());
        }
        let taken = self.taken(KIND);
        let taken = taken.iter().map(String::as_str).collect();
        let f = Flow {
            id: from_name(name, "flow", &taken),
            name: name.to_string(),
            at: self.point_at(at)?,
            note: None,
            rest: Map::new(),
        };
        self.put_rows(KIND, std::slice::from_ref(&f), &[])?;
        Ok(f)
    }

    /// Renames flow `id`, and sets its note where `note` is given, an empty one taking it away.
    /// Gives it as changed.
    pub fn change_flow(&mut self, id: &str, name: Option<&str>, note: Option<&str>) -> Result<Flow, String> {
        let mut f = self.flow_named(id)?;
        if let Some(name) = name {
            let name = name.trim();
            if name.is_empty() {
                return Err("A flow needs a name.".into());
            }
            f.name = name.to_string();
        }
        if let Some(note) = note {
            f.note = Some(note.trim().to_string()).filter(|n| !n.is_empty());
        }
        self.put_rows(KIND, std::slice::from_ref(&f), &[])?;
        Ok(f)
    }

    /// Moves flow `id`'s point to `at`. Refuses once it holds anything but a graph, since that fits
    /// the ground where it stands. Gives it as moved.
    pub fn move_flow(&mut self, id: &str, at: &[f64]) -> Result<Flow, String> {
        let mut f = self.flow_named(id)?;
        if let Some((kind, rid)) = self.flow_holds(id, &CONCRETE).first() {
            return Err(format!(
                "{} can't move: it holds {} {rid}, which fits the ground where it stands",
                f.name,
                kind.replace('-', " ")
            ));
        }
        f.at = self.point_at(at)?;
        self.put_rows(KIND, std::slice::from_ref(&f), &[])?;
        Ok(f)
    }

    /// Takes flow `id` away, which has to hold nothing. No longer works in it, if it was.
    pub fn remove_flow(&mut self, id: &str) -> Result<(), String> {
        let f = self.flow_named(id)?;
        let held = self.flow_holds(id, &STAGES);
        if !held.is_empty() {
            return Err(format!(
                "{} holds {} records: remove them first",
                f.name,
                held.len()
            ));
        }
        self.put_rows(KIND, &[], std::slice::from_ref(&f))?;
        if self.flow() == Some(id) {
            self.flow = None;
        }
        Ok(())
    }
}
