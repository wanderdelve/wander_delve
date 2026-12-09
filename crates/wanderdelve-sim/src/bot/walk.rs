//! Walking somewhere by the server's way (findPath): the bot asks for the way, runs straight at
//! the place till it hears, then runs from place to place on it. It asks again when it's knocked
//! off the way or the place moves far enough, as mobs do, but only so often, since the server
//! answers only so many.

use wanderdelve_protocol::messages::{ClientMessage, FindPathFromClient, PathFromServer};

use super::controls::{Controls, Goal};

/// The least time between asks, in seconds.
const ASK_EVERY: f64 = 1.0;
/// How long it waits to ask again for a place there's no way to, unless it moves.
const NO_WAY_WAIT: f64 = 5.0;
/// How far the place moves before it asks again (the server's REPATH_FT).
const REPATH_FT: f64 = 8.0;

/// Where the bot's walking to by the server's way, and what it knows of the way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Walk {
    /// Where it's going now, where it last asked the way to, and how far short it stops.
    pub to: [f64; 3],
    pub asked: [f64; 3],
    pub short: f64,
    /// What's left of the way, empty till it hears or when there's none.
    pub places: Vec<[f64; 3]>,
    /// It heard there's no way there.
    pub no_way: bool,
    /// Knocked or stopped off the way.
    pub lost: bool,
}

impl Controls {
    /// Walks to continent feet `to`, stopping within stop_within feet, by the way the server
    /// finds. Call it again as the place moves: it asks again when it moves REPATH_FT or more.
    pub fn walk_to(&mut self, to: [f64; 3], stop_within: f64) {
        let now = self.now;
        let asked_at = self.asked_at;
        let w = self.walk.get_or_insert_with(|| Walk {
            lost: true,
            ..Walk::default()
        });
        (w.to, w.short) = (to, stop_within);
        let moved = horizontal(w.asked, to) > REPATH_FT;
        let wait = if w.no_way && !moved {
            NO_WAY_WAIT
        } else {
            ASK_EVERY
        };
        let ask = (moved || w.lost || w.no_way) && now - asked_at >= wait;
        if ask {
            (w.asked, w.no_way, w.lost) = (to, false, false);
            w.places.clear();
            self.actions.push(ClientMessage::FindPath(FindPathFromClient {
                spot: to,
                short: stop_within,
                ..FindPathFromClient::default()
            }));
            self.asked_at = now;
        }
        self.goal = self.walk_goal();
    }

    /// Takes the server's answer to an ask for the way, if it's to where the bot last asked.
    pub fn path(&mut self, m: &PathFromServer) {
        let Some(w) = &mut self.walk else { return };
        if m.spot != w.asked {
            return;
        }
        w.places = m.places.clone();
        w.no_way = w.places.is_empty();
        self.goal = self.walk_goal();
    }

    /// The next place on the way, or the place itself till it hears or when there's none. The
    /// last place on the way is where the place is now, as it moves less than REPATH_FT.
    fn walk_goal(&self) -> Option<Goal> {
        let w = self.walk.as_ref()?;
        if w.places.len() > 1 {
            let next = w.places[0];
            return Some(Goal {
                x: next[0],
                z: next[2],
                stop_within: 0.0,
                y: Some(next[1]),
            });
        }
        Some(Goal {
            x: w.to[0],
            z: w.to[2],
            stop_within: w.short,
            y: Some(w.to[1]),
        })
    }

    /// Moves on to the next place on the way when it's at one, saying whether there is one.
    pub(super) fn on_the_way(&mut self) -> bool {
        match &mut self.walk {
            Some(w) if w.places.len() > 1 => {
                w.places.remove(0);
                self.goal = self.walk_goal();
                true
            }
            _ => false,
        }
    }

    /// Marks the way lost, so the next walk_to asks again.
    pub(super) fn off_the_way(&mut self) {
        if let Some(w) = &mut self.walk {
            w.lost = true;
        }
    }
}

pub(crate) fn horizontal(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
