//! `delvedit`, the editor on the command line: each command reads a package's source in a folder,
//! and prints what it found as JSON or changes the package. It knows nothing of git and has no
//! undo: whoever runs it keeps the folder's history.

use std::path::PathBuf;

use anyhow::{Context as _, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde_json::{Map, Value, json};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::files::Folder;
use wanderdelve_source::{Land, Manifest, Records};

use crate::erosion::Shape;
use crate::ops::Op;
use crate::ridge::Peak;
use crate::water::Kind;

/// The editor on the command line, on a package's source in a folder.
#[derive(Parser, Debug)]
#[command(name = "delvedit", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Prints what the package holds as JSON. With no kind, the kinds of record it and each of its
    /// Lands hold. With a kind, its records' ids, or with an id too, that record. Kind `package`
    /// is its manifest, and kind `land` a Land's settings.
    Get {
        /// The package's source folder.
        folder: PathBuf,
        /// A kind of record, or `package` or `land`.
        kind: Option<String>,
        /// A record's id.
        id: Option<String>,
        /// Reads Land KEY's records, or its settings for kind `land`, in place of the package's.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
    },
    /// Checks the package as the compactor does, among the installed packages it needs, and
    /// prints every problem, each saying where. Exits 1 when there are any.
    Validate {
        /// The package's source folder.
        folder: PathBuf,
        /// The installed packages it's checked among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Draws views of a Land into PNGs, from a views file: a JSON list of cameras, each with `at`
    /// ([x, z] on the ground or [x, y, z], feet), and `above`, `heading`, `tilt`, `fov` and
    /// `name` if wanted. Prints the files written.
    Render {
        /// The package's source folder.
        folder: PathBuf,
        /// The views file.
        views: PathBuf,
        /// Where the pictures go.
        #[arg(long)]
        out: PathBuf,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// The pictures' size, WIDTHxHEIGHT.
        #[arg(long, default_value = "1280x720", value_parser = size)]
        size: (u32, u32),
        /// Leaves the fog out.
        #[arg(long)]
        no_fog: bool,
        /// Draws the views at midnight, not midday.
        #[arg(long)]
        night: bool,
        /// The installed packages it's drawn among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Draws a top-down map of an area of a Land into a PNG: its ground coloured by height, low
    /// green to high white, and hill-shaded, lit from the northwest. Prints the file, its size,
    /// and the lowest and highest ground in it.
    Map {
        /// The package's source folder.
        folder: PathBuf,
        /// The area's northwest corner, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        /// The area's southeast corner, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
        /// The picture.
        #[arg(long)]
        out: PathBuf,
        /// Feet a pixel.
        #[arg(long, default_value_t = 8.0)]
        ft_per_px: f64,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// Draws how water drains the ground over it: each drainage basin tinted its own colour,
        /// streams as blue lines, wider the more ground drains through them, and pits, where
        /// water pools with no way out, as red dots.
        #[arg(long)]
        flow: bool,
    },
    /// Prints everything on a Land within a radius of a point as JSON, nearest first, as the game
    /// reads it: the ground there, the zones and locations the point is in, objects and trees,
    /// structures and slabs, creatures and NPCs, gathering points, graveyards and spawns, cave
    /// entrances, and the other records that are somewhere, such as hubs, camps and spawn areas.
    Details {
        /// The package's source folder.
        folder: PathBuf,
        /// The point, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// How far round it to look, feet: a mile at most.
        #[arg(long)]
        radius: f64,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// The installed packages it's read among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Raises the ground in a soft dome, HEIGHT feet at its middle, and saves the Land. Prints the
    /// corners changed.
    Raise {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// Feet at the middle.
        #[arg(long)]
        height: f64,
    },
    /// Lowers the ground in a soft bowl, HEIGHT feet at its middle, and saves the Land.
    Lower {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// Feet at the middle.
        #[arg(long)]
        height: f64,
    },
    /// Evens out bumps, moving each corner SHARE of the way to the average round it, less toward
    /// the edge, and saves the Land.
    Smooth {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// How far each corner moves toward the average, 0 to 1.
        #[arg(long, default_value_t = 0.5)]
        share: f64,
    },
    /// Brings the ground to TO feet, all the way over the inner half and less beyond, and saves
    /// the Land.
    Flatten {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// The height, feet.
        #[arg(long, allow_hyphen_values = true)]
        to: f64,
    },
    /// Lays a straight slope WIDTH feet wide between two points, at the ground's heights there or
    /// those given, fading into the ground over half its width more each side, and saves the Land.
    Ramp {
        #[command(flatten)]
        land: OnLand,
        /// Where it starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        /// Where it ends, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
        /// How wide its straight part is, feet.
        #[arg(long)]
        width: f64,
        /// Its height at the start, feet, in place of the ground's.
        #[arg(long, allow_hyphen_values = true)]
        from_height: Option<f64>,
        /// Its height at the end, feet, in place of the ground's.
        #[arg(long, allow_hyphen_values = true)]
        to_height: Option<f64>,
    },
    /// Raises a ridge along three points or more, branching where they say, its ends on the
    /// ground, and saves the Land. Each side falls at its angle
    /// until it meets the ground, and the higher ground wins where they meet, so crossing ridges
    /// merge. A spur is a ridge of its own that starts at a point of another.
    Ridge {
        #[command(flatten)]
        land: OnLand,
        /// A point of the crest in order, X,Z,HEIGHT in feet, then if not 60° the angles in
        /// degrees its crest's sides fall at here, LEFT,RIGHT looking along it from the point it
        /// joins, and at that point, FROM_LEFT,FROM_RIGHT. Each joins the point before it, or point N with
        /// :N after, so a ridge can branch, three crests at most meeting at a point. Its ends, the
        /// points only one other joins, sit on the ground: give them as X,Z or X,Z,,LEFT,RIGHT.
        /// Give three or more.
        #[arg(long = "point", value_parser = peak, allow_hyphen_values = true, required = true)]
        points: Vec<Peak>,
        /// How jagged the crest is: each joint of its sections near 200 ft long pulled down by up
        /// to this percent of its height above the ground, 10 at most.
        #[arg(long, default_value_t = 0.0)]
        roughness: f64,
        /// Picks the dips' pattern.
        #[arg(long, default_value_t = 0)]
        seed: u64,
    },
    /// Erodes an area of the Land, or all its dry ground, as running water and creep would, in
    /// rock of varying hardness, and saves the Land. Valleys cut and join downhill, with ridges
    /// and spurs between them. The change eases in over 200 ft inside the area's edge, water from
    /// round it counts, and the sea is left. Says how far along it is as it goes.
    Erode {
        #[command(flatten)]
        land: OnLand,
        /// A point round the area, X,Z in feet, in order. Give three or more, or --all.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required_unless_present = "all", conflicts_with = "all")]
        area: Vec<[f64; 2]>,
        /// Erodes all the Land's dry ground.
        #[arg(long)]
        all: bool,
        /// How long it erodes, in steps.
        #[arg(long, default_value_t = crate::erosion::eroder::STEPS)]
        amount: u32,
        /// Mountains' sharp crests, or hills' rounded ones.
        #[arg(long, value_enum, default_value_t = Shape::Mountains)]
        style: Shape,
    },
    /// Carves the main valleys of an area of the Land, or all its dry ground, and the ridges
    /// between them, as running water and creep would over a long time, on 128 ft cells, and
    /// saves the Land. Run erode after it for the gullies and rills. The change eases in over
    /// 200 ft inside the area's edge, and the sea is left. Says how far along it
    /// is as it goes.
    Valleys {
        #[command(flatten)]
        land: OnLand,
        /// A point round the area, X,Z in feet, in order. Give three or more, or --all.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required_unless_present = "all", conflicts_with = "all")]
        area: Vec<[f64; 2]>,
        /// Carves all the Land's dry ground.
        #[arg(long)]
        all: bool,
        /// How long it carves, in steps.
        #[arg(long, default_value_t = crate::erosion::VALLEY_STEPS)]
        amount: u32,
    },
    /// Runs the operations in a JSON file in order and saves the Land once: a list of objects,
    /// each with `op` (raise, lower, smooth, flatten, ramp, ridge, erode, valleys, fill or drain) and that command's
    /// options, such as {"op": "raise", "at": [100, 200], "radius": 80, "height": 20}. Prints the
    /// corners each changed.
    Run {
        #[command(flatten)]
        land: OnLand,
        /// The operations file.
        ops: PathBuf,
    },
    /// Fills and drains still water: lakes, ponds and swamps.
    #[command(subcommand)]
    Water(WaterCommand),
    /// Looks at the ground without changing it.
    #[command(subcommand)]
    Check(Check),
}

/// What `water` does.
#[derive(Subcommand, Debug)]
pub enum WaterCommand {
    /// Floods still water at LEVEL feet out from a point, over each cell joined to it whose lowest
    /// corner is under the level, and saves the Land. Refuses water that would spill off the
    /// ground, spread more than a mile, or share a 64 ft square with water at another level.
    /// Prints the cells changed.
    Fill {
        #[command(flatten)]
        land: OnLand,
        /// Where it starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its surface, feet.
        #[arg(long, allow_hyphen_values = true)]
        level: f64,
        #[arg(long, value_enum, default_value_t)]
        kind: Kind,
    },
    /// Takes away the water joined to a point, and saves the Land.
    Drain {
        #[command(flatten)]
        land: OnLand,
        /// A point in the water, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
}

/// What `check` looks at.
#[derive(Subcommand, Debug)]
pub enum Check {
    /// Prints the cells within a radius steeper than the 50° characters can walk, steepest first,
    /// each at its middle with its steeper face's slope in degrees.
    Steepness {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
    },
    /// Prints the ground's height, and any water's level, at each point.
    Heights {
        #[command(flatten)]
        land: OnLand,
        /// Points, each X,Z in feet.
        #[arg(value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
}

/// A Land of a package's source.
#[derive(clap::Args, Debug)]
pub struct OnLand {
    /// The package's source folder.
    folder: PathBuf,
    /// The Land, by its key, when the package has more than one.
    #[arg(long = "land", value_name = "KEY")]
    key: Option<String>,
}

/// A round brush's place and size.
#[derive(clap::Args, Debug)]
pub struct Round {
    /// Its middle, X,Z in feet.
    #[arg(long, value_parser = place, allow_hyphen_values = true)]
    at: [f64; 2],
    /// Its radius, feet: a mile at most.
    #[arg(long)]
    radius: f64,
}

/// The most cells `check steepness` lists.
const MOST_STEEP: usize = 200;

/// A place given as X,Z, in feet.
fn place(text: &str) -> Result<[f64; 2], String> {
    let (x, z) = text.split_once(',').ok_or("give a place as X,Z")?;
    let parse = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Ok([parse(x).ok_or("x in feet")?, parse(z).ok_or("z in feet")?])
}

/// A ridge's point given as X,Z,HEIGHT, or X,Z at an end; then if wanted LEFT,RIGHT, the angles
/// its crest's sides fall at here, and FROM_LEFT,FROM_RIGHT, where it joins, an end's height left
/// empty: X,Z,,LEFT,RIGHT; and :N after for the point it joins, if not the one before.
fn peak(text: &str) -> Result<Peak, String> {
    let (text, joins) = match text.split_once(':') {
        Some((point, n)) => (
            point,
            Some(
                n.trim()
                    .parse::<usize>()
                    .map_err(|_| "give the point it joins as :N, from 1")?,
            ),
        ),
        None => (text, None),
    };
    let number = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let parts: Vec<&str> = text.split(',').collect();
    let wrong = || {
        "give a point as X,Z,HEIGHT, or X,Z at an end, then LEFT,RIGHT and FROM_LEFT,FROM_RIGHT if wanted"
            .to_string()
    };
    if !matches!(parts.len(), 2 | 3 | 5 | 7) {
        return Err(wrong());
    }
    let at = [
        number(parts[0]).ok_or_else(wrong)?,
        number(parts[1]).ok_or_else(wrong)?,
    ];
    let height = match parts.get(2).map(|v| v.trim()) {
        None | Some("") => None,
        Some(v) => Some(number(v).ok_or_else(wrong)?),
    };
    let pair = |i: usize| -> Result<Option<[f64; 2]>, String> {
        if parts.len() <= i {
            return Ok(None);
        }
        Ok(Some([
            number(parts[i]).ok_or_else(wrong)?,
            number(parts[i + 1]).ok_or_else(wrong)?,
        ]))
    };
    Ok(Peak {
        height,
        joins,
        sides: pair(3)?,
        from_sides: pair(5)?,
        ..Peak::end(at)
    })
}

/// A size given as WIDTHxHEIGHT, in pixels.
fn size(text: &str) -> Result<(u32, u32), String> {
    let (w, h) = text.split_once('x').ok_or("give a size as WIDTHxHEIGHT")?;
    let parse = |v: &str| v.parse::<u32>().ok().filter(|&v| v > 0);
    Ok((
        parse(w).ok_or("a width in pixels")?,
        parse(h).ok_or("a height in pixels")?,
    ))
}

/// What a command prints, and whether it found the package wanting, to exit 1.
pub struct Printed {
    pub text: String,
    pub wanting: bool,
}

impl Printed {
    fn json(value: &Value) -> Result<Printed> {
        Ok(Printed {
            text: serde_json::to_string_pretty(value)?,
            wanting: false,
        })
    }
}

/// Runs a command: what it prints.
pub fn run(cli: Cli) -> Result<Printed> {
    match cli.command {
        Command::Get {
            folder,
            kind,
            id,
            land,
        } => get(&folder, kind.as_deref(), id.as_deref(), land.as_deref()),
        Command::Validate { folder, packages } => validate(&folder, &packages),
        Command::Render {
            folder,
            views,
            out,
            land,
            size,
            no_fog,
            night,
            packages,
        } => {
            let how = wanderdelve_render::views::Drawing {
                size,
                fogged: !no_fog,
                night,
            };
            render(&folder, &views, &out, land.as_deref(), how, &packages)
        }
        Command::Map {
            folder,
            from,
            to,
            out,
            ft_per_px,
            land,
            flow,
        } => map(
            &folder,
            crate::map::Area { from, to, ft_per_px },
            &out,
            land.as_deref(),
            flow,
        ),
        Command::Details {
            folder,
            at,
            radius,
            land,
            packages,
        } => details(
            &folder,
            crate::details::Circle { at, radius },
            land.as_deref(),
            &packages,
        ),
        Command::Raise { land, brush, height } => brush_ops(
            &land,
            vec![Op::Raise {
                at: brush.at,
                radius: brush.radius,
                height,
            }],
        ),
        Command::Lower { land, brush, height } => brush_ops(
            &land,
            vec![Op::Lower {
                at: brush.at,
                radius: brush.radius,
                height,
            }],
        ),
        Command::Smooth { land, brush, share } => brush_ops(
            &land,
            vec![Op::Smooth {
                at: brush.at,
                radius: brush.radius,
                share,
            }],
        ),
        Command::Flatten { land, brush, to } => brush_ops(
            &land,
            vec![Op::Flatten {
                at: brush.at,
                radius: brush.radius,
                to,
            }],
        ),
        Command::Ramp {
            land,
            from,
            to,
            width,
            from_height,
            to_height,
        } => brush_ops(
            &land,
            vec![Op::Ramp {
                from,
                to,
                width,
                from_height,
                to_height,
            }],
        ),
        Command::Ridge {
            land,
            points,
            roughness,
            seed,
        } => brush_ops(
            &land,
            vec![Op::Ridge {
                points,
                roughness,
                seed,
            }],
        ),
        Command::Erode {
            land,
            area,
            all,
            amount,
            style,
        } => erode(
            &land,
            (!all).then_some(area),
            crate::erosion::Pass::Erode(style.into()),
            amount,
        ),
        Command::Valleys {
            land,
            area,
            all,
            amount,
        } => erode(
            &land,
            (!all).then_some(area),
            crate::erosion::Pass::Valleys,
            amount,
        ),
        Command::Run { land, ops } => {
            let text =
                std::fs::read_to_string(&ops).with_context(|| format!("couldn't read {}", ops.display()))?;
            let list: Vec<Op> = serde_json::from_str(&text)
                .with_context(|| format!("{} isn't a list of operations", ops.display()))?;
            brush_ops(&land, list)
        }
        Command::Water(WaterCommand::Fill {
            land,
            at,
            level,
            kind,
        }) => brush_ops(&land, vec![Op::Fill { at, level, kind }]),
        Command::Water(WaterCommand::Drain { land, at }) => brush_ops(&land, vec![Op::Drain { at }]),
        Command::Check(Check::Steepness { land, brush }) => steepness(&land, &brush),
        Command::Check(Check::Heights { land, points }) => heights(&land, &points),
    }
}

/// Opens the Land to edit.
/// Erodes `area` of the Land, or all of it, in `pass` for `amount` steps, saying how far along it
/// is, and saves it.
fn erode(
    land: &OnLand,
    area: Option<Vec<[f64; 2]>>,
    pass: crate::erosion::Pass,
    amount: u32,
) -> anyhow::Result<Printed> {
    crate::erosion::check(area.as_deref(), amount).map_err(anyhow::Error::msg)?;
    let mut editing = editing(land)?;
    let mut said = -1;
    let changes = editing
        .terrain()
        .read(|ground| {
            crate::erosion::heights(ground, area.as_deref(), pass, amount, &mut |p| {
                let now = (p * 20.0).floor() as i32;
                if now > said {
                    said = now;
                    eprintln!("eroding: {}%", now * 5);
                }
                true
            })
        })
        .map_err(anyhow::Error::msg)?
        .unwrap_or_default();
    let changed = editing.apply_changes(&crate::ops::Changes {
        heights: changes,
        ..Default::default()
    });
    editing.save().map_err(anyhow::Error::msg)?;
    Printed::json(&json!({ "changed": changed }))
}

fn editing(land: &OnLand) -> Result<crate::Editing> {
    let key = land_key(&open(&land.folder)?, land.key.as_deref())?;
    crate::Editing::open(&land.folder, Some(&key)).map_err(anyhow::Error::msg)
}

/// Runs brush operations `ops` on the Land in order, checking them all first, and saves it.
fn brush_ops(land: &OnLand, ops: Vec<Op>) -> Result<Printed> {
    for (n, op) in ops.iter().enumerate() {
        op.check().map_err(|e| anyhow!("operation {}: {e}", n + 1))?;
    }
    let mut editing = editing(land)?;
    let mut changed = Vec::new();
    for (n, op) in ops.iter().enumerate() {
        changed.push(
            editing
                .apply(op)
                .map_err(|e| anyhow!("operation {}: {e}", n + 1))?,
        );
    }
    editing.save().map_err(anyhow::Error::msg)?;
    Printed::json(&match changed[..] {
        [one] => json!({ "changed": one }),
        _ => json!({ "changed": changed }),
    })
}

fn steepness(land: &OnLand, brush: &Round) -> Result<Printed> {
    let circle = crate::details::Circle {
        at: brush.at,
        radius: brush.radius,
    };
    circle.check().map_err(anyhow::Error::msg)?;
    let editing = editing(land)?;
    let terrain = editing.terrain();
    let limit = 50.0;
    let mut steep: Vec<([f64; 2], f64)> = circle
        .cells(CELL_FT)
        .filter_map(|(gx, gz)| {
            let middle = [(gx as f64 + 0.5) * CELL_FT, (gz as f64 + 0.5) * CELL_FT];
            let near = (middle[0] - brush.at[0]).hypot(middle[1] - brush.at[1]) <= brush.radius;
            near.then(|| terrain.steepness(gx, gz).map(|d| (middle, d)))?
        })
        .filter(|&(_, d)| d > limit)
        .collect();
    steep.sort_by(|a, b| b.1.total_cmp(&a.1));
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let cells: Vec<Value> = steep
        .iter()
        .take(MOST_STEEP)
        .map(|&(at, d)| json!({ "at": at, "degrees": round(d) }))
        .collect();
    Printed::json(&json!({
        "limit": limit,
        "too_steep": steep.len(),
        "steepest": steep.first().map(|s| round(s.1)),
        "cells": cells,
        "more": steep.len().saturating_sub(MOST_STEEP),
    }))
}

fn heights(land: &OnLand, points: &[[f64; 2]]) -> Result<Printed> {
    let editing = editing(land)?;
    let terrain = editing.terrain();
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let found: Vec<Value> = points
        .iter()
        .map(|&[x, z]| {
            json!({
                "at": [x, z],
                "height": terrain.height_at(x, z).map(round),
                "water": terrain.water_at(x, z).map(round),
            })
        })
        .collect();
    Printed::json(&Value::Array(found))
}

fn details(
    path: &std::path::Path,
    circle: crate::details::Circle,
    land: Option<&str>,
    packages: &std::path::Path,
) -> Result<Printed> {
    let key = land_key(&open(path)?, land)?;
    circle.check().map_err(anyhow::Error::msg)?;
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    Printed::json(&crate::details::details(&world, &key, circle).map_err(anyhow::Error::msg)?)
}

fn map(
    path: &std::path::Path,
    area: crate::map::Area,
    out: &std::path::Path,
    land: Option<&str>,
    flow: bool,
) -> Result<Printed> {
    let folder = open(path)?;
    let key = land_key(&folder, land)?;
    area.pixels().map_err(anyhow::Error::msg)?;
    let terrain = crate::terrain::Terrain::new(Land::read(&folder, &key)?.ground);
    let mut map = crate::map::draw(
        area,
        |x, z| terrain.height_at(x, z),
        |x, z| terrain.water_at(x, z),
    )
    .map_err(anyhow::Error::msg)?;
    let routed = flow
        .then(|| terrain.read(crate::erosion::flow::Flow::of))
        .flatten();
    if let Some(routed) = &routed {
        routed.draw(&mut map.picture, area);
    }
    map.picture
        .save(out)
        .with_context(|| format!("couldn't write {}", out.display()))?;
    let mut said = json!({
        "file": out,
        "size": [map.picture.width(), map.picture.height()],
        "lowest": map.lowest,
        "highest": map.highest,
    });
    if let Some(routed) = &routed {
        said["basins"] = json!(routed.basins);
        said["pits"] = json!(routed.pits.len());
    }
    Printed::json(&said)
}

fn render(
    path: &std::path::Path,
    views: &std::path::Path,
    out: &std::path::Path,
    land: Option<&str>,
    how: wanderdelve_render::views::Drawing,
    packages: &std::path::Path,
) -> Result<Printed> {
    let key = land_key(&open(path)?, land)?;
    let text =
        std::fs::read_to_string(views).with_context(|| format!("couldn't read {}", views.display()))?;
    let list = wanderdelve_render::views::read(&text).map_err(anyhow::Error::msg)?;
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    let gpu = wanderdelve_render::Gpu::headless()?;
    let written = wanderdelve_render::views::draw(&gpu, &world, &key, &list, out, how)?;
    Printed::json(&json!(written))
}

fn validate(path: &std::path::Path, packages: &std::path::Path) -> Result<Printed> {
    open(path)?;
    let problems = wanderdelve_server::compact::compact(path, packages).problems;
    let mut printed = Printed::json(&json!({ "problems": problems }))?;
    printed.wanting = !problems.is_empty();
    Ok(printed)
}

/// The package source in `folder`, which has to be one.
fn open(folder: &std::path::Path) -> Result<Folder> {
    if !wanderdelve_source::files::is_package(folder) {
        bail!("{} isn't a package's source", folder.display());
    }
    Folder::open(folder).with_context(|| format!("couldn't open {}", folder.display()))
}

/// The Land named, or the package's only one when none is.
fn land_key(folder: &Folder, land: Option<&str>) -> Result<String> {
    let keys = folder.folders("lands")?;
    match land {
        Some(key) if keys.iter().any(|k| k == key) => Ok(key.to_string()),
        Some(key) => bail!("the package has no Land {key}"),
        None => match keys.as_slice() {
            [only] => Ok(only.clone()),
            [] => bail!("the package has no Land"),
            _ => bail!("the package has more than one Land: say which with --land"),
        },
    }
}

fn get(path: &std::path::Path, kind: Option<&str>, id: Option<&str>, land: Option<&str>) -> Result<Printed> {
    let folder = open(path)?;
    let found = match kind {
        None => {
            let records = Records::read(&folder, "records")?;
            let mut lands = Map::new();
            for key in folder.folders("lands")? {
                let land = Land::read_records(&folder, &key)?;
                lands.insert(key, json!(land.records.kinds().collect::<Vec<_>>()));
            }
            json!({"records": records.kinds().collect::<Vec<_>>(), "lands": lands})
        }
        Some("package") => serde_json::to_value(Manifest::read(&folder)?)?,
        Some("land") => Value::Object(Land::settings(&folder, &land_key(&folder, land)?)?),
        Some(kind) => {
            let records = match land {
                Some(_) => Land::read_records(&folder, &land_key(&folder, land)?)?.records,
                None => Records::read(&folder, "records")?,
            };
            match id {
                Some(id) => Value::Object(
                    records
                        .get(kind, id)
                        .cloned()
                        .ok_or_else(|| anyhow!("there's no {kind} {id}"))?,
                ),
                None => json!(records.of(kind).map(|(id, _)| id).collect::<Vec<_>>()),
            }
        }
    };
    Printed::json(&found)
}
