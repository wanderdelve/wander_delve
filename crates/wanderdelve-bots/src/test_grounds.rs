//! Grounds for the bot's tests.

use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;

/// Level ground at 7 ft, with nothing on it.
pub struct Level;

impl NavGround for Level {
    fn at(&self, _: f64, _: f64) -> Result<Option<Sample>> {
        Ok(Some(dry(7.0, 0.0)))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// Level ground with something in the way everywhere.
pub struct WalledOff;

impl NavGround for WalledOff {
    fn at(&self, _: f64, _: f64) -> Result<Option<Sample>> {
        Ok(Some(dry(7.0, 0.0)))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(Some("a wall".into()))
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

pub fn dry(ground: f64, steep: f64) -> Sample {
    Sample {
        ground,
        steep,
        water: f64::NAN,
        ..Sample::default()
    }
}
