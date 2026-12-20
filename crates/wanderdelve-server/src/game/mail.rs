//! Mail (game/mail.go, with what Rails' letters did): characters send each other letters, from a
//! mailbox (a placed object tagged "mailbox") or an NPC that handles mail. A letter has a subject,
//! a body, copper and up to MAX_ITEMS items, which leave the sender's bags as it's sent and are
//! the recipient's from then on. It arrives at once. A letter can instead ask copper for its items,
//! cash on delivery. One left LIFETIME goes back to its sender, and one that's come back, or is
//! from an NPC, is deleted after LIFETIME; one asking cash on delivery goes back after
//! COD_LIFETIME unless it's paid. Quests mail rewards from NPCs, some after a delay.
//!
//! A player's characters share one mailbox: a letter to any of them is for them all, and any of
//! them can read it, take from it or send it back. A character from Rails has its own.
//!
//! The game keeps every letter in memory, read from the save file as it starts. A change to a
//! letter saves with its player's gear, so the save file has both or neither.

use std::collections::BTreeMap;

use wanderdelve_combat::loot::coin_words;
use wanderdelve_combat::{SECOND, Time, distance};
use wanderdelve_protocol::messages::{
    MailFromServer, MailLetter, Mailbox, MailboxesFromServer, NewMailFromServer, SendMailFromClient,
    ServerMessage,
};
use wanderdelve_protocol::rails::Entry;
use wanderdelve_saves::KeptLetter;
use wanderdelve_world::gathering::Station;
use wanderdelve_world::quests::RewardMail;

use super::Game;
use super::achievements::Deed;
use super::death::{carried_entry, gear_of, kept_entry};
use super::layer::Layer;
use crate::stamps::{parse_stamp, stamp};

/// How near a mailbox's edge you read and send mail, in feet.
pub const MAIL_REACH_FT: f64 = 15.0;
/// How near an NPC you talk to it, and so read your mail at it.
pub const TALK_REACH_FT: f64 = 20.0;
/// Copper a letter costs, and each item on it after the first.
pub const POSTAGE: i64 = 30;
pub const MAX_ITEMS: usize = 12;
pub const MAX_SUBJECT: usize = 64;
pub const MAX_BODY: usize = 1000;
/// Letters a character can have; sending to a full mailbox is refused.
pub const INBOX: usize = 100;
pub const LIFETIME: i64 = 30 * 24 * 3600;
pub const COD_LIFETIME: i64 = 3 * 24 * 3600;
/// How often letters whose time is up are seen to, in seconds.
pub const EXPIRE_EVERY: f64 = 60.0;

/// What a letter with n items costs to send.
pub fn postage_for(n: usize) -> i64 {
    POSTAGE * n.max(1) as i64
}

/// The game's mail: every letter by id, where each player has its mail open, and what's waiting
/// on the game: NPCs asked to open mail, and letters coming, by when.
#[derive(Default)]
pub struct Mail {
    pub letters: BTreeMap<i64, KeptLetter>,
    pub open: BTreeMap<i64, String>,
    pub opening: Vec<(i64, i64)>,
    pub coming: Vec<(Time, i64)>,
    pub expired_at: f64,
    /// Whose mailbox each player's character reads, as its player's persona: one not here has its
    /// own.
    pub boxes: BTreeMap<i64, i64>,
}

impl Mail {
    /// Takes in the letters the save file keeps.
    pub fn new(letters: Vec<KeptLetter>) -> Mail {
        Mail {
            letters: letters.into_iter().map(|l| (l.id, l)).collect(),
            ..Mail::default()
        }
    }

    fn next_id(&self) -> i64 {
        self.letters.keys().next_back().map_or(1, |n| n + 1)
    }

    /// The mailbox a character reads: its player's, or its own.
    pub fn mailbox(&self, id: i64) -> i64 {
        self.boxes.get(&id).copied().unwrap_or(id)
    }

    /// Whether a letter's in a character's mailbox, having reached it by `now`.
    pub fn holds(&self, l: &KeptLetter, id: i64, now: Time) -> bool {
        self.mailbox(l.recipient) == self.mailbox(id) && arrived(l, now)
    }

    /// The letters in a character's mailbox that have reached it by `now`, newest first.
    pub fn letters_of(&self, id: i64, now: Time) -> Vec<&KeptLetter> {
        let mut out: Vec<&KeptLetter> = self.letters.values().filter(|l| self.holds(l, id, now)).collect();
        out.sort_by(|a, b| b.sent_at.cmp(&a.sent_at).then(b.id.cmp(&a.id)));
        out
    }

    pub fn unread(&self, id: i64, now: Time) -> i64 {
        self.letters_of(id, now).iter().filter(|l| !l.read).count() as i64
    }

    /// Adds a letter, giving it the next id.
    pub fn post(&mut self, mut l: KeptLetter) -> KeptLetter {
        l.id = self.next_id();
        if l.key.is_empty() {
            l.key = format!("letter-{}", l.id);
        }
        self.letters.insert(l.id, l.clone());
        l
    }
}

fn arrived(l: &KeptLetter, now: Time) -> bool {
    parse_stamp(&l.sent_at).is_none_or(|t| !now.before(t))
}

pub(super) fn after(now: Time, secs: i64) -> String {
    stamp(now.add(secs * SECOND))
}

impl Layer {
    /// The game's time, as combat keeps it.
    fn mail_now(&self) -> Time {
        super::time_of((self.clock)())
    }

    /// Mails a player the letter a quest it handed in sends, from an NPC by name, telling it once
    /// it's come.
    pub(super) fn send_reward_mail(&mut self, id: i64, m: &RewardMail) {
        let now = self.mail_now();
        let delay = m.delay.max(0);
        let items = m
            .items
            .iter()
            .map(|it| Entry {
                item: it.item.clone(),
                count: it.amount(),
                ..Entry::default()
            })
            .collect();
        let at = now.add(delay * SECOND);
        let l = self.mail.post(KeptLetter {
            from_name: m.from.clone(),
            recipient: id,
            subject: m.subject.clone(),
            body: m.body.clone(),
            gold: m.money,
            items,
            sent_at: stamp(at),
            expires_at: after(at, LIFETIME),
            ..KeptLetter::default()
        });
        if let Some(saver) = &self.saver {
            saver.save_letters(vec![l], None);
        }
        self.mail.coming.push((at, id));
        if delay > 0 {
            let text = format!("{} will send you a letter.", m.from);
            let m = ServerMessage::Log(wanderdelve_protocol::messages::LogFromServer {
                kind: "status".into(),
                text,
            });
            wanderdelve_combat::CombatState::send(self, id, &m);
        }
    }
}

impl Game {
    fn now_time(&self) -> Time {
        self.time()
    }

    fn mail(&mut self) -> &mut Mail {
        &mut self.combat.state.mail
    }

    /// Tells a player entering where the mailboxes on its continent are, and that it has unread
    /// mail, if it has.
    pub(super) fn greet_mail(&mut self, id: i64) {
        let Some(continent) = self.combat.get(id).map(|u| u.body.continent.clone()) else {
            return;
        };
        let boxes = self.combat.mailboxes(&continent);
        if !boxes.is_empty() {
            let mailboxes = boxes
                .iter()
                .enumerate()
                .map(|(i, b)| Mailbox {
                    key: format!("mailbox:{i}"),
                    at: [b.x, b.z],
                })
                .collect();
            self.send(id, &ServerMessage::Mailboxes(MailboxesFromServer { mailboxes }));
        }
        let n = self.combat.state.mail.unread(id, self.now_time());
        if n > 0 {
            self.send(id, &ServerMessage::NewMail(NewMailFromServer { unread: n }));
            self.answer(id, "status", "You have unread mail.");
        }
    }

    /// The mailbox a key names on a player's continent.
    fn mailbox_at(&self, id: i64, key: &str) -> Option<Station> {
        let n: usize = key.strip_prefix("mailbox:")?.parse().ok()?;
        let continent = &self.combat.get(id)?.body.continent;
        let found = self.combat.mailboxes(continent).get(n).cloned();
        found.filter(|b| self.combat.object_there(id, &b.id, [b.x, b.z]))
    }

    /// Whether where a player's mail is open is still in reach.
    fn mail_near(&self, id: i64) -> bool {
        let Some(at) = self.combat.state.mail.open.get(&id) else {
            return false;
        };
        let Some(u) = self.combat.get(id) else {
            return false;
        };
        let p = u.body.at;
        if let Some(b) = self.mailbox_at(id, at) {
            return (b.x - p[0]).hypot(b.z - p[2]) - b.edge <= MAIL_REACH_FT;
        }
        if let Some(npc) = at.strip_prefix("npc:").and_then(|n| n.parse::<i64>().ok()) {
            return self
                .combat
                .unit(npc, &u.body.continent)
                .is_some_and(|m| !m.body.dead && distance(p, m.body.at) <= TALK_REACH_FT);
        }
        false
    }

    /// Opens a player's mail at a mailbox, by its key (useObject), if it's in reach.
    pub(super) fn use_mailbox(&mut self, id: i64, key: &str) {
        if self.mailbox_at(id, key).is_none() {
            self.answer(id, "error", "You can't use that.");
            return;
        }
        self.open_mail(id, key);
    }

    /// Opens the mail of players who asked an NPC that handles it.
    pub(super) fn open_asked_mail(&mut self) {
        for (id, npc) in std::mem::take(&mut self.mail().opening) {
            self.open_mail(id, &format!("npc:{npc}"));
        }
    }

    /// Opens a player's mail where `at` says, and shows its letters.
    fn open_mail(&mut self, id: i64, at: &str) {
        if self.combat.fallen(id) {
            let why = self.combat.dead_message(id);
            self.answer(id, "error", why);
            return;
        }
        let before = self.mail().open.insert(id, at.to_string());
        if !self.mail_near(id) {
            match before {
                Some(b) => self.mail().open.insert(id, b),
                None => self.mail().open.remove(&id),
            };
            self.answer(id, "error", "You're too far away to check your mail.");
            return;
        }
        self.show_mail(id, false);
        self.count_unread(id);
    }

    /// Sends a player its open mail, saying with `sent` that the letter it was writing has gone.
    fn show_mail(&mut self, id: i64, sent: bool) {
        let now = self.now_time();
        let open = self.combat.state.mail.open.contains_key(&id);
        let mut letters = Vec::new();
        for r in self.combat.state.mail.letters_of(id, now) {
            let items = r
                .items
                .iter()
                .enumerate()
                .filter_map(|(n, e)| {
                    Some(
                        self.combat
                            .shown_item(id, &format!("mail:{n}"), &carried_entry(e)?),
                    )
                })
                .collect();
            letters.push(MailLetter {
                id: r.id,
                from: self.sender_name(r),
                subject: r.subject.clone(),
                body: r.body.clone(),
                gold: r.gold,
                items,
                read: r.read,
                returned: r.returned,
                sent_at: r.sent_at.clone(),
                expires_at: r.expires_at.clone(),
                from_npc: r.sender == 0,
                cod: r.cod,
            });
        }
        let m = MailFromServer { open, letters, sent };
        self.send(id, &ServerMessage::Mail(m));
    }

    /// Who a letter's from, by name.
    fn sender_name(&self, r: &KeptLetter) -> String {
        if r.sender == 0 {
            return r.from_name.clone();
        }
        self.social
            .people
            .get(&r.sender)
            .map_or_else(|| r.from_name.clone(), |p| p.name.clone())
    }

    /// Tells a player how many of its letters are unread.
    fn count_unread(&mut self, id: i64) {
        let unread = self.combat.state.mail.unread(id, self.now_time());
        self.send(id, &ServerMessage::NewMail(NewMailFromServer { unread }));
    }

    /// Closes a player's mail (closeMail).
    pub(super) fn close_mail(&mut self, id: i64) {
        if self.mail().open.remove(&id).is_some() {
            self.send(id, &ServerMessage::Mail(MailFromServer::default()));
        }
    }

    /// Sees to mail as the game ticks: closes the mail of players who've walked away, tells
    /// players of letters that have come, and sends back or deletes letters whose time is up.
    pub(super) fn check_mail(&mut self, secs: f64) {
        let open: Vec<i64> = self.combat.state.mail.open.keys().copied().collect();
        for id in open {
            if !self.mail_near(id) {
                self.close_mail(id);
            }
        }
        let now = self.now_time();
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.mail().coming)
            .into_iter()
            .partition(|(at, _)| !now.before(*at));
        self.mail().coming = later;
        for (_, id) in due {
            self.mail_arrived(id);
        }
        if secs - self.combat.state.mail.expired_at >= EXPIRE_EVERY {
            self.mail().expired_at = secs;
            self.expire_mail(now);
        }
    }

    /// Tells a character a letter's come, if it's playing, and shows its mail again if it's open.
    fn mail_arrived(&mut self, to: i64) {
        let id = self.reading(to);
        if !self.combat.present(id) {
            return;
        }
        let unread = self.combat.state.mail.unread(id, self.now_time());
        self.send(id, &ServerMessage::NewMail(NewMailFromServer { unread }));
        self.answer(id, "status", "You have new mail.");
        if self.combat.state.mail.open.contains_key(&id) {
            self.show_mail(id, false);
        }
    }

    /// Sends back the letters whose time is up that can go back, and deletes the rest.
    fn expire_mail(&mut self, now: Time) {
        let gone: Vec<i64> = self
            .combat
            .state
            .mail
            .letters
            .values()
            .filter(|l| parse_stamp(&l.expires_at).is_some_and(|t| !now.before(t)))
            .map(|l| l.id)
            .collect();
        for n in gone {
            let Some(l) = self.combat.state.mail.letters.get(&n).cloned() else {
                continue;
            };
            if self.can_go_back(&l) {
                self.return_letter(n, now);
            } else {
                self.drop_letter(n);
            }
        }
    }

    /// Whether a letter can go back: it hasn't come back already, and its sender's still here.
    fn can_go_back(&self, l: &KeptLetter) -> bool {
        !l.returned && l.sender != 0 && self.social.people.contains_key(&l.sender)
    }

    /// Sends a letter back to whoever sent it, with what's still on it, for LIFETIME more, and
    /// tells them.
    fn return_letter(&mut self, n: i64, now: Time) {
        let Some(l) = self.mail().letters.get_mut(&n) else {
            return;
        };
        (l.sender, l.recipient) = (l.recipient, l.sender);
        l.returned = true;
        l.read = false;
        l.cod = 0;
        l.expires_at = after(now, LIFETIME);
        let (l, to) = (l.clone(), l.recipient);
        self.keep_letters(vec![l], None);
        self.mail_arrived(to);
        self.mail_changed(to);
    }

    fn drop_letter(&mut self, n: i64) {
        let Some(l) = self.mail().letters.remove(&n) else {
            return;
        };
        if let Some(saver) = self.saver() {
            saver.drop_letter(n);
        }
        self.mail_changed(l.recipient);
    }

    /// The character here reading a character's mailbox: one of its player's, or itself.
    fn reading(&self, id: i64) -> i64 {
        let mail = &self.combat.state.mail;
        let mailbox = mail.mailbox(id);
        if mailbox == id || self.combat.present(id) {
            return id;
        }
        self.social
            .players
            .keys()
            .copied()
            .find(|o| mail.mailbox(*o) == mailbox && self.combat.present(*o))
            .unwrap_or(id)
    }

    /// Shows a player its mail again, if it's open, after a letter of its changed.
    fn mail_changed(&mut self, to: i64) {
        let id = self.reading(to);
        if self.combat.state.mail.open.contains_key(&id) && self.combat.present(id) {
            self.show_mail(id, false);
            self.count_unread(id);
        }
    }

    /// Saves letters, and with them what a player wears and carries.
    fn keep_letters(&mut self, letters: Vec<KeptLetter>, gear_of_player: Option<i64>) {
        let gear = gear_of_player.map(|id| (id, gear_of(&self.combat.bags(id))));
        if let Some(saver) = self.saver() {
            saver.save_letters(letters, gear);
        }
    }

    /// Why a player can't change its mail now, if it can't.
    fn mail_ready(&self, id: i64) -> Option<String> {
        if !self.combat.state.mail.open.contains_key(&id) {
            return Some("Your mail isn't open.".into());
        }
        if self.combat.fallen(id) {
            return Some(self.combat.dead_message(id).into());
        }
        if !self.mail_near(id) {
            return Some("You're too far away to check your mail.".into());
        }
        None
    }

    /// Checks a letter a player asks to send, and gives it, its postage and the places its items
    /// come from, or why it can't be sent.
    fn letter_from(&self, id: i64, m: &SendMailFromClient) -> Result<(KeptLetter, i64, Vec<String>), String> {
        let (to, subject, body) = (m.to.trim(), m.subject.trim(), m.body.trim());
        let mut places: Vec<String> = Vec::new();
        for p in &m.items {
            if !places.contains(p) {
                places.push(p.clone());
            }
        }
        let name = self
            .social
            .people
            .get(&id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        if to.is_empty() {
            return Err("Say who it's for.".into());
        }
        if to.eq_ignore_ascii_case(&name) {
            return Err("You can't send mail to yourself.".into());
        }
        if subject.is_empty() {
            return Err("Give it a subject.".into());
        }
        if subject.chars().count() > MAX_SUBJECT {
            return Err(format!("A subject can be {MAX_SUBJECT} characters at most."));
        }
        if body.chars().count() > MAX_BODY {
            return Err(format!("A letter can be {MAX_BODY} characters at most."));
        }
        if m.gold < 0 || m.cod < 0 {
            return Err("You can't send less than nothing.".into());
        }
        if m.cod > 0 && (m.gold > 0 || places.is_empty()) {
            return Err("A letter cash on delivery needs items, and carries no money.".into());
        }
        if places.len() > MAX_ITEMS {
            return Err(format!("A letter can carry {MAX_ITEMS} items at most."));
        }
        let bags = self.combat.bags(id);
        let mut items = Vec::new();
        for place in &places {
            let e = bags.at(place).filter(|_| place.starts_with("bag:"));
            let Some(e) = e else {
                return Err("That item isn't in your bags.".into());
            };
            if self.combat.quest_item(&e.item) {
                let (it, _) = self.combat.items().resolve(&e);
                return Err(format!("You can't mail {}.", it.name));
            }
            items.extend(kept_entry(&e));
        }
        let cost = postage_for(places.len());
        if m.gold + cost > bags.gold {
            return Err(format!(
                "You don't have enough money. Postage is {}.",
                coin_words(cost)
            ));
        }
        let l = KeptLetter {
            sender: id,
            from_name: name,
            subject: subject.into(),
            body: body.into(),
            gold: m.gold,
            cod: m.cod,
            items,
            ..KeptLetter::default()
        };
        Ok((l, cost, places))
    }

    /// Why a character can't send a letter to who it names, or who it's for.
    fn recipient(&self, id: i64, to: &str) -> Result<(i64, String), String> {
        let now = self.now_time();
        let Some(p) = self.named(to.trim()) else {
            return Err(format!("No one is called {}.", to.trim()));
        };
        let mail = &self.combat.state.mail;
        if mail.mailbox(p.id) == mail.mailbox(id) {
            return Err("You can't send mail to yourself.".into());
        }
        if self.combat.state.mail.letters_of(p.id, now).len() >= INBOX {
            return Err(format!("{}'s mailbox is full.", p.name));
        }
        if self.combat.state.mail.letters_of(id, now).len() >= INBOX {
            return Err("Your mailbox is full, so you can't send mail.".into());
        }
        Ok((p.id, p.name.clone()))
    }

    /// Sends a letter from a player's open mail (sendMail): takes its items from the player's
    /// bags and its copper and postage from its purse, and delivers it.
    pub(super) fn send_mail(&mut self, id: i64, m: &SendMailFromClient) {
        if let Some(why) = self.mail_ready(id) {
            return self.answer(id, "error", &why);
        }
        let checked = self
            .letter_from(id, m)
            .and_then(|l| Ok((l, self.recipient(id, &m.to)?)));
        let ((mut letter, cost, places), (to, name)) = match checked {
            Ok(c) => c,
            Err(why) => return self.answer(id, "error", &why),
        };
        let gold = letter.gold + cost;
        self.combat.change_bags(id, |b| {
            for p in &places {
                b.put(p, None);
            }
            b.gold -= gold;
        });
        let now = self.now_time();
        letter.recipient = to;
        letter.sent_at = stamp(now);
        letter.expires_at = after(now, if letter.cod > 0 { COD_LIFETIME } else { LIFETIME });
        let letter = self.mail().post(letter);
        self.keep_letters(vec![letter], Some(id));
        self.answer(id, "reply", &format!("Your letter to {name} is on its way."));
        if self.combat.state.mail.open.contains_key(&id) {
            self.show_mail(id, true);
        }
        self.mail_arrived(to);
    }

    /// The letter with an id in a player's mail.
    fn letter_of(&self, id: i64, n: i64) -> Option<KeptLetter> {
        let now = self.now_time();
        self.combat
            .state
            .mail
            .letters
            .get(&n)
            .filter(|l| self.combat.state.mail.holds(l, id, now))
            .cloned()
    }

    /// Takes copper or items from a letter (takeMail): "gold", an item at "mail:N", or "all",
    /// which stops at the first item that doesn't fit.
    pub(super) fn take_mail(&mut self, id: i64, n: i64, take: &str) {
        if let Some(why) = self.mail_ready(id) {
            return self.answer(id, "error", &why);
        }
        let Some(mut r) = self.letter_of(id, n) else {
            return self.answer(id, "error", "That letter's gone.");
        };
        if r.cod > 0 {
            return self.answer(id, "error", "Pay for it first.");
        }
        let mut gold = 0;
        let mut taking: Vec<usize> = Vec::new();
        if take == "gold" || take == "all" {
            gold = r.gold;
            if take == "all" {
                taking = (0..r.items.len()).collect();
            }
        } else if let Some(k) = take.strip_prefix("mail:") {
            match k.parse::<usize>() {
                Ok(k) if k < r.items.len() => taking = vec![k],
                _ => return self.answer(id, "error", "That's not on the letter."),
            }
        }
        let taking = self.fitting(id, &r.items, &taking);
        if gold == 0 && taking.is_empty() {
            let why = if take == "gold" || r.items.is_empty() {
                "There's nothing to take."
            } else {
                "Your bags are full."
            };
            return self.answer(id, "error", why);
        }
        let mut left = Vec::new();
        for (k, e) in r.items.iter().enumerate() {
            if !taking.contains(&k) {
                left.push(e.clone());
                continue;
            }
            let Some(c) = carried_entry(e) else { continue };
            let (it, _) = self.combat.items().resolve(&c);
            let it = it.clone();
            self.combat.change_bags(id, |b| b.carry(&it, &c, c.count.max(1)));
            self.answer(id, "status", &format!("You receive {}.", it.name));
        }
        if gold > 0 {
            // Only copper from an NPC counts as earned.
            self.combat.change_bags(id, |b| b.gold += gold);
            if r.sender == 0 {
                self.combat.state.achievers.deeds.push(Deed::Coin(id, gold));
            }
            self.answer(id, "status", &format!("You receive {}.", coin_words(gold)));
        }
        r.gold -= gold;
        r.items = left;
        r.read = true;
        self.mail().letters.insert(n, r.clone());
        self.keep_letters(vec![r], Some(id));
        self.show_mail(id, false);
        self.count_unread(id);
    }

    /// The first of `taking` that fit in a player's bags together, in order.
    fn fitting(&self, id: i64, entries: &[Entry], taking: &[usize]) -> Vec<usize> {
        let mut bags = self.combat.bags(id);
        let mut out = Vec::new();
        for &k in taking {
            let Some(c) = carried_entry(&entries[k]) else {
                break;
            };
            let (it, _) = self.combat.items().resolve(&c);
            if !bags.carry(&it, &c, c.count.max(1)) {
                break;
            }
            out.push(k);
        }
        out
    }

    /// Reads, pays for, sends back or deletes one of a player's letters (mailLetter).
    pub(super) fn mail_letter(&mut self, id: i64, n: i64, what: &str) {
        if let Some(why) = self.mail_ready(id) {
            return self.answer(id, "error", &why);
        }
        let Some(mut r) = self.letter_of(id, n) else {
            return self.answer(id, "error", "That letter's gone.");
        };
        match what {
            "read" if !r.read => {
                r.read = true;
                self.mail().letters.insert(n, r.clone());
                self.keep_letters(vec![r], None);
                self.show_mail(id, false);
                self.count_unread(id);
            }
            "pay" => self.pay_letter(id, r),
            "return" => {
                if !self.can_go_back(&r) {
                    return self.answer(id, "error", "That letter can't be sent back.");
                }
                let from = self.sender_name(&r);
                self.return_letter(n, self.now_time());
                self.answer(id, "reply", &format!("You sent the letter back to {from}."));
                self.show_mail(id, false);
                self.count_unread(id);
            }
            "delete" => {
                if r.gold > 0 || !r.items.is_empty() {
                    return self.answer(id, "error", "Take what's on it first, or send it back.");
                }
                self.drop_letter(n);
                self.show_mail(id, false);
                self.count_unread(id);
            }
            _ => {}
        }
    }

    /// Pays what a letter asks cash on delivery from a player's purse, and mails the copper to
    /// its sender; or, when its sender's gone, back to the payer.
    fn pay_letter(&mut self, id: i64, mut r: KeptLetter) {
        if r.cod <= 0 {
            return self.answer(id, "error", "That letter asks nothing.");
        }
        if self.combat.bags(id).gold < r.cod {
            return self.answer(id, "error", "You don't have enough money.");
        }
        let (amount, now) = (r.cod, self.now_time());
        self.combat.add_gold(id, -amount);
        self.answer(id, "status", &format!("You pay {}.", coin_words(amount)));
        r.cod = 0;
        r.expires_at = after(now, LIFETIME);
        self.mail().letters.insert(r.id, r.clone());
        let here = r.sender != 0 && self.social.people.contains_key(&r.sender);
        let payment = if here {
            let subject: String = format!("Paid on delivery: {}", r.subject)
                .chars()
                .take(MAX_SUBJECT)
                .collect();
            KeptLetter {
                sender: id,
                from_name: self
                    .social
                    .people
                    .get(&id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
                recipient: r.sender,
                subject,
                gold: amount,
                payment: true,
                ..KeptLetter::default()
            }
        } else {
            KeptLetter {
                from_name: "The post".into(),
                recipient: id,
                subject: "Your money back".into(),
                body: "The letter you paid for had gone, so here's your money back.".into(),
                gold: amount,
                ..KeptLetter::default()
            }
        };
        let payment = self.mail().post(KeptLetter {
            sent_at: stamp(now),
            expires_at: after(now, LIFETIME),
            ..payment
        });
        let to = payment.recipient;
        self.keep_letters(vec![r, payment], Some(id));
        if !here {
            self.answer(
                id,
                "error",
                "The letter you paid for had gone, so your money's coming back.",
            );
        }
        self.show_mail(id, false);
        self.mail_arrived(to);
    }
}
