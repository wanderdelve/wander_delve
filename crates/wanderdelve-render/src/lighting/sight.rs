//! Which of the near lights' glows the camera can see, kept up as it moves. The lights are only
//! worked out again every LOOK_EVERY_FT (`gpu`); between those, a thread of its own looks along a
//! line to each near light as the camera goes, past the slabs and structures found with them.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use wanderdelve_ground::Slab;

use super::records::{Blocker, LitStructure, line_clear};
use super::window::Halo;
use crate::ground::loader::Shared;
use crate::ground::tiles::TileSource;

/// How far the camera moves before it looks again, in feet.
const GLANCE_FT: f64 = 1.0;

/// The near lights, by their glows' places in their list, and what could hide them.
#[derive(Default)]
pub struct Sight {
    pub lights: Vec<(usize, [f64; 3])>,
    pub slabs: Vec<Slab>,
    pub structures: Vec<LitStructure>,
}

impl std::fmt::Debug for Sight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sight of {} lights", self.lights.len())
    }
}

impl Sight {
    /// Whether each of its lights is seen from `eye`, past slabs, structures and the ground.
    pub fn seen(&self, source: &dyn TileSource, eye: [f64; 3]) -> Vec<bool> {
        let blockers: Vec<&dyn Blocker> = self
            .slabs
            .iter()
            .map(|s| s as &dyn Blocker)
            .chain(self.structures.iter().map(|s| s as &dyn Blocker))
            .collect();
        let height_at = |x: f64, z: f64| source.ground_height(x, z);
        self.lights
            .iter()
            .map(|(_, at)| line_clear(*at, eye, &blockers, &height_at))
            .collect()
    }

    /// Puts what `seen` found on its lights' glows.
    pub fn mark(&self, seen: &[bool], halos: &mut [Halo]) {
        for ((k, _), seen) in self.lights.iter().zip(seen) {
            if let Some(h) = halos.get_mut(*k) {
                h.seen = *seen;
            }
        }
    }
}

/// The thread that looks, for one source.
pub struct Glances {
    ask: Sender<(Arc<Sight>, [f64; 3])>,
    done: Receiver<(Arc<Sight>, Vec<bool>)>,
    /// What it last looked at, and where from.
    last: Option<(Arc<Sight>, [f64; 3])>,
    waiting: bool,
}

impl Glances {
    pub fn new(source: Shared) -> Glances {
        let (ask, asked) = channel::<(Arc<Sight>, [f64; 3])>();
        let (send, done) = channel();
        std::thread::Builder::new()
            .name("glows".into())
            .spawn(move || {
                while let Ok((sight, eye)) = asked.recv() {
                    let seen = sight.seen(source.as_ref(), eye);
                    if send.send((sight, seen)).is_err() {
                        return;
                    }
                }
            })
            .expect("the glows' thread starts");
        Glances {
            ask,
            done,
            last: None,
            waiting: false,
        }
    }

    /// Marks `halos`, whose near ones are `sight`'s, with what's been seen since, and looks again
    /// from `eye` if the camera's moved.
    pub fn follow(&mut self, sight: &Arc<Sight>, eye: [f64; 3], halos: &mut [Halo]) {
        match self.done.try_recv() {
            Ok((of, seen)) => {
                self.waiting = false;
                // Not for lights since worked out again.
                if Arc::ptr_eq(&of, sight) {
                    sight.mark(&seen, halos);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.waiting = false,
        }
        let still = self.last.as_ref().is_some_and(|(of, from)| {
            let moved: f64 = (0..3).map(|k| (from[k] - eye[k]).powi(2)).sum();
            Arc::ptr_eq(of, sight) && moved < GLANCE_FT * GLANCE_FT
        });
        if self.waiting || still || sight.lights.is_empty() {
            return;
        }
        self.last = Some((sight.clone(), eye));
        self.waiting = self.ask.send((sight.clone(), eye)).is_ok();
    }

    /// Whether it's looking now.
    pub fn busy(&self) -> bool {
        self.waiting
    }
}
