//! Walk-to, for checking the server's ways by hand (`findPath` in the protocol). With it on, a
//! click on the ground asks the server the way there, and you're run along it place by place.
//! Any move of your own stops it. A port of the old client's `play/walkTo.js`.

use wanderdelve_protocol::messages::{ClientMessage, FindPathFromClient, PathFromServer};

use crate::walker::{WalkGround, Walker, ground_under};

/// How near a place on the way counts as there, feet.
pub const ARRIVE_FT: f64 = 1.5;
/// How far a click reaches across the ground, feet, and how finely it looks along the way.
const PICK_FT: f64 = 1500.0;
const PICK_STEP_FT: f64 = 2.0;

/// The ground a ray from `from` going `way` (a unit vector) first meets, within `PICK_FT`.
pub fn ground_hit(ground: &dyn WalkGround, from: [f64; 3], way: [f64; 3]) -> Option<[f64; 3]> {
    let at = |t: f64| [from[0] + way[0] * t, from[1] + way[1] * t, from[2] + way[2] * t];
    // Under the surface below where the ray last was: through the ground.
    let under = |t: f64, above: f64| {
        let p = at(t);
        let s = ground.sample(p[0], p[2])?;
        ground_under(&s, above).map(|h| p[1] <= h)
    };
    let mut t = 0.0;
    while t < PICK_FT {
        let next = t + PICK_STEP_FT;
        let above = at(t)[1];
        if under(next, above)? {
            let (mut lo, mut hi) = (t, next);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if under(mid, above)? { hi = mid } else { lo = mid }
            }
            let p = at(hi);
            let s = ground.sample(p[0], p[2])?;
            return ground_under(&s, above).map(|h| [p[0], h, p[2]]);
        }
        t = next;
    }
    None
}

/// Walk-to, on or off, with the way it's running you along.
#[derive(Debug, Clone, Default)]
pub struct WalkTo {
    pub on: bool,
    /// Where it last asked the way to.
    asked: Option<[f64; 3]>,
    /// What's left of the way.
    pub places: Vec<[f64; 3]>,
    /// It's running you along the way.
    running: bool,
    /// Why there was no way, last asked.
    pub why: Option<String>,
}

impl WalkTo {
    /// Turns it on or off, as Options' Walk to a click says.
    pub fn set(&mut self, on: bool, walker: &mut Walker) {
        if on != self.on {
            self.toggle(walker);
        }
    }

    pub fn toggle(&mut self, walker: &mut Walker) {
        self.on = !self.on;
        if !self.on {
            self.stop(walker);
        }
    }

    /// A click on `spot` while it's on: asks the way there.
    pub fn ask(&mut self, spot: [f64; 3]) -> Option<ClientMessage> {
        if !self.on {
            return None;
        }
        self.asked = Some(spot);
        Some(ClientMessage::FindPath(FindPathFromClient {
            spot,
            ..Default::default()
        }))
    }

    /// The server's answer: the way to where it last asked, or none and why.
    pub fn heard(&mut self, path: &PathFromServer, walker: &mut Walker) {
        if self.asked != Some(path.spot) {
            return;
        }
        self.asked = None;
        self.stop(walker);
        if path.places.is_empty() {
            let why = if path.why.is_empty() {
                "the server didn't say why"
            } else {
                &path.why
            };
            self.why = Some(format!("No way there: {why}."));
            return;
        }
        self.why = None;
        self.places = path.places.clone();
    }

    /// Each frame: steers you at the next place on the way, and says whether you've reached a
    /// corner, which the server should hear of at once. It stops at the end, or when `yours`, you
    /// moved yourself.
    pub fn frame(&mut self, walker: &mut Walker, yours: bool) -> bool {
        if self.places.is_empty() {
            return false;
        }
        if walker.trip.is_some() || walker.dead || (self.running && (!walker.autorun || yours)) {
            self.stop(walker);
            return false;
        }
        let gap = |p: &[f64; 3]| (p[0] - walker.at[0]).hypot(p[2] - walker.at[2]);
        let mut cornered = false;
        while gap(&self.places[0]) <= ARRIVE_FT {
            self.places.remove(0);
            cornered = true;
            if self.places.is_empty() {
                self.stop(walker);
                return true;
            }
        }
        let [x, _, z] = self.places[0];
        walker.yaw = (x - walker.at[0]).atan2(z - walker.at[2]);
        walker.autorun = true;
        self.running = true;
        cornered
    }

    pub fn stop(&mut self, walker: &mut Walker) {
        if self.running {
            walker.autorun = false;
        }
        self.running = false;
        self.places.clear();
    }
}
