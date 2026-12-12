//! Each cell's terrain, worked out again from the biomes painted on the squares round it and,
//! where none is, from its climate and the kind of ground it is, and written into the ground.
//!
//! First the painted biomes and the climates of the squares nobody painted are worked out cell by
//! cell, as hand-painted biomes are, so painted areas and climates meet in wide, fingered borders.
//! Then each cell that comes out a climate takes that climate's biome for the kind of ground round
//! it, worked out the same way with narrow borders and only a fine wobble, so steep ground's biome
//! stays on the steep ground.

use std::collections::{HashMap, HashSet};

use wanderdelve_ground::TILE_CELLS;
use wanderdelve_source::land::Ground;

use super::climate::{Area, Climate, climates};
use super::kinds::{Kind, sort};
use super::seeds::{BY_GROUND, PAINTED, SeedMap, limit_biomes};

/// A square nobody painted, whose biome comes from its climate and ground.
pub const AUTOMATIC: u16 = wanderdelve_source::land::UNPAINTED;
/// Where the first pass marks a cell its climate's, the climate's place added.
const CLIMATE_MARK: u16 = 0xFFF0;
/// A tile's side, squares.
const TILE_SQUARES: i64 = 8;

/// What ground nobody painted takes.
#[derive(Debug, Clone, Default)]
pub struct Automatic {
    /// The Land's climate, where no area says another.
    pub climate: Option<Climate>,
    pub areas: Vec<Area>,
    /// The terrain code of each climate's biome for each kind of ground. A kind it hasn't takes
    /// its flat ground's, and a climate without even that takes code 0.
    pub codes: HashMap<(Climate, Kind), u16>,
    /// Biomes' own border widths, feet, by their own ground's code.
    pub widths: HashMap<u16, f64>,
    /// The sparse terrains' codes, which always come from the seeds.
    pub sparse: HashSet<u16>,
}

impl Automatic {
    fn code(&self, climate: Climate, kind: Kind) -> u16 {
        let flat = || self.codes.get(&(climate, Kind::Flat)).copied();
        self.codes
            .get(&(climate, kind))
            .copied()
            .or_else(flat)
            .unwrap_or(0)
    }
}

/// Works out again the terrain of the cells of tiles (tx0, tz0) to before (tx1, tz1), and writes
/// it into `ground`. A cell keeps a sub-biome a tool wrote while its biome stays, unless it's a
/// sparse one. Gives the tiles whose cells changed.
pub fn bake(
    ground: &mut Ground,
    auto: &Automatic,
    (tx0, tz0): (i64, i64),
    (tx1, tz1): (i64, i64),
) -> Vec<(i64, i64)> {
    let default = auto.climate.unwrap_or(Climate::Temperate);
    let painted = SeedMap::new(|_, _| 0, PAINTED, auto.widths.clone());
    let reach = (painted.reach() / 64.0).ceil() as i64 + 1;
    let (s0, s1) = (
        (tx0 * TILE_SQUARES - reach, tz0 * TILE_SQUARES - reach),
        (tx1 * TILE_SQUARES + reach, tz1 * TILE_SQUARES + reach),
    );
    let w = (s1.0 - s0.0) as usize;
    let inside = |sx: i64, sz: i64| sx >= s0.0 && sz >= s0.1 && sx < s1.0 && sz < s1.1;
    let index = |sx: i64, sz: i64| (sz - s0.1) as usize * w + (sx - s0.0) as usize;
    let kinds = sort(ground, s0, s1);
    let climate = climates(&auto.areas, default, s0, s1);
    let mut seeds = Vec::with_capacity(kinds.len());
    for sz in s0.1..s1.1 {
        for sx in s0.0..s1.0 {
            seeds.push(match ground.seed(sx, sz) {
                Some(AUTOMATIC) | None => CLIMATE_MARK + climate[index(sx, sz)].index() as u16,
                Some(code) => code,
            });
        }
    }
    let first = SeedMap::new(
        |sx, sz| {
            if inside(sx, sz) {
                seeds[index(sx, sz)]
            } else {
                CLIMATE_MARK + default.index() as u16
            }
        },
        PAINTED,
        auto.widths.clone(),
    );
    let by_ground: Vec<SeedMap<_>> = Climate::ALL
        .into_iter()
        .map(|c| {
            let kinds = &kinds;
            SeedMap::new(
                move |sx, sz| {
                    let kind = if inside(sx, sz) {
                        kinds[index(sx, sz)]
                    } else {
                        Kind::Flat
                    };
                    auto.code(c, kind)
                },
                BY_GROUND,
                auto.widths.clone(),
            )
        })
        .collect();
    let mut changed = Vec::new();
    for tz in tz0..tz1 {
        for tx in tx0..tx1 {
            let (gx0, gz0) = (tx * TILE_CELLS as i64, tz * TILE_CELLS as i64);
            if ground.terrain(gx0, gz0).is_none() {
                continue;
            }
            let mut cells = first.tile_unkept(tx, tz);
            // Each climate's biomes by ground, worked out for the tile where it's met.
            let mut theirs: [Option<Vec<u16>>; 4] = Default::default();
            for (k, cell) in cells.iter_mut().enumerate() {
                if *cell >= CLIMATE_MARK {
                    let c = usize::from(*cell - CLIMATE_MARK);
                    *cell = theirs[c].get_or_insert_with(|| by_ground[c].tile_unkept(tx, tz))[k];
                }
            }
            limit_biomes(&mut cells, TILE_CELLS);
            let mut any = false;
            for (k, &cell) in cells.iter().enumerate() {
                let (gx, gz) = (gx0 + (k % TILE_CELLS) as i64, gz0 + (k / TILE_CELLS) as i64);
                let Some(old) = ground.terrain(gx, gz) else {
                    continue;
                };
                let kept = old / 16 == cell / 16 && cell % 16 == 0 && !auto.sparse.contains(&old);
                let new = if kept { old } else { cell };
                if new != old {
                    ground.set_terrain(gx, gz, new);
                    any = true;
                }
            }
            if any {
                changed.push((tx, tz));
            }
        }
    }
    changed
}
