//! The commands for a flow's or old dungeon's groups and patrols, the stage after its floor plans:
//! where each fight will be, how hard and what kind, before any unit is placed.

use super::dungeon_flows::{At, at};
use super::{Among, InFlow, Printed, editing_in, opened_among_in, saved};
use crate::groups::{Difficulty, GroupChange};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

/// What `group` does, in the flow `--flow` names on a Land, or in the old dungeon `--dungeon`
/// names. A group is picked by its id.
#[derive(Subcommand, Debug)]
pub enum GroupCommand {
    /// Lists the groups and patrols as JSON. Changes nothing.
    List {
        #[command(flatten)]
        land: InFlow,
    },
    /// Lists the tags a group can have, as JSON: the roles, the families of the creatures that can
    /// be placed, and the kinds of fight. Changes nothing.
    Tags {
        #[command(flatten)]
        land: InFlow,
        /// The installed packages, whose creatures' families are tags too.
        #[command(flatten)]
        among: Among,
    },
    /// Adds a group standing at --at, or with --path a patrol, and saves. It's named for the masses
    /// it stands in unless --name is given. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        /// The installed packages, whose creatures' families are tags too.
        #[command(flatten)]
        among: Among,
        /// Where it stands, in feet: a group's middle, or where a patrol starts. X,Z on a Land's
        /// ground, or X,Y,Z.
        #[arg(long, value_parser = at, allow_hyphen_values = true)]
        at: At,
        /// Its name, in place of one made from its masses.
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        settings: GroupSettings,
    },
    /// Changes what's given of a group, and saves. Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        /// The installed packages, whose creatures' families are tags too.
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        id: String,
        /// Where it stands, in feet: X,Z on a Land's ground, or X,Y,Z.
        #[arg(long, value_parser = at, allow_hyphen_values = true)]
        at: Option<At>,
        /// Its name; empty goes back to one made from its masses.
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        settings: GroupSettings,
    },
    /// Takes a group away, and saves.
    Remove {
        #[command(flatten)]
        land: InFlow,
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
    /// Where a patrol walks to from where it stands, and back, in feet: X,Z;X,Z on a Land's ground,
    /// or X,Y,Z;X,Y,Z. Empty makes it a group that stands still.
    #[arg(long, allow_hyphen_values = true)]
    path: Option<String>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
}

impl GroupSettings {
    /// The change these settings make in `editing`, with `name` and where it stands, `at`: each
    /// point given X,Z stands on the ground there.
    fn change(
        self,
        editing: &crate::Editing,
        name: Option<String>,
        at: Option<At>,
    ) -> Result<GroupChange, String> {
        let tags = self.tags.map(|t| {
            let tags = t.split(',').map(|t| t.trim().to_string());
            tags.filter(|t| !t.is_empty()).collect()
        });
        let path = match self.path {
            None => None,
            Some(p) => Some(
                path(&p)?
                    .iter()
                    .map(|p| editing.point_at(&p.0))
                    .collect::<Result<_, _>>()?,
            ),
        };
        Ok(GroupChange {
            name,
            at: at.map(|a| editing.point_at(&a.0)).transpose()?,
            radius: self.radius,
            difficulty: self.difficulty,
            tags,
            path,
            note: self.note,
        })
    }
}

/// A patrol's path given as X,Z;X,Z or X,Y,Z;X,Y,Z, in feet, or nothing.
fn path(text: &str) -> Result<Vec<At>, String> {
    let points = text.split(';').map(str::trim).filter(|p| !p.is_empty());
    points
        .map(|p| at(p).map_err(|_| format!("give a path as X,Z;X,Z or X,Y,Z;X,Y,Z in feet, not {p:?}")))
        .collect()
}

/// Runs a `group` command.
pub(super) fn group(command: GroupCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        GroupCommand::List { land } => {
            let editing = editing_in(&land)?;
            Printed::json(&json!(editing.groups().map_err(msg)?))
        }
        GroupCommand::Tags { land, among } => {
            let mut editing = opened_among_in(&land, &among)?;
            Printed::json(&json!(editing.group_tags()))
        }
        GroupCommand::Add {
            land,
            among,
            at,
            name,
            settings,
        } => {
            let mut editing = opened_among_in(&land, &among)?;
            let change = settings.change(&editing, name, Some(at)).map_err(msg)?;
            let at = change.at.ok_or_else(|| anyhow::anyhow!("give where it stands"))?;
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
            let mut editing = opened_among_in(&land, &among)?;
            let change = settings.change(&editing, name, at).map_err(msg)?;
            let g = editing.change_group(&id, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(g)?)
        }
        GroupCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_group(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}
