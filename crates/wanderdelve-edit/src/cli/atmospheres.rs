//! The commands for places' atmospheres, their ambient light and fog.

use super::{OnLand, Printed, editing, land_key, open, saved};
use crate::atmospheres::{Place, land_atmosphere, set_land_atmosphere};
use anyhow::Result;
use clap::Subcommand;
use serde_json::{Value, json};
use wanderdelve_world::atmospheres::Atmosphere;

/// What `atmosphere` does, for the place given on the Land given.
#[derive(Subcommand, Debug)]
pub enum AtmosphereCommand {
    /// Prints the atmosphere a place names, null for none. Changes nothing.
    Show {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        place: Where,
    },
    /// Has a place name the atmosphere --set gives, and saves. Prints it.
    Set {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        place: Where,
        /// The atmosphere as JSON, any of: light and fog, colours as "#rrggbb"; strength, how
        /// bright its light is (1 unless given); shade, [down, up], how much of its light falls on
        /// what faces each way ([0.5, 1.2]); fogFt, [start, end], in feet ([20, 160]); and share, how
        /// much it tints the surface's light and fog (0.5). In a cave, and under a black sky, it's all
        /// the light there is, a cave's cool dark filling in what it leaves out; on the surface it
        /// tints only what it names. null takes it away.
        #[arg(long = "set", value_name = "JSON")]
        atmosphere: String,
    },
}

/// The place: none for the Land's own, an instanced Land's in its settings.
#[derive(clap::Args, Debug)]
pub struct Where {
    /// zone:ID, location:ID (inside its outline), region:ID (the rest of a location's region),
    /// cave:NAME (a cave network's caves) or world. Leave it out for the Land's own.
    #[arg(long)]
    place: Option<String>,
}

/// Runs an `atmosphere` command.
pub(super) fn atmosphere(command: AtmosphereCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        AtmosphereCommand::Show { land, place } => {
            let shown = match place.place.as_deref() {
                None => land_atmosphere(&land.folder, &key(&land)?).map_err(msg)?,
                Some("world") => {
                    let settings = crate::catalog::Catalog::open(&land.folder)
                        .and_then(|c| c.world_settings())
                        .map_err(msg)?;
                    Atmosphere::of(settings.get("atmosphere"))
                }
                Some(cave) if cave.starts_with("cave:") => {
                    let net = &cave["cave:".len()..];
                    let networks = editing(&land)?.cave_networks();
                    let found = networks
                        .iter()
                        .find(|n| n.get("slug").and_then(Value::as_str) == Some(net))
                        .ok_or_else(|| msg(format!("there's no cave network {net}")))?;
                    Atmosphere::of(found.get("atmosphere"))
                }
                Some(place) => editing(&land)?
                    .atmosphere(&Place::read(place).map_err(msg)?)
                    .map_err(msg)?,
            };
            Printed::json(&json!(shown))
        }
        AtmosphereCommand::Set {
            land,
            place,
            atmosphere,
        } => {
            let value: Value = serde_json::from_str(&atmosphere)
                .map_err(|e| msg(format!("give the atmosphere as JSON: {e}")))?;
            let read = match &value {
                Value::Null => None,
                v => Some(Atmosphere::of(Some(v)).ok_or_else(|| {
                    anyhow::anyhow!("an atmosphere is light, strength, shade, fog, fogFt and share")
                })?),
            };
            let out = json!(read);
            match place.place.as_deref() {
                None => {
                    set_land_atmosphere(&land.folder, &key(&land)?, read.as_ref()).map_err(msg)?;
                    Printed::json(&out)
                }
                Some("world") => {
                    let mut catalog = crate::catalog::Catalog::open(&land.folder).map_err(msg)?;
                    let mut fields = serde_json::Map::new();
                    fields.insert("atmosphere".into(), value);
                    catalog.change_world_settings(&fields).map_err(msg)?;
                    catalog.save().map_err(msg)?;
                    Printed::json(&out)
                }
                Some(cave) if cave.starts_with("cave:") => {
                    let mut e = editing(&land)?;
                    let op =
                        json!({"op": "caveAtmosphere", "net": &cave["cave:".len()..], "atmosphere": value});
                    e.cave_op(&op).map_err(msg)?;
                    saved(e, out)
                }
                Some(place) => {
                    let mut e = editing(&land)?;
                    e.set_atmosphere(&Place::read(place).map_err(msg)?, read.as_ref())
                        .map_err(msg)?;
                    saved(e, out)
                }
            }
        }
    }
}

fn key(land: &OnLand) -> Result<String> {
    if land.dungeon.is_some() {
        return Err(anyhow::Error::msg(
            "a dungeon has no atmosphere of its own: give its Land",
        ));
    }
    land_key(&open(&land.folder)?, land.key.as_deref())
}
