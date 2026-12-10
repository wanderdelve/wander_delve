//! A placed copy's own numbers: picked by where it stands, so they never change from one time it's
//! read or drawn to the next and nothing is stored. Each use salts it differently, so a copy's
//! size doesn't follow its colour.

/// A number from 0 to 1 for a copy standing at (x, z), different for each `salt`: where it stands
/// to a quarter foot, hashed, as the old client's `render/objectMeshes.js` copyTint rolls it.
pub fn own_roll(x: f64, z: f64, salt: u32) -> f64 {
    // JavaScript's Math.round(v * 4) | 0.
    let quarter = |v: f64| (v * 4.0 + 0.5).floor() as i64 as i32;
    let mut h =
        (quarter(x).wrapping_mul(0x2f6b4a83) ^ quarter(z).wrapping_mul(0x5bd1e995u32 as i32)) as u32 ^ salt;
    h = (h ^ (h >> 16)).wrapping_mul(0x45d9f3b);
    h = (h ^ (h >> 13)).wrapping_mul(0x45d9f3b);
    f64::from(h ^ (h >> 16)) / 4294967296.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copys_rolls_are_steady_spread_and_differ_by_salt() {
        assert_eq!(own_roll(12.3, -45.6, 1), own_roll(12.3, -45.6, 1));
        assert_ne!(own_roll(12.3, -45.6, 1), own_roll(12.3, -45.6, 2));
        let rolls: Vec<f64> = (0..1000)
            .map(|i| own_roll(f64::from(i) * 3.7, f64::from(i % 31), 7))
            .collect();
        assert!(rolls.iter().all(|r| (0.0..1.0).contains(r)));
        let mean = rolls.iter().sum::<f64>() / rolls.len() as f64;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
    }
}
