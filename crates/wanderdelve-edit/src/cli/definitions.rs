use super::{OnPackage, Printed, catalog, catalog_saved, json_object, place};
use crate::catalog_definitions::Definition;
use anyhow::Result;
use clap::Subcommand;
use serde_json::{Value, json};
use wanderdelve_render::objects::Catalogue;

#[derive(Subcommand, Debug)]
pub enum DefinitionCommand {
    /// List this package's definitions, by name.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Read the definition and its uses. For objects and structures probe footholds at X,Z in feet.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long,value_parser=place,allow_hyphen_values=true,default_value="0,0")]
        at: [f64; 2],
    },
    /// Check every definition without writing. Exits with 1 if any have problems. Structures list
    /// warnings too, such as an object or a candle that floats.
    Check {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Create a definition. Supply JSON fields including an optional id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "{}")]
        fields: String,
    },
    /// Change fields as JSON. Null takes a field away.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Edit a list by JSON pointer, e.g. /pieces or /floors/0/walls/1/openings.
    /// Omit --index to append or --value to delete. Indices start at zero.
    Part {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        path: String,
        #[arg(long, required_unless_present = "value")]
        index: Option<usize>,
        #[arg(long)]
        value: Option<String>,
    },
    /// Remove a definition. Refuses one used in the package unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

pub(super) fn run(what: Definition, command: DefinitionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        DefinitionCommand::List { on } => {
            Printed::json(&json!(catalog(&on)?.definitions(what).map_err(msg)?))
        }
        DefinitionCommand::Show { on, id, at } => {
            let mut c = catalog(&on)?;
            let r = c.definition(what, &id).map_err(msg)?;
            let details = match what {
                Definition::Structure => c.plan_details(&r, at).map_err(msg)?,
                Definition::Object => {
                    let worn = c.set().map(Catalogue::read).transpose()?.unwrap_or_default();
                    crate::catalog_objects::object_details(&r, at, &worn).map_err(msg)?
                }
                _ => Value::Null,
            };
            Printed::json(
                &json!({"definition":r,"uses":c.definition_uses(what,&id).map_err(msg)?,"details":details}),
            )
        }
        DefinitionCommand::Check { on } => {
            let mut c = catalog(&on)?;
            let rows = c.definitions(what).map_err(msg)?;
            let mut problems = Vec::new();
            let mut warnings = Vec::new();
            for row in &rows {
                if let Err(e) = c.check_definition(what, &row.id) {
                    problems.push(json!({"id":row.id,"problem":e}));
                    continue;
                }
                // What a plan's own list of problems says of it, but for what its author dismissed.
                // An older version's kept as it was for the copies on it, so there's nothing to fix.
                if matches!(what, Definition::Structure) {
                    let plan = c.definition(what, &row.id).map_err(msg)?;
                    if plan.contains_key("revisionOf") {
                        continue;
                    }
                    for t in c.plan_trouble(&plan).map_err(msg)? {
                        let into = if t.error { &mut problems } else { &mut warnings };
                        if !t.dismissed {
                            into.push(json!({"id":row.id,"problem":t.text,"floor":t.floor,"at":t.at}));
                        }
                    }
                }
            }
            let mut out = json!({"checked":rows.len(),"problems":problems});
            if matches!(what, Definition::Structure) {
                out["warnings"] = json!(warnings);
            }
            Printed::checked(&out, !problems.is_empty())
        }
        DefinitionCommand::Add { on, name, fields } => {
            let mut c = catalog(&on)?;
            let r = c
                .add_definition(what, &name, &json_object(&fields, "fields")?)
                .map_err(msg)?;
            catalog_saved(c, json!(r))
        }
        DefinitionCommand::Change { on, id, fields } => {
            let mut c = catalog(&on)?;
            let r = c
                .change_definition(what, &id, &json_object(&fields, "fields")?)
                .map_err(msg)?;
            catalog_saved(c, json!(r))
        }
        DefinitionCommand::Part {
            on,
            id,
            path,
            index,
            value,
        } => {
            let mut c = catalog(&on)?;
            let value = value.as_deref().map(serde_json::from_str).transpose()?;
            let r = c.edit_part(what, &id, &path, index, value).map_err(msg)?;
            catalog_saved(c, json!(r))
        }
        DefinitionCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_definition(what, &id, anyway).map_err(msg)?;
            catalog_saved(c, json!({"removed":id}))
        }
    }
}
