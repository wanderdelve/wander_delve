//! The commands for an instanced Land's switches: each on or off in each copy, turned on by a
//! condition, and lasting the run or a boss's fight.

use super::{OnLand, Printed, editing, saved};
use crate::switches::SwitchChange;
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;
use wanderdelve_world::switches::Condition;

/// What `switch` does, on the instanced Land given. A switch is picked by its id.
#[derive(Subcommand, Debug)]
pub enum SwitchCommand {
    /// Lists the switches as JSON. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Adds a switch turned on by --when, and saves. Its id comes from --name. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long, value_parser = condition)]
        when: Condition,
        #[command(flatten)]
        settings: SwitchSettings,
    },
    /// Changes what's given of a switch, and saves. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long, value_parser = condition)]
        when: Option<Condition>,
        #[command(flatten)]
        settings: SwitchSettings,
    },
    /// Takes a switch away, and saves.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// What to set of a switch.
#[derive(clap::Args, Debug)]
pub struct SwitchSettings {
    /// What the editors call it; its id comes from it.
    #[arg(long)]
    name: Option<String>,
    /// The group, a boss's, whose fight it belongs to: it goes off again when that fight resets.
    /// Empty makes it last the run.
    #[arg(long)]
    fight: Option<String>,
}

/// A condition given as JSON: {"groupDead": GROUP}, {"used": OBJECT}, {"entered": [[X,Z],...]},
/// {"phase": {"group": GROUP, "phase": NAME}}, {"switch": ID}, or {"and"|"or"|"xor": [...]} and
/// {"not": ...} over others. It names groups, never units: a boss is a group.
fn condition(text: &str) -> Result<Condition, String> {
    serde_json::from_str(text).map_err(|e| {
        format!(
            "give a condition as JSON, such as {{\"groupDead\": \"boss\"}} or {{\"and\": [{{\"used\": \"lever\"}}, {{\"switch\": \"gate\"}}]}}: {e}"
        )
    })
}

/// Runs a `switch` command.
pub(super) fn switch(command: SwitchCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        SwitchCommand::List { land } => Printed::json(&json!(editing(&land)?.switches())),
        SwitchCommand::Add { land, when, settings } => {
            let mut e = editing(&land)?;
            let change = SwitchChange {
                name: settings.name,
                fight: settings.fight,
                when: None,
            };
            let s = e.add_switch(when, &change).map_err(msg)?;
            saved(e, serde_json::to_value(s)?)
        }
        SwitchCommand::Change {
            land,
            id,
            when,
            settings,
        } => {
            let mut e = editing(&land)?;
            let change = SwitchChange {
                name: settings.name,
                fight: settings.fight,
                when,
            };
            let s = e.change_switch(&id, &change).map_err(msg)?;
            saved(e, serde_json::to_value(s)?)
        }
        SwitchCommand::Remove { land, id } => {
            let mut e = editing(&land)?;
            e.remove_switch(&id).map_err(msg)?;
            saved(e, json!({ "removed": id }))
        }
    }
}
