//! Fishing (game/fishing.go): using a profession's gathering tool, such as a fishing pole, from
//! your bags casts a line into the water ahead of you, if that profession gathers from water.
//! After a wait something bites, and you reel it in while it's biting, or it gets away. What you
//! catch comes from the profession's catches that fit the water's type, its biome, the zone's
//! level and any pool there. Items such as lures boost a profession's skill for a while.

use wanderdelve_protocol::messages::{FishingFromServer, ServerMessage};
use wanderdelve_rules::items::{Entry, Item};
use wanderdelve_world::gathering::pool_at;
use wanderdelve_world::professions::{Catch, Profession, water_skill};

use crate::combat::Combat;
use crate::professions::{Line, duration_words};
use crate::state::CombatState;
use crate::time::{Time, seconds};

/// The nearest a line lands ahead of you, and the farthest, and how finely it looks for water.
pub const CAST_NEAR_FT: f64 = 15.0;
pub const CAST_FAR_FT: f64 = 45.0;
pub const CAST_STEP_FT: f64 = 2.5;
/// Seconds before something bites, at the soonest, and how much later it can be.
pub const BITE_SOONEST: f64 = 4.0;
pub const BITE_SPREAD: f64 = 14.0;
/// Seconds something bites for before it gets away.
pub const BITE_WINDOW: f64 = 3.0;
/// How far under a zone's skill you can still land some catches.
pub const LAND_MARGIN_SKILL: i64 = 50;

/// A profession's catches that fit where a line is: a pool's own when it's in one.
fn catches_for<'a>(pr: &'a Profession, line: &Line) -> Vec<&'a Catch> {
    pr.catches
        .iter()
        .filter(|c| c.fits(&line.water_type, &line.biome_tags, line.level, &line.pool))
        .collect()
}

/// How likely a catch is to raise fishing skill: always up to 75, then one catch in more as the
/// skill grows, one in 10 by 300. Where you fish doesn't change it.
pub fn water_skill_up_chance(skill: i64) -> f64 {
    1.0 / (1.0 + (skill - 75) as f64 / 25.0).max(1.0)
}

impl<S: CombatState> Combat<S> {
    /// The lowest level of the zone a spot's in, 1 outside any or one without levels.
    fn zone_level(&self, continent: &str, x: f64, z: f64) -> i64 {
        self.crafts
            .world
            .zone_at(continent, x, z)
            .and_then(|z| z.levels)
            .map_or(1, |l| l[0].max(1))
    }

    /// Casts a player's line for a profession that gathers from water, with a tool of it.
    pub(crate) fn cast_line(&mut self, id: i64, it: &Item) {
        let w = self.crafts.world.clone();
        let tool = it
            .gather_tool
            .as_ref()
            .map(|t| t.profession.clone())
            .unwrap_or_default();
        let Some(pr) = w.professions.get(&tool).filter(|p| p.gathers_from("water")) else {
            self.answer(id, "error", &format!("You can't fish with {} here.", it.name));
            return;
        };
        if !self.crafter(id).is_some_and(|c| c.known.contains_key(&pr.id)) {
            self.answer(id, "error", &format!("You don't know {}.", pr.name));
            return;
        }
        let now = self.now();
        if self.in_combat(id, now) {
            self.answer(id, "error", "You can't fish while you're fighting.");
            return;
        }
        let Some(u) = self.units.get(&id) else { return };
        let (continent, at, yaw) = (u.body.continent.clone(), u.body.at, u.body.yaw);
        let Some(ground) = self.state.ground(&continent) else {
            self.answer(id, "error", "There's no water ahead to fish in.");
            return;
        };
        let mut spots = Vec::new();
        let mut d = CAST_NEAR_FT;
        while d <= CAST_FAR_FT {
            let (x, z) = (at[0] + d * yaw.sin(), at[2] + d * yaw.cos());
            d += CAST_STEP_FT;
            let Ok(Some(s)) = ground.at(x, z) else { continue };
            if s.water.is_nan() || s.water <= s.ground {
                continue;
            }
            let pool = w
                .pools
                .get(&continent)
                .and_then(|p| pool_at(p, &pr.id, x, z))
                .map(|p| p.node.clone());
            spots.push(Line {
                profession: pr.id.clone(),
                at: [x, s.water, z],
                water_type: s.water_type.to_string(),
                biome_tags: s.biome_tags.to_vec(),
                level: self.zone_level(&continent, x, z),
                pool: pool.unwrap_or_default(),
                ..Line::default()
            });
        }
        if spots.is_empty() {
            self.answer(id, "error", "There's no water ahead to fish in.");
            return;
        }
        let i = (((self.roll)() * spots.len() as f64) as usize).min(spots.len() - 1);
        let mut line = spots.swap_remove(i);
        if catches_for(pr, &line).is_empty() {
            self.answer(id, "error", "Nothing bites in this water.");
            return;
        }
        if self.lore(id).using.is_some() {
            self.stop_using(id);
        }
        line.bites = now.add(seconds(BITE_SOONEST + (self.roll)() * BITE_SPREAD));
        let at = line.at;
        self.crafter_mut(id).fishing = Some(line);
        self.send(
            id,
            &ServerMessage::Fishing(FishingFromServer {
                at: Some(at),
                bite: false,
            }),
        );
    }

    /// Takes a player's line out of the water, saying why unless why is "".
    pub fn stop_fishing(&mut self, id: i64, why: &str) {
        if self.crafter_mut(id).fishing.take().is_none() {
            return;
        }
        self.send(id, &ServerMessage::Fishing(FishingFromServer::default()));
        if !why.is_empty() {
            self.answer(id, "reply", why);
        }
    }

    /// Whether a player has a line in the water.
    pub fn fishing(&self, id: i64) -> bool {
        self.crafter(id).is_some_and(|c| c.fishing.is_some())
    }

    /// Makes things bite and get away, as combat ticks.
    pub(crate) fn check_fishing(&mut self, now: Time) {
        for id in self.player_ids() {
            let Some(line) = self.crafter(id).and_then(|c| c.fishing.clone()) else {
                continue;
            };
            if self.fallen(id) || self.in_combat(id, now) {
                self.stop_fishing(id, "");
            } else if !line.biting && !now.before(line.bites) {
                if let Some(l) = self.crafter_mut(id).fishing.as_mut() {
                    l.biting = true;
                }
                let m = FishingFromServer {
                    at: Some(line.at),
                    bite: true,
                };
                self.send(id, &ServerMessage::Fishing(m));
            } else if line.biting && !now.before(line.bites.add(seconds(BITE_WINDOW))) {
                self.stop_fishing(id, "The fish got away.");
            }
        }
    }

    /// Reels in a player's line: a catch if something's biting (reel).
    pub fn reel(&mut self, id: i64) {
        let Some(line) = self.crafter(id).and_then(|c| c.fishing.clone()) else {
            return;
        };
        if !line.biting {
            self.stop_fishing(id, "You reel in too soon.");
            return;
        }
        self.stop_fishing(id, "");
        let w = self.crafts.world.clone();
        let Some(pr) = w.professions.get(&line.profession) else {
            return;
        };
        let Some(own) = self
            .crafter(id)
            .and_then(|c| c.known.get(&pr.id))
            .map(|k| k.skill)
        else {
            return;
        };
        let (skill, need) = (self.gather_skill(id, pr), water_skill(line.level));
        if skill < need && (self.roll)() >= 1.0 - (need - skill) as f64 / LAND_MARGIN_SKILL as f64 {
            self.answer(
                id,
                "reply",
                &format!("The fish got away. Fishing here takes {need} skill."),
            );
            return;
        }
        let catches = catches_for(pr, &line);
        let total: f64 = catches.iter().map(|c| c.weight_of()).sum();
        let mut roll = (self.roll)() * total;
        for c in catches {
            roll -= c.weight_of();
            if roll >= 0.0 {
                continue;
            }
            let e = Entry {
                item: c.item.clone(),
                ..Entry::default()
            };
            let (it, ok) = self.loot.items.resolve(&e);
            if !ok {
                return;
            }
            let mut count = 1;
            if let Some([lo, hi]) = c.count {
                count = (lo + ((self.roll)() * (hi - lo + 1) as f64) as i64).clamp(lo, hi);
            }
            let carried = self
                .loot
                .bags
                .get_mut(&id)
                .is_some_and(|b| b.carry(&it, &e, count));
            if !carried {
                self.answer(id, "error", "Your bags are full.");
                return;
            }
            let name = if count > 1 {
                format!("{count} {}", it.name)
            } else {
                it.name.clone()
            };
            self.answer(id, "status", &format!("You catch {name}."));
            self.bags_changed(id);
            self.state.worked(id, "gather", &pr.id, "");
            self.raise_skill(id, pr, water_skill_up_chance(own));
            return;
        }
    }

    /// Uses an item that boosts a profession's skill for a while, such as a lure.
    pub(crate) fn use_boost(&mut self, id: i64, place: &str, item: &str, it: &Item) {
        let Some(boost) = &it.boost else { return };
        let w = self.crafts.world.clone();
        let known = self
            .crafter(id)
            .is_some_and(|c| c.known.contains_key(&boost.profession));
        let Some(pr) = w.professions.get(&boost.profession).filter(|_| known) else {
            let name = self.profession_name(&boost.profession);
            self.answer(id, "error", &format!("You don't know {name}."));
            return;
        };
        let u = crate::consumables::UseUp {
            place: place.to_string(),
            item: item.to_string(),
        };
        if !self.use_up(id, &u) {
            return;
        }
        let lasts = seconds(boost.duration);
        let until = self.now().add(lasts);
        self.crafter_mut(id)
            .boosts
            .insert(pr.id.clone(), (boost.skill, until));
        let text = format!(
            "{} adds {} to your {} skill for {}.",
            it.name,
            boost.skill,
            pr.name,
            duration_words(lasts)
        );
        self.answer(id, "status", &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_raise_skill_less_often_past_75() {
        assert_eq!(water_skill_up_chance(10), 1.0);
        assert_eq!(water_skill_up_chance(75), 1.0);
        assert_eq!(water_skill_up_chance(100), 0.5);
        assert_eq!(water_skill_up_chance(300), 0.1);
    }
}
