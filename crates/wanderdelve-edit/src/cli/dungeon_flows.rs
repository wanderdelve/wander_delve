//! The commands for a Land's flows: each a dungeon's stages tied to a point in the Land, picked for
//! the stage commands with --flow.

use super::{OnLand, Printed, editing, saved};
use anyhow::{Error, Result};
use clap::Subcommand;
use serde_json::json;

/// What `flow` does on a Land. A flow is picked by its id.
#[derive(Subcommand, Debug)]
pub enum FlowCommand {
    /// Lists the Land's flows as JSON. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Adds a flow at a point, empty, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        name: String,
        /// Where it is: X,Z on the ground there, or X,Y,Z, in feet.
        #[arg(long, value_parser = at, allow_hyphen_values = true)]
        at: At,
    },
    /// Renames a flow or sets its note, and saves the Land. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// Empty takes it away.
        #[arg(long)]
        note: Option<String>,
    },
    /// Moves a flow's point, while it holds nothing but a graph, and saves the Land. Prints it.
    Move {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// X,Z on the ground there, or X,Y,Z, in feet.
        #[arg(long, value_parser = at, allow_hyphen_values = true)]
        at: At,
    },
    /// Takes a flow that holds nothing away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// A point given as X,Z or X,Y,Z, in feet.
#[derive(Clone, Debug)]
pub struct At(pub Vec<f64>);

pub(super) fn at(text: &str) -> Result<At, String> {
    let parts: Option<Vec<f64>> = text
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect();
    parts
        .filter(|p| p.len() == 2 || p.len() == 3)
        .map(At)
        .ok_or_else(|| "give a point as X,Z or X,Y,Z in feet".into())
}

pub(super) fn flow(command: FlowCommand) -> Result<Printed> {
    let msg = Error::msg;
    match command {
        FlowCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.flows())?),
        FlowCommand::Add { land, name, at } => {
            let mut editing = editing(&land)?;
            let f = editing.add_flow(&name, &at.0).map_err(msg)?;
            saved(editing, serde_json::to_value(f)?)
        }
        FlowCommand::Change { land, id, name, note } => {
            let mut editing = editing(&land)?;
            let f = editing
                .change_flow(&id, name.as_deref(), note.as_deref())
                .map_err(msg)?;
            saved(editing, serde_json::to_value(f)?)
        }
        FlowCommand::Move { land, id, at } => {
            let mut editing = editing(&land)?;
            let f = editing.move_flow(&id, &at.0).map_err(msg)?;
            saved(editing, serde_json::to_value(f)?)
        }
        FlowCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_flow(&id).map_err(msg)?;
            saved(editing, json!({"removed": id}))
        }
    }
}
