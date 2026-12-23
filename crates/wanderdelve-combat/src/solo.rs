//! The solo buffs. In a copy of a dungeon for one, a player holds the two builtin buffs that stand
//! in for the roles its specialization hasn't, and none of them anywhere else. They're kept in step
//! every tick, so a change of specialization swaps them, and coming back to life puts them back.

use std::sync::Arc;

use wanderdelve_rules::combat::{SOLO_IDS, solo_buffs};

use crate::combat::Combat;
use crate::state::CombatState;
use crate::time::Time;
use crate::{Held, StatusKey};

impl<S: CombatState> Combat<S> {
    /// Gives a player the solo buffs it should have now, and takes away those it shouldn't.
    pub fn show_solo(&mut self, id: i64, now: Time) {
        let Some((class, specialization)) = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| Some((f.class.clone()?, f.build.specialization.clone())))
        else {
            return;
        };
        let wanted: Vec<&str> = if self.state.solo(id) && !self.fallen(id) {
            solo_buffs(class.role_of(&specialization)).to_vec()
        } else {
            Vec::new()
        };
        for buff in SOLO_IDS {
            let key = StatusKey::new(buff, id);
            let held = self.units.get(&id).is_some_and(|u| u.statuses.contains_key(&key));
            let want = wanted.contains(&buff);
            if want && !held {
                let Some(s) = class.status(buff) else {
                    continue;
                };
                let h = Held::new(Arc::new(s.clone()), &class.id, Some(class.clone()), now);
                self.add_status(id, key, h, now);
            } else if !want && held {
                self.take_off(id, &key);
            }
        }
    }
}
