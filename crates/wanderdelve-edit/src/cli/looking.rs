//! The commands that only look: reading a package, drawing its Lands, and checking them.

use super::{Among, OnLand, Printed, Round, among_catalog, editing, land_key, open, opened_among, place};
use anyhow::{Context as _, Result, anyhow, bail};
use clap::Subcommand;
use serde_json::{Map, Value, json};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::{Land, Manifest, Records};

/// What `check` looks at.
#[derive(Subcommand, Debug)]
pub enum Check {
    /// Try entrance yaws, lengths and slopes against the terrain at X,Z.
    Entrance {
        #[command(flatten)]
        land: OnLand,
        #[arg(long,value_parser=place,allow_hyphen_values=true)]
        at: [f64; 2],
        #[arg(long, default_value_t = 18.)]
        width: f64,
        #[arg(long,value_parser=["natural","mine"],default_value="natural")]
        style: String,
    },
    /// Check every hub pair in both directions, eye 6 ft to roof 20 ft. Exit 1 for any visible pair.
    Hubs {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
    /// Lists what on the Land isn't ready: roads in trouble, units that can't be or stand where they
    /// can't, caves with spots you can't get out of or to, zones with no locations, and portals
    /// and Linkstones joined to nothing. In a dungeon, also having no way in, and the rooms, mobs and NPCs you
    /// can't walk to, its graph's routes that go between spaces no path joins, and once it has masses, its spaces with no mass, paths with no marking and markings out of their masses, and once it has groups, groups out of
    /// their masses, spaces holding more or fewer groups than their encounters, and units naming no
    /// group; give `--packages` there. And the package's lore that names entries there aren't or has
    /// changed since it was checked, and its origins that can't be played. Exits 1 for any. Lists
    /// as `noted`, without exiting 1, creatures their group's tags leave out.
    Ready {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
    },
    /// Find places characters can enter but cannot walk or swim out of.
    Traps {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long, required_unless_present = "at")]
        zone: Option<String>,
        #[arg(long,value_parser=place,allow_hyphen_values=true,requires="radius")]
        at: Option<[f64; 2]>,
        #[arg(long, requires = "at")]
        radius: Option<f64>,
    },
    /// Prints the cells within a radius steeper than the 50° characters can walk, steepest first,
    /// each at its middle with its steeper face's slope in degrees.
    Steepness {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
    },
    /// Finds the way a walker takes from one point to another, as the game walks the Land with its
    /// caves and what's placed on it: walking, climbing, swimming and dropping off edges, but not
    /// up ladders. Each point is X,Y,Z in feet, and stands on the floor within a step of its
    /// height, so in a cave give the height of the floor you mean. Prints both ends as stood on,
    /// the places the way goes through and how long it is. Exits 1 when there's no way.
    Path {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// Where it starts, X,Y,Z in feet.
        #[arg(long, value_parser = super::placing::point, allow_hyphen_values = true)]
        from: [f64; 3],
        /// Where it ends, X,Y,Z in feet.
        #[arg(long, value_parser = super::placing::point, allow_hyphen_values = true)]
        to: [f64; 3],
    },
    /// Prints the ground's height, and any water's level, at each point.
    Heights {
        #[command(flatten)]
        land: OnLand,
        /// Points, each X,Z in feet.
        #[arg(value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
    /// Prints the ground's height and slope along a straight line, where it's a wall, steeper than
    /// the 50° characters can walk, and how much of the line is in each band of slope.
    Profile {
        #[command(flatten)]
        land: OnLand,
        /// Where the line starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        /// Where it ends.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
        /// How far apart it reads the ground, feet, 8 or more. Over 16 ft can miss a low cliff.
        #[arg(long, default_value_t = 16.0)]
        step: f64,
    },
}

/// The most cells `check steepness` lists.
const MOST_STEEP: usize = 200;

/// The most steps `check profile` takes.
const MOST_STEPS: f64 = 2000.0;

/// The bands of slope `check profile` shares a line between, each up to so many degrees.
const SLOPE_BANDS: [(&str, f64); 5] = [
    ("under 5", 5.0),
    ("5 to 15", 15.0),
    ("15 to 35", 35.0),
    ("35 to 50", 50.0),
    ("over 50", f64::INFINITY),
];

/// How a zone's professions level, each skill's ease in runs of skills alike.
pub(super) fn skilling(s: &crate::skilling::Skilling) -> Result<Printed> {
    let rows: Vec<Value> = s
        .rows
        .iter()
        .map(|row| {
            let runs: Vec<Value> = row
                .cells
                .chunk_by(|a, b| a.ease == b.ease)
                .map(|run| json!({"skills": [run[0].skill, run[run.len() - 1].skill], "ease": run[0].ease}))
                .collect();
            json!({"profession": row.profession, "name": row.name, "runs": runs})
        })
        .collect();
    Printed::checked(
        &json!({"zone": s.zone, "skills": s.skills, "professions": rows, "problems": s.problems}),
        !s.problems.is_empty(),
    )
}

pub(super) fn steepness(land: &OnLand, brush: &Round) -> Result<Printed> {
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

pub(super) fn heights(land: &OnLand, points: &[[f64; 2]]) -> Result<Printed> {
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

pub(super) fn profile(land: &OnLand, from: [f64; 2], to: [f64; 2], step: f64) -> Result<Printed> {
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    if !(step.is_finite() && step >= CELL_FT) {
        bail!("give a step of {CELL_FT} ft or more");
    }
    if length < step {
        bail!("the line is shorter than its step, {step} ft");
    }
    if length / step > MOST_STEPS {
        bail!("that's more than {MOST_STEPS} steps: give a longer --step or a shorter line");
    }
    let editing = editing(land)?;
    let terrain = editing.terrain();
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let (mut points, mut walls) = (Vec::new(), Vec::<[f64; 2]>::new());
    let mut bands = [0usize; SLOPE_BANDS.len()];
    let mut last: Option<(f64, f64)> = None;
    let mut steepest: Option<f64> = None;
    // The line's whole steps, then its end where they don't reach it.
    let whole = (length / step).floor() as usize;
    let mut along: Vec<f64> = (0..=whole).map(|i| i as f64 * step).collect();
    if length - whole as f64 * step > 1e-6 {
        along.push(length);
    }
    for ft in along {
        let at = [0, 1].map(|i| from[i] + (to[i] - from[i]) * ft / length);
        let height = terrain.height_at(at[0], at[1]);
        let slope = last
            .zip(height)
            .map(|((was_ft, was), now)| ((now - was) / (ft - was_ft)).atan().to_degrees());
        if let (Some(slope), Some((was_ft, _))) = (slope, last) {
            let steep = slope.abs();
            let band = SLOPE_BANDS.iter().position(|b| steep <= b.1);
            bands[band.unwrap_or(SLOPE_BANDS.len() - 1)] += 1;
            steepest = Some(steepest.map_or(steep, |s: f64| s.max(steep)));
            if steep > 50.0 {
                match walls.last_mut() {
                    Some(wall) if wall[1] == round(was_ft) => wall[1] = round(ft),
                    _ => walls.push([round(was_ft), round(ft)]),
                }
            }
        }
        points.push(json!({
            "ft": round(ft),
            "height": height.map(round),
            "slope": slope.map(round),
            "water": terrain.water_at(at[0], at[1]).map(round),
        }));
        last = height.map(|h| (ft, h));
    }
    let steps: usize = bands.iter().sum();
    let shares: Map<String, Value> = SLOPE_BANDS
        .iter()
        .zip(bands)
        .map(|((name, _), n)| {
            (
                (*name).into(),
                json!((n as f64 * 100.0 / steps.max(1) as f64).round()),
            )
        })
        .collect();
    Printed::json(&json!({
        "length": round(length),
        "steepest": steepest.map(round),
        "walls": walls,
        "percent": shares,
        "points": points,
    }))
}

pub(super) fn details(
    path: &std::path::Path,
    circle: crate::details::Circle,
    land: Option<&str>,
    packages: &std::path::Path,
) -> Result<Printed> {
    let key = land_key(&open(path)?, land)?;
    circle.check().map_err(anyhow::Error::msg)?;
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    let mut found = crate::details::details(&world, &key, circle).map_err(anyhow::Error::msg)?;
    if let Some(entrances) = found.get_mut("cave_entrances") {
        *entrances = super::clockwise::entrances(entrances.take());
    }
    Printed::json(&found)
}

pub(super) fn lights(
    path: &std::path::Path,
    circle: Option<crate::details::Circle>,
    land: Option<&str>,
    packages: &std::path::Path,
) -> Result<Printed> {
    let folder = open(path)?;
    let key = land_key(&folder, land)?;
    let circle = match circle {
        Some(c) => {
            c.check().map_err(anyhow::Error::msg)?;
            Some(c)
        }
        None => crate::terrain::Terrain::new(Land::read(&folder, &key)?.ground)
            .bounds()
            .map(|[west, north, east, south]| crate::details::Circle {
                at: [(west + east) / 2., (north + south) / 2.],
                radius: (east - west).hypot(south - north) / 2.,
            }),
    };
    let Some(circle) = circle else {
        return Printed::json(&json!({"land": key, "lights": 0, "crowded": []}));
    };
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    Printed::json(&crate::lights::lights(&world, &key, circle)?)
}

/// What a map draws over its ground: how water drains, the plan (in a zone, if given), and mobs'
/// aggro rings.
pub(super) struct Overlays<'a> {
    pub flow: bool,
    pub plan: Option<&'a crate::Editing>,
    pub zone: Option<&'a str>,
    pub rings: Option<&'a [crate::aggro_rings::Ring]>,
}

pub(super) fn map(
    path: &std::path::Path,
    area: crate::map::Area,
    out: &std::path::Path,
    land: Option<&str>,
    over: Overlays,
) -> Result<Printed> {
    let Overlays {
        flow,
        plan,
        zone,
        rings,
    } = over;
    let folder = open(path)?;
    let key = land_key(&folder, land)?;
    area.pixels().map_err(anyhow::Error::msg)?;
    let terrain = match plan {
        Some(e) => e.terrain().clone(),
        None => std::sync::Arc::new(crate::terrain::Terrain::new(Land::read(&folder, &key)?.ground)),
    };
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
    let counts = plan
        .map(|e| e.draw_plan(&mut map.picture, area, zone))
        .transpose()
        .map_err(anyhow::Error::msg)?;
    let aggro = rings.map(|r| crate::aggro_rings::paint(&mut map.picture, area, r));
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
    if let Some(c) = counts {
        said["plan"] = c;
    }
    if let Some((mobs, seers)) = aggro {
        said["aggro"] = json!({"mobs": mobs, "seers": seers});
    }
    Printed::json(&said)
}

/// The people and creatures placed on `world`'s continent `continent`, standing idle where they
/// spawn and facing their way, as the game puts them there. Those with no model aren't drawn.
pub(super) fn placed_figures(
    world: &wanderdelve_world::World,
    continent: &str,
) -> Result<Vec<wanderdelve_render::characters::figures::Figure>> {
    use wanderdelve_render::characters::cast::{Cast, Kit, Unit};
    let kit = Kit::read(&world.source.set).context("the packages' models")?;
    let ground = wanderdelve_ground::Ground::of_place(world.source.clone(), &world.dungeons, continent);
    // A dungeon keeps its own.
    let placed = match world.dungeons.get(continent) {
        Some(d) => &d.placed,
        None => &world.placed,
    };
    let here = placed.iter().filter(|p| p.continent == continent);
    let mut looks = Vec::new();
    for p in here {
        let kind = if p.npc.is_empty() {
            world.creature(&p.creature)
        } else {
            world.npc(&p.npc)
        };
        let Some(c) = kind else { continue };
        let at = wanderdelve_combat::placed_at(Some(&ground), p.at.0);
        let look = wanderdelve_combat::leaning(&c.look, &p.lean);
        looks.push((p, c, at, look));
    }
    let units: Vec<Unit> = looks
        .iter()
        .map(|(p, c, at, look)| Unit {
            id: i64::from(wanderdelve_combat::seed_of(&p.id)),
            look,
            npc: c.npc,
            variants: c.variants,
            at: *at,
            yaw: p.yaw.to_radians(),
            stance: Default::default(),
            act: None,
            hidden: false,
            stealthed: false,
            size: 0.0,
        })
        .collect();
    Ok(Cast::default().frame(&kit, &units, 0.0))
}

pub(super) fn render(
    path: &std::path::Path,
    views: &std::path::Path,
    out: &std::path::Path,
    land: Option<String>,
    how: wanderdelve_render::views::Drawing,
    units: bool,
    packages: &std::path::Path,
) -> Result<Printed> {
    let key = land_key(&open(path)?, land.as_deref())?;
    let text =
        std::fs::read_to_string(views).with_context(|| format!("couldn't read {}", views.display()))?;
    let list = wanderdelve_render::views::read(&text).map_err(anyhow::Error::msg)?;
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    let gpu = wanderdelve_render::Gpu::headless()?;
    let figures = if units {
        placed_figures(&world, &key)?
    } else {
        Vec::new()
    };
    let shapes = match how.caves_as {
        wanderdelve_render::ground::caves::CavesAs::Walkable => {
            let ground = wanderdelve_ground::Ground::of_place(world.source.clone(), &world.dungeons, &key);
            crate::cave_lips::lip_shapes(&crate::cave_lips::cave_lips(&ground)?)
        }
        _ => Vec::new(),
    };
    let shown = wanderdelve_render::views::Shown {
        figures,
        shapes,
        ..Default::default()
    };
    let written = wanderdelve_render::views::draw_shown(&gpu, &world, &key, &list, out, how, shown)?;
    Printed::json(&json!(written))
}

/// How `picture` takes its picture.
#[derive(clap::Args, Debug)]
pub struct PictureArgs {
    /// How far round from the front it's seen, degrees.
    #[arg(long, default_value_t = 25.0, allow_hyphen_values = true)]
    angle: f32,
    /// How far over level it's seen from, degrees.
    #[arg(long, default_value_t = 20.0, allow_hyphen_values = true, value_parser = tilt)]
    tilt: f32,
    /// How many times nearer than shows all of it.
    #[arg(long, default_value_t = 1.0, value_parser = zoom)]
    zoom: f32,
    /// Puts this many sides on one sheet, spread evenly all the way round from --angle.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=36))]
    angles: u32,
    /// Each side's picture, WIDTHxHEIGHT.
    #[arg(long, default_value = "960x720", value_parser = super::size)]
    size: (u32, u32),
    /// When in the day it's drawn.
    #[arg(long, value_enum, default_value_t)]
    time: crate::picture::Time,
    /// Draws it at midnight, as --time night.
    #[arg(long, conflicts_with = "time")]
    night: bool,
    /// Stands someone 6 ft tall on the left, for scale.
    #[arg(long)]
    person: bool,
    /// Draws objects as they are from afar.
    #[arg(long)]
    far: bool,
    /// What creatures, NPCs and characters are doing.
    #[arg(long, value_enum, default_value_t)]
    pose: crate::picture::Pose,
    /// Puts this picture on the right of the sheet, at its height, to compare with.
    #[arg(long = "ref", value_name = "IMAGE")]
    reference: Option<std::path::PathBuf>,
    /// Stands them on this stock ground look, such as rock, dirt or ash, in place of grass.
    #[arg(long, value_parser = ground)]
    ground: Option<std::sync::Arc<wanderdelve_ground::Biomes>>,
    /// Slopes the ground up toward the east this many degrees, level under the middle.
    #[arg(long, default_value_t = 0.0)]
    slope: f64,
}

fn ground(look: &str) -> Result<std::sync::Arc<wanderdelve_ground::Biomes>, String> {
    crate::lawn::bare(look)
}

fn tilt(text: &str) -> Result<f32, String> {
    let deg: f32 = text.parse().map_err(|_| "give degrees")?;
    (-89.0..=89.0)
        .contains(&deg)
        .then_some(deg)
        .ok_or_else(|| "give -89 to 89 degrees".into())
}

fn zoom(text: &str) -> Result<f32, String> {
    let times: f32 = text.parse().map_err(|_| "give a number")?;
    (0.05..=50.0)
        .contains(&times)
        .then_some(times)
        .ok_or_else(|| "give 0.05 to 50".into())
}

pub(super) fn picture(
    path: &std::path::Path,
    subjects: &[crate::picture::Subject],
    args: &PictureArgs,
    out: &std::path::Path,
    packages: &std::path::Path,
) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    open(path)?;
    let mut c = crate::catalog::Catalog::open(path).map_err(msg)?;
    c.read_among(&[packages.to_owned()]).map_err(msg)?;
    let how = crate::picture::How {
        size: args.size,
        angle: args.angle,
        tilt: args.tilt,
        zoom: args.zoom,
        angles: args.angles,
        time: if args.night {
            crate::picture::Time::Night
        } else {
            args.time
        },
        person: args.person,
        far: args.far,
        pose: args.pose,
        ground: args.ground.clone(),
        slope: args.slope,
    };
    let read = |file: &std::path::PathBuf| {
        let picture = image::open(file).with_context(|| format!("couldn't read {}", file.display()))?;
        anyhow::Ok(picture.to_rgba8())
    };
    let reference = args.reference.as_ref().map(read).transpose()?;
    let scene = crate::picture::stand(&mut c, subjects, &how).map_err(msg)?;
    let feet = scene.feet.clone();
    let gpu = wanderdelve_render::Gpu::headless()?;
    let picture = crate::picture::draw(&gpu, scene, &how, reference.as_ref()).map_err(msg)?;
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder)?;
    }
    picture
        .save_with_format(out, image::ImageFormat::Png)
        .with_context(|| format!("couldn't write {}", out.display()))?;
    let each = subjects.iter().zip(feet);
    Printed::json(&json!({
        "file": out,
        "size": [picture.width(), picture.height()],
        "subjects": each
            .map(|(s, feet)| json!({ "subject": s.to_string(), "feet": feet }))
            .collect::<Vec<_>>(),
    }))
}

/// How `sheet` takes its pictures.
#[derive(clap::Args, Debug)]
pub struct SheetArgs {
    /// How far round from the front each is seen, degrees.
    #[arg(long, default_value_t = 25.0, allow_hyphen_values = true)]
    angle: f32,
    /// How far over level each is seen from, degrees.
    #[arg(long, default_value_t = 20.0, allow_hyphen_values = true, value_parser = tilt)]
    tilt: f32,
    /// Each cell's picture, WIDTHxHEIGHT.
    #[arg(long, default_value = "320x240", value_parser = super::size)]
    size: (u32, u32),
    /// Objects on a page.
    #[arg(long, default_value_t = 6, value_parser = clap::value_parser!(u32).range(1..=40))]
    rows: u32,
    /// Stands someone 6 ft tall beside each, for scale.
    #[arg(long)]
    person: bool,
    /// Draws them as they are from afar.
    #[arg(long)]
    far: bool,
    /// Stands them on this stock ground look, such as rock, dirt or ash, in place of grass.
    #[arg(long, value_parser = ground)]
    ground: Option<std::sync::Arc<wanderdelve_ground::Biomes>>,
    /// Slopes the ground up toward the east this many degrees, level under the middle.
    #[arg(long, default_value_t = 0.0)]
    slope: f64,
}

pub(super) struct Sheet<'a> {
    pub path: &'a std::path::Path,
    pub collection: &'a str,
    pub before: Option<&'a std::path::Path>,
    pub refs: Option<&'a std::path::Path>,
    pub args: &'a SheetArgs,
    pub out: &'a std::path::Path,
    pub packages: &'a std::path::Path,
}

pub(super) fn sheet(s: Sheet) -> Result<Printed> {
    use crate::catalog_definitions::Definition;
    use crate::picture::{How, Subject, Time};
    use crate::review_sheet::{Row, natural, page, reference};
    let msg = anyhow::Error::msg;
    let catalog = |path: &std::path::Path| {
        open(path)?;
        let mut c = crate::catalog::Catalog::open(path).map_err(msg)?;
        c.read_among(&[s.packages.to_owned()]).map_err(msg)?;
        anyhow::Ok(c)
    };
    let mut now = catalog(s.path)?;
    let mut before = s.before.map(catalog).transpose()?;
    let mut held = now.shelved(Definition::Object).map_err(msg)?;
    held.retain(|h| h.collection == s.collection);
    if held.is_empty() {
        bail!("there are no objects in collection {}", s.collection);
    }
    held.sort_by_key(|h| natural(&h.name));
    let gpu = wanderdelve_render::Gpu::headless()?;
    let how = |time| How {
        size: s.args.size,
        angle: s.args.angle,
        tilt: s.args.tilt,
        person: s.args.person,
        far: s.args.far,
        time,
        ground: s.args.ground.clone(),
        slope: s.args.slope,
        ..How::default()
    };
    let (midday, sunset) = (how(Time::Midday), how(Time::Sunset));
    let draw = |c: &mut crate::catalog::Catalog, id: &str, how: &How| {
        let subject = Subject::Defined(Definition::Object, id.to_owned());
        let shown = crate::picture::stand(c, &[subject], how)?;
        crate::picture::draw(&gpu, shown, how, None)
    };
    let (mut rows, mut unseen, mut referenced) = (vec![], vec![], 0);
    for h in &held {
        let refd = s.refs.and_then(|dir| reference(dir, &h.id));
        let refd = refd.map(|f| image::open(&f).map(|i| i.to_rgba8())).transpose()?;
        referenced += usize::from(refd.is_some());
        let was = match &mut before {
            Some(b) => draw(b, &h.id, &midday)
                .map_err(|e| unseen.push(json!({"name": h.name, "why": e})))
                .ok(),
            None => None,
        };
        let name = format!("{} ({})", h.name, h.id);
        let cells = [
            refd,
            was,
            Some(draw(&mut now, &h.id, &midday).map_err(msg)?),
            Some(draw(&mut now, &h.id, &sunset).map_err(msg)?),
        ];
        rows.push(Row { name, cells });
    }
    if let Some(folder) = s.out.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let stem = s.out.with_extension("");
    let mut pages = vec![];
    for (n, chunk) in (1..).zip(rows.chunks(s.args.rows as usize)) {
        let file = std::path::PathBuf::from(format!("{}-{n}.jpg", stem.display()));
        let picture = image::DynamicImage::ImageRgba8(page(chunk, s.args.size)).to_rgb8();
        picture
            .save_with_format(&file, image::ImageFormat::Jpeg)
            .with_context(|| format!("couldn't write {}", file.display()))?;
        pages.push(file);
    }
    Printed::json(&json!({
        "pages": pages,
        "objects": held.len(),
        "references": referenced,
        "notBefore": unseen,
    }))
}

pub(super) fn validate(path: &std::path::Path, packages: &std::path::Path) -> Result<Printed> {
    open(path)?;
    let problems = wanderdelve_server::compact::compact(path, packages).problems;
    Printed::checked(&json!({ "problems": problems }), !problems.is_empty())
}

pub(super) fn get(
    path: &std::path::Path,
    kind: Option<&str>,
    id: Option<&str>,
    land: Option<&str>,
) -> Result<Printed> {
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

/// Runs a `check` command.
pub(super) fn check(command: Check) -> Result<Printed> {
    match command {
        Check::Entrance {
            land,
            at,
            width,
            style,
        } => {
            let e = editing(&land)?;
            let mut tried =
                crate::cave_ops::entrances(e.terrain(), at, width, &style).map_err(anyhow::Error::msg)?;
            if let Some(fits) = tried.get_mut("fits") {
                *fits = super::clockwise::entrances(fits.take());
            }
            Printed::json(&tried)
        }
        Check::Hubs { land, zone } => {
            let report = editing(&land)?.hub_sight(&zone).map_err(anyhow::Error::msg)?;
            Printed::checked(
                &report,
                report["visible"].as_array().is_some_and(|a| !a.is_empty()),
            )
        }
        Check::Ready { land, among } => {
            let mut e = opened_among(&land, &among)?;
            let mut c = among_catalog(&land, &among)?;
            let mut found = e.not_ready().map_err(anyhow::Error::msg)?;
            found.extend(e.package_not_ready(&mut c).map_err(anyhow::Error::msg)?);
            let noted = e.noted();
            let mut out = json!({ "land": e.land(), "notReady": found });
            if !noted.is_empty() {
                out["noted"] = json!(noted);
            }
            Printed::checked(&out, !found.is_empty())
        }
        Check::Traps {
            land,
            among,
            zone,
            at,
            radius,
        } => {
            let e = opened_among(&land, &among)?;
            Printed::json(
                &e.traps(zone.as_deref(), at.zip(radius))
                    .map_err(anyhow::Error::msg)?,
            )
        }
        Check::Path {
            land,
            among,
            from,
            to,
        } => {
            let e = opened_among(&land, &among)?;
            let probe = e.path_between(from, to).map_err(anyhow::Error::msg)?;
            Printed::checked(&json!(probe), probe.way.is_none())
        }
        Check::Steepness { land, brush } => steepness(&land, &brush),
        Check::Heights { land, points } => heights(&land, &points),
        Check::Profile { land, from, to, step } => profile(&land, from, to, step),
    }
}
