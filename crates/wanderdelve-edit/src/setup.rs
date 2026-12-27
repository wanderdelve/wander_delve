//! A new instanced Land, made from a setup: how big its boundary is, the levels and players it's
//! for, and where its first portal end stands. With no choices made, it's a flat clearing about
//! 600 ft across, its boundary a lumpy oval, with a portal end at its south side.

use std::f64::consts::{PI, TAU};
use std::path::Path;

use serde::Serialize;
use serde_json::json;

use crate::noise::fbm;
use crate::packages::{MOST_SQUARES, SQUARE_FT, flat_land, land_middle};
use crate::portals::{Portal, PortalChange};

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

/// What a new instanced Land is made from. Each choice has a default.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The boundary's rough width (west to east) and depth (north to south), ft.
    pub size: [f64; 2],
    /// The lowest and highest levels it's for.
    pub levels: [u32; 2],
    /// The most characters in one copy of it.
    pub players: u32,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            size: USUAL_SIZE_FT,
            levels: [1, 5],
            players: 1,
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

/// Gives the package in source folder `folder` an instanced Land called `name`, made from `setup`.
pub fn new_instanced_land(folder: &Path, name: &str, setup: &Setup) -> Result<Made, String> {
    let [wide, deep] = setup.size;
    let most = f64::from(MOST_SQUARES) * SQUARE_FT - 2.0 * MARGIN_FT;
    if setup.size.iter().any(|ft| !(LEAST_SIZE_FT..=most).contains(ft)) {
        return Err(format!(
            "An instanced Land's boundary is from {LEAST_SIZE_FT:.0} to {most:.0} ft each way."
        ));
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
    land.settings.insert(
        wanderdelve_world::source::INSTANCED.into(),
        json!({"levels": setup.levels, "players": setup.players, "boundary": boundary}),
    );
    land.write(&at).map_err(|e| e.to_string())?;

    let mut editing = crate::Editing::open(folder, Some(&land.key))?;
    let south = south_edge(&boundary, middle[0]).unwrap_or(middle[1] + deep / 2.0);
    let change = PortalChange {
        yaw: Some(PI),
        ..PortalChange::default()
    };
    let portal = editing.add_portal(&land.key, [middle[0], south - PORTAL_IN_FT], &change)?;
    editing.save()?;
    Ok(Made {
        land: land.key,
        name: name.trim().into(),
        squares,
        boundary,
        portal,
    })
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
