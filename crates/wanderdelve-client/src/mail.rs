//! Your mail, as the server says it: the mailboxes on your continent, how many letters you
//! haven't read, and, while it's open at a mailbox or an NPC that handles it, your letters. A
//! letter carries copper and items to take, can ask to be paid for its items, cash on delivery,
//! and goes back to whoever sent it when it runs out. Letters you send carry copper. Postage is 30
//! copper, and 30 more for each item after the first.

use wanderdelve_protocol::messages::{MailLetter, Mailbox, ServerMessage};

/// Postage, in copper: 30, and 30 more for each item after the first.
pub const POSTAGE: i64 = 30;

/// How near a mailbox you have to stand to use it, in feet: the server lets you a little farther,
/// from its edge.
pub const MAILBOX_REACH_FT: f64 = 15.0;

/// What the server last said of your mail.
#[derive(Debug, Default)]
pub struct Mail {
    pub mailboxes: Vec<Mailbox>,
    pub unread: i64,
    /// Whether it's open, and your letters while it is, newest first.
    pub open: bool,
    pub letters: Vec<MailLetter>,
    /// Whether the letter you were writing has just gone.
    pub sent: bool,
}

impl Mail {
    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Mailboxes(m) => self.mailboxes = m.mailboxes.clone(),
            ServerMessage::NewMail(m) => self.unread = m.unread,
            ServerMessage::Mail(m) => {
                self.open = m.open;
                self.letters = if m.open { m.letters.clone() } else { Vec::new() };
                self.sent |= m.sent;
            }
            // Another continent has its own mailboxes, which the server sends as you arrive.
            ServerMessage::Welcome(_) | ServerMessage::NewLayer(_) => self.mailboxes.clear(),
            _ => {}
        }
    }

    /// The mailbox within reach of `at`, a place as x, y and z, nearest first.
    pub fn mailbox_near(&self, at: [f64; 3]) -> Option<&Mailbox> {
        self.mailboxes
            .iter()
            .map(|b| (b, (b.at[0] - at[0]).hypot(b.at[1] - at[2])))
            .filter(|(_, gap)| *gap <= MAILBOX_REACH_FT)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(b, _)| b)
    }
}

/// Postage for a letter with `items` on it.
pub fn postage_for(items: usize) -> i64 {
    POSTAGE * items.max(1) as i64
}

/// Copper as gold, silver and copper: `1g 20s 5c`, leaving out what's none.
pub fn coin_words(copper: i64) -> String {
    let (g, s, c) = (copper / 10_000, copper / 100 % 100, copper % 100);
    let words: Vec<String> = [(g, "g"), (s, "s"), (c, "c")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, kind)| format!("{n}{kind}"))
        .collect();
    if words.is_empty() {
        "0c".into()
    } else {
        words.join(" ")
    }
}

/// Copper from gold, silver and copper as typed, reading what isn't a number as none.
pub fn copper_of(gold: &str, silver: &str, copper: &str) -> i64 {
    let n = |s: &str| s.trim().parse::<i64>().unwrap_or(0).max(0);
    n(gold) * 10_000 + n(silver) * 100 + n(copper)
}

/// What a letter has on it, in a few words: what it asks, its copper and its items.
pub fn letter_has(letter: &MailLetter) -> String {
    let mut parts = Vec::new();
    if letter.cod > 0 {
        parts.push(format!("COD {}", coin_words(letter.cod)));
    }
    if letter.gold > 0 {
        parts.push(coin_words(letter.gold));
    }
    match letter.items.len() {
        0 => {}
        1 => parts.push("1 item".into()),
        n => parts.push(format!("{n} items")),
    }
    parts.join(", ")
}

/// Whether a letter has nothing left on it, so it can be deleted.
pub fn is_empty(letter: &MailLetter) -> bool {
    letter.gold == 0 && letter.items.is_empty()
}

/// How long till a letter goes back, or for one that's come back, is deleted, from `now` in
/// seconds since 1970: in days, or hours within the last day.
pub fn expires_in(expires_at: &str, now: f64) -> Option<String> {
    let at = wanderdelve_server::stamps::parse_stamp(expires_at)?.0 as f64 / 1e9;
    let hours = ((at - now) / 3600.0).max(0.0);
    Some(if hours >= 24.0 {
        let days = (hours / 24.0).floor() as i64;
        if days == 1 {
            "1 day".into()
        } else {
            format!("{days} days")
        }
    } else if hours >= 1.0 {
        let hours = hours.floor() as i64;
        if hours == 1 {
            "1 hour".into()
        } else {
            format!("{hours} hours")
        }
    } else {
        "under an hour".into()
    })
}
