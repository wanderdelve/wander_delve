//! Commands (game/commands.go): what a player types after a slash. The server reads every one
//! and answers in the player's log.

use super::Game;
use super::social::ALLY_NOTE_HELP;

/// The longest line a command can be.
pub const MAX_COMMAND_LINE: usize = 200;

/// Each command, with how to use it.
pub const COMMANDS: &[(&str, &str)] = &[
    ("accept", "/accept, for a party invite"),
    ("ally", "/ally <name>, or /ally to list your allies online"),
    ("allynote", ALLY_NOTE_HELP),
    ("decline", "/decline, for a party invite"),
    (
        "friend",
        "/friend <handle>, to ask an account to be friends or to agree",
    ),
    ("guild", super::guilds::GUILD_HELP),
    ("help", "/help"),
    ("ignore", "/ignore <name>, or /ignore to list who you ignore"),
    (
        "inspect",
        "/inspect <name>, someone near you, to see what they wear",
    ),
    ("invite", "/invite <name>, to your party"),
    ("kick", "/kick <name>, from the party you lead"),
    ("leave", "/leave, your party"),
    (
        "loot",
        "/loot free, round, or group [quality], for the party you lead",
    ),
    ("promote", "/promote <name>, to lead your party"),
    ("spar", "/spar [on or off]"),
    ("unally", "/unally <name>"),
    ("unfriend", "/unfriend <handle>"),
    ("unignore", "/unignore <name>"),
];

impl Game {
    /// Runs what a player typed, and answers in its log.
    pub(super) fn command(&mut self, id: i64, line: &str) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = fields
            .first()
            .filter(|f| line.len() <= MAX_COMMAND_LINE && f.starts_with('/'))
        else {
            return self.answer(id, "error", "Commands start with /. Try /help.");
        };
        let name = first[1..].to_lowercase();
        let args = &fields[1..];
        let done = match name.as_str() {
            "accept" => self.answer_invite(id, true),
            "ally" => self.ally(id, args),
            "allynote" => self.ally_note(id, args),
            "decline" => self.answer_invite(id, false),
            "friend" => self.befriend(id, args),
            "guild" => self.guild_command(id, args),
            "help" => {
                let admin = self.is_admin(id);
                let shown = super::admin::ADMIN_COMMANDS.iter().filter(|_| admin);
                let mut all: Vec<_> = COMMANDS.iter().chain(shown).collect();
                all.sort();
                for (_, usage) in all {
                    self.answer(id, "reply", usage);
                }
                Ok(())
            }
            "inspect" => self.inspect(id, args),
            "spar" => self.spar(id, args),
            "ignore" => self.ignore(id, args),
            "invite" => self.invite(id, args),
            "kick" => self.kick(id, args),
            "leave" => self.leave_party(id, args),
            "loot" => self.set_loot(id, args),
            "promote" => self.promote(id, args),
            "unally" => self.unally(id, args),
            "unfriend" => self.unfriend(id, args),
            "unignore" => self.unignore(id, args),
            _ => self
                .admin_command(id, &name, args)
                .unwrap_or_else(|| Err(format!("There's no /{name}. Try /help."))),
        };
        if let Err(why) = done {
            self.answer(id, "error", &why);
        }
    }
}
