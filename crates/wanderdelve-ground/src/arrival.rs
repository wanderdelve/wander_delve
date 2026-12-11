//! Where a character arriving at a place lands: somewhere near it, so those who arrive together
//! don't stand in one another.

use crate::{Ground, Result, STEP_FT, max_climb};

/// How many places within reach an arrival tries before it settles on the place itself.
const TRIES: usize = 32;

impl Ground {
    /// Where a character arriving at `at` (continent feet, its feet's height) lands: a place drawn
    /// evenly from those within `within` feet, on ground or a floor it could walk to from `at`,
    /// dry, not too steep, and with nothing in the way between; or `at` itself when none it tries
    /// is. `draw` gives numbers in [0, 1).
    pub fn arrival(&self, at: [f64; 3], within: f64, draw: &mut dyn FnMut() -> f64) -> Result<[f64; 3]> {
        if within <= 0.0 {
            return Ok(at);
        }
        for _ in 0..TRIES {
            // The square root spreads them evenly over the circle, rather than bunched at its middle.
            let (turn, out) = (draw() * std::f64::consts::TAU, within * draw().sqrt());
            let (x, z) = (at[0] + out * turn.sin(), at[2] + out * turn.cos());
            if let Some(y) = self.lands_on(at, x, z, out)? {
                return Ok([x, y, z]);
            }
        }
        Ok(at)
    }

    /// The height a character walking `out` feet from `at` would stand at (x, z), or None when it
    /// couldn't stand there: in water, on ground too steep, in a cave's mouth, beyond a climb or
    /// drop it couldn't walk, or with something in the way.
    fn lands_on(&self, at: [f64; 3], x: f64, z: f64, out: f64) -> Result<Option<f64>> {
        let climb = STEP_FT + out * max_climb();
        let s = self.at(x, z)?;
        // What's underfoot within a step of the place's height, as a walker steps: not a roof
        // overhead it could only climb to.
        let Some(stand) = s.stand(at[1], STEP_FT) else {
            return Ok(None);
        };
        let y = stand.at;
        let wet = !s.water_for(y).is_nan() && s.water_for(y) > y;
        if stand.swimming || wet || (y - at[1]).abs() > climb || s.slope_of(y) > max_climb() {
            return Ok(None);
        }
        if self.in_mouth(x, z)? || self.enters(at, [x, y, z])?.is_some() {
            return Ok(None);
        }
        Ok(Some(y))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::testworld::{
        Object, fixture, fixture_ground, ground_with, height_at_fixture, own_kind, place,
    };

    /// Numbers in [0, 1) that wander evenly, the same each run.
    fn draws() -> impl FnMut() -> f64 {
        let mut n: u64 = 0x2545_f491_4f6c_dd1d;
        move || {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            (n >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    #[test]
    fn arrivals_spread_over_the_ground_within_reach() {
        let g = fixture_ground();
        let at = g.standing(256.0, 51.2).unwrap();
        let mut draw = draws();
        let landed: Vec<[f64; 3]> = (0..40).map(|_| g.arrival(at, 20.0, &mut draw).unwrap()).collect();
        for p in &landed {
            assert!((p[0] - at[0]).hypot(p[2] - at[2]) <= 20.0, "{p:?} is past 20 ft");
            assert_eq!(
                p[1],
                g.standing(p[0], p[2]).unwrap()[1],
                "{p:?} isn't on the ground"
            );
        }
        let far = landed
            .iter()
            .filter(|p| (p[0] - at[0]).hypot(p[2] - at[2]) > 10.0)
            .count();
        assert!(
            far > 15,
            "only {far} of 40 landed past 10 ft, so they bunch in the middle"
        );
    }

    #[test]
    fn arrivals_keep_off_ground_too_steep_to_stand_on() {
        // The fixture rises 3 ft a foot from x 600 to x 620.
        let g = fixture_ground();
        let at = g.standing(590.0, 100.0).unwrap();
        let mut draw = draws();
        for _ in 0..40 {
            let p = g.arrival(at, 20.0, &mut draw).unwrap();
            assert!(p[0] <= 600.5, "{p:?} is up the slope");
        }
        let steep = g.standing(610.0, 100.0).unwrap();
        assert_eq!(
            g.arrival(steep, 12.0, &mut draw).unwrap(),
            steep,
            "with nowhere to stand, the place itself"
        );
    }

    #[test]
    fn arrivals_keep_to_their_side_of_a_wall() {
        let mut world = fixture();
        own_kind(
            &mut world,
            "wall0001",
            json!({"footprint": {"rect": [1, 40]}, "height": 10, "sink": 0,
                "solid": {"pieces": [{"type": "box", "size": [1, 10, 40], "at": [0, 5, 0], "turn": [0, 0, 0]}]}}),
        );
        // A wall 5 ft east of the place, running north and south past where arrivals reach.
        place(
            &mut world,
            &[Object {
                kind: "wall0001".into(),
                x: 261.0,
                z: 51.0,
                y: Some(height_at_fixture(261.0, 51.0)),
                scale: 1.0,
                ..Default::default()
            }],
        );
        let (_dir, g) = ground_with(&mut world);
        let at = g.standing(256.0, 51.0).unwrap();
        let mut draw = draws();
        for _ in 0..40 {
            let p = g.arrival(at, 20.0, &mut draw).unwrap();
            assert!(p[0] < 260.5, "{p:?} is through the wall");
        }
    }
}
