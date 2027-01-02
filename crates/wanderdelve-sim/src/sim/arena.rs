//! The flat, round arena a sim fights in, and the world with only its creatures placed on it.

use std::f64::consts::PI;
use std::sync::Arc;

use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;
use wanderdelve_world::{Arrival, Continent, Levels, OfferedOrigin, Placed, Spot, World};

use super::{Setup, Unit};

/// The arena's continent.
pub const ARENA: &str = "arena";

/// The middle of the arena, in its continent's feet, where the creature stands.
pub const MIDDLE: [f64; 3] = [1000.0, 0.0, 1000.0];

/// The arena's ground: level, with nothing on it, and an edge no one walks past.
pub struct Arena {
    pub radius: f64,
}

impl NavGround for Arena {
    fn at(&self, _: f64, _: f64) -> Result<Option<Sample>> {
        Ok(Some(Sample {
            ground: 0.0,
            water: f64::NAN,
            ..Sample::default()
        }))
    }

    fn enters(&self, from: [f64; 3], to: [f64; 3]) -> Result<Option<String>> {
        let out = |p: [f64; 3]| (p[0] - MIDDLE[0]).hypot(p[2] - MIDDLE[2]);
        if out(to) > self.radius && out(to) > out(from) {
            return Ok(Some("the arena's edge".into()));
        }
        Ok(None)
    }

    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

impl Setup {
    /// The creatures placed: the setup's units, its layout's, or its one creature in the middle.
    pub(super) fn units(&self) -> std::result::Result<Vec<Unit>, String> {
        if !self.units.is_empty() {
            return Ok(self.units.clone());
        }
        let Some(l) = &self.layout else {
            return Ok(vec![Unit::default()]);
        };
        if l.count < 1 || l.spacing <= 0.0 {
            return Err("a layout needs a count and spacing".into());
        }
        let pack = if l.packed { "simpack1" } else { "" };
        let unit = |at: [f64; 2], pack: &str| Unit {
            at,
            pack: pack.into(),
            ..Unit::default()
        };
        let mut out = Vec::new();
        for i in 0..l.count {
            let (fi, n) = (i as f64, l.count as f64);
            match l.kind.as_str() {
                "row" => out.push(unit([0.0, fi * l.spacing], pack)),
                "camp" => {
                    let a = 2.0 * PI * fi / n;
                    out.push(unit([a.sin() * l.spacing, a.cos() * l.spacing], pack));
                }
                "route" => {
                    let size = l.pack.max(1);
                    let spread = if l.pack > 1 { 6.0 } else { 0.0 };
                    for j in 0..size {
                        let a = 2.0 * PI * j as f64 / size as f64;
                        out.push(unit(
                            [a.sin() * spread, fi * l.spacing + a.cos() * spread],
                            &format!("simpull{}", i + 1),
                        ));
                    }
                }
                kind => return Err(format!("a layout is a row, a camp or a route, not {kind:?}")),
            }
        }
        Ok(out)
    }

    /// The setup's world with only the sim's creatures placed, on the arena, and the units
    /// placed.
    pub(super) fn world(&self) -> std::result::Result<(World, Vec<Unit>), String> {
        let units = self.units()?;
        if self.distance() >= self.radius() {
            return Err(format!(
                "the character would start {:.0} ft out, past the arena's {:.0} ft edge",
                self.distance(),
                self.radius()
            ));
        }
        let mut w = (*self.world).clone();
        w.continents = vec![Continent {
            key: ARENA.into(),
            name: "Arena".into(),
        }];
        let at = self.start();
        w.origins = vec![OfferedOrigin {
            origin: "stock-gameplay:human".into(),
            starts: vec![Arrival {
                continent: ARENA.into(),
                at: [at[0], at[2]],
                yaw: 0.0,
                name: String::new(),
            }],
            arrivals: Vec::new(),
            classes: Vec::new(),
        }];
        w.dummies.clear();
        w.graveyards.clear();
        w.placed.clear();
        for (i, u) in units.iter().enumerate() {
            let creature = if u.creature.is_empty() {
                &self.creature
            } else {
                &u.creature
            };
            let level = [u.level, self.creature_level, self.level]
                .into_iter()
                .find(|l| *l != 0)
                .unwrap_or(1);
            // The world's, or the copy made for an earlier unit.
            let Some(c) = w.creature(creature).cloned() else {
                return Err(format!("the world has no creature {creature:?}"));
            };
            if !self.classification.is_empty() && c.classification != self.classification {
                let mut copied = (*c).clone();
                copied.classification = self.classification.clone();
                if let Some(slot) = w.creatures.iter_mut().find(|k| k.id == c.id) {
                    *slot = Arc::new(copied);
                }
            }
            if u.at[0].hypot(u.at[1]) >= self.radius() {
                return Err(format!("a {creature} at {:?} is past the arena's edge", u.at));
            }
            w.placed.push(Placed {
                id: format!("simmob{:02}", i + 1),
                creature: creature.clone(),
                continent: ARENA.into(),
                at: Spot([MIDDLE[0] + u.at[0], 0.0, MIDDLE[2] + u.at[1]]),
                pack: u.pack.clone(),
                yaw: 180.0,
                levels: Some(Levels([level, level])),
                respawn: 1e9,
                wander: Some(0.0),
                spots: u
                    .spots
                    .iter()
                    .map(|(k, s)| (k.clone(), [MIDDLE[0] + s[0], MIDDLE[1] + s[1], MIDDLE[2] + s[2]]))
                    .collect(),
                ..Placed::default()
            });
        }
        Ok((w, units))
    }
}
