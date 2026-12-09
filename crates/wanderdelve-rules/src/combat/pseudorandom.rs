//! A pseudo-random chance: the nth try since the last time it came comes with chance
//! min(1, step * n), so it never goes long without, nor comes often in a row, and averages its
//! stated rate. The step is the one whose average comes to that rate, found by bisection, as the
//! standard pseudo-random distribution has it.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Steps found so far, by the bits of their rate.
static STEPS: LazyLock<Mutex<HashMap<u64, f64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The step a pseudo-random chance of this rate grows by each try.
pub fn pseudo_random_step(rate: f64) -> f64 {
    if rate <= 0.0 || rate >= 1.0 {
        return rate.max(0.0);
    }
    if let Some(&step) = STEPS.lock().expect("steps").get(&rate.to_bits()) {
        return step;
    }
    let (mut low, mut high) = (0.0, rate);
    for _ in 0..60 {
        let mid = (low + high) / 2.0;
        if pseudo_random_rate(mid) > rate {
            high = mid;
        } else {
            low = mid;
        }
    }
    let step = (low + high) / 2.0;
    STEPS.lock().expect("steps").insert(rate.to_bits(), step);
    step
}

/// How often a pseudo-random chance with this step comes, on average: one over the tries it
/// takes.
pub fn pseudo_random_rate(step: f64) -> f64 {
    if step <= 0.0 {
        return 0.0;
    }
    // the average tries, and the chance it hasn't come before the nth
    let (mut tries, mut not_yet) = (0.0, 1.0);
    let mut n = 1;
    while not_yet > 0.0 {
        let p = (step * n as f64).min(1.0);
        tries += n as f64 * not_yet * p;
        not_yet *= 1.0 - p;
        n += 1;
    }
    1.0 / tries
}

#[cfg(test)]
mod tests {
    use super::super::Pcg;
    use super::*;

    #[test]
    fn a_pseudo_random_chance_averages_its_rate() {
        for rate in [0.05, 0.1667, 0.2, 0.5, 0.9] {
            let step = pseudo_random_step(rate);
            assert!(step > 0.0 && step < rate, "rate {rate}: step {step}");
            let got = pseudo_random_rate(step);
            assert!((got - rate).abs() <= 1e-9, "rate {rate}: comes at {got}");
            let mut r = Pcg::new(1, 2);
            let (mut came, mut misses, mut longest) = (0, 0, 0);
            for _ in 0..200000 {
                if r.float64() < step * (misses + 1) as f64 {
                    came += 1;
                    misses = 0;
                } else {
                    misses += 1;
                    longest = longest.max(misses);
                }
            }
            let got = came as f64 / 200000.0;
            assert!((got - rate).abs() <= 0.005, "rate {rate}: came {got} of the time");
            let limit = (1.0 / step).ceil() as i64;
            assert!(
                longest < limit,
                "rate {rate}: missed {longest} running, past {limit}"
            );
        }
        assert!(
            pseudo_random_step(0.2) == pseudo_random_step(0.2)
                && pseudo_random_step(1.0) == 1.0
                && pseudo_random_step(0.0) == 0.0
                && pseudo_random_rate(0.0) == 0.0,
            "ends"
        );
    }
}
