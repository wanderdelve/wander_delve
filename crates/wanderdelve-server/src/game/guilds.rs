//! Guilds (game/guild.go, with what Rails' guild pages did): a guild is a group of accounts, each
//! in at most one, with a leader. `/guild` commands stand in for the pages: founding one, applying
//! to join and withdrawing, and for its leader, accepting and declining who applied, removing
//! members, renaming it and passing leadership on. Nobody disbands one. The leader leaves only
//! after passing leadership on, and once they haven't played in LEADER_AWAY, any member can take
//! it over.
//!
//! Guild chat reaches every member playing. Ignoring someone doesn't hide their guild chat. A
//! guild keeps its lines a week, and at most KEPT_LINES of them.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{ChatFromServer, GuildChatFromServer, GuildChatLine, ServerMessage};
use wanderdelve_protocol::rails::GuildLine;
use wanderdelve_saves::Guild;

use super::Game;
use crate::stamps::{parse_stamp, stamp};

pub const NAME_LENGTH: std::ops::RangeInclusive<usize> = 7..=40;
pub const LEADER_AWAY_DAYS: i64 = 30;
pub const KEPT_LINES: i64 = 1000;
pub const KEEP_LINES_DAYS: i64 = 7;
/// How many lines guild chat shows as it opens.
pub const RECENT_LINES: usize = 100;
/// How many applications an account can have open at once.
pub const OPEN_APPLICATIONS: usize = 3;
pub const GUILD_HELP: &str = "/guild, or /guild found|apply|withdraw <name>, accept|decline|remove|lead <handle>, rename <name>, leave or takeover";

const DAY: i64 = 24 * 3600;

/// The guilds, by id.
#[derive(Default)]
pub struct Guilds {
    pub list: BTreeMap<i64, Guild>,
}

impl Guilds {
    pub fn new(list: Vec<Guild>) -> Guilds {
        Guilds {
            list: list.into_iter().map(|g| (g.id, g)).collect(),
        }
    }

    /// The guild an account's in.
    pub fn of(&self, user: i64) -> Option<&Guild> {
        if user == 0 {
            return None;
        }
        self.list.values().find(|g| g.members.contains(&user))
    }

    fn named(&self, name: &str) -> Option<&Guild> {
        let key = name.to_lowercase();
        self.list.values().find(|g| g.name.to_lowercase() == key)
    }
}

/// A guild's name with its spaces squeezed and control characters gone.
fn clean_name(words: &[&str]) -> String {
    words
        .join(" ")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Game {
    pub fn with_guilds(mut self, guilds: Vec<Guild>) -> Game {
        self.guilds = Guilds::new(guilds);
        self
    }

    fn user_of(&self, id: i64) -> i64 {
        self.social.people.get(&id).map_or(0, |p| p.user_id)
    }

    /// An account's handle, or its id for one with none.
    fn guild_handle(&self, user: i64) -> String {
        self.social
            .people
            .values()
            .find(|p| p.user_id == user && !p.handle.is_empty())
            .map_or_else(|| format!("#{user}"), |p| p.handle.clone())
    }

    /// The account with a handle, in any case.
    fn user_handled(&self, handle: &str) -> Option<i64> {
        let h = handle.trim_start_matches('@');
        self.social
            .people
            .values()
            .find(|p| p.user_id != 0 && p.handle.eq_ignore_ascii_case(h))
            .map(|p| p.user_id)
    }

    fn keep_guild(&mut self, gid: i64) {
        let Some(g) = self.guilds.list.get(&gid).cloned() else {
            return;
        };
        if let Some(saver) = self.saver() {
            saver.save_guild(Guild {
                lines: Vec::new(),
                ..g
            });
        }
    }

    /// Runs a /guild command.
    pub(super) fn guild_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let user = self.user_of(id);
        if user == 0 {
            return Err("You need an account to be in a guild.".into());
        }
        let Some((what, rest)) = args.split_first() else {
            return self.guild_info(id, user);
        };
        match what.to_lowercase().as_str() {
            "found" => self.found_guild(id, user, &clean_name(rest)),
            "apply" => self.apply_to_guild(id, user, &clean_name(rest)),
            "withdraw" => self.withdraw_from_guild(id, user, &clean_name(rest)),
            "accept" | "decline" => {
                let accept = what.eq_ignore_ascii_case("accept");
                self.answer_application(id, user, rest.first().copied().unwrap_or(""), accept)
            }
            "remove" => self.remove_member(id, user, rest.first().copied().unwrap_or("")),
            "lead" => self.pass_guild(id, user, rest.first().copied().unwrap_or("")),
            "rename" => self.rename_guild(id, user, &clean_name(rest)),
            "leave" => self.leave_guild(id, user),
            "takeover" => self.take_over_guild(id, user),
            _ => Err(GUILD_HELP.into()),
        }
    }

    /// Tells a player its guild: its name, leader and members, and for its leader, who's applied.
    fn guild_info(&mut self, id: i64, user: i64) -> Result<(), String> {
        let Some(g) = self.guilds.of(user).cloned() else {
            return Err(format!("You aren't in a guild. {GUILD_HELP}"));
        };
        let members: Vec<String> = g.members.iter().map(|m| self.guild_handle(*m)).collect();
        self.answer(
            id,
            "reply",
            &format!("{}, led by {}.", g.name, self.guild_handle(g.leader)),
        );
        self.answer(id, "reply", &format!("Members: {}.", members.join(", ")));
        if g.leader == user && !g.applications.is_empty() {
            let asks: Vec<String> = g.applications.iter().map(|m| self.guild_handle(*m)).collect();
            self.answer(id, "reply", &format!("Applied: {}.", asks.join(", ")));
        }
        Ok(())
    }

    fn found_guild(&mut self, id: i64, user: i64, name: &str) -> Result<(), String> {
        if self.guilds.of(user).is_some() {
            return Err("You're in a guild already.".into());
        }
        self.check_guild_name(name, 0)?;
        let gid = self.guilds.list.keys().next_back().map_or(1, |n| n + 1);
        let g = Guild {
            id: gid,
            name: name.into(),
            leader: user,
            leader_since: stamp(self.time()),
            members: vec![user],
            ..Guild::default()
        };
        self.guilds.list.insert(gid, g);
        self.keep_guild(gid);
        self.drop_applications(user);
        self.answer(id, "reply", &format!("You founded {name}."));
        Ok(())
    }

    /// Why a guild can't take a name, the guild with `gid` aside.
    fn check_guild_name(&self, name: &str, gid: i64) -> Result<(), String> {
        let n = name.chars().count();
        if !NAME_LENGTH.contains(&n) {
            return Err(format!(
                "A guild's name is {} to {} characters.",
                NAME_LENGTH.start(),
                NAME_LENGTH.end()
            ));
        }
        if self.guilds.named(name).is_some_and(|g| g.id != gid) {
            return Err(format!("There's a guild called {name} already."));
        }
        Ok(())
    }

    /// Takes an account's applications back, as it joins or founds a guild.
    fn drop_applications(&mut self, user: i64) {
        let had: Vec<i64> = self
            .guilds
            .list
            .values()
            .filter(|g| g.applications.contains(&user))
            .map(|g| g.id)
            .collect();
        for gid in had {
            if let Some(g) = self.guilds.list.get_mut(&gid) {
                g.applications.retain(|u| *u != user);
            }
            self.keep_guild(gid);
        }
    }

    fn apply_to_guild(&mut self, id: i64, user: i64, name: &str) -> Result<(), String> {
        let Some(gid) = self.guilds.named(name).map(|g| g.id) else {
            return Err(format!("There's no guild called {name}."));
        };
        if self.social.people.get(&id).is_none_or(|p| p.handle.is_empty()) {
            return Err("Set your handle on your profile first.".into());
        }
        if self.guilds.of(user).is_some() {
            return Err("You're in a guild already.".into());
        }
        if self.guilds.list[&gid].applications.contains(&user) {
            return Err("You've applied already.".into());
        }
        let open = self
            .guilds
            .list
            .values()
            .filter(|g| g.applications.contains(&user))
            .count();
        if open >= OPEN_APPLICATIONS {
            return Err(format!(
                "You can have {OPEN_APPLICATIONS} applications open at once. Withdraw one to apply here."
            ));
        }
        let g = self.guilds.list.get_mut(&gid).expect("the guild");
        g.applications.push(user);
        let (leader, gname) = (g.leader, g.name.clone());
        self.keep_guild(gid);
        self.answer(id, "reply", &format!("You applied to {gname}."));
        let handle = self.guild_handle(user);
        for o in self.playing_as(leader) {
            self.answer(o, "status", &format!("{handle} applied to join {gname}."));
        }
        Ok(())
    }

    fn withdraw_from_guild(&mut self, id: i64, user: i64, name: &str) -> Result<(), String> {
        let Some(gid) = self
            .guilds
            .named(name)
            .filter(|g| g.applications.contains(&user))
            .map(|g| g.id)
        else {
            return Err(format!("You haven't applied to {name}."));
        };
        let g = self.guilds.list.get_mut(&gid).expect("the guild");
        g.applications.retain(|u| *u != user);
        let gname = g.name.clone();
        self.keep_guild(gid);
        self.answer(id, "reply", &format!("You withdrew your application to {gname}."));
        Ok(())
    }

    /// The guild an account leads.
    fn led_by(&self, user: i64) -> Result<i64, String> {
        match self.guilds.of(user) {
            Some(g) if g.leader == user => Ok(g.id),
            Some(_) => Err("Only your guild's leader can do that.".into()),
            None => Err("You aren't in a guild.".into()),
        }
    }

    fn answer_application(&mut self, id: i64, user: i64, handle: &str, accept: bool) -> Result<(), String> {
        let gid = self.led_by(user)?;
        let Some(other) = self
            .user_handled(handle)
            .filter(|o| self.guilds.list[&gid].applications.contains(o))
        else {
            return Err(format!("{handle} hasn't applied."));
        };
        let g = self.guilds.list.get_mut(&gid).expect("the guild");
        g.applications.retain(|u| *u != other);
        let gname = g.name.clone();
        if accept {
            g.members.push(other);
            self.drop_applications(other);
        }
        self.keep_guild(gid);
        let (said, told) = if accept {
            (
                format!("{handle} joined {gname}."),
                format!("You joined {gname}."),
            )
        } else {
            (
                format!("You declined {handle}'s application."),
                format!("{gname} declined your application."),
            )
        };
        self.answer(id, "reply", &said);
        for o in self.playing_as(other) {
            self.answer(o, "status", &told);
        }
        Ok(())
    }

    fn remove_member(&mut self, id: i64, user: i64, handle: &str) -> Result<(), String> {
        let gid = self.led_by(user)?;
        let Some(other) = self
            .user_handled(handle)
            .filter(|o| self.guilds.list[&gid].members.contains(o))
        else {
            return Err(format!("{handle} isn't in your guild."));
        };
        if other == user {
            return Err("The leader can't leave before passing leadership on.".into());
        }
        let g = self.guilds.list.get_mut(&gid).expect("the guild");
        g.members.retain(|u| *u != other);
        let gname = g.name.clone();
        self.keep_guild(gid);
        self.answer(id, "reply", &format!("You removed {handle} from {gname}."));
        for o in self.playing_as(other) {
            self.answer(o, "status", &format!("You were removed from {gname}."));
        }
        Ok(())
    }

    fn pass_guild(&mut self, id: i64, user: i64, handle: &str) -> Result<(), String> {
        let gid = self.led_by(user)?;
        let Some(other) = self
            .user_handled(handle)
            .filter(|o| *o != user && self.guilds.list[&gid].members.contains(o))
        else {
            return Err(format!("{handle} isn't in your guild."));
        };
        let since = stamp(self.time());
        let g = self.guilds.list.get_mut(&gid).expect("the guild");
        (g.leader, g.leader_since) = (other, since);
        let gname = g.name.clone();
        self.keep_guild(gid);
        self.answer(id, "reply", &format!("{handle} leads {gname} now."));
        for o in self.playing_as(other) {
            self.answer(o, "status", &format!("You lead {gname} now."));
        }
        Ok(())
    }

    fn rename_guild(&mut self, id: i64, user: i64, name: &str) -> Result<(), String> {
        let gid = self.led_by(user)?;
        self.check_guild_name(name, gid)?;
        self.guilds.list.get_mut(&gid).expect("the guild").name = name.into();
        self.keep_guild(gid);
        self.answer(id, "reply", &format!("Your guild is called {name} now."));
        Ok(())
    }

    fn leave_guild(&mut self, id: i64, user: i64) -> Result<(), String> {
        let Some(g) = self.guilds.of(user).cloned() else {
            return Err("You aren't in a guild.".into());
        };
        if g.leader == user {
            return Err("The leader can't leave before passing leadership on.".into());
        }
        self.guilds
            .list
            .get_mut(&g.id)
            .expect("the guild")
            .members
            .retain(|u| *u != user);
        self.keep_guild(g.id);
        self.answer(id, "reply", &format!("You left {}.", g.name));
        Ok(())
    }

    /// Makes a member the leader, once the leader hasn't played in LEADER_AWAY_DAYS, counting from
    /// when they came to lead it if they've played since.
    fn take_over_guild(&mut self, id: i64, user: i64) -> Result<(), String> {
        let Some(g) = self.guilds.of(user).cloned() else {
            return Err("You aren't in a guild.".into());
        };
        if g.leader == user {
            return Err("You lead it already.".into());
        }
        let now = self.time();
        let played = self
            .social
            .seen
            .get(&g.leader)
            .and_then(|s| parse_stamp(&s.seen_at));
        let playing = !self.playing_as(g.leader).is_empty();
        let since = [played, parse_stamp(&g.leader_since)].into_iter().flatten().max();
        let away = !playing
            && since.is_none_or(|t| {
                t.add(LEADER_AWAY_DAYS * DAY * wanderdelve_combat::SECOND)
                    .before(now)
            });
        if !away {
            return Err(format!(
                "Only once the leader hasn't played in {LEADER_AWAY_DAYS} days."
            ));
        }
        self.pass_guild_to(g.id, user);
        self.answer(id, "reply", &format!("You lead {} now.", g.name));
        Ok(())
    }

    fn pass_guild_to(&mut self, gid: i64, user: i64) {
        let since = stamp(self.time());
        if let Some(g) = self.guilds.list.get_mut(&gid) {
            (g.leader, g.leader_since) = (user, since);
        }
        self.keep_guild(gid);
    }

    /// Says a line in a player's guild, to every member playing.
    pub(super) fn guild_say(&mut self, id: i64, text: &str) {
        let user = self.user_of(id);
        let Some(gid) = self.guilds.of(user).map(|g| g.id) else {
            return self.answer(id, "error", "You aren't in a guild.");
        };
        let now = self.time();
        let name = self
            .social
            .people
            .get(&id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let next = self
            .guilds
            .list
            .values()
            .flat_map(|g| g.lines.iter().map(|l| l.id))
            .max()
            .unwrap_or(0)
            + 1;
        let line = GuildLine {
            id: next,
            user_id: user,
            character: id,
            name: name.clone(),
            text: text.into(),
            at: stamp(now),
            from_page: false,
        };
        let keep_after = stamp(now.add(-KEEP_LINES_DAYS * DAY * wanderdelve_combat::SECOND));
        let g = self.guilds.list.get_mut(&gid).expect("the guild");
        g.lines.push(line.clone());
        g.lines.retain(|l| l.at >= keep_after);
        let over = g.lines.len().saturating_sub(KEPT_LINES as usize);
        g.lines.drain(..over);
        let members = g.members.clone();
        if let Some(saver) = self.saver() {
            saver.save_guild_line(gid, line, keep_after, KEPT_LINES);
        }
        let said = ServerMessage::Chat(ChatFromServer {
            kind: "guild".into(),
            id,
            name,
            text: text.into(),
            to: String::new(),
        });
        let hearing: Vec<i64> = members.iter().flat_map(|m| self.playing_as(*m)).collect();
        for o in hearing {
            self.send(o, &said);
        }
    }

    /// Tells a player its guild's recent lines (guildChat).
    pub(super) fn send_guild_chat(&mut self, id: i64) {
        let user = self.user_of(id);
        let keep_after = stamp(
            self.time()
                .add(-KEEP_LINES_DAYS * DAY * wanderdelve_combat::SECOND),
        );
        let m = match self.guilds.of(user) {
            Some(g) => {
                let recent: Vec<&GuildLine> = g.lines.iter().filter(|l| l.at >= keep_after).collect();
                let from = recent.len().saturating_sub(RECENT_LINES);
                GuildChatFromServer {
                    guild: g.name.clone(),
                    lines: recent[from..]
                        .iter()
                        .map(|l| GuildChatLine {
                            id: l.character,
                            name: l.name.clone(),
                            text: l.text.clone(),
                            at: l.at.clone(),
                        })
                        .collect(),
                }
            }
            None => GuildChatFromServer::default(),
        };
        self.send(id, &ServerMessage::GuildChat(m));
    }
}
