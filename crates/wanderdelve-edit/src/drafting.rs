//! Drafting a flow's or old dungeon's structure masses into structure plans, written to the
//! package's records and placed on its Land, and marking what the draft couldn't settle as seen to.
//! Both work on the package as it's saved.

use std::path::Path;

use serde_json::{Value, json};

use crate::Editing;
use crate::catalog::Catalog;
use crate::catalog_definitions::Definition;

/// Whom plans are drafted for in `editing`: its old dungeon, or its Land and flow.
fn owner(editing: &Editing) -> Result<Value, String> {
    editing
        .draft_owner()
        .ok_or_else(|| "masses are in a flow: pick one".to_string())
}

/// The field a drafted plan keeps whom and which structure it was drafted for in.
const DRAFT: &str = "draft";

/// Drafts structure plans from the structure masses of the flow or old dungeon `open` opens, in the
/// package in source folder `folder`, writes them, and places the new ones, saving the Land. Plans
/// drafted before are refused unless `replace`, which drafts them again where they stand. Gives
/// what's drafted and placed, and what the draft couldn't settle.
pub fn draft(
    folder: &Path,
    open: &dyn Fn() -> Result<Editing, String>,
    replace: bool,
) -> Result<Value, String> {
    let first = open()?;
    let masses = first.masses()?;
    let owner = owner(&first)?;
    if masses.is_empty() {
        return Err("there are no masses to draft from".into());
    }
    let marks = first.marks()?;
    let (wall, usual) = match (first.dungeon(), first.flow()) {
        (Some(id), _) => {
            let row = crate::dungeons::dungeons(folder)?
                .into_iter()
                .find(|d| d.id == id)
                .ok_or_else(|| format!("there's no dungeon {id}"))?;
            (row.wall_width, row.name)
        }
        (None, flow) => {
            let flow = flow.unwrap_or_default();
            let named = first.flows().into_iter().find(|f| f.id == flow);
            let name = named.map_or(flow.to_string(), |f| f.name);
            (wanderdelve_world::masses::WALL_WIDTH_FT, name)
        }
    };
    drop(first);
    let (drafts, unsettled) = crate::floor_draft::draft(&masses, &marks, wall, &usual);
    let mark_of = |d: &crate::floor_draft::Draft| {
        let mut mark = owner.clone();
        mark["structure"] = json!(d.structure);
        mark
    };
    // The plans drafted before, each refused unless they're to be drafted again.
    let mut catalog = Catalog::open(folder)?;
    let mut before = Vec::new();
    for d in &drafts {
        let mark = mark_of(d);
        let found = catalog.definitions(Definition::Structure)?.into_iter().find(|n| {
            catalog.definition(Definition::Structure, &n.id).is_ok_and(|f| {
                f.get(DRAFT)
                    .is_some_and(|d| crate::floor_draft::drafted_for(d, &mark))
            })
        });
        if let Some(n) = &found
            && !replace
        {
            return Err(format!(
                "{} is drafted already, as {}: drafting it again loses what's changed in it since",
                d.structure, n.id
            ));
        }
        before.push(found.map(|n| n.id));
    }
    // A plan drafted again stands where its anchor now is. It's taken down first, or changing a plan
    // in use would keep the old one standing as a frozen revision.
    let redrafted: Vec<&String> = before.iter().flatten().collect();
    if !redrafted.is_empty() {
        let mut editing = open()?;
        let slug = format!("{}:", editing.slug());
        let standing: Vec<String> = editing
            .structures()
            .into_iter()
            .filter(|p| {
                redrafted
                    .iter()
                    .any(|id| p.structure.strip_prefix(&slug).unwrap_or(&p.structure) == id.as_str())
            })
            .map(|p| p.id)
            .collect();
        if !standing.is_empty() {
            editing.remove_structures(&standing)?;
            editing.save()?;
        }
        catalog = Catalog::open(folder)?;
    }
    let mut written = Vec::new();
    let all_unsettled: Vec<Value> = unsettled
        .iter()
        .map(|u| json!({"kind": u.kind, "id": u.id, "why": u.why, "say": u.say}))
        .collect();
    for (d, before) in drafts.iter().zip(&before) {
        let mut fields = d.plan.as_object().cloned().unwrap_or_default();
        let mut kept = mark_of(d);
        // Each draft keeps what wasn't settled in it, till it's settled.
        let own: Vec<Value> = unsettled
            .iter()
            .filter(|u| u.structure == d.structure)
            .map(|u| json!({"kind": u.kind, "id": u.id, "why": u.why, "say": u.say}))
            .collect();
        kept["unsettled"] = json!(own);
        fields.insert(DRAFT.into(), kept);
        let plan = match before {
            Some(id) => catalog.change_definition(Definition::Structure, id, &fields),
            None => catalog.add_definition(Definition::Structure, &d.structure, &fields),
        }?;
        written.push(plan["id"].as_str().unwrap_or_default().to_string());
    }
    catalog.save()?;
    let mut editing = open()?;
    let mut out = Vec::new();
    for (d, plan) in drafts.iter().zip(&written) {
        let placed = editing.place_structure(plan, &d.at, 0.0)?;
        out.push(json!({"structure": d.structure, "plan": plan, "placed": placed.id, "at": placed.at}));
    }
    editing.save()?;
    Ok(json!({"drafted": out, "unsettled": all_unsettled}))
}

/// Takes what the draft couldn't settle about `id` off the plans drafted for `owner`, as
/// `Editing::draft_owner` gives it, in the package in source folder `folder`, once it's been seen
/// to by hand. Gives how many it took.
pub fn settled(folder: &Path, owner: &Value, id: &str) -> Result<usize, String> {
    let mut catalog = Catalog::open(folder)?;
    let mut taken = 0;
    for n in catalog.definitions(Definition::Structure)? {
        let fields = catalog.definition(Definition::Structure, &n.id)?;
        let Some(draft) = fields
            .get(DRAFT)
            .filter(|d| crate::floor_draft::drafted_for(d, owner))
        else {
            continue;
        };
        let list = draft["unsettled"].as_array().cloned().unwrap_or_default();
        let kept: Vec<Value> = list.iter().filter(|u| u["id"] != json!(id)).cloned().collect();
        if kept.len() == list.len() {
            continue;
        }
        taken += list.len() - kept.len();
        let mut draft = draft.clone();
        draft["unsettled"] = json!(kept);
        let change = serde_json::Map::from_iter([(DRAFT.to_string(), draft)]);
        catalog.change_definition(Definition::Structure, &n.id, &change)?;
    }
    if taken == 0 {
        return Err(format!("nothing unsettled is about {id}"));
    }
    catalog.save()?;
    Ok(taken)
}
