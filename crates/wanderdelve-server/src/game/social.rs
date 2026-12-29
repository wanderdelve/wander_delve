//! Social (game/chat.go, ignore.go, allies.go, friends.go): chat, emotes, who each player ignores
//! and keeps as allies, its account's friends, and the zone it's in.
//!
//! Say and yell reach the players near the speaker; zone chat everyone in its zone; world chat
//! everyone; party chat its party; whispers one character, by name. No one hears a character it
//! ignores. Ignores and allies go by persona, as their accounts' pages kept them, and hold for
//! every character of it. Friends are accounts: two are friends once each has asked with
//! /friend, a stand-in for the friends page. A player sees which of its allies and friends are
//! playing, and where, and hears as they come and go.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{
    AlliesFromServer, AllyRow, ChatFromServer, EmoteFromServer, FriendRow, FriendsFromServer,
    IgnoresFromServer, ServerMessage, ZoneFromServer,
};
use wanderdelve_protocol::rails::{Ally, Character, Ignored};
use wanderdelve_saves::{PLAYER_PERSONAS, People, Person, Seen, persona_of};
use wanderdelve_world::zones::zone_at;

use super::Game;
use crate::stamps::stamp;

/// How far say and yell carry, in feet.
pub const SAY_FT: f64 = 180.0;
pub const YELL_FT: f64 = 900.0;
/// The longest a line of chat can be, in characters.
pub const MAX_CHAT: usize = 255;
/// A player can say CHAT_BURST lines at once, then one more each CHAT_REFILL seconds.
pub const CHAT_BURST: f64 = 5.0;
pub const CHAT_REFILL: f64 = 2.0;
/// How long an emote shows, in seconds.
pub const EMOTE_SECONDS: f64 = 10.0;
pub const EMOTES: [&str; 4] = ["smile", "grin", "smirk", "frown"];
/// The most characters a persona can ignore: past it, the oldest are dropped.
pub const MAX_IGNORES: usize = 1000;
pub const MAX_ALLIES: usize = 100;
pub const MAX_ALLY_NOTE: usize = 100;
pub const ALLY_NOTE_HELP: &str = "/allynote <name> <note>, or /allynote <name> to clear it";

/// The game's people: every character, which accounts are friends or have asked, where each
/// account was last seen, each player's own lists, and the parties.
#[derive(Default)]
pub struct Social {
    pub(super) people: BTreeMap<i64, Person>,
    /// Pairs of friends, each both ways, oldest first.
    pub(super) friends: Vec<(i64, i64)>,
    pub(super) asks: Vec<(i64, i64)>,
    pub(super) seen: BTreeMap<i64, Seen>,
    pub(super) players: BTreeMap<i64, Mine>,
}

/// A player's own: who it ignores and keeps as allies, oldest first, how much it can say now, and
/// the zone it's in.
#[derive(Debug, Clone, Default)]
pub struct Mine {
    pub ignores: Vec<Ignored>,
    pub allies: Vec<Ally>,
    pub chat_allowed: f64,
    pub chat_at: Option<f64>,
    pub zone: String,
    pub zone_name: String,
}

impl Mine {
    /// Whether it can say another line at `now`, counting it if so.
    fn allow(&mut self, now: f64) -> bool {
        self.chat_allowed = match self.chat_at {
            None => CHAT_BURST,
            Some(at) => CHAT_BURST.min(self.chat_allowed + (now - at) / CHAT_REFILL),
        };
        self.chat_at = Some(now);
        if self.chat_allowed < 1.0 {
            return false;
        }
        self.chat_allowed -= 1.0;
        true
    }
}

/// Text as it's passed on: control characters as spaces, trimmed, and cut to MAX_CHAT.
pub fn clean_chat(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = text.trim();
    if text.chars().count() > MAX_CHAT {
        return text.chars().take(MAX_CHAT).collect::<String>().trim().to_string();
    }
    text.to_string()
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Social {
    /// The social side of what's kept.
    pub fn new(people: People) -> Social {
        Social {
            people: people.characters.into_iter().map(|p| (p.id, p)).collect(),
            friends: people.friends,
            asks: people.asks,
            seen: people.seen.into_iter().collect(),
            ..Social::default()
        }
    }

    fn are_friends(&self, a: i64, b: i64) -> bool {
        a != 0 && self.friends.contains(&(a, b))
    }
}

impl Game {
    /// Uses what's kept of the game's people.
    pub fn with_people(mut self, people: People) -> Game {
        self.social = Social::new(people);
        let people: Vec<Person> = self.social.people.values().cloned().collect();
        for p in &people {
            self.share_mailbox(p);
        }
        self
    }

    /// Takes in the letters the save file keeps.
    pub fn with_letters(mut self, letters: Vec<wanderdelve_saves::KeptLetter>) -> Game {
        let boxes = std::mem::take(&mut self.combat.state.mail.boxes);
        self.combat.state.mail = super::mail::Mail::new(letters);
        self.combat.state.mail.boxes = boxes;
        self
    }

    /// Has a player's character read its player's mailbox.
    fn share_mailbox(&mut self, p: &Person) {
        if p.persona >= PLAYER_PERSONAS {
            self.combat.state.mail.boxes.insert(p.id, p.persona);
        }
    }

    pub(super) fn person(&self, id: i64) -> Person {
        self.social.people.get(&id).cloned().unwrap_or_default()
    }

    /// The player playing a persona's character, if any.
    fn playing_persona(&self, persona: i64) -> Option<i64> {
        self.social
            .players
            .keys()
            .copied()
            .find(|id| self.person(*id).persona == persona)
    }

    /// The players playing an account's characters.
    pub(super) fn playing_as(&self, user: i64) -> Vec<i64> {
        if user == 0 {
            return Vec::new();
        }
        self.social
            .players
            .keys()
            .copied()
            .filter(|id| self.person(*id).user_id == user)
            .collect()
    }

    /// Whether a player ignores a persona.
    pub(super) fn ignores(&self, id: i64, persona: i64) -> bool {
        self.social
            .players
            .get(&id)
            .is_some_and(|m| m.ignores.iter().any(|i| i.id == persona))
    }

    /// The player called `name`, in any case.
    pub(super) fn online_named(&self, name: &str) -> Option<i64> {
        self.social
            .players
            .keys()
            .copied()
            .find(|id| same(&self.person(*id).name, name))
    }

    /// The character called `name`, in any case, playing or not. A player's characters all go by
    /// its name: this finds the one playing, if one is.
    pub(super) fn named(&self, name: &str) -> Option<Person> {
        if let Some(id) = self.online_named(name) {
            return Some(self.person(id));
        }
        self.social.people.values().find(|p| same(&p.name, name)).cloned()
    }

    fn mine(&mut self, id: i64) -> &mut Mine {
        self.social.players.entry(id).or_default()
    }

    /// Takes a player's social side in as it enters, and tells it and those who keep it.
    pub(super) fn social_enter(&mut self, c: &Character) {
        let was_in = self.social.players.contains_key(&c.id);
        let person = Person {
            id: c.id,
            name: c.name.clone(),
            persona: persona_of(c.id, c.persona_id),
            user_id: c.user_id,
            handle: c.handle.clone(),
        };
        self.share_mailbox(&person);
        self.social.people.insert(c.id, person);
        if !was_in {
            let mine = Mine {
                ignores: c.ignores.clone(),
                allies: c.allies.clone(),
                ..Mine::default()
            };
            self.social.players.insert(c.id, mine);
        }
        let id = c.id;
        self.check_zone(id);
        if !c.ignores.is_empty() {
            self.send_ignores(id);
        }
        if !c.allies.is_empty() {
            self.send_allies(id);
        }
        if self
            .social
            .friends
            .iter()
            .any(|f| f.0 == c.user_id && c.user_id != 0)
        {
            self.send_friends(id);
        }
        if !was_in {
            self.ally_came(id, true);
            self.friend_came(id, true);
        }
        self.party_enter(id);
    }

    /// Lets a leaving player go, telling those who keep it, and keeps where its account was seen.
    pub(super) fn social_leave(&mut self, id: i64) {
        if !self.social.players.contains_key(&id) {
            return;
        }
        let p = self.person(id);
        let level = self.player(id).map_or(1, |p| p.level.max(1));
        let seen = Seen {
            character: p.name.clone(),
            zone: self.mine(id).zone_name.clone(),
            level,
            seen_at: stamp(self.time()),
        };
        self.ally_came(id, false);
        self.friend_came(id, false);
        self.social.players.remove(&id);
        if p.user_id != 0 {
            self.social.seen.insert(p.user_id, seen.clone());
            if let Some(s) = self.saver() {
                s.save_seen(p.user_id, seen);
            }
        }
        self.party_leave(id);
    }

    /// Passes what a player says to everyone who hears it, the speaker too. A whisper is for the
    /// character named `to`.
    pub(super) fn chat(&mut self, id: i64, kind: &str, text: &str, to: &str) {
        let text = clean_chat(text);
        let near = match kind {
            "say" => Some(SAY_FT),
            "yell" => Some(YELL_FT),
            "zone" | "world" | "party" | "whisper" => None,
            _ => return,
        };
        if text.is_empty() {
            return;
        }
        let me = self.person(id);
        let to = to.trim();
        if kind == "whisper" && to.is_empty() {
            return self.answer(id, "error", "Whisper to whom? Use /w and their name.");
        }
        if kind == "whisper" && same(to, &me.name) {
            return self.answer(id, "error", "You can't whisper to yourself.");
        }
        let zone = self.mine(id).zone.clone();
        if kind == "zone" && zone.is_empty() {
            return self.answer(id, "error", "You're not in a zone.");
        }
        let mates = self.party_mates(id);
        if kind == "party" && !self.in_party(id) {
            return self.answer(id, "error", "You aren't in a party.");
        }
        let now = self.seconds();
        if !self.mine(id).allow(now) {
            return self.answer(id, "error", "You're talking too fast. Wait a moment.");
        }
        let line = |to: &str| {
            ServerMessage::Chat(ChatFromServer {
                kind: kind.to_string(),
                id,
                name: me.name.clone(),
                text: text.clone(),
                to: to.to_string(),
            })
        };
        if let Some(reach) = near {
            return self.tell_near(id, reach, &line(""));
        }
        match kind {
            "party" => {
                self.send(id, &line(""));
                for o in mates {
                    if !self.ignores(o, me.persona) {
                        self.send(o, &line(""));
                    }
                }
            }
            "whisper" => match self.online_named(to) {
                None => self.answer(id, "error", &format!("No one called {to} is in this world.")),
                Some(o) if self.ignores(o, me.persona) => {
                    let name = self.person(o).name;
                    self.answer(id, "error", &format!("{name} is ignoring you."));
                }
                Some(o) => {
                    let m = line(&self.person(o).name);
                    self.send(o, &m);
                    self.send(id, &m);
                }
            },
            _ => {
                let continent = self.player(id).map(|p| p.continent.clone()).unwrap_or_default();
                let all: Vec<i64> = self.social.players.keys().copied().collect();
                for o in all {
                    let there = self.player(o).is_some_and(|p| p.continent == continent);
                    let heard = kind == "world" || there && self.social.players[&o].zone == zone;
                    if heard && !self.ignores(o, me.persona) {
                        self.send(o, &line(""));
                    }
                }
            }
        }
    }

    /// Shows a player's expression to those near it, itself too, counted as a line of chat.
    pub(super) fn emote(&mut self, id: i64, expression: &str) {
        if !EMOTES.contains(&expression) {
            return;
        }
        let now = self.seconds();
        if !self.mine(id).allow(now) {
            return self.answer(id, "error", "You're talking too fast. Wait a moment.");
        }
        let m = ServerMessage::Emote(EmoteFromServer {
            id,
            name: self.person(id).name,
            expression: expression.to_string(),
            seconds: EMOTE_SECONDS,
        });
        self.tell_near(id, SAY_FT, &m);
    }

    /// Sends a message to every player on a player's continent within reach of it, itself too,
    /// who doesn't ignore it.
    fn tell_near(&mut self, id: i64, reach: f64, m: &ServerMessage) {
        let Some((continent, at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let persona = self.person(id).persona;
        let all: Vec<i64> = self.social.players.keys().copied().collect();
        for o in all {
            let near = self.player(o).is_some_and(|p| {
                let d = ((p.at[0] - at[0]).powi(2) + (p.at[1] - at[1]).powi(2) + (p.at[2] - at[2]).powi(2))
                    .sqrt();
                p.continent == continent && d <= reach
            });
            if near && !self.ignores(o, persona) {
                self.send(o, m);
            }
        }
    }

    /// Notes the zone a player's in, and tells it when that's changed. One entering outside every
    /// zone hears nothing, and so does a hireling's body, which isn't a player online.
    pub(super) fn check_zone(&mut self, id: i64) {
        if super::hiring::is_hireling(id) {
            return;
        }
        let Some((continent, at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let zone = self
            .world
            .zones
            .get(&continent)
            .and_then(|z| zone_at(z, at[0], at[2]));
        let (zid, name) = match self.copies.list.get(&continent) {
            // A dungeon is a zone of its own.
            Some(copy) => {
                let name = self.world.dungeons.get(&copy.dungeon).map(|d| d.name.clone());
                (copy.dungeon.clone(), name.unwrap_or_default())
            }
            None => zone.map_or((String::new(), String::new()), |z| (z.id.clone(), z.name.clone())),
        };
        let (place, place_name) = self
            .world
            .locations
            .get(&continent)
            .and_then(|l| wanderdelve_world::zones::location_at(l, at[0], at[2]))
            .map_or((String::new(), String::new()), |l| (l.id.clone(), l.name.clone()));
        let was = self.player(id).map(|p| p.location.clone()).unwrap_or_default();
        let mine = self.mine(id);
        let zone_changed = mine.zone != zid;
        if !zone_changed && was == place {
            return;
        }
        mine.zone = zid.clone();
        mine.zone_name = name.clone();
        if let Some(mut p) = self.player_mut(id) {
            p.zone = zid.clone();
            p.location = place.clone();
        }
        let m = ServerMessage::Zone(ZoneFromServer {
            zone: zid,
            name,
            location: place.clone(),
            location_name: place_name.clone(),
        });
        self.send(id, &m);
        self.check_location(id, &place, &place_name);
        if zone_changed {
            self.friend_changed(id);
        }
    }

    /// Tells a player who it ignores.
    fn send_ignores(&mut self, id: i64) {
        let mut names: Vec<String> = self.mine(id).ignores.iter().map(|i| i.name.clone()).collect();
        names.sort();
        self.send(id, &ServerMessage::Ignores(IgnoresFromServer { names }));
    }

    /// Lists who a player ignores, or ignores a character by name (/ignore).
    pub(super) fn ignore(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let me = self.person(id);
        let Some(name) = args.first() else {
            let mut names: Vec<String> = self.mine(id).ignores.iter().map(|i| i.name.clone()).collect();
            names.sort();
            if names.is_empty() {
                self.answer(id, "reply", "You aren't ignoring anyone.");
            } else {
                self.answer(id, "reply", &format!("You're ignoring {}.", names.join(", ")));
            }
            return Ok(());
        };
        if args.len() > 1 {
            return Err("Use /ignore and one name.".into());
        }
        if same(name, &me.name) {
            return Err("You can't ignore yourself.".into());
        }
        let other = self
            .named(name)
            .ok_or_else(|| format!("No one is called {name}."))?;
        if other.persona == me.persona {
            return Err("You can't ignore yourself.".into());
        }
        if self.social.are_friends(me.user_id, other.user_id) {
            return Err(format!(
                "You can't ignore {}: they're your friend {}'s character. Remove them as a friend first.",
                other.name, other.handle
            ));
        }
        let ignored = Ignored {
            id: other.persona,
            name: other.name.clone(),
        };
        let mine = self.mine(id);
        mine.ignores.retain(|i| i.id != ignored.id);
        mine.ignores.push(ignored.clone());
        let over = mine.ignores.len().saturating_sub(MAX_IGNORES);
        let dropped: Vec<Ignored> = mine.ignores.drain(..over).collect();
        if let Some(s) = self.saver() {
            s.save_ignore(me.persona, ignored, true);
            for d in &dropped {
                s.save_ignore(me.persona, d.clone(), false);
            }
        }
        self.answer(id, "reply", &format!("You're ignoring {} now.", other.name));
        if !dropped.is_empty() {
            let names: Vec<String> = dropped.into_iter().map(|d| d.name).collect();
            let text = format!(
                "You can ignore {MAX_IGNORES} characters at most, so you're no longer ignoring {}.",
                names.join(", ")
            );
            self.answer(id, "error", &text);
        }
        self.send_ignores(id);
        Ok(())
    }

    /// Stops ignoring a character by name (/unignore).
    pub(super) fn unignore(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name] = args else {
            return Err("Use /unignore and one name.".into());
        };
        let persona = self.person(id).persona;
        let mine = self.mine(id);
        let Some(i) = mine.ignores.iter().position(|i| same(&i.name, name)) else {
            return Err(format!("You aren't ignoring anyone called {name}."));
        };
        let gone = mine.ignores.remove(i);
        if let Some(s) = self.saver() {
            s.save_ignore(persona, gone.clone(), false);
        }
        self.answer(id, "reply", &format!("You're no longer ignoring {}.", gone.name));
        self.send_ignores(id);
        Ok(())
    }

    /// How an ally looks to a player: online and where, unless it ignores the player.
    fn ally_shown_to(&self, viewer: i64, ally: &Ally) -> AllyRow {
        let mut row = AllyRow {
            id: ally.id,
            name: ally.name.clone(),
            note: ally.note.clone(),
            ..AllyRow::default()
        };
        let Some(o) = self.playing_persona(ally.id) else {
            return row;
        };
        if self.ignores(o, self.person(viewer).persona) {
            return row;
        }
        let Some(p) = self.player(o) else { return row };
        row.online = true;
        row.here = true;
        row.world = self.world.name.clone();
        row.zone = self
            .social
            .players
            .get(&o)
            .map(|m| m.zone_name.clone())
            .unwrap_or_default();
        row.level = p.level.max(1);
        row.class = self
            .world
            .class(&p.class)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        row
    }

    /// Tells a player its allies as they are now.
    pub(super) fn send_allies(&mut self, id: i64) {
        let list = self.mine(id).allies.clone();
        let allies = list.iter().map(|a| self.ally_shown_to(id, a)).collect();
        self.send(id, &ServerMessage::Allies(AlliesFromServer { allies }));
    }

    /// Tells everyone playing who keeps a player as an ally, and whom it doesn't ignore, that it's
    /// come online or gone offline, and sends them their allies.
    fn ally_came(&mut self, id: i64, online: bool) {
        let me = self.person(id);
        let told: Vec<i64> = self
            .social
            .players
            .iter()
            .filter(|(o, m)| **o != id && m.allies.iter().any(|a| a.id == me.persona))
            .map(|(o, _)| *o)
            .filter(|o| !self.ignores(id, self.person(*o).persona))
            .collect();
        for o in told {
            let text = if online {
                format!("{} has come online in {}.", me.name, self.world.name)
            } else {
                format!("{} has gone offline.", me.name)
            };
            self.answer(o, "status", &text);
            self.send_allies(o);
        }
    }

    /// Lists a player's allies online, or keeps a character as one (/ally).
    pub(super) fn ally(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let me = self.person(id);
        let Some(name) = args.first() else {
            let list = self.mine(id).allies.clone();
            let on: Vec<String> = list
                .iter()
                .map(|a| self.ally_shown_to(id, a))
                .filter(|r| r.online)
                .map(|r| format!("{} ({})", r.name, r.world))
                .collect();
            if on.is_empty() {
                self.answer(id, "reply", "None of your allies are online.");
            } else {
                self.answer(id, "reply", &format!("Allies online: {}.", on.join(", ")));
            }
            return Ok(());
        };
        if args.len() > 1 {
            return Err("Use /ally and one name.".into());
        }
        if same(name, &me.name) {
            return Err("You can't be your own ally.".into());
        }
        let mine = self.mine(id);
        if mine.allies.iter().any(|a| same(&a.name, name)) {
            return Err(format!("{name} is already your ally."));
        }
        if mine.allies.len() >= MAX_ALLIES {
            return Err(format!("You can have {MAX_ALLIES} allies at most."));
        }
        let other = self
            .named(name)
            .ok_or_else(|| format!("No one is called {name}."))?;
        let ally = Ally {
            id: other.persona,
            name: other.name.clone(),
            note: String::new(),
        };
        self.mine(id).allies.push(ally.clone());
        if let Some(s) = self.saver() {
            s.save_ally(me.persona, ally.id, Some(ally));
        }
        self.answer(id, "reply", &format!("{} is your ally now.", other.name));
        self.send_allies(id);
        Ok(())
    }

    /// Sets or clears the note on an ally (/allynote).
    pub(super) fn ally_note(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let Some(name) = args.first() else {
            return Err(format!("Use {ALLY_NOTE_HELP}."));
        };
        let persona = self.person(id).persona;
        let note = args[1..].join(" ");
        let Some(ally) = self.mine(id).allies.iter_mut().find(|a| same(&a.name, name)) else {
            return Err(format!("You have no ally called {name}."));
        };
        if note.chars().count() > MAX_ALLY_NOTE {
            return Err(format!("A note can be {MAX_ALLY_NOTE} characters at most."));
        }
        ally.note = note.clone();
        let ally = ally.clone();
        if let Some(s) = self.saver() {
            s.save_ally(persona, ally.id, Some(ally.clone()));
        }
        let text = if note.is_empty() {
            format!("You cleared your note on {}.", ally.name)
        } else {
            format!("Your note on {}: {note}", ally.name)
        };
        self.answer(id, "reply", &text);
        self.send_allies(id);
        Ok(())
    }

    /// Stops keeping a character as an ally (/unally).
    pub(super) fn unally(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name] = args else {
            return Err("Use /unally and one name.".into());
        };
        let persona = self.person(id).persona;
        let mine = self.mine(id);
        let Some(i) = mine.allies.iter().position(|a| same(&a.name, name)) else {
            return Err(format!("You have no ally called {name}."));
        };
        let gone = mine.allies.remove(i);
        if let Some(s) = self.saver() {
            s.save_ally(persona, gone.id, None);
        }
        self.answer(id, "reply", &format!("{} is no longer your ally.", gone.name));
        self.send_allies(id);
        Ok(())
    }

    /// The handle of an account, from any of its characters.
    fn handle_of(&self, user: i64) -> String {
        self.social
            .people
            .values()
            .find(|p| p.user_id == user)
            .map(|p| p.handle.clone())
            .unwrap_or_default()
    }

    /// How a friend looks to a player: where it's playing now, or where it was last.
    fn friend_shown_to(&self, user: i64) -> FriendRow {
        let mut row = FriendRow {
            handle: self.handle_of(user),
            ..FriendRow::default()
        };
        if let Some(o) = self.playing_as(user).first() {
            row.online = true;
            row.here = true;
            row.character = self.person(*o).name;
            row.world = self.world.name.clone();
            row.zone = self
                .social
                .players
                .get(o)
                .map(|m| m.zone_name.clone())
                .unwrap_or_default();
            row.level = self.player(*o).map_or(1, |p| p.level.max(1));
        } else if let Some(s) = self.social.seen.get(&user) {
            row.character = s.character.clone();
            row.world = self.world.name.clone();
            row.zone = s.zone.clone();
            row.level = s.level;
            row.seen_at = s.seen_at.clone();
        }
        row
    }

    /// Tells a player its account's friends as they are now.
    pub(super) fn send_friends(&mut self, id: i64) {
        let user = self.person(id).user_id;
        let friends: Vec<FriendRow> = self
            .social
            .friends
            .iter()
            .filter(|f| f.0 == user && user != 0)
            .map(|f| self.friend_shown_to(f.1))
            .collect();
        self.send(id, &ServerMessage::Friends(FriendsFromServer { friends }));
    }

    /// Who's playing that counts a player's account as a friend.
    fn friends_of(&self, id: i64) -> Vec<i64> {
        let user = self.person(id).user_id;
        self.social
            .players
            .keys()
            .copied()
            .filter(|o| {
                let u = self.person(*o).user_id;
                u != user && self.social.are_friends(u, user)
            })
            .collect()
    }

    /// Tells everyone playing who counts a player's account as a friend that it's come online or
    /// gone offline, unless it's still playing another character, and sends them their friends.
    fn friend_came(&mut self, id: i64, online: bool) {
        let me = self.person(id);
        if me.user_id == 0 || !online && self.playing_as(me.user_id).iter().any(|o| *o != id) {
            return;
        }
        for o in self.friends_of(id) {
            let text = if online {
                format!(
                    "Your friend {} has come online as {} in {}.",
                    me.handle, me.name, self.world.name
                )
            } else {
                format!("Your friend {} has gone offline.", me.handle)
            };
            self.answer(o, "status", &text);
            self.send_friends(o);
        }
    }

    /// Sends everyone who counts a player's account as a friend their friends again, as its zone
    /// or level has changed.
    pub(super) fn friend_changed(&mut self, id: i64) {
        for o in self.friends_of(id) {
            self.send_friends(o);
        }
    }

    /// Asks an account to be friends, by its handle, or agrees to its asking (/friend), a stand-in
    /// for the friends page.
    pub(super) fn befriend(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [handle] = args else {
            return Err("Use /friend and one account's handle.".into());
        };
        let me = self.person(id);
        if me.user_id == 0 {
            return Err("Your character has no account to keep friends.".into());
        }
        let other = self
            .social
            .people
            .values()
            .find(|p| p.user_id != 0 && same(&p.handle, handle))
            .cloned()
            .ok_or_else(|| format!("No account is called {handle}."))?;
        if other.user_id == me.user_id {
            return Err("You can't be your own friend.".into());
        }
        if self.social.are_friends(me.user_id, other.user_id) {
            return Err(format!("{} is your friend already.", other.handle));
        }
        if self.social.asks.contains(&(other.user_id, me.user_id)) {
            let (a, b) = (me.user_id, other.user_id);
            self.social.asks.retain(|x| *x != (a, b) && *x != (b, a));
            self.social.friends.push((a, b));
            self.social.friends.push((b, a));
            if let Some(s) = self.saver() {
                s.save_friends(a, b, true);
            }
            self.answer(id, "reply", &format!("You and {} are friends now.", other.handle));
            self.send_friends(id);
            for o in self.playing_as(b) {
                self.answer(o, "status", &format!("You and {} are friends now.", me.handle));
                self.send_friends(o);
            }
            return Ok(());
        }
        if !self.social.asks.contains(&(me.user_id, other.user_id)) {
            self.social.asks.push((me.user_id, other.user_id));
            if let Some(s) = self.saver() {
                s.save_friend_ask(me.user_id, other.user_id);
            }
        }
        let text = format!(
            "You asked {} to be friends. They can say /friend {} to agree.",
            other.handle, me.handle
        );
        self.answer(id, "reply", &text);
        for o in self.playing_as(other.user_id) {
            let text = format!(
                "{} asks to be friends. Say /friend {} to agree.",
                me.handle, me.handle
            );
            self.answer(o, "status", &text);
        }
        Ok(())
    }

    /// Stops two accounts being friends (/unfriend).
    pub(super) fn unfriend(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [handle] = args else {
            return Err("Use /unfriend and one account's handle.".into());
        };
        let me = self.person(id).user_id;
        let other = self
            .social
            .friends
            .iter()
            .filter(|f| f.0 == me && me != 0)
            .map(|f| f.1)
            .find(|u| same(&self.handle_of(*u), handle))
            .ok_or_else(|| format!("{handle} isn't your friend."))?;
        self.social
            .friends
            .retain(|f| *f != (me, other) && *f != (other, me));
        if let Some(s) = self.saver() {
            s.save_friends(me, other, false);
        }
        let name = self.handle_of(other);
        self.answer(id, "reply", &format!("{name} is no longer your friend."));
        self.send_friends(id);
        for o in self.playing_as(other) {
            self.send_friends(o);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_is_cleaned_and_cut() {
        assert_eq!(clean_chat("  hi\tthere\n "), "hi there");
        assert_eq!(clean_chat(&"a".repeat(300)).len(), MAX_CHAT);
    }

    #[test]
    fn a_player_can_say_five_lines_at_once_then_one_each_two_seconds() {
        let mut m = Mine::default();
        assert!((0..5).all(|_| m.allow(0.0)));
        assert!(!m.allow(0.0));
        assert!(!m.allow(1.0));
        assert!(m.allow(2.5));
    }
}
