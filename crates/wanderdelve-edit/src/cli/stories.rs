use super::{OnPackage, Printed, catalog, catalog_saved, json_object};
use crate::catalog_achievements::Facts;
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;
use wanderdelve_world::World;

#[derive(Subcommand, Debug)]
pub enum LoreCommand {
    /// Find entries by word prefixes. Dropped entries stay hidden unless requested.
    Search {
        #[command(flatten)]
        on: OnPackage,
        words: Vec<String>,
        #[arg(long = "type")]
        kind: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long,value_parser=["canon","draft","dropped","any"])]
        status: Option<String>,
    },
    /// Read an entry, backlinks, broken links and references that need checking.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Add an entry by slug and JSON fields. Defaults to a draft topic.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Set fields as JSON. Null clears an optional field.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Change the slug and update references throughout the package.
    Rename {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        to: String,
    },
    /// Set the lore shown by an item, quest, location, NPC or readable object.
    /// Pass --check to refresh the listed versions instead. Use --clear to unlink all.
    Link {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long, default_value = "")]
        land: String,
        #[arg(long,value_parser=["items","objects","locations","quests","spawns"])]
        kind: String,
        #[arg(long)]
        id: String,
        #[arg(long, required_unless_present = "clear")]
        entry: Vec<String>,
        #[arg(long, conflicts_with = "clear")]
        check: bool,
        #[arg(long, conflicts_with = "entry")]
        clear: bool,
    },
    /// Remove an entry. Use --anyway to leave dangling references.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

pub(super) fn lore(command: LoreCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    let add = matches!(command, LoreCommand::Add { .. });
    match command {
        LoreCommand::Search {
            on,
            words,
            kind,
            tag,
            status,
        } => {
            let hits = catalog(&on)?
                .search_lore(
                    &words.join(" "),
                    kind.as_deref(),
                    tag.as_deref(),
                    status.as_deref(),
                )
                .map_err(msg)?;
            Printed::json(&json!(hits))
        }
        LoreCommand::Show { on, id } => Printed::json(&catalog(&on)?.show_lore(&id).map_err(msg)?),
        LoreCommand::Add { on, id, fields } | LoreCommand::Change { on, id, fields } => {
            let mut c = catalog(&on)?;
            let r = c
                .put_lore(&id, &json_object(&fields, "fields")?, add)
                .map_err(msg)?;
            catalog_saved(c, json!(r))
        }
        LoreCommand::Rename { on, id, to } => {
            let mut c = catalog(&on)?;
            c.rename_lore(&id, &to).map_err(msg)?;
            catalog_saved(c, json!({"id":to}))
        }
        LoreCommand::Link {
            on,
            land,
            kind,
            id,
            entry,
            check,
            ..
        } => {
            let mut c = catalog(&on)?;
            c.set_shown_lore(&land, &kind, &id, &entry, check).map_err(msg)?;
            catalog_saved(c, json!({"id":id,"entries":entry}))
        }
        LoreCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_lore(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({"removed":id}))
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum AchievementCommand {
    /// List stock and custom achievements. With --problems, print only problems and fail if any.
    List {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        problems: bool,
    },
    /// Append a goal from JSON fields, generating its id if omitted.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        fields: String,
    },
    /// Patch a goal. Setting a criterion replaces the old one.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Remove a custom goal.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Turn off a stock goal or group. Use --on to restore it.
    Stock {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long = "on")]
        on_again: bool,
    },
    /// Set the sender of reward letters. Omit --name to restore the default.
    MailFrom {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: Option<String>,
    },
}

/// What achievements are made from in the World at `on`.
fn facts(on: &OnPackage) -> Result<Facts> {
    let world = match &on.packages {
        Some(dir) => World::open_among(&on.folder, dir),
        None => World::open(&on.folder),
    }?;
    Ok(Facts::of(&world))
}

pub(super) fn achievement(command: AchievementCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        AchievementCommand::List { on, problems } => {
            let c = catalog(&on)?;
            let out = c.achievements(&facts(&on)?).map_err(msg)?;
            if problems {
                let mut printed = Printed::json(&out["problems"])?;
                printed.wanting = out["problems"] != json!([]);
                return Ok(printed);
            }
            Printed::json(&out)
        }
        AchievementCommand::Add { on, fields } => {
            let mut c = catalog(&on)?;
            let r = c
                .put_achievement(None, &json_object(&fields, "fields")?)
                .map_err(msg)?;
            catalog_saved(c, json!(r))
        }
        AchievementCommand::Change { on, id, fields } => {
            let mut c = catalog(&on)?;
            let r = c
                .put_achievement(Some(&id), &json_object(&fields, "fields")?)
                .map_err(msg)?;
            catalog_saved(c, json!(r))
        }
        AchievementCommand::Remove { on, id } => {
            let mut c = catalog(&on)?;
            c.remove_achievement(&id).map_err(msg)?;
            catalog_saved(c, json!({"removed":id}))
        }
        AchievementCommand::Stock { on, id, on_again } => {
            let mut c = catalog(&on)?;
            match on_again {
                // One named by a template or stock/* that's off needs the rest of it kept off.
                true => c.achievement_stock_on(&id, &facts(&on)?),
                false => c.achievement_stock(&id, false),
            }
            .map_err(msg)?;
            catalog_saved(c, json!({"id":id,"on":on_again}))
        }
        AchievementCommand::MailFrom { on, name } => {
            let mut c = catalog(&on)?;
            c.achievement_mail_from(name.as_deref()).map_err(msg)?;
            catalog_saved(c, json!({"mailFrom":name}))
        }
    }
}
