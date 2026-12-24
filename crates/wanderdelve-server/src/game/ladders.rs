//! Ladders: the game reads where each placed one is, tells players on its continent, and climbs
//! one a player uses from near either end to the ground by its other end.

use std::collections::BTreeMap;

use wanderdelve_combat::Climb;
use wanderdelve_nav::{distance, ladder_landing};
use wanderdelve_protocol::messages::{LadderSpot, LaddersFromServer, ServerMessage};

use super::Game;

/// How near a ladder's foot's or top's middle a player has to be to climb it, feet.
pub const LADDER_REACH_FT: f64 = 8.0;

impl Game {
    /// Reads the ladders placed in each place.
    pub(super) fn read_ladders(&mut self) {
        let mut all = BTreeMap::new();
        for (key, g) in self.grounds().iter() {
            match g.ladders() {
                Ok(list) if !list.is_empty() => {
                    all.insert(key.clone(), list);
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("worlds: skipping {key}'s ladders: {e}"),
            }
        }
        self.combat.state.ladders = all;
    }

    /// Tells a player entering, in a world with ladders, where those in its place are.
    pub(super) fn greet_ladders(&mut self, id: i64) {
        let Some(continent) = self.player(id).map(|p| p.continent.clone()) else {
            return;
        };
        let all = &self.combat.state.ladders;
        if all.is_empty() {
            return;
        }
        let ladders = all.get(&continent).into_iter().flatten();
        let m = LaddersFromServer {
            ladders: ladders
                .map(|l| LadderSpot {
                    key: l.key.clone(),
                    foot: l.foot,
                    top: l.top,
                    yaw: l.facing,
                })
                .collect(),
        };
        self.send(id, &ServerMessage::Ladders(m));
    }

    /// Starts a player up or down ladder `key`, from the end it's nearer, if there's somewhere to
    /// stand by the other.
    pub(super) fn use_ladder(&mut self, id: i64, key: &str) {
        let Some((continent, at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let state = &self.combat.state;
        let found = state
            .ladders
            .get(&continent)
            .and_then(|all| all.iter().find(|l| l.key == key));
        let Some(l) = found.cloned() else {
            self.answer(id, "error", "You can't use that.");
            return;
        };
        let (from_foot, from_top) = (distance(at, l.foot), distance(at, l.top));
        if from_foot.min(from_top) > LADDER_REACH_FT {
            self.answer(id, "error", "You're too far away to climb that.");
            return;
        }
        let up = from_foot <= from_top;
        let ground = self.combat.state.grounds.get(&continent).cloned();
        let Some(to) = ground.and_then(|g| ladder_landing(g.as_ref(), &l, up)) else {
            self.answer(id, "error", "There's nowhere to stand at its other end.");
            return;
        };
        let end = if up { l.top } else { l.foot };
        let yaw = (to[0] - end[0]).atan2(to[2] - end[2]);
        self.combat.start_climb(id, key, Climb { to, yaw, up });
    }
}
