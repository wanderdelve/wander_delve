use super::{Among, OnLand, Printed, editing, json_object, opened_among, picked, place};
use anyhow::{Error, Result};
use clap::Subcommand;
use serde_json::{Value, json};

#[derive(Subcommand, Debug)]
pub enum Finds {
    /// List secrets and readables with zone counts and validation problems.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: Option<String>,
    },
    /// Change a placed object's readable or loot fields. Null removes a field.
    /// Choose counted or uncounted to convert existing loot to a one-time reward.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long, required_unless_present = "at", conflicts_with = "at")]
        id: Option<String>,
        #[arg(long,value_parser=place,allow_hyphen_values=true)]
        at: Option<[f64; 2]>,
        #[arg(long,value_parser=["counted","uncounted","off"])]
        secret: Option<String>,
        #[arg(long, required_unless_present = "secret")]
        fields: Option<String>,
    },
}
#[derive(Subcommand, Debug)]
pub enum Note {
    /// List notes. Include unannotated subjects with --pending.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: Option<String>,
        #[arg(long)]
        pending: bool,
    },
    /// Add or update a note by kind/key. Null removes a field.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Remove a note by kind/key.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}
pub fn note(command: Note) -> Result<Printed> {
    let (land, id, fields) = match command {
        Note::List { land, zone, pending } => {
            return Printed::json(&json!(
                editing(&land)?
                    .annotations(zone.as_deref(), pending)
                    .map_err(Error::msg)?
            ));
        }
        Note::Change { land, id, fields } => (land, id, Some(json_object(&fields, "note fields")?)),
        Note::Remove { land, id } => (land, id, None),
    };
    let mut e = editing(&land)?;
    let note = e.change_note(&id, fields.as_ref()).map_err(Error::msg)?;
    e.save().map_err(Error::msg)?;
    Printed::json(&json!({"id":id,"note":note}))
}
pub fn finds(command: Finds) -> Result<Printed> {
    match command {
        Finds::List { land, zone } => {
            Printed::json(&editing(&land)?.finds(zone.as_deref()).map_err(Error::msg)?)
        }
        Finds::Change {
            land,
            among,
            id,
            at,
            secret,
            fields,
        } => {
            let mut e = opened_among(&land, &among)?;
            let object = if let Some(id) = id {
                e.find_object(&id).map_err(Error::msg)?
            } else {
                picked(&e, &[at.ok_or_else(|| anyhow::anyhow!("give --at or --id"))?])?.remove(0)
            };
            let mut settings = json_object(fields.as_deref().unwrap_or("{}"), "find fields")?;
            if let Some(mode) = secret {
                settings.insert(
                    "secret".into(),
                    match mode.as_str() {
                        "counted" => json!(true),
                        "off" => Value::Null,
                        _ => json!("uncounted"),
                    },
                );
                if mode != "off" {
                    if !settings.contains_key("loot")
                        && let Some(loot) = object.settings.as_ref().and_then(|s| s.get("loot"))
                    {
                        settings.insert("loot".into(), loot.clone());
                    }
                    if let Some(loot) = settings.get_mut("loot").and_then(Value::as_object_mut) {
                        crate::finds::secret_loot(loot);
                    }
                }
            }
            let objects = e
                .change_objects(
                    &[object],
                    &crate::placing::Change {
                        settings: Some(settings),
                        ..Default::default()
                    },
                )
                .map_err(Error::msg)?;
            // The editor can keep an unfinished secret and show problems while it is being
            // edited. Each CLI change must stand on its own before it reaches disk.
            if let Some(settings) = &objects[0].settings
                && let Some(problem) = crate::finds::secret_problems(settings).first()
            {
                anyhow::bail!("{problem}");
            }
            e.save().map_err(Error::msg)?;
            Printed::json(&json!(objects[0]))
        }
    }
}
