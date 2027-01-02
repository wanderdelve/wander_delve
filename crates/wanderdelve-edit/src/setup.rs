//! A new instanced Land, made from a setup: how big its boundary is, the levels and players it's
//! for, and where its first portal end stands. With no choices made, it's a flat clearing about
//! 600 ft across, its boundary a lumpy oval, with a portal end at its south side.

use std::f64::consts::{PI, TAU};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::json;

use crate::biomes::paint::{Only, Shape};
use crate::noise::{Mulberry, fbm};
use crate::ops::Op;
use crate::packages::{MOST_SQUARES, SQUARE_FT, flat_land, land_middle};
use crate::portals::{Portal, PortalChange};
use crate::ridge::Peak;
use wanderdelve_ground::CELL_FT;
use wanderdelve_world::boundary::Boundary;
use wanderdelve_world::dungeons::DungeonSky;

/// A new instanced Land's boundary's width and depth unless a setup says, ft.
pub const USUAL_SIZE_FT: [f64; 2] = [600.0, 600.0];
/// The least a boundary is across either way, ft.
pub const LEAST_SIZE_FT: f64 = 100.0;
/// How much ground lies past the boundary each way, ft, so its edge is never in sight.
pub const MARGIN_FT: f64 = 200.0;
/// How many points a new boundary has.
const BOUNDARY_POINTS: usize = 16;
/// How far a boundary's points stray in and out of a true oval, as a share of its radius.
const LUMPS: f64 = 0.15;
/// How far inside the boundary the first portal end stands, ft: well clear of the fog line.
const PORTAL_IN_FT: f64 = 40.0;
/// How far inside a basin's boundary the first portal end stands, ft: on its floor, short of where
/// its hills start to rise.
const BASIN_PORTAL_IN_FT: f64 = 140.0;
/// How far round the first portal end the ground's made level, on ground that isn't flat, ft.
const PAD_FT: f64 = 30.0;
/// How high a new Land's ground is over the sea, ft.
const NEW_GROUND_FT: f64 = 10.0;

/// What a new instanced Land is made from. Each choice has a default.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The boundary's rough width (west to east) and depth (north to south), ft.
    pub size: [f64; 2],
    /// The lowest and highest levels it's for.
    pub levels: [u32; 2],
    /// The most characters in one copy of it, in the one size it's made in. More sizes are added
    /// to it later.
    pub players: u32,
    /// The ground's shape.
    pub shape: GroundShape,
    /// The biome painted over all its ground, by name, such as `stock-objects:forest`: one of the
    /// packages it's made among has to have it. None leaves its ground to its climate.
    pub biome: Option<String>,
    /// What's seen over it and round it: its kind of sky, time of day and scenery.
    pub sky: DungeonSky,
    /// Where its first portal end stands.
    pub way_in: WayIn,
}

/// Where a new instanced Land's first portal end stands. Either can be moved later.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum WayIn {
    /// On the ground, inside the boundary's south edge.
    #[default]
    Surface,
    /// In a first cavern under its middle, its floor `depth` ft under the ground above it.
    Cave { depth: f64 },
}

/// How far under the ground a first cavern's floor is unless a setup says, ft.
pub const USUAL_DEPTH_FT: f64 = 80.0;
/// The first cavern's shape and size, width, height and depth, ft.
const CAVERN: (&str, [f64; 3]) = ("dome", [96.0, 40.0, 80.0]);
/// The least rock over the first cavern, ft.
const LEAST_ROOF_FT: f64 = 16.0;

/// The shape of a new instanced Land's ground, made with the ground brushes and seeded by its key,
/// slopes kept as the landform skill has them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum GroundShape {
    /// Flat, 10 ft over the sea.
    #[default]
    Flat,
    /// Low, overlapping hills of different sizes, under 15°.
    Rolling,
    /// Flat ground ringed by hills that rise from about the boundary.
    Basin,
    /// Flat ground running north to south between two steep walls just past the boundary's sides.
    Gorge,
}

impl GroundShape {
    /// Every shape, in order.
    pub const ALL: [GroundShape; 4] = [Self::Flat, Self::Rolling, Self::Basin, Self::Gorge];
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            size: USUAL_SIZE_FT,
            levels: [1, 5],
            players: 1,
            shape: GroundShape::Flat,
            biome: None,
            sky: DungeonSky::default(),
            way_in: WayIn::Surface,
        }
    }
}

/// A new instanced Land as made.
#[derive(Clone, Debug, Serialize)]
pub struct Made {
    /// Its key.
    pub land: String,
    /// Its name.
    pub name: String,
    /// How many squares of ground it has, west to east and north to south.
    pub squares: [i32; 2],
    /// Its boundary, [x, z] ft.
    pub boundary: Vec<[f64; 2]>,
    /// Its first portal end, named for its key, for an end outside to join.
    pub portal: Portal,
}

/// Gives the package in source folder `folder` an instanced Land called `name`, made from `setup`,
/// among the installed packages in folders `packages`, where its biome is looked for.
pub fn new_instanced_land(
    folder: &Path,
    name: &str,
    setup: &Setup,
    packages: &[PathBuf],
) -> Result<Made, String> {
    let [wide, deep] = setup.size;
    let most = f64::from(MOST_SQUARES) * SQUARE_FT - 2.0 * MARGIN_FT;
    if setup.size.iter().any(|ft| !(LEAST_SIZE_FT..=most).contains(ft)) {
        return Err(format!(
            "An instanced Land's boundary is from {LEAST_SIZE_FT:.0} to {most:.0} ft each way."
        ));
    }
    if let WayIn::Cave { depth } = setup.way_in {
        let least = CAVERN.1[1] + LEAST_ROOF_FT;
        if !(depth.is_finite() && depth >= least) {
            return Err(format!(
                "A first cavern's floor is {least:.0} ft or more under the ground."
            ));
        }
    }
    if setup.players < 1 {
        return Err("An instanced Land is for 1 player or more.".into());
    }
    let [low, high] = setup.levels;
    if low < 1 || high < low {
        return Err("Its levels start at 1, the highest no lower than the lowest.".into());
    }
    let squares = [wide, deep].map(|ft| ((ft + 2.0 * MARGIN_FT) / SQUARE_FT).ceil() as i32);
    let (at, mut land) = flat_land(folder, name, squares)?;
    let middle = land_middle(squares);
    let boundary = lumpy_oval(middle, setup.size, seed_of(&land.key));
    let mut instanced = json!({"levels": setup.levels, "sizes": [setup.players], "boundary": boundary});
    // As it is unless it says is left unsaid.
    if setup.sky != DungeonSky::default() {
        instanced["sky"] = json!(setup.sky);
    }
    land.settings
        .insert(wanderdelve_world::source::INSTANCED.into(), instanced);
    land.write(&at).map_err(|e| e.to_string())?;
    let made = shaped(folder, &land.key, setup, &boundary, middle, packages);
    if made.is_err() {
        let _ = std::fs::remove_dir_all(folder.join("lands").join(&land.key));
    }
    Ok(Made {
        land: land.key,
        name: name.trim().into(),
        squares,
        boundary,
        portal: made?,
    })
}

/// Shapes new instanced Land `key`'s ground as `setup` says and places its first portal end, which
/// it gives.
fn shaped(
    folder: &Path,
    key: &str,
    setup: &Setup,
    boundary: &[[f64; 2]],
    middle: [f64; 2],
    packages: &[PathBuf],
) -> Result<Portal, String> {
    let mut editing = crate::Editing::open(folder, Some(key))?;
    let seed = seed_of(key);
    let mut draws = Mulberry::new(seed as u32);
    for op in shape_ops(setup.shape, boundary, &mut draws) {
        editing.apply(&op)?;
    }
    if let Some(rise) = rise(setup.shape, boundary, seed) {
        let [x0, z0, x1, z1] = crate::outlines::bounds(boundary);
        let corner = |ft: f64| (ft / CELL_FT).round() as i64;
        let (xs, zs) = (
            corner(x0 - MARGIN_FT)..=corner(x1 + MARGIN_FT),
            corner(z0 - MARGIN_FT)..=corner(z1 + MARGIN_FT),
        );
        let heights = editing.terrain().read(|ground| {
            zs.flat_map(|gz| xs.clone().map(move |gx| (gx, gz)))
                .filter_map(|(gx, gz)| {
                    let was = f64::from(ground.height(gx, gz)?) / 4.0;
                    let up = rise(gx as f64 * CELL_FT, gz as f64 * CELL_FT);
                    Some(((gx, gz), ((was + up) * 4.0).round() as i32))
                })
                .collect()
        });
        editing.apply_changes(&crate::ops::Changes {
            heights,
            ..Default::default()
        })?;
    }
    let south = south_edge(boundary, middle[0]).unwrap_or(middle[1] + setup.size[1] / 2.0);
    if let Some(biome) = &setup.biome {
        editing.read_biomes(packages)?;
        let [x0, z0, x1, z1] = editing.terrain().bounds().ok_or("it has no ground")?;
        let all = Shape::Area(vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]);
        editing.paint_biome(&all, &Only::default(), Some((biome, false)))?;
    }
    if let WayIn::Cave { depth } = setup.way_in {
        return first_cavern(&mut editing, key, middle, depth);
    }
    let inside = match setup.shape {
        GroundShape::Basin => BASIN_PORTAL_IN_FT,
        _ => PORTAL_IN_FT,
    };
    let door = [middle[0], (south - inside).max(middle[1])];
    if setup.shape == GroundShape::Rolling {
        let to = editing.terrain().height_at(door[0], door[1]).unwrap_or(0.0);
        let pad = Op::Flatten {
            at: door,
            radius: PAD_FT,
            to,
        };
        editing.apply(&pad)?;
    }
    let change = PortalChange {
        yaw: Some(PI),
        ..PortalChange::default()
    };
    let portal = editing.add_portal(key, door, &change)?;
    editing.save()?;
    Ok(portal)
}

/// Carves a first cavern in a network of its own, named for Land `key`, under `middle`, its floor
/// `depth` ft under the ground there, and stands the Land's first portal end in the middle of it,
/// facing north. Gives the end, with the Land saved.
fn first_cavern(
    editing: &mut crate::Editing,
    key: &str,
    middle: [f64; 2],
    depth: f64,
) -> Result<Portal, String> {
    let ground = editing
        .terrain()
        .height_at(middle[0], middle[1])
        .ok_or("it has no ground in its middle")?;
    // Cave air keeps to 4 ft steps.
    let floor = ((ground - depth) / 4.0).floor() * 4.0;
    let (shape, size) = CAVERN;
    let at = [middle[0], floor, middle[1]];
    editing.cave_op(
        &json!({"op": "caveRoughOut", "net": format!("{key}-cave"), "seed": seed_of(key),
        "density": 0, "caverns": [{"id": "first", "shape": shape, "at": at, "size": size}],
        "connections": []}),
    )?;
    let change = PortalChange {
        y: Some(floor),
        yaw: Some(PI),
        ..PortalChange::default()
    };
    let portal = editing.add_portal(key, middle, &change)?;
    editing.save()?;
    Ok(portal)
}

/// The ground brushes that give ground inside and round `boundary` `shape`, drawing on `draws`,
/// for the shapes made with brushes.
fn shape_ops(shape: GroundShape, boundary: &[[f64; 2]], draws: &mut Mulberry) -> Vec<Op> {
    let [x0, z0, x1, z1] = crate::outlines::bounds(boundary);
    let mut between = |low: f64, high: f64| low + (high - low) * draws.draw();
    match shape {
        GroundShape::Flat | GroundShape::Rolling | GroundShape::Basin => Vec::new(),
        // Two scarps, their faces 75° inward and their backs 15°, their crests 80 to 120 ft up and
        // wandering every 300 ft or so, running past both ends of the boundary.
        GroundShape::Gorge => {
            let top = between(80.0, 120.0) + NEW_GROUND_FT;
            let (north, south) = (z0 - 300.0, z1 + 300.0);
            let steps = ((south - north) / 300.0).ceil().max(2.0) as usize;
            let mut wall = |x: f64, face_left: bool| {
                let sides = if face_left { [75.0, 15.0] } else { [15.0, 75.0] };
                let points: Vec<Peak> = (0..=steps)
                    .map(|i| {
                        let z = north + (south - north) * i as f64 / steps as f64;
                        let at = [x + between(-30.0, 30.0), z];
                        let peak = Peak {
                            sides: Some(sides),
                            from_sides: Some(sides),
                            ..Peak::new(at, top + between(-4.0, 4.0))
                        };
                        match i {
                            0 => Peak::end(at),
                            _ if i == steps => Peak { height: None, ..peak },
                            _ => peak,
                        }
                    })
                    .collect();
                Op::Ridge {
                    points,
                    roughness: 0.0,
                    seed: 0,
                }
            };
            // Looking south along a crest, its left side is the east.
            vec![wall(x0 - 40.0, true), wall(x1 + 40.0, false)]
        }
    }
}

/// How far ground of shape `shape` rises over flat ground at (x, z), ft, inside and round
/// `boundary`, for the shapes made as a height field, as is usual for noise-made terrain: None for
/// the others.
fn rise(shape: GroundShape, boundary: &[[f64; 2]], seed: i32) -> Option<impl Fn(f64, f64) -> f64> {
    let edge = Boundary::of(boundary.to_vec())?;
    let [x0, z0, x1, z1] = edge.bounds();
    let middle = [(x0 + x1) / 2.0, (z0 + z1) / 2.0];
    let basin = match shape {
        GroundShape::Rolling => false,
        GroundShape::Basin => true,
        GroundShape::Flat | GroundShape::Gorge => return None,
    };
    Some(move |x: f64, z: f64| {
        if !basin {
            // Three octaves of noise, the broadest 450 ft across, up to about 40 ft: its slopes
            // under 15°.
            return 20.0 * (fbm(x, z, seed, 450.0, 3) + 1.0);
        }
        // The hills' crest runs 200 ft out from the boundary, 45 to 115 ft high by noise round
        // it. They rise from 120 ft inside it, their inner sides at most about 27°, and fall away
        // over 300 ft past their crest. Small bumps all over keep it from looking turned.
        let (dx, dz) = (x - middle[0], z - middle[1]);
        let turn = dz.atan2(dx);
        let crest = 80.0 + 35.0 * fbm(turn.cos() * 3.0, turn.sin() * 3.0, seed, 1.0, 2);
        let out = -edge.depth(x, z);
        let share = if out < 200.0 {
            smoothstep((out + 120.0) / 320.0)
        } else {
            smoothstep(1.0 - (out - 200.0) / 300.0)
        };
        crest * share + 4.0 * (fbm(x, z, seed ^ 0x5bd1, 160.0, 2) + 1.0)
    })
}

/// 0 at 0 and below, 1 at 1 and over, easing in and out between.
fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The biomes a setup can paint for the package in source folder `folder`, among the installed
/// packages in folders `packages`: those of the packages it depends on, by name, in order.
pub fn biome_names(folder: &Path, packages: &[PathBuf]) -> Result<Vec<String>, String> {
    let set = wanderdelve_source::PackageSet::among(folder, packages).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = wanderdelve_ground::biome_assets::biome_assets(&set)?
        .into_iter()
        .map(|a| a.name)
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// A seed for a Land's noise, from its key, so the same setup makes the same Land.
fn seed_of(key: &str) -> i32 {
    key.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    }) as i32
}

/// An oval `size` across about `middle`, its points pushed in and out a little by noise, rounded
/// to the foot, going round clockwise from the east as seen from above.
pub fn lumpy_oval(middle: [f64; 2], size: [f64; 2], seed: i32) -> Vec<[f64; 2]> {
    (0..BOUNDARY_POINTS)
        .map(|i| {
            let angle = TAU * i as f64 / BOUNDARY_POINTS as f64;
            let (sin, cos) = angle.sin_cos();
            let lump = 1.0 + LUMPS * fbm(cos * 2.0, sin * 2.0, seed, 1.0, 2);
            let [x, z] = [
                middle[0] + cos * size[0] / 2.0 * lump,
                middle[1] + sin * size[1] / 2.0 * lump,
            ];
            [x.round(), z.round()]
        })
        .collect()
}

/// The southmost z where the line x = `x` crosses outline `points`, if it does.
fn south_edge(points: &[[f64; 2]], x: f64) -> Option<f64> {
    let n = points.len();
    (0..n)
        .filter_map(|i| {
            let ([x0, z0], [x1, z1]) = (points[i], points[(i + 1) % n]);
            let between = (x0 <= x && x <= x1) || (x1 <= x && x <= x0);
            (between && x0 != x1).then(|| z0 + (z1 - z0) * (x - x0) / (x1 - x0))
        })
        .max_by(f64::total_cmp)
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
