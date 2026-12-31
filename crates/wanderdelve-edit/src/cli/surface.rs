//! The commands for what the ground's covered with: its biomes and climates, and what's gathered there.

use super::{OnLand, Printed, Surfaced, editing, place, saved, surfaced};
use crate::biomes::climate::{Area, Climate};
use crate::biomes::kinds::Kind as GroundKind;
use crate::biomes::paint::{Only, Shape as Painted};
use anyhow::{Result, bail};
use clap::Subcommand;
use serde_json::{Map, Value, json};

/// What `biome` does.
#[derive(Subcommand, Debug)]
pub enum BiomeCommand {
    /// Paints a biome, or with --erase none, on the squares in a circle, an outline or a fill,
    /// keeping to ground of a slope, height or nearness to water if asked, works the cells within
    /// reach out again, and saves the Land. Ground with no biome painted takes its climate's
    /// biome for its kind of ground. Prints the squares painted.
    Paint {
        #[command(flatten)]
        on: Surfaced,
        /// The biome, by name, such as stock-objects:forest.
        #[arg(long, required_unless_present = "erase", conflicts_with = "erase")]
        biome: Option<String>,
        /// Takes away what's painted, so the ground takes its climate's biome.
        #[arg(long)]
        erase: bool,
        /// Paints the biome's sparse ground, with fewer trees.
        #[arg(long)]
        sparse: bool,
        /// The middle of a circle, X,Z in feet, with --radius.
        #[arg(long, value_parser = place, allow_hyphen_values = true, requires = "radius", conflicts_with_all = ["area", "fill"])]
        at: Option<[f64; 2]>,
        /// The circle's radius, feet: a mile at most.
        #[arg(long)]
        radius: Option<f64>,
        /// A point round an outline, X,Z in feet, in order. Give three or more.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, conflicts_with = "fill")]
        area: Vec<[f64; 2]>,
        /// Fills from the square at X,Z over those painted as it is, jumping gaps of a square or two.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        fill: Option<[f64; 2]>,
        /// Only ground this steep, MIN,MAX in degrees.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        slope: Option<[f64; 2]>,
        /// Only ground this high, MIN,MAX in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        height: Option<[f64; 2]>,
        /// Only ground within this many feet of water.
        #[arg(long, conflicts_with = "far_from_water")]
        near_water: Option<f64>,
        /// Only ground farther than this many feet from water.
        #[arg(long)]
        far_from_water: Option<f64>,
    },
    /// Works every cell's terrain out again from the biomes painted and the climates, and saves
    /// the Land. Prints the cells changed.
    Bake {
        #[command(flatten)]
        on: Surfaced,
        /// Only the cells inside this zone, by id, dithered into the ground round it across its
        /// edge, leaving the rest as it is.
        #[arg(long, conflicts_with = "area")]
        zone: Option<String>,
        /// The same for this area, by id.
        #[arg(long)]
        area: Option<String>,
    },
}

/// What `climate` does.
#[derive(Subcommand, Debug)]
pub enum ClimateCommand {
    /// Prints the Land's climate, its areas of other climates, and each climate's biome for each
    /// kind of ground with the biomes that would fit.
    Show {
        #[command(flatten)]
        on: Surfaced,
    },
    /// Sets the Land's climate where no area says another, and saves it.
    Set {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long, value_enum)]
        climate: Climate,
    },
    /// Sets a climate's biome for a kind of ground, and saves the Land.
    Pick {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long, value_enum)]
        climate: Climate,
        #[arg(long, value_enum)]
        kind: GroundKind,
        /// The biome, by name, such as stock-objects:taiga.
        #[arg(long)]
        biome: String,
    },
    /// Adds an area of a climate, and saves the Land. Prints its id.
    Area {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long, value_enum)]
        climate: Climate,
        /// A point round the area, X,Z in feet, in order. Give three or more.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required = true)]
        area: Vec<[f64; 2]>,
    },
    /// Takes away a climate area by its id, and saves the Land.
    Remove {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        id: String,
    },
}

/// What `gather` does. A profession is one of the World's that gathers from nodes, by its name
/// there.
#[derive(Subcommand, Debug)]
pub enum GatherCommand {
    /// Lists the professions that gather from nodes, and their nodes. Changes nothing.
    Professions {
        #[command(flatten)]
        on: Surfaced,
    },
    /// Lists the Land's gathering points and targets. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Places a point by hand, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        profession: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// A kind of node that spawns there; any that suit its zone without.
        #[arg(long = "node")]
        nodes: Vec<String>,
    },
    /// Takes points away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// Fills a zone with a profession's points, keeping those placed by hand, sets its target, and
    /// saves the Land. Prints its skill bands, with advice for those nothing in the zone suits.
    Fill {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        profession: String,
        #[arg(long)]
        zone: String,
        /// The same seed places the same points; a new one each time without.
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Takes a profession's points in a zone away, or with --filled only those a fill placed, and
    /// saves the Land.
    Clear {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        profession: String,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        filled: bool,
    },
    /// Says how a zone is covered for a profession. Changes nothing.
    Coverage {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        profession: String,
        #[arg(long)]
        zone: String,
    },
}

pub(super) fn paint_biome(
    on: &Surfaced,
    shape: &Painted,
    only: &Only,
    biome: Option<(&str, bool)>,
) -> Result<Printed> {
    shape.check().map_err(anyhow::Error::msg)?;
    let mut editing = surfaced(on)?;
    let painted = editing
        .paint_biome(shape, only, biome)
        .map_err(anyhow::Error::msg)?;
    saved(editing, json!({ "painted": painted }))
}

pub(super) fn climate(command: ClimateCommand) -> Result<Printed> {
    match command {
        ClimateCommand::Show { on } => {
            let mut editing = surfaced(&on)?;
            let mut picks = Map::new();
            for c in Climate::ALL {
                let mut kinds = Map::new();
                for k in GroundKind::ALL {
                    let fits = editing.fitting_biomes(c, k);
                    kinds.insert(
                        k.name().into(),
                        json!({"biome": editing.picked(c, k), "fits": fits}),
                    );
                }
                picks.insert(c.name().into(), Value::Object(kinds));
            }
            let areas: Vec<Value> = editing
                .climate_areas()
                .into_iter()
                .map(|(id, a)| {
                    let points: Vec<[f64; 2]> = a.points.iter().map(|&(x, z)| [x, z]).collect();
                    json!({"id": id, "climate": a.climate.name(), "points": points})
                })
                .collect();
            let out = json!({"climate": editing.climate().name(), "areas": areas, "picks": picks});
            // Showing picks what nothing had, so keep those picks.
            editing.save().map_err(anyhow::Error::msg)?;
            Printed::json(&out)
        }
        ClimateCommand::Set { on, climate } => {
            let mut editing = surfaced(&on)?;
            let changed = editing.set_climate(climate).map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "changed": changed }))
        }
        ClimateCommand::Pick {
            on,
            climate,
            kind,
            biome,
        } => {
            let mut editing = surfaced(&on)?;
            let changed = editing
                .set_pick(climate, kind, &biome)
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "changed": changed }))
        }
        ClimateCommand::Area { on, climate, area } => {
            let mut editing = surfaced(&on)?;
            let points = area.iter().map(|p| (p[0], p[1])).collect();
            let id = editing
                .add_climate_area(Area { climate, points })
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "id": id }))
        }
        ClimateCommand::Remove { on, id } => {
            let mut editing = surfaced(&on)?;
            editing.remove_climate_area(&id).map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `gather` command.
pub(super) fn gather(command: GatherCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        GatherCommand::Professions { on } => {
            let mut editing = surfaced(&on)?;
            Printed::json(&serde_json::to_value(&*editing.node_professions().map_err(msg)?)?)
        }
        GatherCommand::List { land } => {
            let editing = editing(&land)?;
            Printed::json(&json!({ "points": editing.gather_points(), "targets": editing.gather_targets() }))
        }
        GatherCommand::Add {
            on,
            profession,
            at,
            nodes,
        } => {
            let mut editing = surfaced(&on)?;
            let p = editing.add_gather_point(&profession, at, &nodes).map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        GatherCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_gather_points(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
        GatherCommand::Fill {
            on,
            profession,
            zone,
            seed,
        } => {
            let seed = seed.unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos() as u64)
            });
            let mut editing = surfaced(&on)?;
            let report = editing.fill_gathering(&profession, &zone, seed).map_err(msg)?;
            saved(editing, serde_json::to_value(report)?)
        }
        GatherCommand::Clear {
            land,
            profession,
            zone,
            filled,
        } => {
            let mut editing = editing(&land)?;
            let n = editing.clear_gathering(&profession, &zone, filled).map_err(msg)?;
            saved(editing, json!({ "removed": n }))
        }
        GatherCommand::Coverage { on, profession, zone } => {
            let mut editing = surfaced(&on)?;
            Printed::json(&serde_json::to_value(
                editing.gather_coverage(&profession, &zone).map_err(msg)?,
            )?)
        }
    }
}

/// Runs a `biome` command.
pub(super) fn biome(command: BiomeCommand) -> Result<Printed> {
    match command {
        BiomeCommand::Paint {
            on,
            biome,
            erase,
            sparse,
            at,
            radius,
            area,
            fill,
            slope,
            height,
            near_water,
            far_from_water,
        } => {
            let shape = match (at, radius, fill) {
                (Some(at), Some(radius), _) => Painted::Circle { at, radius },
                (_, _, Some(at)) => Painted::Fill { at },
                _ if !area.is_empty() => Painted::Area(area),
                _ => bail!("give --at and --radius, --area three times or more, or --fill"),
            };
            let only = Only {
                slope,
                height,
                water: near_water.or(far_from_water.map(|ft| -ft)),
            };
            let biome = (!erase).then_some(biome).flatten();
            paint_biome(&on, &shape, &only, biome.as_deref().map(|b| (b, sparse)))
        }
        BiomeCommand::Bake { on, zone, area } => {
            let mut editing = surfaced(&on)?;
            let changed = match (zone, area) {
                (Some(id), _) => editing.bake_zone_biomes(&id),
                (_, Some(id)) => editing.bake_area_biomes(&id),
                _ => editing.bake_every_biome().map(|cells| {
                    for line in rebaked_warnings(&editing, &cells) {
                        eprintln!("{line}");
                    }
                    cells.len()
                }),
            }
            .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "changed": changed }))
        }
    }
}

/// How many cells a whole-Land bake has to change in a zone, or outside them all, to warn.
const REBAKED_CELLS: usize = 1000;

/// A warning for each zone a whole-Land bake changed REBAKED_CELLS or more of `cells` in, and one
/// for those outside any zone, when the Land has zones.
pub(crate) fn rebaked_warnings(editing: &crate::Editing, cells: &[(i64, i64)]) -> Vec<String> {
    let (by, outside) = editing.cells_by_zone(cells);
    let undo = "undo it if that wasn't meant, and bake one zone with --zone";
    let mut lines: Vec<String> = by
        .into_iter()
        .filter(|&(_, n)| n >= REBAKED_CELLS)
        .map(|(id, n)| format!("the bake changed {n} cells in zone {id}: {undo}"))
        .collect();
    if outside >= REBAKED_CELLS && !editing.zones().is_empty() {
        lines.push(format!(
            "the bake changed {outside} cells outside any zone: {undo}"
        ));
    }
    lines
}
