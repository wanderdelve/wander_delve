//! Still water on a Land: lakes, ponds and swamps at a set level, filled and drained.
//!
//! A fill floods out from a point, as a basin fill does, across each cell joined to it whose
//! lowest corner is under the level, so the water stops where the ground rises above it. The
//! ground keeps one level and kind of water to a 64 ft square, so a fill that would put water at
//! another level into a square already holding some is refused, as is one that would spill off
//! the ground or spread past `MOST_FT` from where it started. A drain takes away the water joined
//! to a point at that water's level.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::{SQUARE_CELLS, Square};
use wanderdelve_source::grid::Water;
use wanderdelve_source::land::Ground;

use crate::draft::{Cell, Draft, cell_at, square_of};
use crate::wetting::{Area, Measured, Wetting};

/// How far from where it starts water spreads at most: a mile.
pub const MOST_FT: f64 = 5280.0;

/// A kind of still water.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Lake,
    Pond,
    Swamp,
}

impl Kind {
    /// Its number in the ground's water layer.
    pub fn code(self) -> u8 {
        match self {
            Kind::Lake => 2,
            Kind::Pond => 3,
            Kind::Swamp => 4,
        }
    }
}

/// Still water held inside an outline: the ground inside under its level, joined to where it
/// starts, goes wet, and other water inside dries but the sea.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lake {
    /// Round where it can be.
    pub points: Vec<[f64; 2]>,
    /// Its surface, feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    #[serde(default)]
    pub kind: Kind,
    /// Where it starts from; the lowest ground inside without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// Dries the water inside in place of setting it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry: bool,
}

impl Lake {
    /// Why it can't be set, if it can't.
    pub fn check(&self) -> Result<(), String> {
        Area::Ring(&self.points).check()?;
        match self.level {
            Some(_) if self.dry => Err("water to dry takes no level".into()),
            Some(level) if level.is_finite() => Ok(()),
            None if self.dry => Ok(()),
            _ => Err("give the water's level in feet, or dry".into()),
        }
    }

    fn wetting(&self) -> Wetting<'_> {
        Wetting {
            area: Area::Ring(&self.points),
            level: self.level.map(|l| (l * 4.0).round() as i32),
            kind: self.kind.code(),
            at: self.at,
            arrows: &[],
            speed: 0.0,
            keep: false,
            yields: false,
        }
    }

    pub fn set(&self, draft: &mut Draft) -> Result<(), String> {
        self.check()?;
        self.wetting().set(draft)?;
        Ok(())
    }

    /// How it measures up on `draft`.
    pub fn measure(&self, draft: &Draft) -> Result<Measured, String> {
        self.wetting().measure(draft)
    }
}

/// The cell's lowest corner, quarter feet, or None off the ground.
fn lowest(ground: &Ground, (gx, gz): Cell) -> Option<i32> {
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .map(|(di, dj)| ground.height(gx + di, gz + dj))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min()
}

/// The squares' water once `kind` water at `level` feet floods out from (x, z): what changes.
pub fn fill(ground: &Ground, at: [f64; 2], level: f64, kind: Kind) -> Result<Vec<(Square, Water)>, String> {
    if !level.is_finite() {
        return Err("give the water's level in feet".into());
    }
    let level = (level * 4.0).round() as i32;
    let start = cell_at(at);
    match lowest(ground, start) {
        None => return Err("there's no ground there".into()),
        Some(h) if h >= level => return Err("the ground there is above that level".into()),
        Some(_) => {}
    }
    let reach = (MOST_FT / CELL_FT) as i64;
    let mut wet = BTreeSet::from([start]);
    let mut next = VecDeque::from([start]);
    while let Some((gx, gz)) = next.pop_front() {
        for near in [(gx - 1, gz), (gx + 1, gz), (gx, gz - 1), (gx, gz + 1)] {
            if wet.contains(&near) {
                continue;
            }
            match lowest(ground, near) {
                None => {
                    return Err(
                        "the water would spill off the edge of the ground: give a lower level".into(),
                    );
                }
                Some(h) if h < level => {
                    if (near.0 - start.0).abs().max((near.1 - start.1).abs()) > reach {
                        return Err("the water would spread more than a mile: give a lower level".into());
                    }
                    wet.insert(near);
                    next.push_back(near);
                }
                Some(_) => {}
            }
        }
    }
    let mut squares: BTreeMap<Square, u64> = BTreeMap::new();
    for cell in wet {
        let (square, bit) = square_of(cell);
        *squares.entry(square).or_default() |= 1 << bit;
    }
    let code = kind.code();
    let mut out = Vec::new();
    for (square, bits) in squares {
        let was = ground.water(square.0, square.1).unwrap_or_default();
        let held = was.kind > 0 && was.wet != 0;
        if held && (was.level != level || was.kind != code) {
            let (x, z) = (square.0 * SQUARE_CELLS, square.1 * SQUARE_CELLS);
            return Err(format!(
                "the 64 ft square at {},{} already holds water at {} ft, and a square holds water at one level",
                x as f64 * CELL_FT,
                z as f64 * CELL_FT,
                f64::from(was.level) / 4.0
            ));
        }
        let wet = if held { was.wet | bits } else { bits };
        let now = Water {
            kind: code,
            level,
            wet,
        };
        if now != was {
            out.push((square, now));
        }
    }
    Ok(out)
}

/// The squares' water once the water joined to (x, z) is taken away: what changes.
pub fn drain(ground: &Ground, at: [f64; 2]) -> Result<Vec<(Square, Water)>, String> {
    let start = cell_at(at);
    let water = |cell: Cell| {
        let (square, bit) = square_of(cell);
        ground
            .water(square.0, square.1)
            .filter(|w| w.kind > 0 && w.wet >> bit & 1 == 1)
    };
    let Some(here) = water(start) else {
        return Err("there's no water there".into());
    };
    let same = |w: &Water| w.kind == here.kind && w.level == here.level;
    let mut gone = BTreeSet::from([start]);
    let mut next = VecDeque::from([start]);
    while let Some((gx, gz)) = next.pop_front() {
        for near in [(gx - 1, gz), (gx + 1, gz), (gx, gz - 1), (gx, gz + 1)] {
            if !gone.contains(&near) && water(near).is_some_and(|w| same(&w)) {
                gone.insert(near);
                next.push_back(near);
            }
        }
    }
    let mut squares: BTreeMap<Square, u64> = BTreeMap::new();
    for cell in gone {
        let (square, bit) = square_of(cell);
        *squares.entry(square).or_default() |= 1 << bit;
    }
    Ok(squares
        .into_iter()
        .map(|(square, bits)| {
            let was = ground.water(square.0, square.1).unwrap_or_default();
            let wet = was.wet & !bits;
            (
                square,
                if wet == 0 {
                    Water::default()
                } else {
                    Water { wet, ..was }
                },
            )
        })
        .collect())
}
