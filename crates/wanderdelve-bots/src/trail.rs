//! Following a leader along the way it walked, as a group does: the bot keeps the leader's
//! trail, a crumb every few feet, and keeps its own spot on it, `behind` feet back from the
//! leader and `side` feet off to one side. It walks the trail itself, so it goes round the
//! corners the leader went round, and asks the server the way back to it when it's knocked or
//! led off it. With the trail too short, or the leader just arrived from afar, it walks to
//! within `behind` of the leader.

use std::collections::VecDeque;

use super::controls::Controls;
use super::state::{State, distance};

/// How far apart the crumbs are, and how much trail it keeps, in feet.
const CRUMB_FT: f64 = 2.0;
const KEPT_FT: f64 = 200.0;
/// A leader that moves this far at once has gone somewhere new, and its trail starts again.
const JUMP_FT: f64 = 40.0;
/// How near its spot counts as there, how far off the trail it walks by the server's way, and
/// how far ahead on the trail it heads for, in feet.
const THERE_FT: f64 = 1.5;
const OFF_TRAIL_FT: f64 = 6.0;
const AHEAD_FT: f64 = 4.0;

pub struct Trail {
    /// The leader's name.
    pub target: String,
    /// The furthest off it notices its leader, in feet.
    pub notice: f64,
    pub behind: f64,
    pub side: f64,
    /// Where the leader's been, oldest first.
    crumbs: VecDeque<[f64; 3]>,
}

impl Trail {
    pub fn new(target: String, notice: f64, behind: f64, side: f64) -> Trail {
        Trail {
            target,
            notice,
            behind,
            side,
            crumbs: VecDeque::new(),
        }
    }

    /// Follows the leader a tick.
    pub fn tick(&mut self, s: &State, c: &mut Controls) {
        let Some(leader) = s.named(&self.target).map(|t| t.at) else {
            c.stop();
            return;
        };
        if distance(c.at, leader) > self.notice {
            c.stop();
            return;
        }
        self.drop_crumb(leader);
        let Some((older, spot)) = self.spot() else {
            if distance(c.at, leader) > self.behind + THERE_FT {
                c.walk_to(leader, self.behind);
            } else {
                c.stop();
            }
            return;
        };
        if distance(c.at, spot) <= THERE_FT {
            c.stop();
            return;
        }
        let (near, off) = self.nearest(c.at);
        if off > OFF_TRAIL_FT {
            c.walk_to(self.crumbs[near], 1.0);
            return;
        }
        if near > older {
            // Ahead of its spot, nearer the leader: it waits for the leader to go on.
            c.stop();
            return;
        }
        // On along the trail, as far as its spot.
        let ahead = (near..=older)
            .map(|i| self.crumbs[i])
            .find(|p| distance(c.at, *p) >= AHEAD_FT)
            .unwrap_or(spot);
        let to = if near == older { spot } else { ahead };
        c.move_toward(to[0], to[2], 0.5, None);
    }

    /// Adds where the leader is to its trail, when it's moved on far enough, and starts the trail
    /// again when it's jumped somewhere new.
    fn drop_crumb(&mut self, leader: [f64; 3]) {
        match self.crumbs.back() {
            Some(last) if distance(*last, leader) > JUMP_FT => {
                self.crumbs.clear();
                self.crumbs.push_back(leader);
            }
            Some(last) if distance(*last, leader) < CRUMB_FT => {}
            _ => self.crumbs.push_back(leader),
        }
        while self.crumbs.len() as f64 * CRUMB_FT > KEPT_FT {
            self.crumbs.pop_front();
        }
    }

    /// Its spot: `behind` feet back along the trail from its newest crumb, and `side` feet to its
    /// side, with the index of the crumb before it. None while the trail's shorter than that.
    fn spot(&self) -> Option<(usize, [f64; 3])> {
        let mut left = self.behind;
        for i in (1..self.crumbs.len()).rev() {
            let (newer, older) = (self.crumbs[i], self.crumbs[i - 1]);
            let gap = distance(newer, older);
            if gap <= 0.0 {
                continue;
            }
            if left <= gap {
                let t = left / gap;
                let on = [
                    newer[0] + (older[0] - newer[0]) * t,
                    newer[1] + (older[1] - newer[1]) * t,
                    newer[2] + (older[2] - newer[2]) * t,
                ];
                let (dx, dz) = ((newer[0] - older[0]) / gap, (newer[2] - older[2]) / gap);
                return Some((i - 1, [on[0] + dz * self.side, on[1], on[2] - dx * self.side]));
            }
            left -= gap;
        }
        None
    }

    /// The crumb nearest `at`, the newest of any as near, and how far it is.
    fn nearest(&self, at: [f64; 3]) -> (usize, f64) {
        let mut best = (0, f64::INFINITY);
        for (i, p) in self.crumbs.iter().enumerate() {
            let d = distance(at, *p);
            if d <= best.1 {
                best = (i, d);
            }
        }
        best
    }
}
