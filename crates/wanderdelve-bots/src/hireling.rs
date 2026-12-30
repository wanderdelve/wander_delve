//! A hireling: a character the game plays for a party, directed by the game. While its party
//! isn't fighting, it follows its leader along its way (trail.rs) and starts nothing. Once its party is, it fights by its
//! role (roles.rs) and its rotation, fighting only the target the game gives it, or nothing when
//! it gives none. Fighting or following, it keeps out of harm.

use super::controls::Controls;
use super::fight::Fight;
use super::state::State;
use super::strategies::Strategy;
use super::trail::Trail;

pub struct Hireling {
    pub fight: Fight,
    pub follow: Trail,
    /// Whether its party is fighting, as the game says.
    pub engaged: bool,
    /// What it's to fight, by id, as the game says.
    pub target: Option<i64>,
}

impl Hireling {
    pub fn new(fight: Fight, follow: Trail) -> Hireling {
        Hireling {
            fight,
            follow,
            engaged: false,
            target: None,
        }
    }
}

impl Strategy for Hireling {
    fn tick(&mut self, s: &mut State, c: &mut Controls, now: f64) {
        self.fight.only = Some(self.target.into_iter().collect());
        if !self.engaged && self.fight.dodging(s, c, now) {
            return;
        }
        if self.engaged {
            self.fight.tick(s, c, now);
        } else {
            if s.attacking != 0 {
                c.attack(0);
            }
            self.follow.tick(s, c);
        }
    }

    fn fight(&mut self) -> Option<&mut Fight> {
        Some(&mut self.fight)
    }

    fn hireling(&mut self) -> Option<&mut Hireling> {
        Some(self)
    }
}
