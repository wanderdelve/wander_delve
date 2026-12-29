//! The cave tools' floor view (#595): caves drawn as only their floors, with the ground left out
//! so they read as a plan from over it, and coloured by who walks there, with red along each lip a
//! character drops off and can't walk back up. The lips are worked out on a thread of their own,
//! again each time the caves change.

use std::sync::{Arc, Mutex};

use wanderdelve_render::ground::caves::CavesAs;
use wanderdelve_render::shapes::Shape;

/// Where lips being found are put once they are, or why they couldn't be.
type Found = Arc<Mutex<Option<Result<Vec<Shape>, String>>>>;

/// What the floor view shows, and the lips found for the caves as they were at a version.
#[derive(Default)]
pub struct CaveFloors {
    pub shown: CavesAs,
    /// The lips drawn, and the caves' version they're for.
    lips: Option<(u64, Vec<Shape>)>,
    /// The caves' version lips are being found for, and where they'll be put, or why they couldn't.
    finding: Option<(u64, Found)>,
    /// Why the lips couldn't be found, for the version asked.
    pub failed: Option<String>,
}

impl CaveFloors {
    /// Whether the floors alone are drawn.
    pub fn floors(&self) -> bool {
        self.shown != CavesAs::Played
    }

    /// Whether lips are being found.
    pub fn finding(&self) -> bool {
        self.finding.is_some()
    }

    /// The lips to draw over the floors, for caves at `version`: those found for it, or for an
    /// earlier one while they're found again, by `find` on a thread of its own. None to draw where
    /// the floors aren't coloured.
    pub fn lips(
        &mut self,
        version: u64,
        find: impl FnOnce() -> Box<dyn FnOnce() -> Result<Vec<Shape>, String> + Send>,
    ) -> Vec<Shape> {
        if self.shown != CavesAs::Walkable {
            return Vec::new();
        }
        if let Some((at, slot)) = &self.finding {
            let done = slot.lock().expect("the lips").take();
            if let Some(done) = done {
                let at = *at;
                self.finding = None;
                match done {
                    Ok(shapes) => {
                        self.lips = Some((at, shapes));
                        self.failed = None;
                    }
                    Err(why) => {
                        self.lips = Some((at, Vec::new()));
                        self.failed = Some(why);
                    }
                }
            }
        }
        let stale = self.lips.as_ref().is_none_or(|(at, _)| *at != version);
        if stale && self.finding.is_none() {
            let slot: Found = Arc::new(Mutex::new(None));
            let work = find();
            let put = slot.clone();
            std::thread::spawn(move || {
                *put.lock().expect("the lips") = Some(work());
            });
            self.finding = Some((version, slot));
        }
        self.lips.as_ref().map(|(_, s)| s.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "cave_floors_tests.rs"]
mod tests;
