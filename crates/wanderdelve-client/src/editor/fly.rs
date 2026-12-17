//! The editor's camera: where it is, which way it looks and what it's in. The builder carries it
//! along (`builder`), and anything may put it somewhere to look at a thing, which the builder
//! follows.

use glam::Vec3;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::slabs::lids::in_ship;
use wanderdelve_render::{Camera, Within};

/// How near a ship is to keep the water off the camera, in feet.
const SHIP_FT: f64 = 400.0;

/// Where the camera is and which way it looks: heading and tilt in degrees, as `Camera` has them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fly {
    pub at: Vec3,
    pub heading: f32,
    pub tilt: f32,
    /// The builder's gone into the rock on purpose, so the camera's let in it.
    pub through: bool,
}

/// Whether `p` is in a cave's air.
fn in_air(p: Vec3, terrain: &Terrain) -> bool {
    let [x, y, z] = p.to_array().map(f64::from);
    let spans = terrain.cave_air(x, z);
    spans.iter().any(|s| s[0] <= y && y <= s[1])
}

/// How far `p` is over the ground, where there's any.
fn above(p: Vec3, terrain: &Terrain) -> Option<f64> {
    let ground = terrain.standing_height(f64::from(p.x), f64::from(p.z))?;
    Some(f64::from(p.y) - ground)
}

impl Fly {
    /// Over the middle of `bounds` (west, north, east, south, feet), high enough to see much of
    /// it, looking north-ish and down.
    pub fn over(bounds: [f64; 4], ground: Option<f64>) -> Fly {
        let [west, north, east, south] = bounds.map(|b| b as f32);
        let (x, z) = ((west + east) / 2.0, (north + south) / 2.0);
        let y = ground.unwrap_or(0.0) as f32 + 800.0;
        Fly::at(Vec3::new(x, y, z), 0.0, -35.0)
    }

    /// At `at`, looking along `heading` and `tilt`.
    pub fn at(at: Vec3, heading: f32, tilt: f32) -> Fly {
        Fly {
            at,
            heading,
            tilt,
            through: false,
        }
    }

    /// Whether it's in the rock under the ground, gone into on purpose.
    pub fn in_rock(&self, terrain: &Terrain) -> bool {
        self.through && above(self.at, terrain).is_some_and(|up| up < 0.0) && !in_air(self.at, terrain)
    }

    /// What it's in, over `terrain`. Ground raised over it doesn't count as rock.
    pub fn within(&self, terrain: &Terrain) -> Within {
        if self.in_rock(terrain) {
            return Within::Rock;
        }
        let [x, y, z] = self.at.to_array().map(f64::from);
        let wet = terrain.water_at(x, z).is_some_and(|level| y < level);
        if !wet || above(self.at, terrain).is_some_and(|up| up < 0.0) {
            return Within::Air;
        }
        let water = |x: f64, z: f64| terrain.water_at(x, z);
        let aboard = terrain.structures().iter().any(|(placed, plan)| {
            (placed.at[0] - x).hypot(placed.at[2] - z) < SHIP_FT && in_ship(placed, plan, &water, x, z)
        });
        if aboard { Within::Air } else { Within::Water }
    }

    /// Whether it's in a cave, under the ground.
    pub fn in_cave(&self, terrain: &Terrain) -> bool {
        above(self.at, terrain).is_some_and(|up| up < 0.0) && in_air(self.at, terrain)
    }

    /// Looks at `target` from `distance` feet off, keeping the way it heads, and looking down
    /// if it was looking near level or up.
    pub fn look_at(&mut self, target: Vec3, distance: f32) {
        if self.tilt > -15.0 {
            self.tilt = -35.0;
        }
        self.at = target - self.camera(1.0).forward() * distance;
    }

    /// The camera, for a picture `aspect` wide over high.
    pub fn camera(&self, aspect: f32) -> Camera {
        Camera {
            at: self.at,
            heading: self.heading,
            tilt: self.tilt,
            fov: 60.0,
            aspect,
        }
    }
}
