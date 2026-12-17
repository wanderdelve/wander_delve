//! The commands for a Land's layout: pins, routes, zones, locations, regions, roads, areas and worn
//! ground.

use super::{OnLand, Printed, editing, levels_of, place, saved};
use crate::Editing;
use crate::music::Place;
use anyhow::Result;
use clap::Subcommand;
use serde_json::{Map, Value, json};

/// What `pin` does, to the pins of `--kind`: hubs, dungeons or camps. A pin is picked by its id.
#[derive(Subcommand, Debug)]
pub enum PinCommand {
    /// Lists the Land's pins of a kind, each with whether play's map shows it. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
    },
    /// Places a pin, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        name: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its kind's own fields, as JSON, such as {"type": "town", "levels": [1, 3]} for a hub or
        /// {"kind": "raid"} for a dungeon.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Changes a pin, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Whether play's map shows it.
        #[arg(long)]
        shown: Option<bool>,
        /// Fields to set, as JSON; null takes one away.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Takes pins away, and saves the Land. A hub leaves the routes it's on.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `route` does.
#[derive(Subcommand, Debug)]
pub enum RouteCommand {
    /// Lists the Land's routes. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Sets a zone's route, and saves the Land. Prints it.
    Set {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        /// Its hubs' ids, in the order players come to them.
        #[arg(long = "hub", required = true)]
        hubs: Vec<String>,
        /// Bends in the way between hubs, as JSON: [{"from": id, "to": id, "points": [[x, z], ...]}].
        #[arg(long)]
        legs: Option<String>,
    },
    /// Puts a hub on a zone's route, right after another or else first, taking it from wherever on
    /// it it was, and saves the Land. Bends between hubs that still follow each other stay.
    Put {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        hub: String,
        #[arg(long)]
        after: Option<String>,
    },
    /// Takes a hub off a zone's route, and saves the Land.
    Take {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        hub: String,
    },
    /// Bends the way from a hub to the next on a zone's route, in place of the bends it had, and
    /// saves the Land. With no points it's straight.
    Bend {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        from: String,
        /// X,Z in feet, in order.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true)]
        points: Vec<[f64; 2]>,
    },
    /// Takes a zone's route away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
}

/// What `location` does. A location is picked by its id.
#[derive(Subcommand, Debug)]
pub enum LocationCommand {
    /// Lists locations with outlines and regions, optionally limited to one zone.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: Option<String>,
    },
    /// Draws a location, cut back to where the others end, grows its zone's regions again, and
    /// saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        name: String,
        /// X,Z in feet, three or more, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
    /// Renames a location, gives it a new outline or sets its music, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true)]
        points: Vec<[f64; 2]>,
        /// The score that plays inside its outline: <package>:<name>, a name alone for the
        /// package's own, "none" for silence, or "" for its region's.
        #[arg(long)]
        score: Option<String>,
        /// The score that plays in the rest of its region, named as --score is, or "" for its
        /// zone's.
        #[arg(long)]
        region_score: Option<String>,
    },
    /// Takes locations away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `region` does, to the regions of the zone picked by `--zone`.
#[derive(Subcommand, Debug)]
pub enum RegionCommand {
    /// Grows the zone's regions round its locations again, unless it keeps them, and saves the
    /// Land. Prints them.
    Grow {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
    /// Moves a boundary point in every region that has it, and saves the Land. The zone keeps its
    /// regions from then on.
    Move {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
    },
    /// Adds a boundary point on the edge from A to B, in every region with that edge.
    AddPoint {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        a: [f64; 2],
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        b: [f64; 2],
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Takes a boundary point out of every region that has it.
    RemovePoint {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Sets whether the zone keeps its regions as they are; letting them go grows them again.
    Keep {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, action = clap::ArgAction::Set)]
        keep: bool,
    },
}

/// What `zone` does. A zone is picked by its id.
#[derive(Subcommand, Debug)]
pub enum ZoneCommand {
    /// Lists the Land's zones. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Draws a zone, cut back to where the zones round it end and snapped onto them, and saves the
    /// Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        name: String,
        /// X,Z in feet, three or more, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
    /// Changes a zone, and saves the Land. Prints it, with what the change left outside every zone,
    /// which stays where it is.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// A new outline: X,Z in feet, three or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true)]
        points: Vec<[f64; 2]>,
        /// LOW,HIGH, or "hubs" to take its hubs' levels.
        #[arg(long)]
        levels: Option<String>,
        /// How many players its mobs are built for.
        #[arg(long)]
        group_size: Option<u32>,
        /// What lies beyond stretches of its edge, as JSON: [{"from": [x, z], "to": [x, z],
        /// "label": "..."}, ...].
        #[arg(long)]
        beyond: Option<String>,
        /// The score that plays where none of its locations or regions has its own:
        /// <package>:<name>, a name alone for the package's own, "none" for silence, or "" for
        /// the World's.
        #[arg(long)]
        score: Option<String>,
    },
    /// Takes zones away, and saves the Land. Prints what that left outside every zone.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// How a zone compares with the guidance for its size, and the stretches of its edge along
    /// its neighbours. Changes nothing.
    Check {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
    /// Lists the hubs, camps, dungeons, locations, NPCs and spawn areas in no zone. Changes nothing.
    Strays {
        #[command(flatten)]
        land: OnLand,
    },
}

/// What `road` does. A road is picked by its id. Roads paint the cells they cover and never move
/// the ground.
#[derive(Subcommand, Debug)]
pub enum RoadCommand {
    /// Lists the Land's roads. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Routes a road through its pins over the ground, keeping round structures and crossing water
    /// only where a bridge could, and saves the Land. Prints it, with how it was routed: where it's
    /// steeper than its grade and where it crosses water, ft along it. A new one unless `--id`.
    Route {
        #[command(flatten)]
        land: OnLand,
        /// The road to route again, keeping its kind, width and grade unless they're given.
        #[arg(long)]
        id: Option<String>,
        /// X,Z in feet, two or more, in order.
        #[arg(long = "pin", value_parser = place, allow_hyphen_values = true, required = true)]
        pins: Vec<[f64; 2]>,
        /// footpath, trail or road; a trail by default.
        #[arg(long)]
        kind: Option<String>,
        /// Ft; its kind's by default.
        #[arg(long)]
        width: Option<f64>,
        /// How steeply it's meant to climb at most, ft a foot; its kind's by default.
        #[arg(long)]
        grade: Option<f64>,
    },
    /// Changes a road's kind, width or grade, keeping its line, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        width: Option<f64>,
        #[arg(long)]
        grade: Option<f64>,
    },
    /// Takes roads away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// Says how steeply each road climbs, and where it's in trouble: steeper than its grade, over
    /// a gap it needs a bridge for, or over one too long to bridge. Changes nothing.
    Check {
        #[command(flatten)]
        land: OnLand,
        /// The roads to check; all of them by default.
        #[arg(long = "id")]
        ids: Vec<String>,
    },
    /// Levels the ground across roads in a circle, never along them, and saves the Land.
    Level {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        #[arg(long)]
        radius: f64,
        /// How far toward level at the middle, more than 0 to 1.
        #[arg(long, default_value_t = 1.0)]
        share: f64,
    },
}

/// What `area` does. An area is picked by its id.
#[derive(Subcommand, Debug)]
pub enum AreaCommand {
    /// Lists the Land's areas, each with what names it, or only those that hold a point. Changes
    /// nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        /// Only those that hold X,Z.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
    },
    /// Draws an area, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet, three or more, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// What it's for, for authors to read.
        #[arg(long)]
        notes: Option<String>,
    },
    /// Changes an area, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// A new outline: X,Z in feet, three or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required_unless_present = "notes")]
        points: Vec<[f64; 2]>,
        /// What it's for, or "" for none.
        #[arg(long)]
        notes: Option<String>,
    },
    /// Takes an area away, and saves the Land. One something names stays unless --anyway.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `worn` does. Worn ground is picked by its id.
#[derive(Subcommand, Debug)]
pub enum WornCommand {
    /// Lists the Land's worn ground. Where two overlap, the later in the list shows. Changes
    /// nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Wears the ground inside an outline, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet, 3 to 64, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// earth, trodden or cobbles.
        #[arg(long, default_value = "earth")]
        surface: String,
    },
    /// Changes worn ground, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// A new outline: X,Z in feet, 3 to 64.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required_unless_present = "surface")]
        points: Vec<[f64; 2]>,
        /// earth, trodden or cobbles.
        #[arg(long)]
        surface: Option<String>,
    },
    /// Takes worn ground away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// JSON fields of a pin, an object.
pub(super) fn pin_fields(text: Option<String>) -> Result<Map<String, Value>> {
    match text {
        None => Ok(Map::new()),
        Some(t) => match serde_json::from_str(&t)? {
            Value::Object(m) => Ok(m),
            _ => Err(anyhow::anyhow!("fields are a JSON object")),
        },
    }
}

/// Runs a `pin` command.
pub(super) fn pin(command: PinCommand) -> Result<Printed> {
    use crate::sketch::PinChange;
    let msg = anyhow::Error::msg;
    match command {
        PinCommand::List { land, kind } => {
            let editing = editing(&land)?;
            let pins: Vec<Value> = editing
                .pins(&kind)
                .map_err(msg)?
                .into_iter()
                .map(|p| {
                    let shown = editing.pin_shown(&kind, &p);
                    let mut v = serde_json::to_value(p).unwrap_or_default();
                    v["onMap"] = json!(shown);
                    v
                })
                .collect();
            Printed::json(&json!(pins))
        }
        PinCommand::Add {
            land,
            kind,
            name,
            at,
            fields,
        } => {
            let fields = pin_fields(fields)?;
            let mut editing = editing(&land)?;
            let p = editing.add_pin(&kind, &name, at, &fields).map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        PinCommand::Change {
            land,
            kind,
            id,
            name,
            at,
            shown,
            fields,
        } => {
            let fields = pin_fields(fields)?;
            let mut editing = editing(&land)?;
            let p = editing
                .change_pin(
                    &kind,
                    &id,
                    &PinChange {
                        name,
                        at,
                        shown,
                        fields,
                    },
                )
                .map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        PinCommand::Remove { land, kind, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_pins(&kind, &ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
    }
}

/// Runs a `route` command.
pub(super) fn route(command: RouteCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        RouteCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.routes())?),
        RouteCommand::Set {
            land,
            zone,
            hubs,
            legs,
        } => {
            let legs: Vec<crate::sketch::Leg> = match legs {
                Some(l) => serde_json::from_str(&l).map_err(|e| msg(format!("legs as JSON: {e}")))?,
                None => Vec::new(),
            };
            let mut editing = editing(&land)?;
            let r = editing.set_route(&zone, &hubs, &legs).map_err(msg)?;
            saved(editing, serde_json::to_value(r)?)
        }
        RouteCommand::Put {
            land,
            zone,
            hub,
            after,
        } => {
            let mut editing = editing(&land)?;
            editing.route_after(&zone, &hub, after.as_deref()).map_err(msg)?;
            let route = editing.routes().into_iter().find(|r| r.zone == zone);
            saved(editing, json!(route))
        }
        RouteCommand::Take { land, zone, hub } => {
            let mut editing = editing(&land)?;
            editing.unroute(&zone, &hub).map_err(msg)?;
            let route = editing.routes().into_iter().find(|r| r.zone == zone);
            saved(editing, json!(route))
        }
        RouteCommand::Bend {
            land,
            zone,
            from,
            points,
        } => {
            let mut editing = editing(&land)?;
            editing.bend_route(&zone, &from, &points).map_err(msg)?;
            let route = editing.routes().into_iter().find(|r| r.zone == zone);
            saved(editing, json!(route))
        }
        RouteCommand::Remove { land, zone } => {
            let mut editing = editing(&land)?;
            editing.remove_route(&zone).map_err(msg)?;
            saved(editing, json!({ "removed": zone }))
        }
    }
}

/// Sets `place`'s music as it's given on the command line: nothing leaves it, and "" takes it away.
fn set_music(editing: &mut Editing, place: Place, score: Option<&str>) -> Result<()> {
    let Some(score) = score else { return Ok(()) };
    let score = Some(score).filter(|s| !s.is_empty());
    editing.set_music(place, score).map_err(anyhow::Error::msg)
}

/// Runs a `location` command.
pub(super) fn location(command: LocationCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        LocationCommand::List { land, zone } => {
            let e = editing(&land)?;
            let locations = match zone {
                Some(id) => e.locations_in(&e.zone(&id).map_err(msg)?),
                None => e.locations(),
            };
            Printed::json(&json!(locations))
        }
        LocationCommand::Add { land, name, points } => {
            let mut editing = editing(&land)?;
            let l = editing.add_location(&name, &points).map_err(msg)?;
            saved(editing, serde_json::to_value(l)?)
        }
        LocationCommand::Change {
            land,
            id,
            name,
            points,
            score,
            region_score,
        } => {
            let mut editing = editing(&land)?;
            let points = (!points.is_empty()).then_some(points);
            let music = [
                (Place::Location(&id), &score),
                (Place::Region(&id), &region_score),
            ];
            for (place, score) in music {
                set_music(&mut editing, place, score.as_deref())?;
            }
            // Music alone leaves its zone's regions as they are.
            if name.is_some() || points.is_some() || (score.is_none() && region_score.is_none()) {
                editing
                    .change_location(&id, name.as_deref(), points.as_deref())
                    .map_err(msg)?;
            }
            let l = editing.location(&id).map_err(msg)?;
            saved(editing, serde_json::to_value(l)?)
        }
        LocationCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_locations(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
    }
}

/// Runs a `region` command.
pub(super) fn region(command: RegionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        RegionCommand::Grow { land, zone } => {
            let mut editing = editing(&land)?;
            editing.grow_regions(std::slice::from_ref(&zone)).map_err(msg)?;
            let regions = editing.zone_regions(&zone).map_err(msg)?;
            saved(editing, serde_json::to_value(regions)?)
        }
        RegionCommand::Move { land, zone, from, to } => {
            let mut editing = editing(&land)?;
            let changed = editing.move_region_point(&zone, from, to).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        RegionCommand::AddPoint { land, zone, a, b, at } => {
            let mut editing = editing(&land)?;
            let changed = editing.add_region_point(&zone, a, b, at).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        RegionCommand::RemovePoint { land, zone, at } => {
            let mut editing = editing(&land)?;
            let changed = editing.remove_region_point(&zone, at).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        RegionCommand::Keep { land, zone, keep } => {
            let mut editing = editing(&land)?;
            editing.keep_regions(&zone, keep).map_err(msg)?;
            saved(editing, json!({ "zone": zone, "keep": keep }))
        }
    }
}

/// Runs a `zone` command.
pub(super) fn zone(command: ZoneCommand) -> Result<Printed> {
    use crate::zones::{ZoneChange, ZoneDone};
    let msg = anyhow::Error::msg;
    match command {
        ZoneCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.zones())?),
        ZoneCommand::Add { land, name, points } => {
            let mut editing = editing(&land)?;
            let done = editing.add_zone(&name, &points).map_err(msg)?;
            saved(editing, serde_json::to_value(done)?)
        }
        ZoneCommand::Change {
            land,
            id,
            name,
            points,
            levels,
            group_size,
            beyond,
            score,
        } => {
            let levels = match levels.as_deref() {
                None => None,
                Some("hubs") => Some(None),
                Some(text) => Some(Some(levels_of(text).map_err(msg)?)),
            };
            let beyond = beyond
                .map(|b| serde_json::from_str(&b).map_err(|e| msg(format!("beyond as JSON: {e}"))))
                .transpose()?;
            let mut editing = editing(&land)?;
            set_music(&mut editing, Place::Zone(&id), score.as_deref())?;
            let change = ZoneChange {
                name,
                points: (!points.is_empty()).then_some(points),
                levels,
                group_size: group_size.map(Some),
                beyond,
            };
            // Music alone leaves its regions as they are.
            let done = if score.is_some() && change == ZoneChange::default() {
                ZoneDone {
                    zone: editing.zone(&id).map_err(msg)?,
                    cut: false,
                    left_out: Vec::new(),
                }
            } else {
                editing.change_zone(&id, &change).map_err(msg)?
            };
            saved(editing, serde_json::to_value(done)?)
        }
        ZoneCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            let left_out = editing.remove_zones(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids, "left_out": left_out }))
        }
        ZoneCommand::Check { land, id } => {
            let editing = editing(&land)?;
            Printed::json(&json!({
                "guidance": editing.zone_guidance(&id).map_err(msg)?,
                "neighbours": editing.zone_neighbours(&id).map_err(msg)?,
            }))
        }
        ZoneCommand::Strays { land } => Printed::json(&serde_json::to_value(editing(&land)?.strays())?),
    }
}

/// Runs a `road` command.
pub(super) fn road(command: RoadCommand) -> Result<Printed> {
    use crate::roads::{RoadChange, RoadRoute};
    let msg = anyhow::Error::msg;
    match command {
        RoadCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.roads())?),
        RoadCommand::Route {
            land,
            id,
            pins,
            kind,
            width,
            grade,
        } => {
            let mut editing = editing(&land)?;
            let (road, routed) = editing
                .route_road(&RoadRoute {
                    id,
                    pins,
                    kind,
                    width,
                    grade,
                })
                .map_err(msg)?;
            saved(editing, json!({ "road": road, "routed": routed }))
        }
        RoadCommand::Change {
            land,
            id,
            kind,
            width,
            grade,
        } => {
            let mut editing = editing(&land)?;
            let road = editing
                .change_road(&id, &RoadChange { kind, width, grade })
                .map_err(msg)?;
            saved(editing, serde_json::to_value(road)?)
        }
        RoadCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_roads(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
        RoadCommand::Check { land, ids } => Printed::json(&serde_json::to_value(
            editing(&land)?.check_roads(&ids).map_err(msg)?,
        )?),
        RoadCommand::Level {
            land,
            at,
            radius,
            share,
        } => {
            let mut editing = editing(&land)?;
            let changed = editing.level_road(at, radius, share).map_err(msg)?;
            editing.end_stroke();
            saved(editing, json!({ "corners": changed }))
        }
    }
}

/// Runs an `area` command.
pub(super) fn area(command: AreaCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        AreaCommand::List { land, at } => {
            let editing = editing(&land)?;
            let uses = editing.area_uses();
            let listed: Vec<Value> = editing
                .areas()
                .into_iter()
                .filter(|a| at.is_none_or(|at| crate::slab_shapes::in_polygon(&a.points, at)))
                .map(|a| {
                    let by = uses.get(&a.id).cloned().unwrap_or_default();
                    json!({ "area": a, "namedBy": by })
                })
                .collect();
            Printed::json(&Value::Array(listed))
        }
        AreaCommand::Add { land, points, notes } => {
            let mut editing = editing(&land)?;
            let a = editing.add_area(&points, notes.as_deref()).map_err(msg)?;
            saved(editing, serde_json::to_value(a)?)
        }
        AreaCommand::Change {
            land,
            id,
            points,
            notes,
        } => {
            let mut editing = editing(&land)?;
            let mut a = editing.area(&id).map_err(msg)?;
            if !points.is_empty() {
                a.points = points;
            }
            a.notes = notes.or(a.notes);
            let a = editing.put_area(&a).map_err(msg)?;
            saved(editing, serde_json::to_value(a)?)
        }
        AreaCommand::Remove { land, id, anyway } => {
            let mut editing = editing(&land)?;
            editing.remove_area(&id, anyway).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `worn` command.
pub(super) fn worn(command: WornCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        WornCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.worn())?),
        WornCommand::Add {
            land,
            points,
            surface,
        } => {
            let mut editing = editing(&land)?;
            let w = editing.add_worn(&points, &surface).map_err(msg)?;
            saved(editing, serde_json::to_value(w)?)
        }
        WornCommand::Change {
            land,
            id,
            points,
            surface,
        } => {
            let mut editing = editing(&land)?;
            let mut w = editing.worn_ground(&id).map_err(msg)?;
            if !points.is_empty() {
                w.outline = points;
            }
            w.surface = surface.unwrap_or(w.surface);
            let w = editing.put_worn(&w).map_err(msg)?;
            saved(editing, serde_json::to_value(w)?)
        }
        WornCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_worn(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}
