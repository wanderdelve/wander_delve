//! The ground at a point, and where feet come to rest on it.

/// The rise over run of the steepest ground or slab a character walks up: 50°.
pub fn max_climb() -> f64 {
    50f64.to_radians().tan()
}

/// The rise over run of the steepest ground or face a mob walks up: 70°. Mobs climb steeper and
/// higher than characters, so they can follow one anywhere it climbs.
pub fn mob_climb() -> f64 {
    70f64.to_radians().tan()
}

/// How far below the water's surface a swimming character's feet are.
pub const SWIM_DEPTH: f64 = 4.5;

/// How far under a sump's ceiling a swimmer's feet keep, so its head stays out of the rock.
pub const SUMP_HEAD_FT: f64 = 6.0;

/// How far into lava feet sink: it's too thick to go under, and a body's middle stays over it.
pub const LAVA_SINK_FT: f64 = 3.0;

/// How far under a cave pool's bed its floor may be smoothed and still be its bed.
const BED_SLACK_FT: f64 = 4.0;

/// How far under a hull's top face feet can be and still count as over it.
const HULL_SLACK_FT: f64 = 0.5;

/// The ground at a point.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    /// Feet, straight between cell corners.
    pub ground: f64,
    /// How steep the ground's face is there, rise over run (faces.rs).
    pub steep: f64,
    /// The water's surface over the cell, or NaN; water_for leaves out hulls.
    pub water: f64,
    /// The water's type there (sea, lake, pond, swamp or river), or "" where it's dry.
    pub water_type: &'static str,
    /// The cell's biome, or "" off the tiles, and its tags.
    pub biome: String,
    pub biome_tags: Vec<String>,
    /// The heights of ships' hull floors there: over them it's dry.
    pub hulls: Vec<f64>,
    /// The heights of slabs', structures' and objects' faces there gentle enough for a character to
    /// stand on, and steep_footholds those steeper, that only a mob stands on.
    pub footholds: Vec<f64>,
    pub steep_footholds: Vec<f64>,
    /// The smoothed floors of caves under the ground there, and how steep each one's face is. `open`
    /// is whether a cave opens the ground itself, at a mouth, so it isn't there to stand on.
    pub floors: Vec<f64>,
    pub floor_slopes: Vec<f64>,
    pub open: bool,
    /// The water and lava in the caves there, each a flooded span of their air, lowest first.
    pub pools: Vec<crate::cave_pools::Wet>,
}

/// Where feet come to rest (Sample::stand).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub at: f64,
    pub swimming: bool,
}

impl Sample {
    /// The water's surface over feet at this height, or NaN where there's none: none over the
    /// cell, or the feet are over a ship's hull floor, inside it.
    pub fn water_for(&self, feet: f64) -> f64 {
        if let Some(w) = self.pool_for(feet) {
            return w.level;
        }
        if self.hulls.iter().any(|&h| h <= feet + HULL_SLACK_FT) {
            return f64::NAN;
        }
        self.water
    }

    /// The cave pool of water feet at this height are in, or None. Lava isn't water: it holds feet
    /// up (`lava_for`).
    pub fn pool_for(&self, feet: f64) -> Option<&crate::cave_pools::Wet> {
        self.pools
            .iter()
            .rev()
            .find(|w| w.liquid == crate::cave_pools::Liquid::Water && w.holds(feet))
    }

    /// The cave lava feet at this height are in, or None.
    pub fn lava_for(&self, feet: f64) -> Option<&crate::cave_pools::Wet> {
        self.pools
            .iter()
            .rev()
            .find(|w| w.liquid == crate::cave_pools::Liquid::Lava && w.holds(feet))
    }

    /// The bottom of the water feet at this height are in: a cave pool's floor, the highest of the
    /// cave's floors in it under the feet, or the ground.
    pub fn bed_for(&self, feet: f64) -> f64 {
        let Some(w) = self.pool_for(feet) else {
            return self.ground;
        };
        self.floors
            .iter()
            .copied()
            .filter(|&f| f >= w.bottom - BED_SLACK_FT && f <= feet.max(w.bottom) + 0.5)
            .fold(None, |best: Option<f64>, f| Some(best.map_or(f, |b| b.max(f))))
            .unwrap_or(w.bottom)
    }

    /// How high a swimmer's feet come in the water feet at this height are in: the swimming depth
    /// under its surface, or in a sump far enough under the rock to keep its head out of it. NaN
    /// where there's no water.
    pub fn swim_top(&self, feet: f64) -> f64 {
        if let Some(w) = self.pool_for(feet) {
            return (w.level - SWIM_DEPTH).min(w.ceiling - SUMP_HEAD_FT);
        }
        self.water_for(feet) - SWIM_DEPTH
    }

    /// Whether the water feet at this height are in is too deep to stand in.
    pub fn deep_for(&self, feet: f64) -> bool {
        let top = self.swim_top(feet);
        !top.is_nan() && top > self.bed_for(feet)
    }

    /// Where feet at this height come to rest here: the highest thing to stand on no more than
    /// `reach` above them, or else the lowest there is. Things to stand on are the ground (but at a
    /// cave's mouth), a swimming depth under water too deep to stand in, slabs' footholds and
    /// caves' floors, though not a cave's under water the feet are in. None where there's nothing.
    pub fn stand(&self, feet: f64, reach: f64) -> Option<Stand> {
        self.stand_as(feet, reach, false)
    }

    /// stand, for a mob, standing on steep_footholds too, where `mob` is true.
    pub fn stand_as(&self, feet: f64, reach: f64, mob: bool) -> Option<Stand> {
        if let Some(w) = self.pool_for(feet) {
            return Some(self.stand_in_pool(*w, feet, reach, mob));
        }
        let water = self.water_for(feet);
        let swim = !water.is_nan() && water - SWIM_DEPTH > self.ground;
        let mut ground = self.ground;
        let mut floors: &[f64] = &self.floors;
        if swim {
            ground = water - SWIM_DEPTH;
            // In the water rather than a cave under it, the caves' floors are out of reach.
            if !self.open && feet + reach >= self.ground {
                floors = &[];
            }
        }
        let mut heights: Vec<f64> = self.footholds.iter().chain(floors).copied().collect();
        if mob {
            heights.extend(&self.steep_footholds);
        }
        if !self.open {
            heights.push(ground);
        }
        if heights.is_empty() {
            return None;
        }
        let at = heights
            .iter()
            .copied()
            .filter(|&h| h <= feet + reach)
            .fold(None, |best: Option<f64>, h| {
                Some(best.map_or(h, |b| if h > b { h } else { b }))
            })
            .unwrap_or_else(|| heights.iter().copied().fold(f64::INFINITY, f64::min));
        Some(Stand {
            at,
            swimming: swim && !self.open && at == ground,
        })
    }

    /// stand_as, for feet in cave pool `w`: deep, at the swimming height, over its floors, which
    /// are out of reach; shallow, on its bed or the highest thing in reach.
    fn stand_in_pool(&self, w: crate::cave_pools::Wet, feet: f64, reach: f64, mob: bool) -> Stand {
        let (bed, top) = (self.bed_for(feet), self.swim_top(feet));
        let deep = top > bed;
        let in_it = |h: f64| h >= w.bottom - BED_SLACK_FT && h < top;
        let mut heights: Vec<f64> = self
            .footholds
            .iter()
            .chain(&self.floors)
            .copied()
            .filter(|&h| !deep || !in_it(h))
            .collect();
        if mob {
            heights.extend(&self.steep_footholds);
        }
        heights.push(if deep { top } else { bed });
        let at = heights
            .iter()
            .copied()
            .filter(|&h| h <= feet + reach)
            .fold(f64::NEG_INFINITY, f64::max);
        let at = if at.is_finite() {
            at
        } else {
            heights.iter().copied().fold(f64::INFINITY, f64::min)
        };
        Stand {
            at,
            swimming: deep && at == top,
        }
    }

    /// How steep the face is of what stands at height `at` here, rise over run, as stand finds it:
    /// a cave's floor's, the ground's, or 0 for a slab's tops (never too steep to stand on) and for
    /// swimming.
    pub fn slope_of(&self, at: f64) -> f64 {
        if self.footholds.contains(&at) {
            return 0.0;
        }
        for (n, &f) in self.floors.iter().enumerate() {
            if f == at && n < self.floor_slopes.len() {
                return self.floor_slopes[n];
            }
        }
        if at == self.ground { self.steep } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ground: f64, water: f64) -> Sample {
        Sample {
            ground,
            water,
            ..Default::default()
        }
    }

    fn at(s: &Sample, feet: f64, reach: f64) -> (f64, bool) {
        let st = s.stand(feet, reach).unwrap();
        (st.at, st.swimming)
    }

    #[test]
    fn stands_as_the_go_server_does() {
        let deep = sample(0.0, 10.0);
        assert_eq!(at(&deep, 8.0, 2.5), (10.0 - SWIM_DEPTH, true));
        // Diving in deep water over a cave, you swim, and don't drop through the bed into the cave;
        // down in the cave, you stand on its floor.
        let over_cave = Sample {
            floors: vec![-40.0],
            ..sample(0.0, 10.0)
        };
        assert_eq!(at(&over_cave, 2.0, 1.5), (10.0 - SWIM_DEPTH, true));
        assert_eq!(at(&over_cave, -40.0, 1.5), (-40.0, false));
        let slab = Sample {
            footholds: vec![3.0],
            ..sample(0.0, f64::NAN)
        };
        assert_eq!(at(&slab, 1.0, 2.5), (3.0, false));
        assert_eq!(at(&slab, 0.0, 2.5).0, 0.0);
        // In a hull with its floor under the water, it's dry: you stand on the floor, not swim.
        let hull = Sample {
            footholds: vec![-6.0],
            hulls: vec![-6.0],
            ..sample(-40.0, 0.0)
        };
        assert_eq!(at(&hull, -6.0, 2.5), (-6.0, false));
        assert!(hull.water_for(-3.0).is_nan());
        assert_eq!(hull.water_for(-12.0), 0.0);
        let mouth = Sample {
            open: true,
            ..sample(0.0, f64::NAN)
        };
        assert_eq!(mouth.stand(0.0, 2.5), None);
        let steep = Sample {
            steep_footholds: vec![3.0],
            ..sample(0.0, f64::NAN)
        };
        assert_eq!(at(&steep, 0.0, 4.0).0, 0.0);
        assert_eq!(steep.stand_as(0.0, 4.0, true).unwrap().at, 3.0);
        assert_eq!(slab.slope_of(3.0), 0.0);
    }

    fn wet(bottom: f64, ceiling: f64, level: f64) -> crate::cave_pools::Wet {
        crate::cave_pools::Wet {
            bottom,
            ceiling,
            level,
            liquid: crate::cave_pools::Liquid::Water,
            flow: None,
            pool: 0,
            light: Default::default(),
        }
    }

    #[test]
    fn in_a_cave_pool_you_swim_where_its_deep_and_wade_where_its_not() {
        // A pool in a cave 40 ft under the ground, its smoothed floor at -39, its water at -30.
        let cave = Sample {
            floors: vec![-39.0],
            floor_slopes: vec![0.0],
            pools: vec![wet(-40.0, -16.0, -30.0)],
            ..sample(0.0, f64::NAN)
        };
        assert_eq!(cave.water_for(-36.0), -30.0);
        assert_eq!(cave.bed_for(-36.0), -39.0);
        assert!(cave.deep_for(-36.0));
        assert_eq!(at(&cave, -36.0, 2.5), (-30.0 - SWIM_DEPTH, true));
        assert_eq!(
            at(&cave, -39.0, 2.5),
            (-30.0 - SWIM_DEPTH, true),
            "it floats you up"
        );
        assert!(cave.water_for(-20.0).is_nan(), "over it is air");
        assert_eq!(at(&cave, 0.0, 2.5), (0.0, false), "the ground over it is dry");

        let shallow = Sample {
            pools: vec![wet(-40.0, -16.0, -36.0)],
            ..cave.clone()
        };
        assert!(!shallow.deep_for(-39.0));
        assert_eq!(at(&shallow, -39.0, 2.5), (-39.0, false), "you wade on its floor");

        let sump = Sample {
            pools: vec![wet(-40.0, -32.0, -20.0)],
            ..cave
        };
        assert_eq!(sump.swim_top(-36.0), -32.0 - SUMP_HEAD_FT, "kept under the rock");
        assert_eq!(at(&sump, -37.0, 2.5), (-32.0 - SUMP_HEAD_FT, true));
        assert_eq!(sump.water_for(-37.0), -20.0, "its level, for breath");
    }
}
