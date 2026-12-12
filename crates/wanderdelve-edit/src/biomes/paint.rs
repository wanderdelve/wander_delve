//! Which 64 ft squares painting a biome covers: a circle, an outline, or a fill from a square
//! over those painted as it is, each kept, if asked, to ground of some slope, height or nearness
//! to water, as the old browser editor's biome tool did.

use std::collections::{BTreeSet, VecDeque};

use wanderdelve_source::edit::Square;
use wanderdelve_source::land::Ground;

use super::kinds::slope_deg;

const SQUARE_FT: f64 = 64.0;
/// How many squares a fill jumps, so a gap a square or two wide doesn't stop it.
pub const FILL_REACH: i64 = 2;
/// The most squares a fill covers.
pub const MOST_FILL: usize = 250_000;
/// The most squares a circle or an outline covers, a mile and a half across.
const MOST_SQUARES: usize = 1_000_000;

/// Where a biome's painted.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// The squares whose middles are within `radius` ft of `at`.
    Circle { at: [f64; 2], radius: f64 },
    /// The squares whose middles are inside an outline, its points in order.
    Area(Vec<[f64; 2]>),
    /// The square at a place and those joined to it painted as it is, jumping gaps up to
    /// FILL_REACH squares.
    Fill { at: [f64; 2] },
}

/// What ground painting keeps to; none of them, all ground.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Only {
    /// Slope in degrees, from and to.
    pub slope: Option<[f64; 2]>,
    /// Height in feet, from and to.
    pub height: Option<[f64; 2]>,
    /// Within this many feet of water, or, negative, farther than that from it.
    pub water: Option<f64>,
}

impl Only {
    /// Whether square (sx, sz) is ground it keeps to.
    pub fn allows(&self, ground: &Ground, (sx, sz): Square) -> bool {
        if let Some([lo, hi]) = self.slope {
            let s = slope_deg(ground, sx, sz);
            if s < lo || s > hi {
                return false;
            }
        }
        if let Some([lo, hi]) = self.height {
            let Some(h) = ground.height(sx * 8 + 4, sz * 8 + 4).map(|h| f64::from(h) / 4.0) else {
                return false;
            };
            if h < lo || h > hi {
                return false;
            }
        }
        if let Some(within) = self.water {
            let ft = within.abs();
            let reach = (ft / SQUARE_FT).ceil() as i64;
            let wet = |a: i64, b: i64| ground.water(sx + a, sz + b).is_some_and(|w| w.wet != 0);
            let near = (-reach..=reach)
                .any(|b| (-reach..=reach).any(|a| (a as f64).hypot(b as f64) * SQUARE_FT <= ft && wet(a, b)));
            if near != (within >= 0.0) {
                return false;
            }
        }
        true
    }
}

impl Shape {
    /// What's wrong with it, if anything.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Shape::Circle { radius, .. } if !(*radius > 0.0 && *radius <= 5280.0) => {
                Err("give a radius over 0 and no more than a mile".into())
            }
            Shape::Area(points) if points.len() < 3 => Err("give three points or more round the area".into()),
            _ => Ok(()),
        }
    }

    /// The squares it covers on `ground` that `only` allows.
    pub fn squares(&self, ground: &Ground, only: &Only) -> Result<Vec<Square>, String> {
        self.check()?;
        let on = |s: Square| ground.seed(s.0, s.1).is_some() && only.allows(ground, s);
        let middle = |(sx, sz): Square| ((sx as f64 + 0.5) * SQUARE_FT, (sz as f64 + 0.5) * SQUARE_FT);
        let boxed = |x0: f64, z0: f64, x1: f64, z1: f64| {
            let (i0, i1) = ((x0 / SQUARE_FT).floor() as i64, (x1 / SQUARE_FT).floor() as i64);
            let (j0, j1) = ((z0 / SQUARE_FT).floor() as i64, (z1 / SQUARE_FT).floor() as i64);
            ((i1 - i0 + 1) * (j1 - j0 + 1)) as usize <= MOST_SQUARES
        };
        let within = |x0: f64, z0: f64, x1: f64, z1: f64| {
            let (i0, i1) = ((x0 / SQUARE_FT).floor() as i64, (x1 / SQUARE_FT).floor() as i64);
            let (j0, j1) = ((z0 / SQUARE_FT).floor() as i64, (z1 / SQUARE_FT).floor() as i64);
            (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| (i, j)))
        };
        match self {
            Shape::Circle { at, radius } => {
                let [x, z] = *at;
                let near = |s: Square| {
                    let (mx, mz) = middle(s);
                    (mx - x).hypot(mz - z) <= *radius
                };
                Ok(within(x - radius, z - radius, x + radius, z + radius)
                    .filter(|&s| near(s) && on(s))
                    .collect())
            }
            Shape::Area(points) => {
                let xs = points.iter().map(|p| p[0]);
                let zs = points.iter().map(|p| p[1]);
                let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max));
                let (z0, z1) = (zs.clone().fold(f64::MAX, f64::min), zs.fold(f64::MIN, f64::max));
                if !boxed(x0, z0, x1, z1) {
                    return Err("the area's too big: keep it within a mile and a half across".into());
                }
                let ring: Vec<(f64, f64)> = points.iter().map(|p| (p[0], p[1])).collect();
                let outline = super::climate::Area {
                    climate: super::climate::Climate::Temperate,
                    points: ring,
                };
                Ok(within(x0, z0, x1, z1)
                    .filter(|&s| {
                        let (mx, mz) = middle(s);
                        outline.holds(mx, mz) && on(s)
                    })
                    .collect())
            }
            Shape::Fill { at } => {
                let start = (
                    (at[0] / SQUARE_FT).floor() as i64,
                    (at[1] / SQUARE_FT).floor() as i64,
                );
                let Some(seed) = ground.seed(start.0, start.1) else {
                    return Err("that's off the ground".into());
                };
                let mut seen = BTreeSet::from([start]);
                let mut todo = VecDeque::from([start]);
                let mut out = Vec::new();
                while let Some(s) = todo.pop_front() {
                    if only.allows(ground, s) {
                        out.push(s);
                    }
                    if seen.len() > MOST_FILL {
                        return Err(format!(
                            "the fill reaches more than {MOST_FILL} squares: outline the area instead"
                        ));
                    }
                    for b in -FILL_REACH..=FILL_REACH {
                        for a in -FILL_REACH..=FILL_REACH {
                            let n = (s.0 + a, s.1 + b);
                            if !seen.contains(&n) && ground.seed(n.0, n.1) == Some(seed) {
                                seen.insert(n);
                                todo.push_back(n);
                            }
                        }
                    }
                }
                out.sort_by_key(|&(x, z)| (z, x));
                Ok(out)
            }
        }
    }
}
