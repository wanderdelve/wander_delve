//! Homes (game/home.go): an innkeeper can make its place a character's home, and the homeward
//! ability takes the character there, or where it first came into the world without one.

use wanderdelve_protocol::messages::{HomeFromServer, ServerMessage};
use wanderdelve_world::creatures::Placed;
use wanderdelve_world::{PLACE_SPREAD_FT, SPAWN_SPREAD_FT};

use super::Game;

/// What a player hears going home in a world with no spawn point and no home.
pub const NO_SPAWN_TEXT: &str = "This world has no spawn point.";

impl Game {
    /// The innkeeper with this placed id, if the world still has it.
    fn innkeeper(&self, id: &str) -> Option<&Placed> {
        self.world
            .placed
            .iter()
            .find(|p| !id.is_empty() && p.id == id && p.innkeeper)
    }

    /// A player's home: its innkeeper's id, continent and where it stands, or all empty when it
    /// has none or the world no longer has it.
    fn home_of(&self, id: i64) -> HomeFromServer {
        let home = self.player(id).map(|p| p.home.clone()).unwrap_or_default();
        let Some(inn) = self.innkeeper(&home) else {
            return HomeFromServer::default();
        };
        HomeFromServer {
            home: inn.id.clone(),
            continent: inn.continent.clone(),
            at: self.standing(&inn.continent, inn.at.0[0], inn.at.0[2]),
        }
    }

    /// Tells a player entering where its home is, if it has one.
    pub(super) fn greet_home(&mut self, id: i64) {
        let home = self.player(id).map(|p| p.home.clone()).unwrap_or_default();
        if self.innkeeper(&home).is_some() {
            let m = self.home_of(id);
            self.send(id, &ServerMessage::Home(m));
        }
    }

    /// Does what the layer was asked meanwhile: homes made and players sent home.
    pub(super) fn settle_homes(&mut self) {
        for (id, placed) in std::mem::take(&mut self.combat.state.homes.made) {
            self.make_home(id, &placed);
        }
        for id in std::mem::take(&mut self.combat.state.homes.going) {
            self.go_home(id);
        }
    }

    /// Makes the innkeeper placed as `placed` a player's home.
    pub(super) fn make_home(&mut self, id: i64, placed: &str) {
        if self.innkeeper(placed).is_none() {
            return self.answer(id, "error", "They can't give you a home.");
        }
        if let Some(mut p) = self.player_mut(id) {
            p.home = placed.into();
        }
        let m = self.home_of(id);
        self.send(id, &ServerMessage::Home(m));
        self.answer(id, "reply", "Welcome home.");
        if let Some(saver) = self.saver() {
            saver.save_home(id, placed.into());
        }
    }

    /// Where player `id` goes home to: its home innkeeper, or its origin's arrival when it has none
    /// or the world no longer has it, as a continent, x and z, how far round it arrivals spread,
    /// and whether it's the home. None with neither, or no such player.
    pub(super) fn home_or_spawn(&self, id: i64) -> Option<(String, f64, f64, f64, bool)> {
        let p = self.player(id)?;
        match (self.innkeeper(&p.home), &p.spawn) {
            (Some(inn), _) => Some((
                inn.continent.clone(),
                inn.at.0[0],
                inn.at.0[2],
                PLACE_SPREAD_FT,
                true,
            )),
            (None, Some((continent, at))) => Some((continent.clone(), at[0], at[1], SPAWN_SPREAD_FT, false)),
            (None, None) => None,
        }
    }

    /// Takes a player to its home innkeeper, or its origin's arrival when it has none or the world
    /// no longer has it. With neither, it stays put and is told.
    pub(super) fn go_home(&mut self, id: i64) {
        if self.player(id).is_none() {
            return;
        }
        let Some((continent, x, z, within, home)) = self.home_or_spawn(id) else {
            return self.answer(id, "status", NO_SPAWN_TEXT);
        };
        let name = match home {
            true => "your home",
            false => "where you first came into the world",
        };
        let at = self.arriving(&continent, x, z, within);
        self.combat.teleport(id, &continent, at);
        self.answer(id, "status", &format!("You're back at {name}."));
    }
}
