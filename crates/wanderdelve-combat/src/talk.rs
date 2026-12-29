//! Talking to NPCs (game/talk.go, npctalk.go): you talk to one from within TALK_REACH_FT, and it
//! turns to face you and stops what it was doing. Play walks the NPC's dialogue itself, from what
//! the NPC comes with (`talk_of`); the server keeps who you're talking to and does what you ask
//! of it: open its shop, or restore you where its dialogue has a choice that does. A few seconds
//! after the last talk with it ends, it goes on from where it stood. Mail, homes and training
//! come with their own slices, and say they aren't offered till then.

use std::f64::consts::PI;

use wanderdelve_protocol::messages::{
    DialogueEndFromServer, HitFromServer, NpcOffer, NpcTalk, ServerMessage,
};
use wanderdelve_world::dialogues::{Dialogue, DialogueWhen};

use crate::combat::{Combat, distance};
use crate::lore::{Lore, Talking};
use crate::minds::still;
use crate::state::CombatState;
use crate::time::seconds;

/// How near you have to be to start talking.
pub const TALK_REACH_FT: f64 = 20.0;
/// How far you can walk off before the talk ends.
pub const TALK_LEAVE_FT: f64 = 30.0;
/// How long an NPC stands after a talk, before going on, in seconds.
pub const TALK_LINGER: f64 = 3.0;

/// Whether all of a dialogue's `when` holds of a player's quests.
pub fn holds(lore: &Lore, w: &DialogueWhen) -> bool {
    w.finished.iter().all(|id| lore.finished(id))
        && w.not_finished.iter().all(|id| !lore.finished(id))
        && w.in_log.iter().all(|id| lore.in_log(id))
        && w.not_in_log.iter().all(|id| !lore.in_log(id))
}

/// Whether a dialogue has a choice that restores a player, offered it by its quests.
fn restores(lore: &Lore, d: Option<&Dialogue>) -> bool {
    d.is_some_and(|d| {
        d.lines.values().any(|line| {
            line.choices
                .iter()
                .any(|c| c.restore && c.when.as_ref().is_none_or(|w| holds(lore, w)))
        })
    })
}

impl<S: CombatState> Combat<S> {
    /// What play needs to talk to an NPC itself.
    pub fn talk_of(&self, m: i64) -> Option<NpcTalk> {
        let d = self.mob_of(m)?;
        if !d.npc() {
            return None;
        }
        let mut t = NpcTalk {
            says: d.creature.as_ref().map(|c| c.says.clone()).unwrap_or_default(),
            faction: d.faction.clone(),
            faction_start: self.start_standing(&d.faction),
            ..NpcTalk::default()
        };
        if !d.placing.dialogue.is_empty() && self.lore.world.dialogues.contains_key(&d.placing.dialogue) {
            t.dialogue = d.placing.dialogue.clone();
        }
        t.offers = self
            .offers(m)
            .into_iter()
            .map(|o| NpcOffer {
                text: if o == "train" {
                    self.train_text(m)
                } else {
                    offer_text(&o).into()
                },
                r#do: o,
            })
            .collect();
        if let Some(v) = &d.placing.vendor {
            t.sells = v.sells.clone();
            t.repairs = self.repairs(m);
            t.wares = self.wares_of(m);
        }
        Some(t)
    }

    /// What an NPC with no dialogue of its own offers, in order: its shop, its mail, a home, for
    /// an innkeeper, and its hirelings, for a Tavern. Training comes with professions.
    pub(crate) fn offers(&self, m: i64) -> Vec<String> {
        let Some(d) = self.mob_of(m) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if d.placing.vendor.is_some() {
            out.push("vendor".to_string());
        }
        if self.trains(m) {
            out.push("train".to_string());
        }
        if d.placing.mail {
            out.push("mail".to_string());
        }
        if d.placing.innkeeper && !d.placing.id.is_empty() {
            out.push("home".to_string());
        }
        if d.placing.hirelings.is_some() && !d.placing.id.is_empty() {
            out.push("hirelings".to_string());
        }
        out
    }

    /// Starts a player talking to an NPC, or with 0 ends its talk (talk).
    pub fn talk(&mut self, id: i64, npc: i64) {
        if !self.present(id) {
            return;
        }
        if npc == 0 {
            self.end_talk(id);
            return;
        }
        if self.fallen(id) {
            let why = self.dead_message(id);
            self.answer(id, "error", why);
            return;
        }
        let Some(p) = self.units.get(&id) else { return };
        let (continent, at) = (p.body.continent.clone(), p.body.at);
        let found = self
            .mob(npc, &continent)
            .filter(|m| !m.body.dead && m.mob.as_ref().is_some_and(|d| d.npc()));
        let Some(m) = found else {
            self.answer(id, "error", "There's no one there to talk to.");
            return;
        };
        if distance(at, m.body.at) > TALK_REACH_FT {
            self.answer(id, "error", "You're too far away to talk to them.");
            return;
        }
        if self.shuns(id, npc) {
            return;
        }
        let d = self.mob_of(npc).unwrap();
        if !d.mind.mode.is_empty() {
            self.answer(id, "error", "They're busy.");
            return;
        }
        let (faction, dialogue) = (d.faction.clone(), d.placing.dialogue.clone());
        if self.lore_mut(id).talk.is_some() {
            self.end_talk(id);
        }
        if !faction.is_empty() && self.meet(id, &faction) {
            self.send_standings(id); // talking to one of its NPCs is meeting a faction
        }
        let has_dialogue = self.lore.world.dialogues.contains_key(&dialogue);
        self.lore_mut(id).talk = Some(Talking {
            npc,
            dialogue: if has_dialogue { dialogue } else { String::new() },
            ..Talking::default()
        });
        if let Some(d) = self.mob_mut(npc) {
            if d.faced.is_none() {
                d.faced = Some(f64::NAN);
            }
            d.talks += 1;
            let n = d.talks;
            d.talkers.insert(id, n);
        }
        if let Some(d) = self.units.get_mut(&npc)
            && let Some(mp) = d.mob.as_mut()
            && mp.faced.is_some_and(f64::is_nan)
        {
            mp.faced = Some(d.body.yaw);
        }
        self.face_talker(npc, id);
        self.credit_talk(id, npc);
    }

    /// Does what a player asks of the NPC it's talking to (talkDo): opens its shop, or restores
    /// it where its dialogue has a choice that does.
    pub fn talk_do(&mut self, id: i64, npc: i64, what: &str) {
        if !self.present(id) {
            return;
        }
        let lore = self.lore(id);
        let continent = self
            .units
            .get(&id)
            .map(|u| u.body.continent.clone())
            .unwrap_or_default();
        let talking = lore.talk.as_ref().is_some_and(|t| t.npc == npc);
        if !talking || self.mob(npc, &continent).is_none() {
            self.answer(id, "error", "You're not talking to them.");
            return;
        }
        if self.talk_over(id, npc) {
            self.end_talk(id);
            self.answer(id, "error", "You're too far away to talk to them.");
            return;
        }
        let w = self.lore.world.clone();
        let dialogue = lore.talk.as_ref().and_then(|t| w.dialogues.get(&t.dialogue));
        if what == "restore" {
            if restores(&lore, dialogue) {
                self.restore(id, npc);
            } else {
                self.answer(id, "error", "They can't do that.");
            }
            return;
        }
        if what == "vendor" && self.offers(npc).iter().any(|o| o == "vendor") {
            self.open_shop(id, npc);
            return;
        }
        if what == "train" && self.trains(npc) {
            self.open_training(id, npc);
            return;
        }
        if what == "mail" && self.offers(npc).iter().any(|o| o == "mail") {
            self.end_talk(id);
            self.state.open_mail(id, npc);
            return;
        }
        if what == "home" && self.offers(npc).iter().any(|o| o == "home") {
            let placed = (self.units.get(&npc).and_then(|u| u.mob.as_ref()))
                .map(|d| d.placing.id.clone())
                .unwrap_or_default();
            self.end_talk(id);
            self.state.make_home(id, &placed);
            return;
        }
        if what == "hirelings" && self.offers(npc).iter().any(|o| o == "hirelings") {
            self.end_talk(id);
            self.state.open_tavern(id, npc);
            return;
        }
        let why = match what {
            "hirelings" => "They have no one for hire.",
            "vendor" => "They have nothing to sell.",
            "train" => "They have nothing to teach.",
            "mail" => "They don't handle mail.",
            "home" => "They can't give you a home.",
            _ => "",
        };
        self.answer(id, "error", why);
    }

    /// Has an NPC fully restore a player's health and the resources that fill, such as mana, as
    /// a dialogue choice asks, shown as a heal from the NPC.
    fn restore(&mut self, id: i64, npc: i64) {
        let Some(u) = self.units.get(&id) else { return };
        let (healed, most) = (u.max_health - u.health, u.max_health);
        let own = u.fighter.as_ref().map(|f| f.own_resources()).unwrap_or_default();
        self.set_health(id, most);
        for r in own {
            let pool = self.pool(id, &r);
            if (pool.regen > 0.0 || pool.rest > 0.0)
                && let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut())
            {
                f.resources.insert(r.key.clone(), pool.max);
                f.res_changed = true;
            }
        }
        let h = HitFromServer {
            from: npc,
            on: id,
            effect: "heal".into(),
            amount: healed.round(),
            ..crate::combat::hit(npc, id, "heal")
        };
        self.show_hit(npc, id, h);
    }

    /// Ends a player's talk, if it has one, and tells it so.
    pub fn end_talk(&mut self, id: i64) {
        let Some(t) = self.lore.players.get_mut(&id).and_then(|l| l.talk.take()) else {
            return;
        };
        self.send(
            id,
            &ServerMessage::DialogueEnd(DialogueEndFromServer { npc: t.npc }),
        );
        if t.npc != 0 {
            self.stop_talking_to(t.npc, id);
        }
    }

    /// Takes a player off those talking to an NPC. With no one left, it stands a little longer,
    /// then goes on.
    fn stop_talking_to(&mut self, npc: i64, id: i64) {
        let now = self.now();
        let Some(d) = self.mob_mut(npc) else { return };
        if d.talkers.remove(&id).is_none() {
            return;
        }
        if d.talkers.is_empty() {
            d.resume_at = now.add(seconds(TALK_LINGER));
            return;
        }
        // It turns back to whoever of those still talking started last.
        let last = d.talkers.iter().max_by_key(|(_, n)| **n).map(|(p, _)| *p);
        if let Some(p) = last.filter(|p| self.present(*p)) {
            self.face_talker(npc, p);
        }
    }

    /// Turns an NPC to face a player talking to it.
    fn face_talker(&mut self, npc: i64, id: i64) {
        let (Some(m), Some(p)) = (self.units.get(&npc), self.units.get(&id)) else {
            return;
        };
        let face = (p.body.at[0] - m.body.at[0]).atan2(p.body.at[2] - m.body.at[2]);
        let at = m.body.at;
        let now = self.now();
        self.say(npc, at, if face.is_nan() { PI } else { face }, still(), now);
    }

    /// Whether a player is near enough an NPC to deal with it, and both can: what keeps a talk
    /// going.
    pub fn can_deal_with(&self, id: i64, npc: i64) -> bool {
        self.present(id) && self.mob(npc, "").is_some() && !self.talk_over(id, npc)
    }

    /// Whether a player's talk with an NPC can't go on: it walked off or died, or the NPC died
    /// or took to fighting.
    pub(crate) fn talk_over(&self, id: i64, npc: i64) -> bool {
        let (Some(p), Some(m)) = (self.units.get(&id), self.units.get(&npc)) else {
            return true;
        };
        self.fallen(id)
            || m.body.dead
            || m.mob.as_ref().is_none_or(|d| !d.mind.mode.is_empty())
            || m.body.continent != p.body.continent
            || distance(p.body.at, m.body.at) > TALK_LEAVE_FT
    }

    /// Ends the talks that can't go on, as combat ticks.
    pub fn check_talks(&mut self) {
        for id in self.player_ids() {
            if self.lore(id).talk.is_some_and(|t| t.object.is_some()) && self.object_talk_over(id) {
                self.end_talk(id);
            }
        }
        for m in self.mob_ids() {
            let talkers: Vec<i64> = self
                .mob_of(m)
                .map(|d| d.talkers.keys().copied().collect())
                .unwrap_or_default();
            for id in talkers {
                let talking = self
                    .lore
                    .players
                    .get(&id)
                    .and_then(|l| l.talk.as_ref())
                    .map(|t| t.npc);
                if !self.present(id) || talking != Some(m) {
                    self.stop_talking_to(m, id);
                } else if self.talk_over(id, m) {
                    self.end_talk(id);
                }
            }
        }
    }
}

/// What a player says to take an offer.
fn offer_text(offer: &str) -> &'static str {
    match offer {
        "mail" => "I'd like to check my mail.",
        "home" => "Make this place your home.",
        "hirelings" => "Who's looking for work?",
        _ => "Show me what you have for sale.",
    }
}
