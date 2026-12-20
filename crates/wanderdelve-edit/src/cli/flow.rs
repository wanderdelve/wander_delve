//! The commands for a zone's story seen from above, after the old editor's Flow view: its forces,
//! and the plans for its quests and NPCs.
use super::clockwise;
use super::{Among, OnLand, Printed, editing, json_object, opened_among, place, saved};
use anyhow::{Error, Result};
use clap::Subcommand;
use serde_json::{Value, json};

/// What `force` does. A force is picked by its id.
#[derive(Subcommand, Debug)]
pub enum ForceCommand {
    /// Lists the forces, optionally one zone's. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: Option<String>,
    },
    /// Adds a force to a zone, in the next colour, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        name: String,
        /// Its color, notes, loci and strokes, as JSON, as `change` takes them.
        #[arg(long, default_value = "{}")]
        fields: String,
    },
    /// Changes a force's fields, given as JSON, null taking one away, and saves the Land: name,
    /// zone, color like "#3cc8b4", notes, loci [[x, z], ...] where its activity comes from, and
    /// strokes [[[x, z], ...], ...] from where it acts to where it pushes. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Rubs out the parts of every force's strokes near a place, and saves the Land.
    Erase {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Ft.
        #[arg(long)]
        radius: f64,
    },
    /// Takes a force away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// `force` with `fields` in place of its own.
fn with_fields(force: &crate::forces::Force, fields: &str) -> Result<crate::forces::Force> {
    let mut row = serde_json::to_value(force)?;
    for (key, value) in json_object(fields, "fields")? {
        anyhow::ensure!(key != "id", "a force's id doesn't change");
        match value {
            Value::Null => drop(row.as_object_mut().expect("a record").remove(&key)),
            value => row[key] = value,
        }
    }
    Ok(serde_json::from_value(row)?)
}

/// Runs a `force` command.
pub fn force(command: ForceCommand) -> Result<Printed> {
    let msg = Error::msg;
    match command {
        ForceCommand::List { land, zone } => {
            let e = editing(&land)?;
            if let Some(zone) = &zone {
                e.zone(zone).map_err(msg)?;
            }
            Printed::json(&json!(e.forces(zone.as_deref())))
        }
        ForceCommand::Add {
            land,
            zone,
            name,
            fields,
        } => {
            let mut e = editing(&land)?;
            let force = e.add_force(&zone, &name).map_err(msg)?;
            let force = e.put_force(&with_fields(&force, &fields)?).map_err(msg)?;
            saved(e, json!(force))
        }
        ForceCommand::Change { land, id, fields } => {
            let mut e = editing(&land)?;
            let force = e.force(&id).map_err(msg)?;
            let force = e.put_force(&with_fields(&force, &fields)?).map_err(msg)?;
            saved(e, json!(force))
        }
        ForceCommand::Erase { land, at, radius } => {
            let mut e = editing(&land)?;
            let changed = e.erase_strokes(at, radius, |_| true).map_err(msg)?;
            saved(e, json!({ "changed": changed }))
        }
        ForceCommand::Remove { land, id } => {
            let mut e = editing(&land)?;
            e.remove_force(&id).map_err(msg)?;
            saved(e, json!({ "removed": id }))
        }
    }
}

/// What `quest-plan` does. A protoquest is a `quests/<id>` note, and its quest takes its id; a line
/// is a `chains/<key>` note.
#[derive(Subcommand, Debug)]
pub enum QuestPlanCommand {
    /// Lists a zone's quest lines and protoquests: whether each is made, the line it's in, what it
    /// comes after, and the hubs it's given and handed in at. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
    /// Adds a quest line to a zone, and saves the Land. Prints its key.
    AddLine {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        name: String,
    },
    /// Plans a quest in a zone, at the end of a line if one's given, and saves the Land. Prints its
    /// id.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        line: Option<String>,
    },
    /// Moves a protoquest to a line, or out of every line with none given, and saves the Land.
    Move {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: Option<String>,
        /// The place in the line it takes, from 0. Without it, its end, or where it is when it's in
        /// that line already.
        #[arg(long, requires = "line")]
        index: Option<usize>,
    },
    /// Makes a quest from a protoquest, with its id, name, level, zone, summary and placed giver,
    /// and saves the Land. Prints the quest.
    Make {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
    /// Takes away a quest line, whose protoquests stay in none, and saves the Land.
    RemoveLine {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        line: String,
    },
    /// Takes away a protoquest's plan, and saves the Land. A quest made from it stays.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
    /// Counts quests toward a hub's goal, or toward none with no hub given, and saves the Land.
    Link {
        #[command(flatten)]
        land: OnLand,
        #[arg(long, required_unless_present = "ids")]
        hub: Option<String>,
        #[arg(long = "id", required_unless_present = "near")]
        ids: Vec<String>,
        /// Every quest given in the hub's reach too.
        #[arg(long, requires = "hub")]
        near: bool,
    },
}

/// Runs a `quest-plan` command.
pub fn quest_plan(command: QuestPlanCommand) -> Result<Printed> {
    let msg = Error::msg;
    match command {
        QuestPlanCommand::List { land, zone } => {
            Printed::json(&json!(editing(&land)?.quest_plans(&zone).map_err(msg)?))
        }
        QuestPlanCommand::AddLine { land, zone, name } => {
            let mut e = editing(&land)?;
            let key = e.add_quest_line(&zone, &name).map_err(msg)?;
            saved(e, json!({ "key": key }))
        }
        QuestPlanCommand::Add {
            land,
            zone,
            name,
            line,
        } => {
            let mut e = editing(&land)?;
            let id = e.add_protoquest(&zone, &name, line.as_deref()).map_err(msg)?;
            saved(e, json!({ "id": id }))
        }
        QuestPlanCommand::Move {
            land,
            id,
            line,
            index,
        } => {
            let mut e = editing(&land)?;
            e.put_in_line(&id, line.as_deref(), index).map_err(msg)?;
            saved(e, json!({ "id": id, "line": line }))
        }
        QuestPlanCommand::Make { land, id } => {
            let mut e = editing(&land)?;
            let quest = e.make_quest(&id).map_err(msg)?;
            saved(e, json!(quest))
        }
        QuestPlanCommand::RemoveLine { land, line } => {
            let mut e = editing(&land)?;
            e.remove_quest_line(&line).map_err(msg)?;
            saved(e, json!({ "removed": line }))
        }
        QuestPlanCommand::Remove { land, id } => {
            let mut e = editing(&land)?;
            e.remove_protoquest(&id).map_err(msg)?;
            saved(e, json!({ "removed": id }))
        }
        QuestPlanCommand::Link {
            land,
            hub,
            mut ids,
            near,
        } => {
            let mut e = editing(&land)?;
            if let Some(hub) = hub.as_deref().filter(|_| near) {
                ids.extend(e.quests_near_hub(hub).map_err(msg)?);
                ids.sort();
                ids.dedup();
            }
            e.link_quests(&ids, hub.as_deref()).map_err(msg)?;
            saved(e, json!({ "hub": hub, "quests": ids }))
        }
    }
}

/// What `npc-plan` does. A planned NPC is an `npcs/<id>` note, and takes its id once it's placed.
#[derive(Subcommand, Debug)]
pub enum NpcPlanCommand {
    /// Lists a zone's NPCs, planned and placed, each with its plan. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        zone: String,
    },
    /// Plans an NPC in a zone, and saves the Land. Prints its id.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        name: String,
    },
    /// Places a planned NPC, with its id and name, and saves the Land. Prints it as placed.
    Place {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        id: String,
        /// The kind of NPC, by id.
        #[arg(long)]
        npc: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its height in feet; left out, it stands on the ground wherever that is.
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        /// The way it faces, degrees clockwise from above; 0 faces +z.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        yaw: f64,
    },
}

/// Runs an `npc-plan` command.
pub fn npc_plan(command: NpcPlanCommand) -> Result<Printed> {
    let msg = Error::msg;
    match command {
        NpcPlanCommand::List { land, among, zone } => {
            let mut e = opened_among(&land, &among)?;
            Printed::json(&json!(e.npc_plans(&zone).map_err(msg)?))
        }
        NpcPlanCommand::Add { land, zone, name } => {
            let mut e = editing(&land)?;
            let id = e.add_npc_plan(&zone, &name).map_err(msg)?;
            saved(e, json!({ "id": id }))
        }
        NpcPlanCommand::Place {
            land,
            among,
            id,
            npc,
            at: [x, z],
            y,
            yaw,
        } => {
            let mut e = opened_among(&land, &among)?;
            let at = y.map_or_else(|| vec![x, z], |y| vec![x, y, z]);
            let placed = e
                .place_npc_plan(&id, &npc, &at, clockwise::degrees(yaw))
                .map_err(msg)?;
            saved(e, clockwise::units(json!(placed)))
        }
    }
}
