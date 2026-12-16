//! The commands for a zone's story seen from above, after the old editor's Flow view: its forces.
use super::{OnLand, Printed, editing, json_object, place};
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

fn saved(mut e: crate::Editing, out: Value) -> Result<Printed> {
    e.save().map_err(Error::msg)?;
    Printed::json(&out)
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
            let changed = e.erase_strokes(at, radius).map_err(msg)?;
            saved(e, json!({ "changed": changed }))
        }
        ForceCommand::Remove { land, id } => {
            let mut e = editing(&land)?;
            e.remove_force(&id).map_err(msg)?;
            saved(e, json!({ "removed": id }))
        }
    }
}
