//! The people you know, as the Social window shows them, in tabs. Friends are accounts: each row
//! is whichever character they play, in any world, or were last, added by name with /friend.
//! Allies are characters you keep, in every world, with a note. Party is your party, with what
//! you can do to each member and how it shares loot. Ignored is who you ignore. A party invite
//! asks to be answered, Accept or Decline, till it runs out.

use wanderdelve_protocol::messages::{
    AllyRow, ClientMessage, DismissFromClient, FriendRow, PartyFromServer, PartyMember, ServerMessage,
};

/// The most allies and friends one keeps, and the most one ignores.
pub const MAX_ALLIES: usize = 100;
pub const MAX_FRIENDS: usize = 100;
pub const MAX_IGNORED: usize = 1000;

/// The Social window's tabs, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Friends,
    Allies,
    Party,
    Ignored,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Friends, Tab::Allies, Tab::Party, Tab::Ignored];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Friends => "Friends",
            Tab::Allies => "Allies",
            Tab::Party => "Party",
            Tab::Ignored => "Ignored",
        }
    }
}

/// How a party shares loot: its rule's id and name.
pub const LOOT_RULES: [(&str, &str); 3] = [
    ("free", "Free-for-all"),
    ("round", "Round-robin"),
    ("group", "Group loot"),
];

/// The qualities group loot can roll for, at and over.
pub const QUALITIES: [&str; 5] = ["poor", "common", "uncommon", "rare", "epic"];

/// A party invite waiting for an answer: who from, and till when, in the scene's seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Invite {
    pub name: String,
    pub until: f64,
}

/// What the server last said of the people you know.
#[derive(Debug, Default)]
pub struct Social {
    pub friends: Vec<FriendRow>,
    pub allies: Vec<AllyRow>,
    pub ignored: Vec<String>,
    pub invite: Option<Invite>,
}

impl Social {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Friends(m) => self.friends = sorted_friends(&m.friends),
            ServerMessage::Allies(m) => self.allies = sorted_allies(&m.allies),
            ServerMessage::Ignores(m) => self.ignored = m.names.clone(),
            ServerMessage::PartyInvite(m) => {
                self.invite = Some(Invite {
                    name: m.name.clone(),
                    until: now + m.seconds,
                });
            }
            // Joining a party answers its invite.
            ServerMessage::Party(m) if !m.members.is_empty() => self.invite = None,
            _ => {}
        }
    }

    /// The invite still waiting at `now`, dropping one that's run out.
    pub fn invite_at(&mut self, now: f64) -> Option<&Invite> {
        if self.invite.as_ref().is_some_and(|i| i.until <= now) {
            self.invite = None;
        }
        self.invite.as_ref()
    }
}

/// Friends online first, then by handle.
pub fn sorted_friends(friends: &[FriendRow]) -> Vec<FriendRow> {
    let mut out = friends.to_vec();
    out.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.handle.cmp(&b.handle)));
    out
}

/// Allies online first, then by name.
pub fn sorted_allies(allies: &[AllyRow]) -> Vec<AllyRow> {
    let mut out = allies.to_vec();
    out.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.name.cmp(&b.name)));
    out
}

/// What a row says of an ally: its level, class, world and zone, or that it's offline.
pub fn ally_where(ally: &AllyRow) -> String {
    if !ally.online {
        return "offline".into();
    }
    let level = (ally.level > 0).then(|| format!("Level {}", ally.level));
    let who = join(&[level.as_deref().unwrap_or(""), &ally.class], " ");
    let place = join(&[&ally.world, &ally.zone], ", ");
    if who.is_empty() || place.is_empty() {
        return format!("{who}{place}");
    }
    format!("{who}, in {place}")
}

/// What a row says of a friend: who they're playing, at what level and where, or when they were
/// last on and as whom. `now` is the time in seconds since 1970.
pub fn friend_where(friend: &FriendRow, now: f64) -> String {
    if !friend.online && friend.seen_at.is_empty() {
        return "hasn't played yet".into();
    }
    let character = if friend.character.is_empty() {
        "a deleted character"
    } else {
        &friend.character
    };
    let place = join(&[&friend.zone, &friend.world], ", ");
    let mut who = format!("{character}, level {}", friend.level);
    if !place.is_empty() {
        who += &format!(", in {place}");
    }
    if friend.online {
        return who;
    }
    let seen = wanderdelve_server::stamps::parse_stamp(&friend.seen_at).map(|t| t.0 as f64 / 1e9);
    match seen {
        Some(seen) => format!("last on {} as {who}", time_ago(now - seen)),
        None => format!("last on as {who}"),
    }
}

/// How long ago something was, `seconds` back, roughly: minutes, hours or days.
pub fn time_ago(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor().max(0.0) as i64;
    if minutes < 60 {
        return if minutes <= 1 {
            "a minute ago".into()
        } else {
            format!("{minutes} minutes ago")
        };
    }
    let hours = minutes / 60;
    if hours < 24 {
        return if hours == 1 {
            "an hour ago".into()
        } else {
            format!("{hours} hours ago")
        };
    }
    let days = hours / 24;
    if days == 1 {
        "a day ago".into()
    } else {
        format!("{days} days ago")
    }
}

/// How a party shares loot, in words.
pub fn loot_words(party: &PartyFromServer) -> String {
    match party.loot.as_str() {
        "free" => "Free-for-all: anyone takes anything.".into(),
        "round" => "Round-robin: each kill's loot is one member's, in turn.".into(),
        _ => format!(
            "Group loot: round-robin, with need or greed rolls for {} and better.",
            threshold_of(party)
        ),
    }
}

/// The quality group loot rolls for, at and over.
pub fn threshold_of(party: &PartyFromServer) -> &str {
    if party.threshold.is_empty() {
        "uncommon"
    } else {
        &party.threshold
    }
}

/// The party's loot rule's id, group loot when it doesn't say.
pub fn rule_of(party: &PartyFromServer) -> &str {
    if party.loot.is_empty() {
        "group"
    } else {
        &party.loot
    }
}

/// The command that sets a party's loot to `rule`, rolling for `threshold` under group loot.
pub fn loot_command(rule: &str, threshold: &str) -> String {
    if rule == "group" {
        format!("/loot group {threshold}")
    } else {
        format!("/loot {rule}")
    }
}

/// How a member's row reads: their name, and whether they lead, are you, are a hireling, or are
/// away.
pub fn member_line(party: &PartyFromServer, member: &PartyMember, you: i64) -> String {
    let tags: Vec<&str> = [
        (member.id == party.leader, "leader"),
        (member.id == you, "you"),
        (member.hireling, "hireling"),
        (!member.online, "away"),
    ]
    .into_iter()
    .filter_map(|(on, tag)| on.then_some(tag))
    .collect();
    if tags.is_empty() {
        member.name.clone()
    } else {
        format!("{} ({})", member.name, tags.join(", "))
    }
}

/// What you can do to a party member: each a button's words and the command it sends. A hireling
/// is dismissed instead (`dismissal`).
pub fn member_actions(party: &PartyFromServer, member: &PartyMember, you: i64) -> Vec<(String, String)> {
    if member.id == you {
        return vec![("Leave party".into(), "/leave".into())];
    }
    let mut out = Vec::new();
    if member.hireling {
        return out;
    }
    if party.leader == you && member.online {
        out.push((
            format!("Make {} leader", member.name),
            format!("/promote {}", member.name),
        ));
    }
    if party.leader == you {
        out.push((format!("Kick {}", member.name), format!("/kick {}", member.name)));
    }
    out
}

/// The button that dismisses a hireling from the party you lead, its words and what it sends.
pub fn dismissal(party: &PartyFromServer, member: &PartyMember, you: i64) -> Option<(String, ClientMessage)> {
    (member.hireling && party.leader == you).then(|| {
        (
            format!("Dismiss {}", member.name),
            ClientMessage::Dismiss(DismissFromClient { id: member.id }),
        )
    })
}

/// Whether you can invite: with no party, or as its leader.
pub fn can_invite(party: Option<&PartyFromServer>, you: i64) -> bool {
    party.is_none_or(|p| p.members.is_empty() || p.leader == you)
}

/// What the invite prompt says, with `left` seconds to answer.
pub fn invite_line(name: &str, left: f64) -> String {
    format!(
        "{name} invites you to a party. ({} s)",
        left.max(0.0).ceil() as i64
    )
}

fn join(parts: &[&str], with: &str) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(with)
}
