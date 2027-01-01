//! The editor's side of drafting a flow's structure masses into floor plans (`wanderdelve_draft::floor_draft`):
//! whom it drafts for, and what isn't ready in the plans drafted.

use serde_json::{Value, json};
use wanderdelve_world::masses::{Mass, MassType};

pub use wanderdelve_draft::floor_draft::*;

impl crate::Editing {
    /// Whom plans are drafted for here, as a drafted plan's `draft` records it: the Land and the
    /// flow picked in it. None with no flow picked.
    pub fn draft_owner(&self) -> Option<Value> {
        let flow = self.flow()?;
        Some(json!({"land": self.land(), "flow": flow}))
    }

    /// The plans drafted for here, by id, with their fields.
    pub fn drafted_plans(&self) -> Vec<(String, serde_json::Map<String, Value>)> {
        let Some(owner) = self.draft_owner() else {
            return Vec::new();
        };
        let plans = self.package.records.of("structures");
        plans
            .filter(|(_, p)| p.get("draft").is_some_and(|d| drafted_for(d, &owner)))
            .map(|(id, p)| (id.to_string(), p.clone()))
            .collect()
    }

    /// What isn't ready in the plans drafted for the flow: rooms whose masses have
    /// changed or gone since they were drafted, what the draft couldn't settle, and structure
    /// masses no room records. Nothing before a plan's drafted.
    pub fn floor_plans_not_ready(&self) -> Vec<crate::ready::Found> {
        use crate::ready::Found;
        let plans = self.drafted_plans();
        if plans.is_empty() {
            return Vec::new();
        }
        let masses = self.masses().unwrap_or_default();
        let print = |id: &str| masses.iter().find(|m| m.id == id).map(fingerprint);
        let mut out = Vec::new();
        let mut recorded = std::collections::BTreeSet::new();
        for (plan, p) in &plans {
            for floor in p.get("floors").and_then(Value::as_array).into_iter().flatten() {
                for r in floor["rooms"].as_array().into_iter().flatten() {
                    let Some(first) = r["mass"].as_str() else { continue };
                    let ids: Vec<String> = match r["masses"].as_array() {
                        Some(all) => all
                            .iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect(),
                        None => vec![first.to_string()],
                    };
                    recorded.extend(ids.iter().cloned());
                    let name = r["name"].as_str().unwrap_or(first);
                    let room = |why: &str, say: String, fix: &str| Found {
                        kind: "room",
                        id: format!("{plan}/{name}"),
                        name: format!("Room {name}"),
                        why: why.into(),
                        say,
                        fixes: vec![fix.into()],
                        ..Found::default()
                    };
                    if let Some(gone) = ids.iter().find(|id| print(id).is_none()) {
                        out.push(room(
                            "massless",
                            format!("its mass {gone} is gone"),
                            "take the room out of the plan, or draft again with --replace",
                        ));
                    } else if r
                        .get("drafted")
                        .is_some_and(|d| d != &json!(drafted_from(&ids, print)))
                    {
                        out.push(room(
                            "out-of-step",
                            "its mass has changed since it was drafted".into(),
                            "change the room to match, or draft again with --replace",
                        ));
                    }
                }
            }
            let unsettled = p.get("draft").and_then(|d| d["unsettled"].as_array().cloned());
            for u in unsettled.into_iter().flatten() {
                let id = u["id"].as_str().unwrap_or_default().to_string();
                out.push(Found {
                    kind: match u["kind"].as_str() {
                        Some("mark") => "mark",
                        Some("mass") => "mass",
                        _ => "structure",
                    },
                    name: format!(
                        "Draft of {}",
                        p.get("name").and_then(Value::as_str).unwrap_or(plan)
                    ),
                    why: u["why"].as_str().unwrap_or("unsettled").into(),
                    say: u["say"].as_str().unwrap_or_default().into(),
                    fixes: vec![
                        "change the masses or markings and draft again with --replace".into(),
                        format!("or see to it in the plan by hand, then: mass settled --id {id}"),
                    ],
                    id,
                    ..Found::default()
                });
            }
        }
        let drafted = |m: &&Mass| m.kind == MassType::Structure && !recorded.contains(&m.id);
        for m in masses.iter().filter(drafted) {
            out.push(Found {
                kind: "mass",
                id: m.id.clone(),
                name: format!("Mass {}", m.name),
                why: "undrafted".into(),
                say: "no room in a drafted plan records it".into(),
                fixes: vec!["draft again with --replace, or add its room by hand".into()],
                at: Some([m.at[0], m.at[2]]),
                spots: vec![m.at],
                ..Found::default()
            });
        }
        out
    }
}
