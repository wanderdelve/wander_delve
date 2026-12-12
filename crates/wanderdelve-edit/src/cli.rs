//! `delvedit`, the editor on the command line: each command reads a package's source in a folder,
//! and prints what it found as JSON or changes the package. It knows nothing of git and has no
//! undo: whoever runs it keeps the folder's history.

use std::path::PathBuf;

use anyhow::{Context as _, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde_json::{Map, Value, json};
use wanderdelve_source::files::Folder;
use wanderdelve_source::{Land, Manifest, Records};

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
}

/// A place given as X,Z, in feet.
fn place(text: &str) -> Result<[f64; 2], String> {
    let (x, z) = text.split_once(',').ok_or("give a place as X,Z")?;
    let parse = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Ok([parse(x).ok_or("x in feet")?, parse(z).ok_or("z in feet")?])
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
        } => map(
            &folder,
            crate::map::Area { from, to, ft_per_px },
            &out,
            land.as_deref(),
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
    }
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
) -> Result<Printed> {
    let folder = open(path)?;
    let key = land_key(&folder, land)?;
    area.pixels().map_err(anyhow::Error::msg)?;
    let terrain = crate::terrain::Terrain::new(Land::read(&folder, &key)?.ground);
    let map = crate::map::draw(
        area,
        |x, z| terrain.height_at(x, z),
        |x, z| terrain.water_at(x, z),
    )
    .map_err(anyhow::Error::msg)?;
    map.picture
        .save(out)
        .with_context(|| format!("couldn't write {}", out.display()))?;
    Printed::json(&json!({
        "file": out,
        "size": [map.picture.width(), map.picture.height()],
        "lowest": map.lowest,
        "highest": map.highest,
    }))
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
