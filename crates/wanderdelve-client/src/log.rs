//! The log on the play screen, as the old client's `play/log.js` keeps it: lines of what's
//! happened and what's said, in tabs. Each type of line goes to one tab, and a tab you're not on
//! marks itself unread for the types it flashes for. Each character you've whispered with lately
//! has a tab of their own. This is what it holds; `screens/playing.rs` draws it.

use std::collections::VecDeque;

use wanderdelve_protocol::messages::{
    ChatFromClient, ClientMessage, CommandFromClient, EmoteFromClient, ServerMessage,
};

/// How many lines a tab keeps, and how many typed lines are kept to step back through.
pub const LINES: usize = 200;
const TYPED: usize = 50;
/// A whisper tab goes this long after its last line, unless it's open.
pub const WHISPER_S: f64 = 600.0;

/// What a line is, which colours it and picks its tab: reply, an answer to what you typed or did;
/// status, what's happened to you or the world; error; combat, what's landed in a fight; debug,
/// the server's combat debug lines; and each kind of chat.
pub const TYPES: [&str; 11] = [
    "reply", "status", "error", "combat", "debug", "say", "yell", "zone", "world", "party", "whisper",
];

/// A line's type, as one of TYPES: the server's older `system` and anything else unknown are
/// statuses.
pub fn type_of(kind: &str) -> &'static str {
    TYPES.iter().find(|t| **t == kind).copied().unwrap_or("status")
}

/// A tab: its id and name, the types of line it holds, the kinds of chat you can say in it (the
/// first said first), and the types that mark it unread while you're on another.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: String,
    pub name: String,
    types: Vec<&'static str>,
    kinds: Vec<&'static str>,
    flashes: Vec<&'static str>,
    /// The kind of chat a line with no slash goes as here.
    pub kind: &'static str,
    /// Who a whisper tab's lines go to.
    pub to: String,
    pub lines: VecDeque<Line>,
    pub unread: bool,
    /// When a whisper tab last had a line.
    last: f64,
}

/// A line in a tab: its text, its type, and who said it, empty for you or no one.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub kind: &'static str,
    pub who: String,
}

fn tab(
    id: &str,
    name: &str,
    types: &[&'static str],
    kinds: &[&'static str],
    flashes: &[&'static str],
) -> Tab {
    Tab {
        id: id.into(),
        name: name.into(),
        types: types.to_vec(),
        kinds: kinds.to_vec(),
        flashes: flashes.to_vec(),
        kind: kinds[0],
        to: String::new(),
        lines: VecDeque::new(),
        unread: false,
        last: 0.0,
    }
}

/// The log: its tabs, the one open, and who last whispered you.
#[derive(Debug, Clone, PartialEq)]
pub struct Log {
    pub tabs: Vec<Tab>,
    pub open: usize,
    pub reply_to: String,
    pub typed: Typed,
    /// What's in the box you type in, while it's open.
    pub typing: Option<String>,
    /// The zone and location you're in, by id, to name them as you walk into new ones.
    zone: String,
    location: String,
    /// Whether bad words others say are masked, and a choice /filter made, for play to keep.
    pub filter: bool,
    pub filter_set: Option<bool>,
    /// A problem report /bug asked for, its note or empty to open the window, for play to take.
    pub report: Option<String>,
    /// The lines added since play last took them, for a phone to show as chat stays hidden.
    fresh: Vec<Line>,
    /// The box to type in is to take the keyboard, as it does on a phone on opening.
    pub focus_box: bool,
    /// On a phone, Close beside the box was tapped: chat's to be put away.
    pub put_away: bool,
}

impl Default for Log {
    fn default() -> Log {
        Log {
            tabs: vec![
                tab(
                    "log",
                    "Log",
                    &["reply", "status", "error", "say", "yell"],
                    &["say", "yell"],
                    &["error"],
                ),
                tab("combat", "Combat", &["combat", "debug"], &["say", "yell"], &[]),
                tab("zone", "Zone", &["zone"], &["zone"], &["zone"]),
                tab("world", "World", &["world"], &["world"], &["world"]),
                tab("party", "Party", &["party"], &["party"], &["party"]),
            ],
            open: 0,
            reply_to: String::new(),
            typed: Typed::default(),
            typing: None,
            zone: String::new(),
            location: String::new(),
            filter: true,
            filter_set: None,
            report: None,
            fresh: Vec::new(),
            focus_box: false,
            put_away: false,
        }
    }
}

impl Log {
    /// Takes in what the server said, `you` your id and `now` the time in seconds: its log
    /// lines, chat, emotes, and what you walk into, gain and earn.
    pub fn hear(&mut self, message: &ServerMessage, you: i64, now: f64) {
        match message {
            ServerMessage::Log(m) => self.add(m.text.clone(), &m.kind, ""),
            ServerMessage::Refused(m) if !m.why.is_empty() => {
                let said = refused_line(&m.why);
                // Pressing again only says it again.
                let last = self.tabs[0].lines.back().map(|l| l.text.as_str());
                if last != Some(said.as_str()) {
                    self.add(said, "error", "");
                }
            }
            // The restart warnings are kept in the log; the last few seconds count down at the
            // top of the screen.
            ServerMessage::Restarting(m) if m.r#in >= 10 => {
                self.add(crate::records::restart_words(m.r#in), "status", "")
            }
            ServerMessage::Chat(m) => {
                let text = if self.filter && m.id != you {
                    crate::chat_filter::censored(&m.text)
                } else {
                    m.text.clone()
                };
                if m.kind == "whisper" {
                    self.whisper(&m.name, &m.to, &text, m.id == you, now)
                } else {
                    let who = if m.id == you { "" } else { m.name.as_str() };
                    self.add(chat_line(&m.kind, &m.name, &text), &m.kind, who);
                }
            }
            ServerMessage::Emote(m) => {
                let who = if m.id == you { "" } else { m.name.as_str() };
                self.add(emote_line(&m.name, &m.expression), "say", who);
            }
            ServerMessage::Zone(m) => {
                if m.zone != self.zone {
                    self.zone = m.zone.clone();
                    if !m.name.is_empty() {
                        self.add(format!("You're in {} now.", m.name), "status", "");
                    }
                }
                if m.location != self.location {
                    self.location = m.location.clone();
                    if !m.location_name.is_empty() {
                        self.add(format!("You've come to {}.", m.location_name), "status", "");
                    }
                }
            }
            ServerMessage::Xp(m) if m.gained > 0 => {
                let line = if m.bonus > 0 {
                    format!("You gain {} experience ({} rested bonus).", m.gained, m.bonus)
                } else {
                    format!("You gain {} experience.", m.gained)
                };
                self.add(line, "status", "");
            }
            ServerMessage::Achievement(m) => {
                self.add(format!("Achievement earned: {}.", m.name), "status", "")
            }
            ServerMessage::AchievementsCaughtUp(m) => {
                let what = if m.count == 1 {
                    "achievement"
                } else {
                    "achievements"
                };
                self.add(format!("You earned {} {what}.", m.count), "status", "");
            }
            ServerMessage::Discovered(m) if !m.name.is_empty() => {
                self.add(format!("Discovered {}.", m.name), "status", "");
            }
            _ => {}
        }
    }

    /// Adds a line of type `kind`, said by `who` (empty for you or no one), to its tab.
    pub fn add(&mut self, text: impl Into<String>, kind: &str, who: &str) {
        let kind = type_of(kind);
        let at = self
            .tabs
            .iter()
            .position(|t| t.types.contains(&kind))
            .unwrap_or(0);
        let flash = self.tabs[at].flashes.contains(&kind);
        self.add_to(at, text.into(), kind, flash, who);
    }

    fn add_to(&mut self, at: usize, text: String, kind: &'static str, flash: bool, who: &str) {
        let tab = &mut self.tabs[at];
        let line = Line {
            text,
            kind,
            who: who.into(),
        };
        self.fresh.push(line.clone());
        tab.lines.push_back(line);
        while tab.lines.len() > LINES {
            tab.lines.pop_front();
        }
        if at != self.open && flash {
            tab.unread = true;
        }
    }

    /// The lines added since last asked.
    pub fn take_fresh(&mut self) -> Vec<Line> {
        std::mem::take(&mut self.fresh)
    }

    /// The tab for whispers with a character, by name in any case, made if it's not there yet,
    /// at `now` in seconds.
    pub fn whisper_tab(&mut self, name: &str, now: f64) -> usize {
        let id = format!("whisper:{}", name.to_lowercase());
        let at = match self.tabs.iter().position(|t| t.id == id) {
            Some(at) => at,
            None => {
                let mut made = tab(&id, name, &[], &["whisper"], &["whisper"]);
                made.to = name.into();
                self.tabs.push(made);
                self.tabs.len() - 1
            }
        };
        self.tabs[at].last = now;
        at
    }

    /// A whisper from `name` to `to`, `mine` when it's yours, in the tab of the one you're
    /// whispering with.
    pub fn whisper(&mut self, name: &str, to: &str, text: &str, mine: bool, now: f64) {
        let partner = if mine { to } else { name };
        let at = self.whisper_tab(partner, now);
        let tab = &mut self.tabs[at];
        tab.name = partner.into();
        tab.to = partner.into();
        let line = if mine {
            format!("To {to}: {text}")
        } else {
            self.reply_to = partner.into();
            format!("{name} whispers: {text}")
        };
        self.add_to(at, line, "whisper", !mine, if mine { "" } else { partner });
    }

    /// Drops the whisper tabs that have had no line for WHISPER_S, but the open one.
    pub fn drop_quiet_whispers(&mut self, now: f64) {
        let open = self.tabs[self.open].id.clone();
        self.tabs
            .retain(|t| t.id == open || t.kinds[0] != "whisper" || now - t.last <= WHISPER_S);
        self.open = self.tabs.iter().position(|t| t.id == open).unwrap_or(0);
    }

    /// Takes a line you typed, at `now` in seconds: says it, sends its command or emote, opens a
    /// whisper tab, picks a kind of chat, or shows an error. Gives what to send the server.
    pub fn submit(&mut self, text: &str, now: f64) -> Option<ClientMessage> {
        self.typed.add(text.trim());
        if let Some(args) = text.trim().strip_prefix("/filter")
            && (args.is_empty() || args.starts_with(' '))
        {
            let (line, set) = crate::chat_filter::command(args, self.filter);
            if let Some(on) = set {
                self.filter = on;
                self.filter_set = Some(on);
            }
            self.add(line, "status", "");
            return None;
        }
        let tab = self.tab();
        match read_line(text, tab.kind, &tab.to, &self.reply_to) {
            Typing::Nothing => None,
            Typing::Chat { kind, text, to } => {
                if let Some(picked) = TYPES.iter().find(|t| **t == kind) {
                    self.say_as(picked);
                }
                Some(ClientMessage::Chat(ChatFromClient { kind, text, to }))
            }
            Typing::SayAs(kind) => {
                self.say_as(kind);
                None
            }
            Typing::WhisperTab(name) => {
                let at = self.whisper_tab(&name, now);
                self.show(at);
                None
            }
            Typing::Emote(expression) => Some(ClientMessage::Emote(EmoteFromClient { expression })),
            Typing::Command(line) => Some(ClientMessage::Command(CommandFromClient { line })),
            Typing::Error(text) => {
                self.add(text, "error", "");
                None
            }
            Typing::Report(note) => {
                self.report = Some(note);
                None
            }
        }
    }

    /// The kind of chat a line with no slash goes as in the open tab, as the box's hint says it.
    pub fn hint(&self) -> String {
        let tab = self.tab();
        match tab.kind {
            "whisper" => format!("To {}", tab.to),
            kind => {
                let mut name = kind.to_string();
                name[..1].make_ascii_uppercase();
                name
            }
        }
    }

    /// Opens tab `at`, reading what it had.
    pub fn show(&mut self, at: usize) {
        self.open = at.min(self.tabs.len() - 1);
        self.tabs[self.open].unread = false;
    }

    /// Opens the tab `by` steps round from the open one, the tabs a ring.
    pub fn step(&mut self, by: isize) {
        let n = self.tabs.len() as isize;
        self.show((self.open as isize + by).rem_euclid(n) as usize);
    }

    /// Which way round the ring the nearest unread tab is: back, ahead, or both when it's as far
    /// either way; neither with none unread.
    pub fn unread_toward(&self) -> (bool, bool) {
        let n = self.tabs.len();
        let unread = |k: usize| self.tabs[(self.open + k) % n].unread;
        let ahead = (1..n).find(|k| unread(*k));
        let back = (1..n).find(|k| unread(n - k));
        match (back, ahead) {
            (Some(b), Some(a)) => (b <= a, a <= b),
            _ => (false, false),
        }
    }

    /// The open tab.
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.open]
    }

    /// Keeps saying lines with no slash as `kind` in the open tab, when it's one of its kinds.
    pub fn say_as(&mut self, kind: &'static str) {
        let tab = &mut self.tabs[self.open];
        if tab.kinds.contains(&kind) {
            tab.kind = kind;
        }
    }
}

/// What to do with a typed line.
#[derive(Debug, Clone, PartialEq)]
pub enum Typing {
    /// An empty line: nothing.
    Nothing,
    /// Say `text` as `kind`, to `to` for a whisper.
    Chat { kind: String, text: String, to: String },
    /// Keep saying lines as `kind`, a slash command having picked it with nothing to say.
    SayAs(&'static str),
    /// Open the whisper tab of the one named.
    WhisperTab(String),
    /// Show your face's expression.
    Emote(String),
    /// Send a command to the server.
    Command(String),
    /// Show an error in the log.
    Error(String),
    /// Report a problem saying this, or with nothing said, open the window to.
    Report(String),
}

/// The slash commands that pick a kind of chat, and keep saying it.
fn chat_kind(name: &str) -> Option<&'static str> {
    Some(match name {
        "s" | "say" => "say",
        "y" | "yell" => "yell",
        "z" | "zone" => "zone",
        "a" | "world" => "world",
        "p" | "party" => "party",
        _ => return None,
    })
}

/// The emotes, each a slash command showing its expression on your face, and what the log says
/// of it.
pub const EMOTES: [(&str, &str); 4] = [
    ("smile", "smiles"),
    ("grin", "grins"),
    ("smirk", "smirks"),
    ("frown", "frowns"),
];

/// What the log shows for someone's emote.
pub fn emote_line(name: &str, expression: &str) -> String {
    let did = EMOTES
        .iter()
        .find(|(e, _)| *e == expression)
        .map_or("makes a face", |(_, d)| *d);
    format!("{name} {did}.")
}

/// What the log shows for why an ability was refused, which the server says in lower case, as
/// "you need an enemy targeted".
pub fn refused_line(why: &str) -> String {
    let mut chars = why.trim().chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut line: String = first.to_uppercase().chain(chars).collect();
    if !line.ends_with(['.', '!', '?']) {
        line.push('.');
    }
    line
}

/// What the log shows for a line someone said.
pub fn chat_line(kind: &str, name: &str, text: &str) -> String {
    match kind {
        "zone" | "world" | "party" => format!("{name}: {text}"),
        "yell" => format!("{name} yells: {text}"),
        _ => format!("{name} says: {text}"),
    }
}

/// What to do with `text` typed in a tab whose lines with no slash go as `kind`, to `to` for a
/// whisper, with `reply_to` the last to whisper you. /w name text whispers, and /r text replies;
/// either with no text opens their tab.
pub fn read_line(text: &str, kind: &str, to: &str, reply_to: &str) -> Typing {
    let line = text.trim();
    if line.is_empty() {
        return Typing::Nothing;
    }
    let Some(command) = line.strip_prefix('/') else {
        return Typing::Chat {
            kind: kind.into(),
            text: line.into(),
            to: if kind == "whisper" {
                to.into()
            } else {
                String::new()
            },
        };
    };
    let name = command.split_whitespace().next().unwrap_or("");
    let said = command[name.len()..].trim();
    let lower = name.to_lowercase();
    if let Some(picked) = chat_kind(&lower) {
        return if said.is_empty() {
            Typing::SayAs(picked)
        } else {
            Typing::Chat {
                kind: picked.into(),
                text: said.into(),
                to: String::new(),
            }
        };
    }
    let whisper = |who: &str, rest: &str| {
        if rest.is_empty() {
            Typing::WhisperTab(who.into())
        } else {
            Typing::Chat {
                kind: "whisper".into(),
                text: rest.into(),
                to: who.into(),
            }
        }
    };
    match lower.as_str() {
        "w" | "whisper" => match said.split_once(char::is_whitespace) {
            _ if said.is_empty() => Typing::Error("Whisper to whom? Use /w and their name.".into()),
            Some((who, rest)) => whisper(who, rest.trim()),
            None => whisper(said, ""),
        },
        "r" | "reply" if reply_to.is_empty() => Typing::Error("No one has whispered to you yet.".into()),
        "r" | "reply" => whisper(reply_to, said),
        "bug" | "problem" => Typing::Report(said.into()),
        _ if EMOTES.iter().any(|(e, _)| *e == lower) => Typing::Emote(lower),
        _ => Typing::Command(line.into()),
    }
}

/// What you've typed, newest last, to step back through with up and down, with what you'd started
/// typing kept to come back to at the bottom.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Typed {
    lines: Vec<String>,
    at: usize,
    draft: String,
}

impl Typed {
    /// What was typed, kept in `path` a line each, or none when it doesn't read.
    pub fn read(path: &std::path::Path) -> Typed {
        let mut typed = Typed::default();
        for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
            typed.add(line);
        }
        typed
    }

    /// Keeps what was typed in `path`, a line each.
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut text = self.lines.join("\n");
        text.push('\n');
        std::fs::write(path, text)
    }

    /// How many lines were typed, and the last.
    pub fn latest(&self) -> (usize, Option<&str>) {
        (self.lines.len(), self.lines.last().map(String::as_str))
    }

    pub fn add(&mut self, line: &str) {
        if !line.is_empty() && self.lines.last().map(String::as_str) != Some(line) {
            self.lines.push(line.into());
        }
        if self.lines.len() > TYPED {
            self.lines.remove(0);
        }
        self.at = self.lines.len();
        self.draft.clear();
    }

    pub fn up(&mut self, current: &str) -> String {
        if self.at == self.lines.len() {
            self.draft = current.into();
        }
        self.at = self.at.saturating_sub(1);
        self.lines.get(self.at).cloned().unwrap_or_else(|| current.into())
    }

    pub fn down(&mut self) -> String {
        self.at = (self.at + 1).min(self.lines.len());
        self.lines
            .get(self.at)
            .cloned()
            .unwrap_or_else(|| self.draft.clone())
    }
}
