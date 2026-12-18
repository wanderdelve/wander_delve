//! Named parts of a frame's work, timed, so the log can say where a slow frame's time went.
//! Mark a part by holding what `part` gives while it runs. A part inside another counts in
//! both, and parts named alike add up. Only the thread that draws the frames is told of.

use std::cell::RefCell;
use std::time::{Duration, Instant};

thread_local! {
    static PARTS: RefCell<Vec<(&'static str, Duration)>> = const { RefCell::new(Vec::new()) };
}

/// A part being timed, until it's dropped.
#[must_use = "the part is timed till this is dropped"]
pub struct Timed {
    name: &'static str,
    started: Instant,
}

/// Times the part `name` till what's given is dropped.
pub fn part(name: &'static str) -> Timed {
    Timed {
        name,
        started: Instant::now(),
    }
}

impl Drop for Timed {
    fn drop(&mut self) {
        let took = self.started.elapsed();
        PARTS.with_borrow_mut(
            |parts| match parts.iter_mut().find(|(name, _)| *name == self.name) {
                Some((_, sum)) => *sum += took,
                None => parts.push((self.name, took)),
            },
        );
    }
}

/// The parts timed on this thread since this was last asked, longest first, and forgets them.
pub fn take() -> Vec<(&'static str, Duration)> {
    let mut parts = PARTS.with_borrow_mut(std::mem::take);
    parts.sort_by_key(|part| std::cmp::Reverse(part.1));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_add_up_by_name_longest_first_and_are_forgotten_once_taken() {
        take();
        for _ in 0..2 {
            let _short = part("short");
        }
        {
            let _long = part("long");
            std::thread::sleep(Duration::from_millis(5));
        }
        let parts = take();
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), ["long", "short"]);
        assert!(parts[0].1 >= Duration::from_millis(5));
        assert!(take().is_empty());
    }
}
