//! Seeded value noise over the ground, by feet, from 32-bit integer hashing alone, as the old
//! browser editor's `world/noise.js` makes it, so erosion, rock and biomes come out as they did
//! there.

/// A number from 0 to 1 for integer lattice point (ix, iz), fixed by `seed`.
pub fn hash2(ix: i32, iz: i32, seed: i32) -> f64 {
    let mut h = ix.wrapping_mul(0x27d4_eb2d) ^ iz.wrapping_mul(0x1656_67b1) ^ seed;
    h = (h ^ ((h as u32) >> 15) as i32).wrapping_mul(0x85eb_ca6b_u32 as i32);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(0xc2b2_ae35_u32 as i32);
    h ^= ((h as u32) >> 16) as i32;
    f64::from(h as u32) / 4_294_967_296.0
}

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Smooth noise from -1 to 1, its features about one unit apart.
pub fn value_noise(x: f64, z: f64, seed: i32) -> f64 {
    let (ix, iz) = (x.floor(), z.floor());
    let (u, v) = (fade(x - ix), fade(z - iz));
    let (ix, iz) = (ix as i32, iz as i32);
    let a = hash2(ix, iz, seed);
    let b = hash2(ix.wrapping_add(1), iz, seed);
    let c = hash2(ix, iz.wrapping_add(1), seed);
    let d = hash2(ix.wrapping_add(1), iz.wrapping_add(1), seed);
    (a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v) * 2.0 - 1.0
}

/// Fractal noise, about -1 to 1: `octaves` of value noise, the first `wavelength` feet across and
/// each after half the one before.
pub fn fbm(x: f64, z: f64, seed: i32, wavelength: f64, octaves: u32) -> f64 {
    let (mut sum, mut amp, mut norm, mut scale) = (0.0, 1.0, 0.0, 1.0 / wavelength);
    for o in 0..octaves {
        let seed = seed.wrapping_add((o as i32).wrapping_mul(0x9e37_79b9_u32 as i32));
        sum += value_noise(x * scale, z * scale, seed) * amp;
        norm += amp;
        amp *= 0.5;
        scale *= 2.0;
    }
    sum / norm
}

/// A seeded run of numbers from 0 to 1, as `mulberry32` makes them.
pub struct Mulberry(u32);

impl Mulberry {
    pub fn new(seed: u32) -> Mulberry {
        Mulberry(seed)
    }

    pub fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}
