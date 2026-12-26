//! The commands for a dungeon's masses, the second stage of designing a dungeon: plain boxes and
//! rounds made from its graph's spaces, and markings where doors, stairs and holes between them will
//! go.

use super::placing::point;
use super::{OnLand, Printed, editing, saved};
use crate::masses::{MarkChange, MarkEnd, MarkKind, MassChange};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

/// What `mass` does, in the dungeon `--dungeon` names. A mass is picked by its id.
#[derive(Subcommand, Debug)]
pub enum MassCommand {
    /// Lists the dungeon's masses and markings as JSON. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Adds a mass, a box with --size or a round with --radius, and saves the dungeon. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        name: String,
        #[command(flatten)]
        settings: MassSettings,
    },
    /// Changes what's given of a mass, and saves the dungeon. --size makes it a box and --radius a
    /// round. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        settings: MassSettings,
    },
    /// Takes a mass away, with the markings to and from it, and saves the dungeon.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
    /// Markings, each where a door, stairs, a hole or a gap between two masses will go.
    #[command(subcommand)]
    Mark(MarkCommand),
}

/// What to set of a mass.
#[derive(clap::Args, Debug)]
pub struct MassSettings {
    /// The graph space it's made from; empty takes it away.
    #[arg(long)]
    space: Option<String>,
    /// The middle of its floor, X,Y,Z in feet.
    #[arg(long, value_parser = point)]
    at: Option<[f64; 3]>,
    /// A box's width along x and depth along z before it turns, W,D in feet.
    #[arg(long, value_parser = size)]
    size: Option<[f64; 2]>,
    /// A round's radius, in feet.
    #[arg(long)]
    radius: Option<f64>,
    /// From its floor up to its ceiling, in feet.
    #[arg(long)]
    height: Option<f64>,
    /// Degrees it's turned about its middle.
    #[arg(long)]
    turn: Option<f64>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
}

impl MassSettings {
    fn change(self, name: Option<String>) -> MassChange {
        MassChange {
            name,
            space: self.space,
            at: self.at,
            size: self.size,
            radius: self.radius,
            height: self.height,
            turn: self.turn,
            note: self.note,
        }
    }
}

/// What `mass mark` does. A marking is picked by its id.
#[derive(Subcommand, Debug)]
pub enum MarkCommand {
    /// Adds a marking from a point in one mass to a point in another, and saves the dungeon. Prints
    /// it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// Its first end, MASS:X,Y,Z: a mass's id, and a point in it or on its wall, floor or ceiling.
        #[arg(long, value_parser = mark_end)]
        from: MarkEnd,
        /// Its other end, MASS:X,Y,Z.
        #[arg(long, value_parser = mark_end)]
        to: MarkEnd,
        #[command(flatten)]
        settings: MarkSettings,
    },
    /// Changes what's given of a marking, and saves the dungeon. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// Its first end, MASS:X,Y,Z.
        #[arg(long, value_parser = mark_end)]
        from: Option<MarkEnd>,
        /// Its other end, MASS:X,Y,Z.
        #[arg(long, value_parser = mark_end)]
        to: Option<MarkEnd>,
        #[command(flatten)]
        settings: MarkSettings,
    },
    /// Takes a marking away, and saves the dungeon.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// What to set of a marking.
#[derive(clap::Args, Debug)]
pub struct MarkSettings {
    /// What will go there: door, stairs, hole or gap. A new one is a door unless it says.
    #[arg(long, value_parser = MarkKind::named)]
    kind: Option<MarkKind>,
    /// The graph path it stands for; empty takes it away.
    #[arg(long)]
    path: Option<String>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
}

impl MarkSettings {
    fn change(self, from: Option<MarkEnd>, to: Option<MarkEnd>) -> MarkChange {
        MarkChange {
            kind: self.kind,
            path: self.path,
            from,
            to,
            note: self.note,
        }
    }
}

/// A box's size given as W,D, in feet.
fn size(text: &str) -> Result<[f64; 2], String> {
    let bad = || "give a size as W,D in feet".to_string();
    let (w, d) = text.split_once(',').ok_or_else(bad)?;
    let parse = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Ok([parse(w).ok_or_else(bad)?, parse(d).ok_or_else(bad)?])
}

/// A marking's end given as MASS:X,Y,Z.
fn mark_end(text: &str) -> Result<MarkEnd, String> {
    let (mass, at) = text
        .split_once(':')
        .ok_or("give an end as MASS:X,Y,Z, a mass's id and a point in it")?;
    Ok(MarkEnd {
        mass: mass.trim().to_string(),
        at: point(at)?,
    })
}

/// Runs a `mass` command.
pub(super) fn mass(command: MassCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        MassCommand::List { land } => {
            let editing = editing(&land)?;
            let masses = editing.masses().map_err(msg)?;
            let marks = editing.marks().map_err(msg)?;
            Printed::json(&json!({ "masses": masses, "marks": marks }))
        }
        MassCommand::Add { land, name, settings } => {
            let mut editing = editing(&land)?;
            let m = editing.add_mass(&name, &settings.change(None)).map_err(msg)?;
            saved(editing, serde_json::to_value(m)?)
        }
        MassCommand::Change {
            land,
            id,
            name,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let m = editing.change_mass(&id, &settings.change(name)).map_err(msg)?;
            saved(editing, serde_json::to_value(m)?)
        }
        MassCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_mass(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
        MassCommand::Mark(c) => mark(c),
    }
}

fn mark(command: MarkCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        MarkCommand::Add {
            land,
            from,
            to,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let k = editing
                .add_mark(from, to, &settings.change(None, None))
                .map_err(msg)?;
            saved(editing, serde_json::to_value(k)?)
        }
        MarkCommand::Change {
            land,
            id,
            from,
            to,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let k = editing
                .change_mark(&id, &settings.change(from, to))
                .map_err(msg)?;
            saved(editing, serde_json::to_value(k)?)
        }
        MarkCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_mark(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}
