//! What the game asks of combat's death, experience and loot, and keeps of them, as the Go
//! server's death.go, xp.go, loot.go and lootables.go have it: a character's death, experience,
//! summons and what it carries put back as it enters, what it's told of them then, and its
//! asking to let go of its body.

use wanderdelve_combat::death::KeptDeath;
use wanderdelve_combat::loot::{BACKPACK_SLOTS, Carried};
use wanderdelve_protocol::messages::{AppearFromServer, ServerMessage};
use wanderdelve_protocol::rails::{self, Kept};

use super::Game;
use crate::stamps::parse_stamp;

impl Game {
    /// Puts back what a character kept as it enters: its experience, built on with the rest it
    /// had while away, its death and what it carries.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn restore(
        &mut self,
        id: i64,
        rested_at: &str,
        xp: i64,
        rested: f64,
        resting: bool,
        kept: &Kept,
        gold: i64,
        backpack: &[Option<rails::Entry>],
    ) {
        let now = self.time();
        self.combat
            .start_progress(id, xp, rested, parse_stamp(rested_at), resting, now);
        let death = kept.death.as_ref().map(|d| KeptDeath {
            state: d.state.clone(),
            died_at: parse_stamp(&d.died_at).unwrap_or(now),
            corpse: d.corpse.as_ref().map(|c| wanderdelve_combat::death::Corpse {
                continent: c.continent.clone(),
                at: c.at,
            }),
        });
        self.combat.restore_death(id, death.as_ref(), now);
        let mut carried = Carried {
            gold,
            backpack: backpack
                .iter()
                .map(|e| e.as_ref().and_then(carried_entry))
                .collect(),
        };
        carried
            .backpack
            .resize(BACKPACK_SLOTS.max(carried.backpack.len()), None);
        self.combat.set_carried(id, carried);
    }

    /// Tells a fallen player it's dead or a ghost, and shows a ghost's body to those near it
    /// (greetDeath).
    pub(super) fn greet_death(&mut self, id: i64) {
        if self.combat.fallen(id) {
            self.combat.send_death(id, self.time());
        }
        if let Some(body) = self.combat.state.body(id) {
            let m = ServerMessage::Appear(AppearFromServer {
                character: body.clone(),
            });
            for o in self.combat.state.players_near(&body.continent, body.at) {
                self.send(o, &m);
            }
        }
        if !self.world.graveyards.is_empty() {
            let m = self.combat.graveyards_for(id);
            self.send(id, &m);
        }
    }

    /// Tells a player entering what it carries and where the lootable objects on its continent
    /// are (greetLootables, sendBags).
    pub(super) fn greet_loot(&mut self, id: i64) {
        self.combat.send_carried(id);
        if let Some(m) = self.combat.lootables_for(id) {
            self.send(id, &m);
        }
    }

    /// A player asking to let go of its body (Layer.releaseFor).
    pub(super) fn release_for(&mut self, id: i64) {
        self.combat.release_for(id);
    }

    /// One lying dead stays where it fell: a move that's taken it more than half a foot from
    /// there is put back. Says whether it's lying dead, when its report goes no further.
    pub(super) fn lying_dead(&mut self, id: i64, to: Option<[f64; 3]>) -> bool {
        let Some((at, yaw)) = self.player(id).filter(|p| p.dead).map(|p| (p.at, p.yaw)) else {
            return false;
        };
        if let Some(to) = to
            && (to[0] - at[0]).hypot(to[2] - at[2]) > 0.5
        {
            self.send(
                id,
                &ServerMessage::Correct(wanderdelve_protocol::messages::CorrectFromServer { at, yaw }),
            );
        }
        true
    }

    /// Keeps a player's gold and what's in its backpack.
    pub(super) fn save_carried(&mut self, id: i64) {
        let c = self.combat.carried(id);
        let backpack = c
            .backpack
            .iter()
            .map(|e| {
                e.as_ref()
                    .and_then(|e| serde_json::to_value(e).ok())
                    .and_then(|v| serde_json::from_value(v).ok())
            })
            .collect();
        if let Some(saver) = self.saver() {
            saver.save_carried(id, c.gold, backpack);
        }
    }
}

/// A slot's entry as kept, as combat carries it: one whose rolled names no template is a written
/// item, not rolled.
fn carried_entry(e: &rails::Entry) -> Option<wanderdelve_rules::items::Entry> {
    let mut v = serde_json::to_value(e).ok()?;
    if e.rolled.template.is_empty()
        && let Some(o) = v.as_object_mut()
    {
        o.remove("rolled");
    }
    serde_json::from_value(v).ok()
}

impl Game {
    /// Says something to a player in its log.
    pub(super) fn answer(&mut self, id: i64, kind: &str, text: &str) {
        self.send(
            id,
            &ServerMessage::Log(wanderdelve_protocol::messages::LogFromServer {
                kind: kind.into(),
                text: text.into(),
            }),
        );
    }
}
