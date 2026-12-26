//! The commands for a dungeon's groups and patrols, the stage after its floor plans: where each
//! fight will be, how hard and what kind, before any unit is placed.

use super::placing::point;
use super::{Among, OnLand, Printed, editing, opened_among, saved};
use crate::groups::{Difficulty, GroupChange};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

/// What `group` does, in the dungeon `--dungeon` names. A group is picked by its id.
#[derive(Subcommand, Debug)]
pub enum GroupCommand {
    /// Lists the dungeon's groups and patrols as JSON. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Lists the tags a group can have, as JSON: the roles, the families of the creatures that can
    /// be placed, and the kinds of fight. Changes nothing.
    Tags {
        #[command(flatten)]
        land: OnLand,
        /// The installed packages, whose creatures' families are tags too.
        #[command(flatten)]
        among: Among,
    },
    /// Adds a group standing at --at, or with --path a patrol, and saves the dungeon. It's named
    /// for the masses it stands in unless --name is given. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// The installed packages, whose creatures' families are tags too.
        #[command(flatten)]
        among: Among,
        /// Where it stands, X,Y,Z in feet: a group's middle, or where a patrol starts.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        at: [f64; 3],
        /// Its name, in place of one made from its masses.
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        settings: GroupSettings,
    },
    /// Changes what's given of a group, and saves the dungeon. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        /// The installed packages, whose creatures' families are tags too.
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        id: String,
        /// Where it stands, X,Y,Z in feet.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        at: Option<[f64; 3]>,
        /// Its name; empty goes back to one made from its masses.
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        settings: GroupSettings,
    },
    /// Takes a group away, and saves the dungeon.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// What to set of a group.
#[derive(clap::Args, Debug)]
pub struct GroupSettings {
    /// How near it a player draws it, in feet. A new one's is 40.
    #[arg(long)]
    radius: Option<f64>,
    /// easy, normal, hard or deadly, for one player at the dungeon's level. A new one's is normal.
    #[arg(long, value_parser = Difficulty::named)]
    difficulty: Option<Difficulty>,
    /// Its tags, TAG,TAG: roles, creature families and kinds of fight, as `group tags` lists them.
    /// Empty takes them all away.
    #[arg(long)]
    tags: Option<String>,
    /// Where a patrol walks to from where it stands, and back: X,Y,Z;X,Y,Z in feet. Empty makes it
    /// a group that stands still.
    #[arg(long, allow_hyphen_values = true)]
    path: Option<String>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
}

impl GroupSettings {
    fn change(self, name: Option<String>, at: Option<[f64; 3]>) -> Result<GroupChange, String> {
        let tags = self.tags.map(|t| {
            let tags = t.split(',').map(|t| t.trim().to_string());
            tags.filter(|t| !t.is_empty()).collect()
        });
        let path = match self.path {
            None => None,
            Some(p) => Some(path(&p)?),
        };
        Ok(GroupChange {
            name,
            at,
            radius: self.radius,
            difficulty: self.difficulty,
            tags,
            path,
            note: self.note,
        })
    }
}

/// A patrol's path given as X,Y,Z;X,Y,Z, in feet, or nothing.
fn path(text: &str) -> Result<Vec<[f64; 3]>, String> {
    let points = text.split(';').map(str::trim).filter(|p| !p.is_empty());
    points
        .map(|p| point(p).map_err(|_| format!("give a path as X,Y,Z;X,Y,Z in feet, not {p:?}")))
        .collect()
}

/// Runs a `group` command.
pub(super) fn group(command: GroupCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        GroupCommand::List { land } => {
            let editing = editing(&land)?;
            Printed::json(&json!(editing.groups().map_err(msg)?))
        }
        GroupCommand::Tags { land, among } => {
            let mut editing = opened_among(&land, &among)?;
            Printed::json(&json!(editing.group_tags()))
        }
        GroupCommand::Add {
            land,
            among,
            at,
            name,
            settings,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let change = settings.change(name, None).map_err(msg)?;
            let g = editing.add_group(at, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(g)?)
        }
        GroupCommand::Change {
            land,
            among,
            id,
            at,
            name,
            settings,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let change = settings.change(name, at).map_err(msg)?;
            let g = editing.change_group(&id, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(g)?)
        }
        GroupCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_group(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}
