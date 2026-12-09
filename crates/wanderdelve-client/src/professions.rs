//! Your professions as the server says them: those you have, with your skill; the crafting window
//! of one; a trainer's training; the gathering nodes near you, the bodies you can skin and your
//! fishing line; and what you're using or making, for how long. Objects aren't drawn yet, so
//! nodes, bodies and the bobber are reached through buttons (professions_view.rs).

use std::collections::BTreeSet;

use wanderdelve_protocol::messages::{
    CraftRecipe, CraftingFromServer, FishingFromServer, GatherNode, ServerMessage, ShownProfession,
    TrainerFromServer,
};

/// How near a body you have to be to skin it, in feet.
pub const SKIN_REACH_FT: f64 = 10.0;
/// The prefix of the key that skins a body, `skin:<id>`.
pub const SKIN_PREFIX: &str = "skin:";

/// Something you're using or making: its label, and when it started and ends, in the scene's
/// seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Using {
    pub label: String,
    pub from: f64,
    pub until: f64,
}

#[derive(Debug, Default)]
pub struct Crafts {
    pub professions: Vec<ShownProfession>,
    pub crafting: Option<CraftingFromServer>,
    pub trainer: Option<TrainerFromServer>,
    pub nodes: Vec<GatherNode>,
    pub fishing: Option<FishingFromServer>,
    pub skinnable: BTreeSet<i64>,
    pub using: Option<Using>,
}

impl Crafts {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Professions(m) => {
                self.professions = m.professions.clone();
                // A window of a profession you've given up closes.
                if self
                    .crafting
                    .as_ref()
                    .is_some_and(|c| !self.professions.iter().any(|p| p.id == c.profession))
                {
                    self.crafting = None;
                }
            }
            ServerMessage::Crafting(m) => self.crafting = Some(m.clone()),
            ServerMessage::Trainer(m) => self.trainer = Some(m.clone()),
            ServerMessage::DialogueEnd(m) => {
                if self.trainer.as_ref().is_some_and(|t| t.npc == m.npc) {
                    self.trainer = None;
                }
            }
            ServerMessage::Nodes(m) => self.nodes = m.nodes.clone(),
            ServerMessage::Fishing(m) => {
                self.fishing = m.at.is_some().then(|| m.clone());
            }
            ServerMessage::Skinnable(m) => {
                if m.has {
                    self.skinnable.insert(m.id);
                } else {
                    self.skinnable.remove(&m.id);
                }
            }
            ServerMessage::ObjectUsing(m) => {
                self.using = (m.time > 0.0).then(|| Using {
                    label: m.label.clone(),
                    from: now,
                    until: now + m.time,
                });
            }
            _ => {}
        }
    }

    /// What you're using or making at `now`, and how far along, 0 to 1.
    pub fn using_at(&self, now: f64) -> Option<(&str, f32)> {
        let u = self.using.as_ref().filter(|u| u.until > now)?;
        let share = ((now - u.from) / (u.until - u.from).max(0.001)).clamp(0.0, 1.0);
        Some((&u.label, share as f32))
    }

    /// The node nearest `at` that's within its reach, and not one only a status reveals.
    pub fn node_in_reach(&self, at: [f64; 3]) -> Option<&GatherNode> {
        self.nodes
            .iter()
            .filter(|n| !n.revealed)
            .map(|n| (n, (n.at[0] - at[0]).hypot(n.at[1] - at[2])))
            .filter(|(n, gap)| *gap <= n.reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(n, _)| n)
    }
}

/// What keeps you from a trainer's rank or recipe without hiding it: your level or skill, or its
/// cost.
const SHOWN_BLOCKERS: [&str; 4] = ["", "level", "skill", "cost"];

/// Whether a trainer lists a rank or recipe: never one you know, and one something other than
/// your level, skill or copper keeps you from only when you ask to see those.
pub fn trainer_shows(known: bool, blocked_by: &str, unlearnable: bool) -> bool {
    !known && (unlearnable || SHOWN_BLOCKERS.contains(&blocked_by))
}

/// Whether you could make a recipe now.
pub fn can_create(r: &CraftRecipe) -> bool {
    r.can > 0 && (r.tool.is_empty() || r.tool_have) && (r.station.is_empty() || r.station_near)
}

/// A station's tag as words: `stone-forge` as `Stone forge`.
pub fn station_words(tag: &str) -> String {
    let words = tag.replace('-', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// How many moments of inspiration you have, and when the next comes.
pub fn inspiration_words(c: &CraftingFromServer) -> String {
    let have = format!("Inspiration {} / {}", c.inspiration, c.inspiration_max);
    if c.next_inspiration <= 0.0 {
        return have;
    }
    let hours = (c.next_inspiration / 3600.0).floor() as i64;
    let minutes = ((c.next_inspiration / 60.0).ceil() as i64).max(1);
    let plural = |n: i64| if n == 1 { "" } else { "s" };
    if hours >= 1 {
        format!("{have}, the next in {hours} hour{}", plural(hours))
    } else {
        format!("{have}, the next in {minutes} minute{}", plural(minutes))
    }
}

/// The color a recipe's name shows in, by how likely making it is to raise your skill.
pub fn recipe_color(color: &str) -> egui::Color32 {
    match color {
        "orange" => egui::Color32::from_rgb(0xff, 0x80, 0x40),
        "yellow" => egui::Color32::from_rgb(0xff, 0xff, 0x00),
        "green" => egui::Color32::from_rgb(0x40, 0xc0, 0x40),
        _ => egui::Color32::from_rgb(0x80, 0x80, 0x80),
    }
}
