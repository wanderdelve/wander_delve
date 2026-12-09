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
    pub biome_tags: &'static [String],
    /// The heights of hull slabs' top faces there: over them it's dry.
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
}

/// Where feet come to rest (Sample::stand).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub at: f64,
    pub swimming: bool,
}

impl Sample {
    /// The water's surface over feet at this height, or NaN where there's none: none over the
    /// cell, or the feet are over a hull slab, inside it.
    pub fn water_for(&self, feet: f64) -> f64 {
        if self.hulls.iter().any(|&h| h <= feet + HULL_SLACK_FT) {
            return f64::NAN;
        }
        self.water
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
}
