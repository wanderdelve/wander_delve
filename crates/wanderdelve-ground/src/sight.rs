//! Line of sight (.agents/formats.md), by the rules client/src/play/sight.js keeps too, tested
//! against the same cases (game-server/internal/worlds/testdata/sight.json). Clutter doesn't block
//! sight.

use std::collections::BTreeSet;

use crate::structures::{PlacedStructure, Through};
use crate::things::{Thing, Who};
use crate::{Ground, Result, SIGHT_EYE_FT, Slab};

/// Sight ends this far over the feet of what's looked at.
pub const SIGHT_CHEST_FT: f64 = 3.5;
/// The ground this near either end doesn't block: low ceilings, steep ground.
const SIGHT_ENDS_FT: f64 = 2.0;
/// How often along the line it looks.
const SIGHT_STEP_FT: f64 = 0.5;

/// An object, trees among them, that blocks sight, standing at `bottom`: by its kind's solid where
/// it has one (solids.rs), else its footprint.
pub struct SightSolid {
    pub thing: Thing,
    pub bottom: f64,
}

impl SightSolid {
    /// Whether the point is in its upright footprint, a tree's trunk. One with a solid is looked at
    /// along the whole line instead (sight_clear).
    pub fn holds(&self, x: f64, y: f64, z: f64) -> bool {
        let up = y - self.bottom;
        up >= 0.0 && up <= self.thing.height && self.thing.inside(x, z)
    }

    /// Whether it's in the way of the line from a to b, by its solid, or else its footprint looked
    /// at every `step` feet along. One either end is in doesn't count.
    pub fn blocks_line(&self, a: [f64; 3], b: [f64; 3], step: f64) -> bool {
        if let Some(solid) = &self.thing.solid {
            return self.thing.standing(solid, self.bottom).blocks_sight(a, b);
        }
        if self.holds(a[0], a[1], a[2]) || self.holds(b[0], b[1], b[2]) {
            return false;
        }
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let steps = ((length / step).ceil() as usize).max(1);
        (1..steps).any(|n| {
            let u = n as f64 / steps as f64;
            self.holds(
                a[0] + (b[0] - a[0]) * u,
                a[1] + (b[1] - a[1]) * u,
                a[2] + (b[2] - a[2]) * u,
            )
        })
    }
}

/// Whether (x, y, z) is in rock.
pub type RockAt<'a> = dyn Fn(f64, f64, f64) -> Result<bool> + 'a;

/// Whether the line from a to b (both the sighted points, not feet) misses them all. What either
/// end is in doesn't block it.
pub fn sight_clear(
    a: [f64; 3],
    b: [f64; 3],
    rock: &RockAt<'_>,
    solids: &[SightSolid],
    slabs: &[&Slab],
    structures: &[PlacedStructure],
) -> Result<bool> {
    if slabs.iter().any(|s| s.enters(a, b)) || structures.iter().any(|s| s.enters(a, b, Through::Sight)) {
        return Ok(false);
    }
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    let steps = ((length / SIGHT_STEP_FT).ceil() as usize).max(1);
    let mut in_way = Vec::new();
    for s in solids {
        if let Some(solid) = &s.thing.solid {
            if s.thing.standing(solid, s.bottom).blocks_sight(a, b) {
                return Ok(false);
            }
            continue;
        }
        if !s.holds(a[0], a[1], a[2]) && !s.holds(b[0], b[1], b[2]) {
            in_way.push(s);
        }
    }
    for n in 0..=steps {
        let u = n as f64 / steps as f64;
        let (x, y, z) = (
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
        );
        let along = u * length;
        if along >= SIGHT_ENDS_FT && along <= length - SIGHT_ENDS_FT && rock(x, y, z)? {
            return Ok(false);
        }
        if in_way.iter().any(|s| s.holds(x, y, z)) {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Ground {
    /// Whether someone with their feet at `from` can see what has its feet at `to`.
    /// What's there only for some characters hides nothing.
    pub fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        self.sees_by(from, to, Who::NoOne)
    }

    /// The same for a character with `flags`, from which what's there for it hides things.
    pub fn sees_for(&self, from: [f64; 3], to: [f64; 3], flags: &BTreeSet<String>) -> Result<bool> {
        self.sees_by(from, to, Who::With(flags))
    }

    fn sees_by(&self, from: [f64; 3], to: [f64; 3], who: Who) -> Result<bool> {
        let a = [from[0], from[1] + SIGHT_EYE_FT, from[2]];
        let b = [to[0], to[1] + SIGHT_CHEST_FT, to[2]];
        let (mx, mz) = ((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0);
        let reach = (b[0] - a[0]).hypot(b[2] - a[2]) / 2.0;
        let plates = self.plates_near(mx, mz, reach + crate::slabs::SLAB_REACH_FT * 2.0)?;
        let slabs: Vec<&Slab> = plates
            .iter()
            .flat_map(|p| &p.slabs)
            .filter(|s| s.near(mx, mz, reach))
            .collect();
        let mut solids = Vec::new();
        for t in self.things_around(mx, mz, reach, who, |_, _| true)? {
            if self.seen_through(&t.kind)? {
                continue;
            }
            let bottom = if t.solid.is_some() {
                self.thing_bottom(&t)?
            } else {
                self.bottom_of(&t)?
            };
            solids.push(SightSolid { thing: t, bottom });
        }
        let structures = self.structures_near(mx, mz, reach)?;
        sight_clear(
            a,
            b,
            &|x, y, z| self.rock_at(x, y, z),
            &solids,
            &slabs,
            &structures,
        )
    }

    /// How high the rock, slab or structure over `from` is, when there's one within `most` ft.
    pub fn ceiling_over(&self, from: [f64; 3], most: f64) -> Result<Option<f64>> {
        let [x, y, z] = from;
        let plates = self.plates_near(x, z, crate::slabs::SLAB_REACH_FT)?;
        let slabs: Vec<&Slab> = plates
            .iter()
            .flat_map(|p| &p.slabs)
            .filter(|s| s.near(x, z, 0.0))
            .collect();
        let structures = self.structures_near(x, z, 0.0)?;
        let rock = |x, y, z| self.rock_at(x, y, z);
        let open = |up: f64| -> Result<bool> {
            let to = [x, y + up, z];
            // The rock at the very top too, which a line of sight takes no notice of.
            Ok(!self.rock_at(x, y + up, z)? && sight_clear(from, to, &rock, &[], &slabs, &structures)?)
        };
        if open(most)? {
            return Ok(None);
        }
        let (mut low, mut high) = (0.0, most);
        while high - low > 0.02 {
            let middle = (low + high) / 2.0;
            match open(middle)? {
                true => low = middle,
                false => high = middle,
            }
        }
        Ok(Some(y + low))
    }

    /// Whether rock, the ground's or a cave's, stands between the points `a` and `b`: what's on the
    /// ground, trees, objects and buildings, doesn't count, nor rock either end is in.
    pub fn rock_between(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        let rock = |x, y, z| self.rock_at(x, y, z);
        Ok(!sight_clear(a, b, &rock, &[], &[], &[])?)
    }

    /// Whether (x, y, z) is under the ground and in none of the bakes' air.
    fn rock_at(&self, x: f64, y: f64, z: f64) -> Result<bool> {
        match self.height_at(x, z)? {
            Some(ground) if y < ground => Ok(!self.in_baked_air(x, y, z)? && !self.in_structure_at(x, y, z)?),
            _ => Ok(false),
        }
    }

    /// The height an object stands at. What's in a tile's slots hasn't its own.
    fn bottom_of(&self, t: &Thing) -> Result<f64> {
        if t.in_tile {
            let mut t = t.clone();
            t.y = f64::NAN;
            return self.object_y(&t);
        }
        self.object_y(t)
    }

    /// Whether you can see through objects of a type: an object whose definition in a package
    /// says so.
    pub fn seen_through(&self, kind: &str) -> Result<bool> {
        Ok(self.built_kind(kind)?.is_some_and(|k| k.seen()))
    }
}
