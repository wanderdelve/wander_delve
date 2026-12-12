//! Storms for erosion: most of a landscape's wear comes from rare big storms rather than steady
//! weather (Wolman and Miller 1960), and each storm rains on some places and not others. So each
//! step of erosion is a storm of its own strength, mostly weak and now and then several times the
//! average (drawn from an exponential spread, mean 1), raining in patches thousands of feet
//! across that move from storm to storm, over a lasting pattern of wetter and drier country.
//! Rivers carry the rain gathered upstream, rather than plain ground. All of it's fixed by the
//! step's number, so a run comes out the same every time.

use super::noise::{fbm, hash2};

const SEED: i32 = 0x2f31;
/// The strongest a storm is, times the average.
const STRONGEST: f64 = 6.0;
/// A storm's patches of rain, and the lasting wetter and drier country, about this far across.
const PATCH_FT: f64 = 3000.0;
const COUNTRY_FT: f64 = 15_000.0;
/// How unevenly a storm rains, and the country's wet and dry.
const PATCHINESS: f64 = 0.8;
const COUNTRY: f64 = 0.3;
/// The rain's worked out on a grid this coarse and read between.
const RAIN_CELL_FT: f64 = 512.0;

/// How strong storm `step` is, times the average.
pub fn strength(step: u32) -> f64 {
    let u = hash2(step as i32, 7, SEED);
    (-(1.0 - u).ln()).min(STRONGEST)
}

/// One storm's rain over a box of ground.
pub struct Storm {
    pub strength: f64,
    rain: Vec<f64>,
    nx: usize,
    nz: usize,
    x0: f64,
    z0: f64,
}

impl Storm {
    /// Storm `step` over the box from (x0, z0), `width` by `depth` feet.
    pub fn of(step: u32, x0: f64, z0: f64, width: f64, depth: f64) -> Storm {
        let strength = strength(step);
        let nx = (width / RAIN_CELL_FT).ceil() as usize + 2;
        let nz = (depth / RAIN_CELL_FT).ceil() as usize + 2;
        let rain = (0..nx * nz)
            .map(|k| {
                let x = x0 + (k % nx) as f64 * RAIN_CELL_FT;
                let z = z0 + (k / nx) as f64 * RAIN_CELL_FT;
                let patch =
                    (1.0 + PATCHINESS * fbm(x, z, SEED.wrapping_add(step as i32), PATCH_FT, 2)).max(0.1);
                let country = 1.0 + COUNTRY * fbm(x, z, SEED - 1, COUNTRY_FT, 2);
                strength * patch * country
            })
            .collect();
        Storm {
            strength,
            rain,
            nx,
            nz,
            x0,
            z0,
        }
    }

    /// The same rain everywhere, at the average: weather that doesn't vary.
    pub fn even() -> Storm {
        Storm {
            strength: 1.0,
            rain: vec![1.0],
            nx: 1,
            nz: 1,
            x0: 0.0,
            z0: 0.0,
        }
    }

    /// How much rain falls at (x, z), times the average.
    pub fn rain(&self, x: f64, z: f64) -> f64 {
        if self.rain.len() == 1 {
            return self.rain[0];
        }
        let (u, v) = ((x - self.x0) / RAIN_CELL_FT, (z - self.z0) / RAIN_CELL_FT);
        let (i, j) = (
            (u.floor().max(0.0) as usize).min(self.nx - 2),
            (v.floor().max(0.0) as usize).min(self.nz - 2),
        );
        let (fu, fv) = ((u - i as f64).clamp(0.0, 1.0), (v - j as f64).clamp(0.0, 1.0));
        let at = |a: usize, b: usize| self.rain[b * self.nx + a];
        (at(i, j) * (1.0 - fu) + at(i + 1, j) * fu) * (1.0 - fv)
            + (at(i, j + 1) * (1.0 - fu) + at(i + 1, j + 1) * fu) * fv
    }
}
