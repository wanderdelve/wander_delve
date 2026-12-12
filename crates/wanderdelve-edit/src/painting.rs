//! Painting the ground's looks by hand, with undo, as the old editor did (`model/paintOps.js`): a
//! circle or an outline moves the ground it covers toward a look, `strength` of the way, easing
//! out over `fade` ft inside its edge; or with no look, back toward the looks its features give it,
//! taking painting by hand away. Ground no one's painted draws from its features, so a square
//! painted back to its features' looks is left unpainted again.

use std::sync::Arc;

use wanderdelve_ground::Biomes;
use wanderdelve_ground::paint::Paint;
use wanderdelve_render::ground::features::{paint_of, with_features};
use wanderdelve_render::looks::LOOKS;
use wanderdelve_source::land::SquarePaint;

use crate::Editing;
use crate::biomes::climate::Area;
use crate::looks::{Shares, brush_paint, shares_at};
use crate::terrain::{TILE_SQUARES, cell_of, square_of};

const TILE_FT: f64 = 512.0;

/// Where paint goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Reach {
    /// Within `radius` ft of `at`, easing out over `fade` ft inside the edge.
    Circle { at: [f64; 2], radius: f64, fade: f64 },
    /// Inside an outline, easing in over `fade` ft from its edge.
    Area { points: Vec<[f64; 2]>, fade: f64 },
}

impl Reach {
    /// A circle easing out over the outer quarter of its radius, as a brush paints.
    pub fn brush(at: [f64; 2], radius: f64) -> Reach {
        Reach::Circle {
            at,
            radius,
            fade: radius / 4.0,
        }
    }

    /// How much of the way it moves the ground at (x, z), 0 to 1 before strength.
    fn amount(&self, x: f64, z: f64) -> f64 {
        let ease = |d: f64, fade: f64| {
            if fade > 0.0 {
                (d / fade).min(1.0)
            } else if d >= 0.0 {
                1.0
            } else {
                0.0
            }
        };
        match self {
            Reach::Circle { at, radius, fade } => {
                let d = radius - (x - at[0]).hypot(z - at[1]);
                if d < 0.0 { 0.0 } else { ease(d, *fade) }
            }
            Reach::Area { points, fade } => {
                let outline = Area {
                    climate: crate::biomes::climate::Climate::Temperate,
                    points: points.iter().map(|p| (p[0], p[1])).collect(),
                };
                if outline.holds(x, z) {
                    ease(edge_distance(points, x, z), *fade)
                } else {
                    0.0
                }
            }
        }
    }

    /// Its box: west, north, east and south, ft.
    fn bounds(&self) -> [f64; 4] {
        match self {
            Reach::Circle { at, radius, .. } => {
                [at[0] - radius, at[1] - radius, at[0] + radius, at[1] + radius]
            }
            Reach::Area { points, .. } => points
                .iter()
                .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
                    [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
                }),
        }
    }

    fn check(&self) -> Result<(), String> {
        match self {
            Reach::Circle { at, radius, fade } => {
                if !(at.iter().all(|v| v.is_finite()) && *radius > 0.0 && *fade >= 0.0) {
                    return Err("paint takes a point and a radius over 0".into());
                }
            }
            Reach::Area { points, fade } => {
                if points.len() < 3 || *fade < 0.0 {
                    return Err("paint's outline takes 3 points or more".into());
                }
            }
        }
        let b = self.bounds();
        if b[2] - b[0] > MOST_FT || b[3] - b[1] > MOST_FT {
            return Err("that's too big to paint: keep it within 2 miles across".into());
        }
        Ok(())
    }
}

/// The widest paint goes at once, ft.
const MOST_FT: f64 = 10560.0;

/// How far (x, z) is from the nearest edge of outline `points`.
fn edge_distance(points: &[[f64; 2]], x: f64, z: f64) -> f64 {
    let mut best = f64::INFINITY;
    for (k, a) in points.iter().enumerate() {
        let b = points[(k + 1) % points.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = dx * dx + dz * dz;
        let t = (((x - a[0]) * dx + (z - a[1]) * dz) / if len > 0.0 { len } else { 1.0 }).clamp(0.0, 1.0);
        best = best.min((x - a[0] - dx * t).hypot(z - a[1] - dz * t));
    }
    best
}

/// The id of look `name`, such as grass or rock.
pub fn look_id(name: &str) -> Result<u16, String> {
    LOOKS.id(name).ok_or_else(|| {
        format!("there's no look {name}: the looks are those in grounds.json, such as grass or rock")
    })
}

impl Editing {
    /// Moves the ground `reach` covers `strength` (over 0, at most 1) of the way toward look
    /// `look`, or with None, toward its features' looks. Gives the tiles it changed.
    pub fn paint_look(&mut self, reach: &Reach, strength: f64, look: Option<u16>) -> Result<usize, String> {
        if !(strength > 0.0 && strength <= 1.0) {
            return Err("paint's strength is over 0 and at most 1".into());
        }
        reach.check()?;
        let biomes = self.paint_biomes()?;
        let b = reach.bounds();
        let (tx0, tz0) = ((b[0] / TILE_FT).floor() as i64, (b[1] / TILE_FT).floor() as i64);
        let (tx1, tz1) = ((b[2] / TILE_FT).floor() as i64, (b[3] / TILE_FT).floor() as i64);
        let mut changed = 0;
        for tz in tz0..=tz1 {
            for tx in tx0..=tx1 {
                if self.paint_tile(tx, tz, &biomes, reach, strength, look) {
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// The biomes the cells' terrains name, as features paint from them.
    fn paint_biomes(&self) -> Result<Arc<Biomes>, String> {
        let (table, _) = self
            .biome_table()
            .ok_or_else(|| "the biomes haven't been read".to_string())?;
        Ok(Arc::new(table))
    }

    /// Tile (tx, tz)'s paint from its features, the water round it read from its neighbours.
    fn features(&self, tx: i64, tz: i64, biomes: &Arc<Biomes>) -> Option<Paint> {
        let own = self.terrain.drawn_tile(tx, tz, biomes.clone())?;
        let around: Vec<_> = (-1..=1)
            .flat_map(|dj| (-1..=1).map(move |di| (di, dj)))
            .map(|(di, dj)| self.terrain.drawn_tile(tx + di, tz + dj, biomes.clone()))
            .collect();
        Some(paint_of(&own, |di, dj| {
            around[((dj + 1) * 3 + di + 1) as usize].as_ref()
        }))
    }

    /// Paints tile (tx, tz) as `paint_look` does; whether it changed it.
    fn paint_tile(
        &mut self,
        tx: i64,
        tz: i64,
        biomes: &Arc<Biomes>,
        reach: &Reach,
        strength: f64,
        look: Option<u16>,
    ) -> bool {
        let Some(features) = self.features(tx, tz, biomes) else {
            return false;
        };
        let own = self.terrain.tile_paint(tx, tz);
        let paint = match &own {
            Some(own) => with_features(own, features.clone()),
            None => features.clone(),
        };
        let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
        let amount = |x: f64, z: f64| strength * reach.amount(x0 + x, z0 + z);
        let target = look.map(Shares::look);
        let toward = |c: usize, u: f64, v: f64| match &target {
            Some(t) => t.clone(),
            None => shares_at(&features.chunks[c], u, v),
        };
        let Some(out) = brush_paint(&paint, amount, toward) else {
            return false;
        };
        let squares: Vec<((i64, i64), SquarePaint)> = (0..out.chunks.len())
            .filter_map(|c| {
                let now = &out.chunks[c];
                let maps = chunk_maps(&out, c);
                if *now == paint.chunks[c] && maps == chunk_maps(&paint, c) {
                    return None;
                }
                // Painted back to its features' looks, it's unpainted again.
                let back = *now == features.chunks[c] && maps.is_empty();
                let square = if back {
                    SquarePaint::none()
                } else {
                    square_of(now, maps.into_iter())
                };
                let at = (
                    tx * TILE_SQUARES + c as i64 % TILE_SQUARES,
                    tz * TILE_SQUARES + c as i64 / TILE_SQUARES,
                );
                Some((at, square))
            })
            .collect();
        if squares.is_empty() {
            return false;
        }
        let stroke = self.stroke.get_or_insert_with(Default::default);
        self.terrain.edit(|ground| {
            squares
                .into_iter()
                .filter(|(at, square)| stroke.set_paint(ground, *at, square.clone()))
                .map(|((sx, sz), _)| (sx * 8, sz * 8))
                .collect()
        });
        true
    }
}

/// Chunk `c` of `paint`'s cells' blend maps, by their place in it.
fn chunk_maps(paint: &Paint, c: usize) -> Vec<(u8, [u8; 48])> {
    (0..64)
        .filter_map(|n| paint.maps.get(&cell_of(c, n)).map(|m| (n as u8, *m)))
        .collect()
}
